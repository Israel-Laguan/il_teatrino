//! The cuts in all saved scenes of the project, read from their files. Nothing here opens or changes a scene.
//!
//! Jackdaw does not hand its reader of `.bsn` files to extensions, so this reads the same text form: nodes with components, and
//! nodes inside of nodes. A file that does not follow it is named, because a cut in it could be missing from the answer.
use super::*;
use jackdaw_extension::scene::Tags;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// A cut as its file has it.
#[derive(Clone, PartialEq, Debug)]
pub struct Saved {
    pub cut: IlTeatrinoCut,
    pub id: Option<String>,
    tags: Tags,
}
/// What is in the scenes, or why one cannot be read, by the path of its file.
type Read = Result<Vec<Saved>, String>;
#[derive(Clone, Default, Debug)]
pub struct Library(BTreeMap<PathBuf, (u64, Option<SystemTime>, Read)>);

/// One scene with the cuts that fit a search. The number of each cut is its place in the whole scene.
pub struct Found {
    pub path: PathBuf,
    pub cuts: Vec<(usize, Saved)>,
}
impl Library {
    /// Look at the files again. Those that are as they were are not read again.
    pub fn look(&self, project: &Path) -> Self {
        let (files, problems) = files::walk(project, &["bsn"], |folder| {
            let name = files::name(folder);
            // What tools make, also in a crate further down. A folder of assets can have any name.
            name.starts_with('.') || ["target", "node_modules"].contains(&name.as_str()) && !folder.starts_with(project.join("assets"))
        });
        let mut out: BTreeMap<_, _> = problems.into_iter().map(|(path, e)| (path, (0, None, Err(e.to_string())))).collect();
        for path in files {
            let about = std::fs::metadata(&path).ok();
            let (bytes, date) = about.map_or((0, None), |a| (a.len(), a.modified().ok()));
            let known = self.0.get(&path).filter(|k| k.0 == bytes && k.1 == date && date.is_some());
            let read = known.map_or_else(|| std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| read(&b)), |k| k.2.clone());
            out.insert(path, (bytes, date, read));
        }
        Self(out)
    }
    pub fn find(&self, search: &labels::Search) -> Vec<Found> {
        let fits = |cuts: &Vec<Saved>| (1..).zip(cuts).filter(|(_, c)| search.finds(&c.cut, Some(&c.tags))).map(|(i, c)| (i, c.clone())).collect::<Vec<_>>();
        let all = self.0.iter().filter_map(|(path, (.., read))| Some(Found { path: path.clone(), cuts: fits(read.as_ref().ok()?) }));
        all.filter(|f| !f.cuts.is_empty()).collect()
    }
    /// The files that could not be read, with the reason.
    pub fn problems(&self) -> impl Iterator<Item = (&PathBuf, &String)> {
        self.0.iter().filter_map(|(path, (.., read))| Some((path, read.as_ref().err()?)))
    }
    /// How many files were read.
    pub fn count(&self) -> usize {
        self.0.values().filter(|v| v.2.is_ok()).count()
    }
}
/// The folder of the project that this scene is in.
pub fn project(scene: Option<&str>) -> Result<PathBuf, String> {
    const SAVE: &str = "save the scene first, because the project is found by its file";
    let project = scene.and_then(|s| capture::project_folder(s, "photos")?.parent()?.parent().map(Path::to_owned)).ok_or(SAVE)?;
    std::fs::canonicalize(&project).map_err(|e| format!("{} cannot be read: {e}", project.display()))
}
pub fn inside(project: &Path, path: &Path) -> String {
    path.strip_prefix(project).unwrap_or(path).to_string_lossy().replace('\\', "/")
}
/// Whether two paths are the same file.
pub fn same(scene: Option<&str>, path: &Path) -> bool {
    scene.is_some_and(|s| std::fs::canonicalize(s).is_ok_and(|s| std::fs::canonicalize(path).is_ok_and(|p| p == s)))
}
/// For `cut.list`.
pub fn report(world: &World, search: &labels::Search) -> Result<Value, String> {
    let front = world.get_resource::<jackdaw_extension::document::SceneFilePath>().and_then(|s| s.path.as_deref());
    let project = project(front)?;
    let library = Library::default().look(&project);
    let cut = |(place, c): &(usize, Saved)| {
        json!({"place": place, "cut": c.cut.name, "id": c.id, "beat": c.cut.beat, "duration_frames": c.cut.duration_frames,
            "labels": c.tags.0, "ticks": notes::report(&c.cut.notes)})
    };
    let scene = |f: &Found| json!({"scene": inside(&project, &f.path), "in_front": same(front, &f.path), "cuts": f.cuts.iter().map(cut).collect::<Vec<_>>()});
    let bad: Vec<_> = library.problems().map(|(path, why)| json!({"file": inside(&project, path), "why": why})).collect();
    Ok(json!({
        "scenes": library.find(search).iter().map(scene).collect::<Vec<_>>(), "searched": library.count(), "cannot_be_read": bad,
        "note": "Only saved files were searched. Changes that are not saved are not in this answer. scene.open and then cut.apply show a cut",
    }))
}

