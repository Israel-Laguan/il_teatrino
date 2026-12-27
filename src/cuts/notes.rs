//! Lines of a note that can be ticked. They are plain text in the note of the cut, so nothing else is stored.
//!
//! `[ ] fix the hand @48` is open and is about frame 48. `[x]` is done. Every other line stays as it is.
use super::*;

#[derive(Clone, PartialEq, Debug)]
pub struct Tick {
    /// The line in the note, from 1.
    pub line: usize,
    pub done: bool,
    pub text: String,
    pub frame: Option<u32>,
}
fn read(line: &str) -> Option<(bool, &str)> {
    let (mark, rest) = (line.get(..3)?, &line[3..]);
    let done = match mark {
        "[ ]" => false,
        "[x]" | "[X]" => true,
        _ => return None,
    };
    (rest.is_empty() || rest.starts_with(char::is_whitespace)).then(|| (done, rest.trim()))
}
/// The frame at the end of a line, and the words before it.
fn frame(text: &str) -> (&str, Option<u32>) {
    let (words, last) = text.rsplit_once(char::is_whitespace).unwrap_or(("", text));
    match last.strip_prefix('@').filter(|n| n.bytes().all(|b| b.is_ascii_digit())).and_then(|n| n.parse().ok()) {
        Some(frame) => (words.trim_end(), Some(frame)),
        None => (text, None),
    }
}
pub fn ticks(notes: &str) -> Vec<Tick> {
    let one = |(line, words): (usize, &str)| {
        let (done, words) = read(words)?;
        let (text, frame) = frame(words);
        Some(Tick { line, done, text: text.to_owned(), frame })
    };
    (1..).zip(notes.split('\n')).filter_map(one).collect()
}
pub fn report(notes: &str) -> Value {
    ticks(notes).iter().map(|t| json!({"line": t.line, "done": t.done, "text": t.text, "frame": t.frame})).collect()
}
/// The note with one line changed. The others stay byte for byte.
fn with_line(notes: &str, number: i64, change: impl FnOnce(&str) -> Option<String>) -> Result<String, String> {
    let mut lines: Vec<String> = notes.split('\n').map(str::to_owned).collect();
    let at = usize::try_from(number).ok().and_then(|n| n.checked_sub(1)).filter(|at| lines.get(*at).is_some_and(|l| read(l).is_some()));
    let Some(at) = at else {
        let known: Vec<_> = ticks(notes).iter().map(|t| t.line.to_string()).collect();
        let known = if known.is_empty() { "The note has none".into() } else { format!("There are ticks in line {}", known.join(", ")) };
        return Err(format!("line {number} has no tick. {known}"));
    };
    match change(&lines[at]) {
        Some(new) => lines[at] = new,
        None => _ = lines.remove(at),
    }
    Ok(lines.join("\n"))
}

#[operator(
    id = "il_teatrino.cut.note",
    allows_undo = false,
    label = "Note with tick",
    params(
        cut(String, doc = "Name or id of the cut. The active one if omitted"),
        add(String, doc = "The words of a new line that can be ticked"),
        frame(i64, doc = "With add: the frame that it is about, from 0"),
        tick(i64, doc = "Number of the line in the note to tick, from 1. A line that is done is opened again"),
        remove(i64, doc = "Number of the line to remove")
    ),
    description = "Add, tick or remove one line in the note of a cut, as one undo step, and report the lines that can be ticked. Other lines stay as they are, and so do the takes."
)]
pub fn cut_note(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let read = |world: &mut World| -> Result<(Entity, String, change::Changes), String> {
        let cut = change::named(world, &params)?;
        let own = world.get::<IlTeatrinoCut>(cut).ok_or("the cut is gone")?;
        let (notes, last) = (own.notes.clone(), own.duration_frames.saturating_sub(1));
        let (add, tick, remove, at) = (params.as_str("add"), params.as_int("tick"), params.as_int("remove"), params.as_int("frame"));
        if at.is_some() && add.is_none() {
            return Err("frame needs add".into());
        }
        let new = match (add, tick, remove) {
            (Some(words), None, None) => {
                let words = words.trim();
                if words.is_empty() || words.contains(char::is_control) {
                    return Err("add needs words on one line".into());
                }
                let line = at.map_or(format!("[ ] {words}"), |f| format!("[ ] {words} @{f}"));
                let about = at.or(frame(words).1.map(i64::from));
                if about.is_some_and(|f| !(0..=last.into()).contains(&f)) {
                    return Err(format!("the frame must be one of the cut, from 0 to {last}"));
                }
                let end = if notes.is_empty() || notes.ends_with('\n') { "" } else { "\n" };
                format!("{notes}{end}{line}")
            }
            // Only the mark changes, and not what is behind it.
            (None, Some(line), None) => with_line(&notes, line, |l| Some(format!("{}{}", if l.starts_with("[ ]") { "[x]" } else { "[ ]" }, &l[3..])))?,
            (None, None, Some(line)) => with_line(&notes, line, |_| None)?,
            _ => return Err("use one of add, tick and remove".into()),
        };
        let changes = change::plan(world, cut, &json!({"cut": {"notes": new}}))?;
        Ok((cut, new, changes))
    };
    let (cut, notes, changes) = match read(world) {
        Ok(found) => found,
        Err(reason) => return refused(world, "note", &reason),
    };
    let name = world.get::<IlTeatrinoCut>(cut).map(|c| c.name.clone());
    if jackdaw_extension::op::with_history_span(world, "Edit note", |world| change::write(world, cut, changes)).is_none() {
        return refused(world, "note", "the editor could not write the note");
    }
    jackdaw_extension::op::report_to_caller(world, json!({"cut": name, "ticks": report(&notes)}).to_string());
    OperatorResult::Finished
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_lines_with_a_mark_are_ticks() {
        let notes = "Slower here\n[ ] fix the hand @48\n[x]\n[X] mail a@7 \n [ ] not at the start\n[x]no\n[ ] @3\n[ ] at @4x\né[ ]";
        let all: Vec<_> = ticks(notes).into_iter().map(|t| (t.line, t.done, t.text, t.frame)).collect();
        let wanted =
            [(2, false, "fix the hand", Some(48)), (3, true, "", None), (4, true, "mail a@7", None), (7, false, "", Some(3)), (8, false, "at @4x", None)];
        assert_eq!(all, wanted.map(|(l, d, t, f)| (l, d, t.to_owned(), f)));
        assert!(ticks("").is_empty() && ticks("[ ] too long @99999999999").first().unwrap().frame.is_none());
    }

    #[test]
    fn one_line_changes_and_the_others_stay() {
        let notes = "a\r\n[ ]  b  @2\r\n\n[x] c\n";
        let mark = |line| with_line(notes, line, |l| Some(l.replace("[ ]", "[x]")));
        assert_eq!(mark(2).unwrap(), "a\r\n[x]  b  @2\r\n\n[x] c\n");
        assert_eq!(with_line(notes, 4, |_| None).unwrap(), "a\r\n[ ]  b  @2\r\n\n");
        for wrong in [0, 1, 3, 5, 9, -1] {
            assert_eq!(mark(wrong).unwrap_err(), format!("line {wrong} has no tick. There are ticks in line 2, 4"));
        }
        assert!(with_line("", 1, |_| None).unwrap_err().ends_with("The note has none"));
    }
}
