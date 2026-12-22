//! Goals that are exactly one shortcut.
//!
//! The screen does not show whether it worked, so this never says `Done` and never presses twice.

use super::{apps, press, was_done};
use crate::{Next, Situation};

const SHORTCUTS: &[(&str, &[&str])] = &[
    ("ctrl+z", &["undo", "undo that", "undo this", "undo it", "undo last change", "undo last action", "undo last edit", "undo last step",
        "take back last change"]),
    ("ctrl+y", &["redo", "redo that", "redo it", "redo last change", "redo last action"]),
    ("ctrl+c", &["copy", "copy this", "copy that", "copy selection", "copy selected text", "copy what is selected"]),
    ("ctrl+x", &["cut", "cut this", "cut that", "cut selection", "cut selected text"]),
    ("ctrl+v", &["paste", "paste it", "paste here", "paste it here", "paste text", "paste copied text", "paste clipboard",
        "paste from clipboard", "paste what i copied"]),
    ("ctrl+a", &["select all", "select everything", "select all text", "select all of text", "select whole document",
        "select entire document", "select whole text"]),
    ("ctrl+s", &["save", "save this", "save it", "save document", "save this document", "save open document", "save file", "save this file",
        "save open file", "save changes", "save work", "save spreadsheet", "save open spreadsheet", "save presentation"]),
    ("ctrl+t", &["open new tab", "open a new tab", "new tab"]),
    ("f5", &["refresh", "refresh page", "refresh this page", "reload", "reload page", "reload this page"]),
];

pub fn one_key(goal: &str, now: &Situation) -> Option<Next> {
    let words: Vec<String> = goal.split_whitespace().map(str::to_lowercase).filter(|w| w != "the" && w != "my").collect();
    let goal = words.join(" ");
    let (keys, _) = SHORTCUTS.iter().find(|(_, goals)| goals.contains(&goal.as_str()))?;
    let fits = match *keys {
        "ctrl+s" => apps::edits_documents(&now.app),
        "ctrl+t" | "f5" => apps::is_browser(&now.app),
        // In Explorer these change files, in a terminal Ctrl+C stops the program.
        "ctrl+z" | "ctrl+y" | "ctrl+x" => !now.app.eq_ignore_ascii_case("explorer.exe") && !apps::is_terminal(&now.app),
        _ => !apps::is_terminal(&now.app),
    };
    let secret = now.items.iter().any(|i| i.password);
    let ready = fits && !secret && !now.items.is_empty() && !was_done(now, &[&format!("Pressed {keys}")]);
    ready.then(|| press(keys))
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;

    const PAGE: [&str; 2] = ["MenuItem: Edit", "Document: Text editor = hello"];

    #[test]
    fn presses_once() {
        for (goal, wanted) in [("Undo my last edit.", "ctrl+z"), ("Please redo that", "ctrl+y"), ("Select all the text in Notepad", "ctrl+a"),
            ("Copy the selected text", "ctrl+c"), ("Paste it here", "ctrl+v"), ("Save my changes", "ctrl+s")] {
            assert_eq!(step("notepad.exe", goal, &[], &PAGE), keys(wanted), "{goal}");
            assert_eq!(step("notepad.exe", goal, &[&format!("Pressed {wanted}")], &PAGE), None, "{goal}");
        }
        assert_eq!(step("chrome.exe", "Reload the page", &[], &["Link: Home"]), keys("f5"));
    }

    #[test]
    fn leaves_more_than_one_key() {
        for goal in ["Undo the last two changes", "Copy the second line", "Select all and copy", "Paste it into Word", "Save the picture"] {
            assert_eq!(step("notepad.exe", goal, &[], &PAGE), None, "{goal}");
        }
        assert_eq!(step("WindowsTerminal.exe", "Copy this", &[], &PAGE), None);
        assert_eq!(step("explorer.exe", "Undo", &[], &["ListItem: a.txt"]), None);
        assert_eq!(step("chrome.exe", "Save this", &[], &PAGE), None);
    }
}