/// The part of a value that matters here.
#[derive(Clone, PartialEq, Debug)]
enum Item {
    Text(String),
    /// As it is written, because an id has more digits than a decimal number keeps.
    Number(String),
    List(Vec<Item>),
    /// A path, with its fields by name or by place.
    Of(String, BTreeMap<String, Item>, Vec<Item>),
    Other,
}
#[derive(Clone, PartialEq, Debug)]
enum Token {
    Word(String),
    Text(String),
    Number(String),
    Sign(&'static str),
}
fn tokens(text: &str) -> Result<Vec<(Token, usize)>, String> {
    let (mut out, mut rest, mut line) = (vec![], text, 1);
    let bad = |line: usize, what: &str| format!("line {line}: {what}");
    'next: while let Some(first) = rest.chars().next() {
        if first.is_whitespace() {
            line += usize::from(first == '\n');
            rest = &rest[first.len_utf8()..];
            continue;
        }
        if rest.starts_with("//") {
            rest = rest.find('\n').map_or("", |end| &rest[end..]);
            continue;
        }
        if rest.starts_with("/*") {
            // They can stand inside of each other.
            let (mut deep, mut at) = (0, 0);
            while let Some(c) = rest[at..].chars().next() {
                let step = if rest[at..].starts_with("/*") { 1 } else { -i32::from(rest[at..].starts_with("*/")) };
                deep += step;
                line += usize::from(c == '\n');
                at += if step == 0 { c.len_utf8() } else { 2 };
                if deep == 0 {
                    rest = &rest[at..];
                    continue 'next;
                }
            }
            return Err(bad(line, "a comment does not end"));
        }
        if first == '"' {
            let start = line;
            let (words, end) = quoted(&rest[1..]).ok_or_else(|| bad(start, "a text does not end"))?;
            line += rest[..end + 1].matches('\n').count();
            out.push((Token::Text(words), start));
            rest = &rest[end + 1..];
            continue;
        }
        if first.is_ascii_alphabetic() || first == '_' {
            let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(rest.len());
            out.push((Token::Word(rest[..end].to_owned()), line));
            rest = &rest[end..];
            continue;
        }
        if let Some(sign) = ["--", "::"].into_iter().find(|s| rest.starts_with(s)) {
            out.push((Token::Sign(sign), line));
            rest = &rest[2..];
            continue;
        }
        if first.is_ascii_digit() || "+-.".contains(first) {
            let mut before = ' ';
            let end = rest[1..].find(|c: char| {
                let on = c.is_ascii_alphanumeric() || c == '.' || ("+-".contains(c) && "eE".contains(before));
                before = c;
                !on
            });
            let end = end.map_or(rest.len(), |e| e + 1);
            out.push((Token::Number(rest[..end].to_owned()), line));
            rest = &rest[end..];
            continue;
        }
        let sign = ["{", "}", "(", ")", "[", "]", ",", ":", "#", "@", "<", ">"].into_iter().find(|s| rest.starts_with(s));
        out.push((Token::Sign(sign.ok_or_else(|| bad(line, &format!("{first:?} does not belong there")))?), line));
        rest = &rest[1..];
    }
    Ok(out)
}
/// A text up to its end, and how long it is in the file. Signs are written as Jackdaw reads them.
fn quoted(text: &str) -> Option<(String, usize)> {
    let (mut out, mut signs) = (String::new(), text.char_indices());
    while let Some((at, c)) = signs.next() {
        match c {
            '"' => return Some((out, at + 1)),
            '\\' => match signs.next()?.1 {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                '0' => out.push('\0'),
                same @ ('\\' | '"') => out.push(same),
                'x' => {
                    let byte = text.get(at + 2..at + 4).and_then(|n| u8::from_str_radix(n, 16).ok());
                    match byte {
                        Some(byte) => {
                            out.push(byte as char);
                            signs.nth(1);
                        }
                        None => out.push_str("\\x"),
                    }
                }
                other => out.extend(['\\', other]),
            },
            c => out.push(c),
        }
    }
    None
}

