use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env,
    error::Error,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    process::Command,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const PLATFORMS: [&str; 3] = ["linux", "macos", "windows"];

fn target(platform: &str) -> Result<&'static str> {
    match platform {
        "linux" => Ok("x86_64-unknown-linux-gnu"),
        "macos" => Ok("aarch64-apple-darwin"),
        "windows" => Ok("x86_64-pc-windows-msvc"),
        _ => Err(format!("unknown platform: {platform}").into()),
    }
}

struct Config {
    name: String,
    repository: String,
    version: String,
    jackdaw: String,
    bevy: String,
}
impl Config {
    fn load() -> Result<Self> {
        let cargo: toml::Value = toml::from_str(&fs::read_to_string("Cargo.toml")?)?;
        let pins: toml::Value = toml::from_str(&fs::read_to_string("jackdaw.toml")?)?;
        let field = |doc: &toml::Value, section: &str, key: &str| -> Result<String> {
            Ok(doc.get(section).and_then(|v| v.get(key)).and_then(toml::Value::as_str).ok_or_else(|| format!("missing {section}.{key}"))?.to_owned())
        };
        Ok(Self {
            name: field(&cargo, "package", "name")?,
            repository: field(&cargo, "package", "repository")?,
            version: field(&cargo, "package", "version")?,
            jackdaw: field(&pins, "jackdaw", "version")?,
            bevy: field(&pins, "jackdaw", "bevy")?,
        })
    }
    fn bundle(&self, platform: &str) -> Result<PathBuf> {
        Ok(Path::new("dist").join(format!("{}-{}-{}.jdext", self.name, self.version, target(platform)?)))
    }
    fn check_tag(&self, tag: &str) -> Result<()> {
        if tag != format!("v{}", self.version) {
            return Err(format!("Expected tag v{}, got {tag}", self.version).into());
        }
        self.changelog_notes(tag)?;
        Ok(())
    }
    fn changelog_notes(&self, tag: &str) -> Result<String> {
        let heading = format!("## [{tag}] - ");
        let mut in_section = false;
        let mut notes = Vec::new();
        let changelog = fs::read_to_string("CHANGELOG.md")?;
        for line in changelog.lines() {
            if !in_section {
                if let Some(date) = line.strip_prefix(&heading) {
                    let bytes = date.as_bytes();
                    let valid_date = bytes.len() == 10
                        && bytes[4] == b'-'
                        && bytes[7] == b'-'
                        && bytes.iter().enumerate().all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit());
                    if !valid_date {
                        return Err(format!("Expected a dated CHANGELOG.md heading for {tag}: {line}").into());
                    }
                    in_section = true;
                    continue;
                }
            } else if line.starts_with("## ") {
                break;
            }
            if in_section {
                notes.push(line);
            }
        }
        if !in_section {
            return Err(format!("Missing dated CHANGELOG.md section `## [{tag}] - YYYY-MM-DD`").into());
        }
        let body = notes.join("\n").trim().to_owned();
        if body.is_empty() {
            return Err(format!("CHANGELOG.md section for {tag} is empty").into());
        }
        // A release page has no folder that relative links could start from.
        Ok(body.replace("](docs/", &format!("]({}/blob/{tag}/docs/", self.repository)))
    }
    fn inspect(&self, platform: &str) -> Result<Value> {
        let path = self.bundle(platform)?;
        let bundle: Value = serde_json::from_reader(fs::File::open(&path)?)?;
        let manifest = &bundle["manifest"];
        if manifest["id"] != self.name || manifest["version"] != self.version || manifest["target"] != target(platform)? {
            return Err(format!("Unexpected manifest in {}", path.display()).into());
        }
        let abi = manifest["sdk_abi"].as_str().ok_or("missing sdk_abi")?;
        let key = bundle["publisher_key"].as_str().ok_or("missing publisher key")?;
        Ok(
            json!({"file": path.file_name().ok_or("missing filename")?.to_string_lossy(), "sha256": hash(&path)?, "target": target(platform)?, "sdk_abi": abi, "publisher_key": key}),
        )
    }
    fn check_sdk(&self, platform: &str) -> Result<String> {
        let output = Command::new("jd").args(["extension", "abi", "--json"]).output()?;
        if !output.status.success() {
            return Err("jd extension abi failed".into());
        }
        let abi: Value = serde_json::from_slice(&output.stdout)?;
        if abi["jackdaw"] != self.jackdaw || abi["bevy"] != self.bevy || abi["target"] != target(platform)? {
            return Err(format!("Unexpected SDK: {abi}").into());
        }
        let key = abi["sdk_abi"].as_str().filter(|s| !s.is_empty()).ok_or("missing sdk_abi")?;
        println!("{key} {}", target(platform)?);
        Ok(key.to_owned())
    }
    fn install_sdk(&self, platform: &str) -> Result<()> {
        let triple = target(platform)?;
        let archive = format!("jackdaw-{triple}.{}", if platform == "linux" { "tar.zst" } else { "zip" });
        let url = if platform == "macos" {
            env::var("SDK_URL")?
        } else {
            format!("https://github.com/jbuehler23/jackdaw/releases/download/v{}/{archive}", self.jackdaw)
        };
        let expected = env::var("SDK_SHA256")?;
        if url.is_empty() || expected.is_empty() {
            return Err("Missing SDK URL or checksum".into());
        }
        let temp = PathBuf::from(env::var_os("RUNNER_TEMP").ok_or("missing RUNNER_TEMP")?);
        let path = temp.join(&archive);
        run(Command::new("curl").args(["--proto", "=https", "-fsSL", "--retry", "3", "--output"]).arg(&path).arg(url))?;
        if hash(&path)? != expected.to_lowercase() {
            return Err(format!("Incorrect SHA-256 for {archive}").into());
        }
        if platform == "linux" {
            run(Command::new("tar").arg("--zstd").arg("-xf").arg(&path).arg("-C").arg(&temp))?;
        } else {
            run(Command::new("tar").arg("-xf").arg(&path).arg("-C").arg(&temp))?;
        }
        let root = temp.join(format!("jackdaw-{triple}"));
        if !root.join("sdk/manifest.txt").is_file() || !root.join("sdk").join(triple).is_dir() {
            return Err(format!("Missing SDK for {triple} in {}", root.display()).into());
        }
        let toolchain = fs::read_to_string(root.join("toolchain.txt"))?;
        run(Command::new("rustup").args(["toolchain", "install", toolchain.trim(), "--profile", "minimal"]))?;
        writeln!(fs::OpenOptions::new().append(true).open(env::var_os("GITHUB_PATH").ok_or("missing GITHUB_PATH")?)?, "{}", root.display())?;
        Ok(())
    }
}
fn run(cmd: &mut Command) -> Result<()> {
    if !cmd.status()?.success() {
        return Err(format!("command failed: {cmd:?}").into());
    }
    Ok(())
}
fn hash(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let size = file.read(&mut buffer)?;
        if size == 0 {
            break;
        }
        hash.update(&buffer[..size]);
    }
    Ok(hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect())
}
fn checksum_line(asset: &Value) -> Result<String> {
    Ok(format!("{}  {}\n", asset["sha256"].as_str().ok_or("missing hash")?, asset["file"].as_str().ok_or("missing filename")?))
}
fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    let command = args.next().ok_or("usage: release <command> <platform-or-tag>")?;
    let value = args.next().ok_or("missing platform or tag")?;
    if args.next().is_some() {
        return Err("unexpected extra argument".into());
    }
    let config = Config::load()?;
    match command.as_str() {
        "check-tag" => config.check_tag(&value)?,
        "release-notes" => {
            config.check_tag(&value)?;
            println!("{}", config.changelog_notes(&value)?);
        }
        "check-sdk" => {
            config.check_sdk(&value)?;
        }
        "verify-bundle" => {
            let asset = config.inspect(&value)?;
            if asset["sdk_abi"] != config.check_sdk(&value)? {
                return Err("Bundle ABI differs from the installed editor".into());
            }
            if fs::read_to_string(format!("dist/checksums-{value}.txt"))? != checksum_line(&asset)? {
                return Err("Bundle checksum mismatch".into());
            }
        }
        "install-sdk" => config.install_sdk(&value)?,
        "bundle" => println!("{}", config.bundle(&value)?.to_string_lossy().replace('\\', "/")),
        "checksum" => {
            let asset = config.inspect(&value)?;
            fs::write(format!("dist/checksums-{value}.txt"), checksum_line(&asset)?)?;
        }
        "assemble" => {
            config.check_tag(&value)?;
            let mut assets = serde_json::Map::new();
            let mut key = None;
            for platform in PLATFORMS {
                let asset = config.inspect(platform)?;
                if fs::read_to_string(format!("dist/checksums-{platform}.txt"))? != checksum_line(&asset)? {
                    return Err(format!("Checksum mismatch for {platform}").into());
                }
                let current = asset["publisher_key"].as_str().ok_or("missing publisher key")?.to_owned();
                if key.as_ref().is_some_and(|previous| previous != &current) {
                    return Err("Bundles must be signed by the same publisher".into());
                }
                key = Some(current);
                assets.insert(platform.to_owned(), asset);
            }
            let metadata =
                json!({"version": config.version, "jackdaw": config.jackdaw, "bevy": config.bevy, "commit": env::var("GITHUB_SHA")?, "bundles": assets});
            fs::write("dist/release-metadata.json", format!("{}\n", serde_json::to_string_pretty(&metadata)?))?;
        }
        _ => return Err(format!("unknown command: {command}").into()),
    }
    Ok(())
}
