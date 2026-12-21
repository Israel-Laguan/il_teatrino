"""Check the native SDK and assemble Il Teatrino release assets (Python 3.11+)."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tomllib
import zipfile

PACKAGE = tomllib.loads(Path("Cargo.toml").read_text())["package"]
PINS = tomllib.loads(Path("jackdaw.toml").read_text())["jackdaw"]
VERSION = PACKAGE["version"]
DIST = Path("dist")
TARGETS = {
    "linux": "x86_64-unknown-linux-gnu",
    "macos": "x86_64-apple-darwin",
    "windows": "x86_64-pc-windows-msvc",
}


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def check_tag(tag):
    if tag != f"v{VERSION}":
        raise SystemExit(f"Expected tag v{VERSION}, got {tag}")
    if not Path(f"RELEASE-{tag}.md").is_file():
        raise SystemExit(f"Missing RELEASE-{tag}.md")


def install_sdk(platform):
    target = TARGETS[platform]
    archive = f"jackdaw-{target}." + ("tar.zst" if platform == "linux" else "zip")
    base = f"https://github.com/jbuehler23/jackdaw/releases/download/v{PINS['version']}"
    url = os.environ.get("SDK_URL") if platform == "macos" else f"{base}/{archive}"
    expected = os.environ.get("SDK_SHA256")
    if not url or not expected:
        raise SystemExit("Missing SDK URL or checksum. See docs/RELEASE_PROCESS.md")
    temp = Path(os.environ["RUNNER_TEMP"])
    path = temp / archive
    subprocess.run(["curl", "--proto", "=https", "-fsSL", "--retry", "3",
                    "--output", path, url], check=True)
    if digest(path) != expected.lower():
        raise SystemExit(f"Incorrect SHA-256 for {archive}")
    if platform == "windows":
        with zipfile.ZipFile(path) as sdk:
            sdk.extractall(temp)
    elif platform == "macos":
        subprocess.run(["unzip", "-q", path, "-d", temp], check=True)
    else:
        subprocess.run(["tar", "--zstd", "-xf", path, "-C", temp], check=True)
    root = temp / f"jackdaw-{target}"
    if not (root / "sdk/manifest.txt").is_file() or not (root / "sdk" / target).is_dir():
        raise SystemExit(f"Missing SDK for {target} in {root}")
    toolchain = (root / "toolchain.txt").read_text().strip()
    subprocess.run(["rustup", "toolchain", "install", toolchain, "--profile", "minimal"], check=True)
    with open(os.environ["GITHUB_PATH"], "a", encoding="utf-8") as paths:
        print(root, file=paths)


def check_sdk(platform):
    abi = json.loads(subprocess.check_output(["jd", "extension", "abi", "--json"]))
    expected = {"jackdaw": PINS["version"], "bevy": PINS["bevy"], "target": TARGETS[platform]}
    if not expected.items() <= abi.items():
        raise SystemExit(f"Expected {expected}, found {abi}")
    print(abi["sdk_abi"], abi["target"])


def bundle_path(platform):
    return DIST / f"{PACKAGE['name']}-{VERSION}-{TARGETS[platform]}.jdext"


def inspect_bundle(platform):
    path = bundle_path(platform)
    bundle = json.loads(path.read_bytes())
    manifest = bundle["manifest"]
    expected = {"id": PACKAGE["name"], "version": VERSION, "target": TARGETS[platform]}
    if not expected.items() <= manifest.items():
        raise SystemExit(f"Unexpected manifest in {path}, expected {expected}")
    return {"file": path.name, "sha256": digest(path), "target": manifest["target"],
            "sdk_abi": manifest["sdk_abi"], "publisher_key": bundle["publisher_key"]}


def checksum(platform):
    asset = inspect_bundle(platform)
    (DIST / f"checksums-{platform}.txt").write_bytes(
        f"{asset['sha256']}  {asset['file']}\n".encode()
    )


def assemble(tag):
    check_tag(tag)
    assets = {}
    for platform in TARGETS:
        asset = inspect_bundle(platform)
        expected = f"{asset['sha256']}  {asset['file']}\n"
        if (DIST / f"checksums-{platform}.txt").read_bytes() != expected.encode():
            raise SystemExit(f"Checksum mismatch for {platform}")
        assets[platform] = asset
    if len({asset["publisher_key"] for asset in assets.values()}) != 1:
        raise SystemExit("Bundles must be signed by the same publisher")
    metadata = {"version": VERSION, "jackdaw": PINS["version"], "bevy": PINS["bevy"],
                "commit": os.environ["GITHUB_SHA"], "bundles": assets}
    (DIST / "release-metadata.json").write_text(json.dumps(metadata, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(required=True)
    for name, function in [("install-sdk", install_sdk), ("check-sdk", check_sdk),
                           ("bundle", bundle_path), ("checksum", checksum),
                           ("check-tag", check_tag), ("assemble", assemble)]:
        command = commands.add_parser(name)
        command.set_defaults(run=function)
        if function in (check_tag, assemble):
            command.add_argument("value", metavar="TAG")
        else:
            command.add_argument("value", choices=TARGETS)
    args = parser.parse_args()
    result = args.run(args.value)
    if result is not None:
        print(result.as_posix())
