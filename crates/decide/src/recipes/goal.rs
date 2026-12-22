//! Reading the person's goal. Strict on purpose: what does not fit is not guessed.

/// The goal without politeness and end marks.
pub fn tidy(goal: &str) -> &str {
    let mut goal = goal.trim();
    loop {
        let before = goal;
        for start in ["please ", "can you ", "could you ", "would you ", "i want you to ", "i want to ", "i'd like to ", "now "] {
            goal = after(goal, start).unwrap_or(goal).trim_start();
        }
        for end in [" please", " for me", " thanks", " thank you"] {
            goal = before_end(goal, end).unwrap_or(goal);
        }
        goal = goal.trim_end_matches(['.', '!', '?', ',', ' ']);
        if goal == before {
            return goal;
        }
    }
}

/// The rest after `start`, whatever its case.
pub fn after<'a>(text: &'a str, start: &str) -> Option<&'a str> {
    text.get(..start.len()).filter(|s| s.eq_ignore_ascii_case(start)).map(|_| &text[start.len()..])
}

pub fn after_any<'a>(text: &'a str, starts: &[&str]) -> Option<&'a str> {
    starts.iter().find_map(|start| after(text, start))
}

pub fn before_end<'a>(text: &'a str, end: &str) -> Option<&'a str> {
    let at = text.len().checked_sub(end.len())?;
    text.get(at..).filter(|e| e.eq_ignore_ascii_case(end)).map(|_| &text[..at])
}

/// Both sides of the first `middle`, whatever its case.
pub fn around<'a>(text: &'a str, middle: &str) -> Option<(&'a str, &'a str)> {
    let at = text.to_ascii_lowercase().find(middle)?;
    Some((&text[..at], &text[at + middle.len()..]))
}

/// The text in the quotes that `text` starts with, and the rest after them.
pub fn quoted(text: &str) -> Option<(&str, &str)> {
    let open = text.chars().next()?;
    let close = match open {
        '"' | '\'' => open,
        '“' => '”',
        '‘' => '’',
        _ => return None,
    };
    let inside = &text[open.len_utf8()..];
    let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let (at, _) = inside.match_indices(close).find(|(at, _)| {
        // The apostrophe in "don't" closes nothing.
        let apostrophe = matches!(close, '\'' | '’');
        !(apostrophe && letter(inside[..*at].chars().next_back()) && letter(inside[at + close.len_utf8()..].chars().next()))
    })?;
    let rest = &inside[at + close.len_utf8()..];
    (!inside[..at].trim().is_empty()).then_some((&inside[..at], rest))
}

#[derive(Debug, PartialEq)]
pub struct FileName<'a> {
    pub text: &'a str,
    pub quoted: bool,
}

/// All of `text` as one file name. Without quotes, words like "and" may start a second wish, so they are refused.
pub fn file_name(text: &str) -> Option<FileName<'_>> {
    let text = text.trim();
    let (name, quoted) = match quoted(text) {
        Some((name, "")) => (name, true),
        Some(_) => return None,
        None => (text, false),
    };
    let allowed = !name.is_empty()
        && !name.ends_with(['.', ' '])
        && !name.contains(['/', '\\', ':', '*', '?', '"', '“', '”', '<', '>', '|'])
        && !name.contains(char::is_control);
    let words: Vec<String> = name.split_whitespace().map(str::to_lowercase).collect();
    let more = ["and", "then", "but", "or", "in", "on", "to", "into", "as", "at", "with", "without", "before", "after", "instead", "inside"];
    let one = !words.iter().any(|w| more.contains(&w.as_str()))
        && !name.contains([',', ';'])
        && words.iter().rev().skip(1).all(|w| !w.contains('.'));
    (allowed && (quoted || one)).then_some(FileName { text: name, quoted })
}

/// `docx` for `report.docx`. The "0" in "version 2.0" is not one.
pub fn extension(name: &str) -> Option<&str> {
    let (stem, end) = name.rsplit_once('.')?;
    let fits = !stem.is_empty() && end.len() <= 5 && end.chars().all(|c| c.is_ascii_alphanumeric());
    (fits && end.contains(|c: char| c.is_ascii_alphabetic())).then_some(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn politeness_and_end_marks_go() {
        assert_eq!(tidy(" Could you please undo that for me? "), "undo that");
        assert_eq!(tidy("Save it as a.txt."), "Save it as a.txt");
        assert_eq!(tidy("Écris « é »"), "Écris « é »");
    }

    #[test]
    fn quotes_end_where_they_should() {
        assert_eq!(quoted("\"a b\" in x"), Some(("a b", " in x")));
        assert_eq!(quoted("'don't go'"), Some(("don't go", "")));
        assert_eq!(quoted("“é”"), Some(("é", "")));
        assert_eq!(quoted("\"open"), None);
        assert_eq!(quoted("\"\""), None);
    }

    #[test]
    fn file_names_are_strict() {
        for good in ["a.txt", "trip plan.docx", "\"salt and pepper.txt\""] {
            assert!(file_name(good).is_some(), "{good}");
        }
        for bad in ["a.txt and close it", "a.txt, then print", "a.txt b.txt", "C:\\a.txt", "a.txt in Documents", "\"a.txt\" now", ""] {
            assert_eq!(file_name(bad), None, "{bad}");
        }
        assert_eq!(extension("a.b.txt"), Some("txt"));
        assert_eq!(extension("version 2.0"), None);
        assert_eq!(extension(".env"), None);
    }
}