/// A scene nested deeper than this is no scene. Without a limit, a broken file could end the editor.
const DEEP: usize = 200;
struct Reader {
    tokens: Vec<(Token, usize)>,
    at: usize,
    cuts: Vec<(Saved, String, u32, u64)>,
}
impl Reader {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.at).map(|t| &t.0)
    }
    fn is(&self, sign: &str) -> bool {
        matches!(self.peek(), Some(Token::Sign(s)) if *s == sign)
    }
    fn take(&mut self, sign: &str) -> bool {
        let there = self.is(sign);
        self.at += usize::from(there);
        there
    }
    fn wrong<T>(&self, wanted: &str) -> Result<T, String> {
        let line = self.tokens.get(self.at).or(self.tokens.last()).map_or(1, |t| t.1);
        Err(format!("line {line}: {wanted} is missing"))
    }
    fn need(&mut self, sign: &str) -> Result<(), String> {
        if self.take(sign) { Ok(()) } else { self.wrong(sign) }
    }
    /// The end of a list, or of the file.
    fn closes(&self) -> bool {
        self.peek().is_none() || ["]", "}", ")"].iter().any(|s| self.is(s))
    }
    fn deeper(&self, deep: usize) -> Result<usize, String> {
        if deep < DEEP { Ok(deep + 1) } else { self.wrong("an end of what is nested") }
    }
    fn path(&mut self, deep: usize) -> Result<String, String> {
        let deep = self.deeper(deep)?;
        self.take("::");
        let mut out = String::new();
        loop {
            let Some(Token::Word(word)) = self.peek() else { return self.wrong("a name") };
            out += word;
            self.at += 1;
            if self.take("<") {
                loop {
                    // What a type is made of makes no difference here.
                    if matches!(self.peek(), Some(Token::Number(_))) {
                        self.at += 1
                    } else {
                        _ = self.path(deep)?
                    }
                    if self.take(">") {
                        break;
                    }
                    self.need(",")?;
                }
                out += "<>";
            }
            if !self.take("::") {
                return Ok(out);
            }
            out += "::";
        }
    }
    /// Values up to a closing sign, which stays.
    fn values(&mut self, deep: usize) -> Result<Vec<Item>, String> {
        let mut out = vec![];
        while !self.closes() {
            out.push(self.value(deep)?);
            if !self.take(",") {
                break;
            }
        }
        Ok(out)
    }
    fn fields(&mut self, deep: usize) -> Result<(BTreeMap<String, Item>, Vec<Item>), String> {
        let (mut names, mut places) = (BTreeMap::new(), vec![]);
        if self.take("(") {
            places = self.values(deep)?;
            self.need(")")?;
        } else if self.take("{") {
            while !self.closes() {
                let name = match self.peek() {
                    Some(Token::Word(name)) => Some(name.clone()),
                    // Jackdaw 0.20.0 wrote places like this.
                    Some(Token::Number(_)) => None,
                    _ => return self.wrong("the name of a field"),
                };
                self.at += 1;
                self.need(":")?;
                let value = self.value(deep)?;
                match name {
                    Some(name) => _ = names.insert(name, value),
                    None => places.push(value),
                }
                if !self.take(",") {
                    break;
                }
            }
            self.need("}")?;
        }
        Ok((names, places))
    }
    fn value(&mut self, deep: usize) -> Result<Item, String> {
        let deep = self.deeper(deep)?;
        match self.peek().cloned() {
            Some(Token::Text(text)) => {
                self.at += 1;
                Ok(Item::Text(text))
            }
            Some(Token::Number(number)) => {
                let hex = number.trim_start_matches(['+', '-']).get(..2).is_some_and(|p| p.eq_ignore_ascii_case("0x"));
                // `-inf` is a sign and a name here.
                if number != "-" && !hex && number.parse::<f64>().is_err() {
                    return self.wrong("a number");
                }
                self.at += 1;
                if number == "-" {
                    self.path(deep)?;
                }
                Ok(Item::Number(number))
            }
            Some(Token::Sign("[")) => {
                self.at += 1;
                let all = self.values(deep)?;
                self.need("]")?;
                Ok(Item::List(all))
            }
            Some(Token::Word(word)) if word == "map" && self.tokens.get(self.at + 1).is_some_and(|t| t.0 == Token::Sign("[")) => {
                self.at += 2;
                while !self.closes() {
                    self.need("(")?;
                    self.value(deep)?;
                    self.need(",")?;
                    self.value(deep)?;
                    self.need(")")?;
                    if !self.take(",") {
                        break;
                    }
                }
                self.need("]")?;
                Ok(Item::Other)
            }
            Some(Token::Word(_) | Token::Sign("@" | "::")) => {
                self.take("@");
                let path = self.path(deep)?;
                let (names, places) = self.fields(deep)?;
                Ok(Item::Of(path, names, places))
            }
            _ => self.wrong("a value"),
        }
    }
    /// Nodes with `--` between them, up to a closing sign or the end.
    fn nodes(&mut self, deep: usize) -> Result<(), String> {
        let deep = self.deeper(deep)?;
        while !self.closes() {
            self.node(deep)?;
            if !self.take("--") {
                break;
            }
        }
        Ok(())
    }
    fn node(&mut self, deep: usize) -> Result<(), String> {
        let mut parts = BTreeMap::new();
        while !self.closes() && !self.is("--") {
            if self.take("#") {
                let Some(Token::Text(_) | Token::Word(_)) = self.peek() else { return self.wrong("the name of a node") };
                self.at += 1;
                continue;
            }
            let template = self.take("@");
            if (template || self.take(":")) && matches!(self.peek(), Some(Token::Text(_))) {
                // Another file, which is searched too.
                self.at += 1;
                continue;
            }
            let path = self.path(deep)?;
            if self.take("[") {
                self.nodes(deep)?;
                self.need("]")?;
            } else {
                parts.insert(path, self.fields(deep)?);
            }
        }
        let part = |name: &str| parts.get(name);
        let Some((fields, _)) = part(std::any::type_name::<IlTeatrinoCut>()) else { return Ok(()) };
        // A field that is not there is empty, but one of another kind means that this reader does not know the file.
        let text = |key: &str| match fields.get(key) {
            None => Ok(String::new()),
            Some(Item::Text(text)) => Ok(text.clone()),
            Some(_) => Err(format!("the {key} of a cut is not a text")),
        };
        let whole = |fields: &BTreeMap<String, Item>, key: &str| match fields.get(key) {
            None => Ok(0),
            Some(Item::Number(n)) => n.parse::<u32>().map_err(|_| format!("the {key} of a cut is {n}, which is not a whole number")),
            Some(_) => Err(format!("the {key} of a cut is not a number")),
        };
        let cut =
            IlTeatrinoCut { name: text("name")?, beat: text("beat")?, notes: text("notes")?, duration_frames: whole(fields, "duration_frames")?, ..default() };
        let list = part(jackdaw_extension::scene::TAGS_TYPE_PATH).and_then(|t| t.1.first());
        let mut tags = Tags::default();
        if let Some(Item::List(all)) = list {
            all.iter().for_each(|t| {
                if let Item::Text(t) = t {
                    tags.0.push(t.clone())
                }
            });
        }
        let place = part(std::any::type_name::<order::CutOrder>()).map_or(Ok(0), |(fields, _)| whole(fields, "place"))?;
        let id = part(jackdaw_extension::scene::SCENE_NODE_ID_TYPE_PATH).and_then(|t| t.1.first());
        let id: Option<u64> = id.and_then(|id| if let Item::Number(n) = id { n.parse().ok() } else { None });
        let name = cut.name.clone();
        self.cuts.push((Saved { cut, id: id.map(|id| id.to_string()), tags }, name, place, id.unwrap_or(u64::MAX)));
        Ok(())
    }
}
/// The cuts of a scene in their order.
fn read(file: &[u8]) -> Read {
    if file.starts_with(&[0x89, b'B', b'S', b'B']) {
        return Err("it is in Jackdaw's binary form, which only Jackdaw reads".into());
    }
    let text = std::str::from_utf8(file).map_err(|_| "it is not a text")?;
    let mut reader = Reader { tokens: tokens(text)?, at: 0, cuts: vec![] };
    reader.nodes(0)?;
    if reader.at < reader.tokens.len() {
        return reader.wrong("the start of a list");
    }
    Ok(order::sort(reader.cuts, None).into_iter().map(|c| c.0).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCENE: &str = r##"// jackdaw 0.20.2 | bevy 0.20
/* old /* very old */ */
bevy_ecs::hierarchy::Children [
    #"Shot 1"
    :"prefabs/base.bsn"
    il_teatrino::IlTeatrinoCut {
        name: "rain \"one\"",
        duration_frames: 48,
        notes: "[ ] fix -- the ] hand @4
il_teatrino::IlTeatrinoCut { name: \"no\" }",
        start_eye: glam::Vec3 { x: -1.5e-3, y: 0.0, z: 2.0 },
        start_fov: -inf,
    }
    jackdaw_scene_types::Tags(["night", "roof"])
    jackdaw_scene_types::node_id::SceneNodeId(18446744073709551614)
    il_teatrino::cuts::order::CutOrder { place: 2 }
    il_teatrino::cuts::CutSettings { nodes: map[("9", map[("shown", "false")]),] }
    --
    #Root
    @my_game::Template { on: true }
    my_game::Grid<16, a::B<c::D>>
    my_game::Pair(1, None, [["a", 2]])
    bevy_ecs::hierarchy::Children [
        #Deep
        il_teatrino::IlTeatrinoCut { name: "first", beat: "Dawn" }
        il_teatrino::cuts::order::CutOrder { place: 1 }
        jackdaw_scene_types::node_id::SceneNodeId { 0: 7 }
        bevy_ecs::hierarchy::Children [
            jackdaw_scene_types::node_id::SceneNodeId(8)
        ]
    ]
    --
    #Empty
]
"##;

    fn search(text: &str, label: Option<&str>) -> labels::Search {
        labels::Search { text: text.into(), label: label.map(str::to_owned) }
    }

    #[test]
    fn a_scene_file_gives_its_cuts_in_their_order() {
        let cuts = read(SCENE.as_bytes()).unwrap();
        let about: Vec<_> = cuts.iter().map(|c| (c.cut.name.as_str(), c.cut.beat.as_str(), c.id.as_deref(), c.cut.duration_frames)).collect();
        assert_eq!(about, [("first", "Dawn", Some("7"), 0), ("rain \"one\"", "", Some("18446744073709551614"), 48)]);
        assert_eq!(cuts[1].tags.0, ["night", "roof"]);
        assert_eq!(cuts[1].cut.notes, "[ ] fix -- the ] hand @4\nil_teatrino::IlTeatrinoCut { name: \"no\" }");
        // An empty scene, and one from a tool that has a single root.
        assert_eq!(read(b"// nothing\n"), Ok(vec![]));
        assert_eq!(read(b"#A\nil_teatrino::IlTeatrinoCut { name: \"a\\x41\\n\\q\" }").unwrap()[0].cut.name, "aA\n\\q");
    }

    #[test]
    fn a_broken_file_says_what_is_wrong_and_where() {
        for (text, reason) in [
            ("#A\na::B {", "line 2: } is missing"),
            ("#A\n--\n]", "line 3: the start of a list is missing"),
            ("a::B { x: }", "line 1: a value is missing"),
            ("a::B { x: \"b }", "line 1: a text does not end"),
            ("a::B\n$", "line 2: '$' does not belong there"),
            ("/* a", "line 1: a comment does not end"),
            ("a::B { x: 1.2.3 }", "line 1: a number is missing"),
            ("il_teatrino::IlTeatrinoCut { name: 7 }", "the name of a cut is not a text"),
            ("il_teatrino::IlTeatrinoCut { duration_frames: 1.5 }", "the duration_frames of a cut is 1.5, which is not a whole number"),
            ("il_teatrino::IlTeatrinoCut { duration_frames: -1 }", "the duration_frames of a cut is -1, which is not a whole number"),
            ("il_teatrino::IlTeatrinoCut { duration_frames: \"x\" }", "the duration_frames of a cut is not a number"),
            (
                "il_teatrino::IlTeatrinoCut {}\nil_teatrino::cuts::order::CutOrder { place: 99999999999 }",
                "the place of a cut is 99999999999, which is not a whole number",
            ),
        ] {
            assert_eq!(read(text.as_bytes()), Err(reason.into()), "{text}");
        }
        assert!(read(b"\x89BSB\x01").unwrap_err().contains("binary"));
        assert!(read(b"\xff\xfe").unwrap_err().contains("not a text"));
        for open in ["a::B [", "a::B { x: ", "a<"] {
            assert!(read(open.repeat(100_000).as_bytes()).unwrap_err().contains("nested"));
        }
    }

    #[test]
    fn every_scene_of_the_project_is_searched_and_a_bad_one_is_named() {
        let dir = std::env::temp_dir().join(format!("il-teatrino-scenes-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        let write = |path: &str, text: &str| {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("assets/scenes/a.bsn", SCENE);
        write("assets/scenes/more/b.bsn", "#A\nil_teatrino::IlTeatrinoCut { name: \"other\", notes: \"NIGHT\" }");
        write("assets/scenes/bad.bsn", "#A {");
        write("assets/scenes/none.bsn", "#A");
        // Copies that a tool keeps are no scenes of the project.
        write(".jackdaw/a.bsn", SCENE);
        write("target/a.bsn", SCENE);
        write("game/target/a.bsn", SCENE);
        write("web/node_modules/b/a.bsn", SCENE);
        write("assets/scenes/target/c.bsn", "#A\nil_teatrino::IlTeatrinoCut { name: \"goal\" }");
        let library = Library::default().look(&dir);
        let found = |library: &Library, s: &labels::Search| {
            let name = |f: &Found| f.cuts.iter().map(|c| format!("{}: {} {}", inside(&dir, &f.path), c.0, c.1.cut.name)).collect::<Vec<_>>();
            library.find(s).iter().flat_map(name).collect::<Vec<_>>()
        };
        let goal = "assets/scenes/target/c.bsn: 1 goal";
        let [first, rain, other] = ["assets/scenes/a.bsn: 1 first", "assets/scenes/a.bsn: 2 rain \"one\"", "assets/scenes/more/b.bsn: 1 other"];
        assert_eq!(found(&library, &search("", None)), [first, rain, other, goal]);
        // By label and note, name, beat, and a whole label.
        assert_eq!(found(&library, &search("night", None)), [rain, other]);
        assert_eq!(found(&library, &search("RAIN", None)), [rain]);
        assert_eq!(found(&library, &search(" dawn ", None)), [first]);
        assert_eq!(found(&library, &search("", Some("night"))), [rain]);
        assert_eq!(library.count(), 4);
        let problems: Vec<_> = library.problems().map(|(p, why)| (inside(&dir, p), why.as_str())).collect();
        assert_eq!(problems, [("assets/scenes/bad.bsn".to_owned(), "line 1: a name is missing")]);
        // A file that changed is read again, and one that is gone is not found any more.
        write("assets/scenes/bad.bsn", "#A\nil_teatrino::IlTeatrinoCut { name: \"good now\" }");
        std::fs::remove_file(dir.join("assets/scenes/a.bsn")).unwrap();
        let library = library.look(&dir);
        assert_eq!(found(&library, &search("", None)), ["assets/scenes/bad.bsn: 1 good now", other, goal]);
        assert_eq!(library.problems().count(), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
