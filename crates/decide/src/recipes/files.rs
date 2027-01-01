//! Saving the open document under a name, and renaming in File Explorer. Never over another file.

use super::goal::{after, after_any, around, extension, file_name, quoted};
use super::{apps, input, holds, is_empty, only, plain, press, type_into, typed_at, was_done};
use crate::{Next, ScreenItem, Situation};

/// The name box of an open save dialog.
pub fn name_field(now: &Situation) -> Option<&ScreenItem> {
    now.items.iter().find(|i| is_save(i))?;
    input(now, |name| matches!(name, "file name" | "filename"))
}

fn is_save(item: &ScreenItem) -> bool {
    item.role == "Button" && plain(&item.name) == "save"
}

pub fn save_as(goal: &str, now: &Situation) -> Option<Next> {
    let wanted = save_name(goal)?;
    if !apps::edits_documents(&now.app) {
        return None;
    }
    let confirmed = typed_at(now, wanted)
        .is_some_and(|at| now.done[at + 1..].iter().any(|d| d == "Clicked Save" || d == "Pressed enter"));
    if let Some(field) = name_field(now) {
        let taken = now.items.iter().any(|i| is_row(i) && i.name.eq_ignore_ascii_case(wanted));
        if confirmed || taken {
            return None;
        }
        if !holds(field, wanted) {
            return Some(type_into(field, wanted));
        }
        return match only(now.items.iter().filter(|i| is_save(i))) {
            Some(save) => Some(Next::Click(save.id)),
            // Another Save button is on screen. Enter is safe only while the name box has the focus.
            None => (typed_at(now, wanted)? + 1 == now.done.len()).then(|| press("enter")),
        };
    }
    let mut titles = now.items.iter().filter_map(open_file);
    if confirmed {
        return titles.any(|(name, saved)| saved && name.eq_ignore_ascii_case(wanted)).then_some(Next::Done);
    }
    // Ctrl+S in a document that already is a file would save over that file.
    // Only trust an explicit untitled tab or window title. Another tab may be active.
    let mut untitled = false;
    for item in now.items.iter().filter(|i| matches!(i.role.as_str(), "TitleBar" | "TabItem")) {
        let title = item.name.trim().trim_start_matches('*');
        if !title.eq_ignore_ascii_case("Untitled") && !title.eq_ignore_ascii_case("Untitled - Notepad") {
            return None;
        }
        untitled = true;
    }
    (untitled && !was_done(now, &["Pressed ctrl+s"])).then(|| press("ctrl+s"))
}

fn save_name(goal: &str) -> Option<&str> {
    let rest = after(goal, "save")?;
    let (what, name, plain_as) = [" as ", " under the name ", " with the name ", " under the file name ", " with the file name ",
        " and name it ", " and call it "]
        .iter()
        .find_map(|middle| around(rest, middle).map(|(what, name)| (what, name, *middle == " as ")))?;
    let known = ["this", "the", "my", "it", "open", "current", "new", "text", "document", "doc", "file", "note", "notes", "work",
        "spreadsheet", "sheet", "workbook", "presentation", "drawing", "picture", "image", "letter"];
    if !what.split_whitespace().all(|w| known.contains(&w.to_lowercase().as_str())) {
        return None;
    }
    let called = after_any(name, &["a file called ", "a file named "]);
    let name = file_name(called.unwrap_or(name))?;
    // "Save it as PDF" names a format, not a file.
    let is_name = name.quoted || extension(name.text).is_some() || ((called.is_some() || !plain_as) && !name.text.contains(' '));
    is_name.then_some(name.text)
}

/// The document named in a tab or title like "*notes.txt - Notepad", and whether it is saved.
fn open_file(item: &ScreenItem) -> Option<(&str, bool)> {
    if !matches!(item.role.as_str(), "TabItem" | "TitleBar" | "Text") {
        return None;
    }
    let title = item.name.trim();
    let name = title.trim_start_matches('*');
    let end = [" - ", " – ", ". "].iter().filter_map(|m| name.find(m)).min().unwrap_or(name.len());
    let state = name[end..].to_lowercase();
    let changed = title.starts_with('*') || state.contains(". modified") || state.contains("unsaved");
    Some((name[..end].trim(), !changed))
}

fn is_row(item: &ScreenItem) -> bool {
    matches!(item.role.as_str(), "ListItem" | "DataItem")
}

pub fn rename(goal: &str, now: &Situation) -> Option<Next> {
    let (old, new) = names(goal)?;
    if !now.app.eq_ignore_ascii_case("explorer.exe") {
        return None;
    }
    let rows = |name: &str| now.items.iter().filter(|i| is_row(i) && i.name.eq_ignore_ascii_case(name)).collect::<Vec<_>>();
    let typed = typed_at(now, new);
    let row = match (rows(old).as_slice(), rows(new).as_slice()) {
        ([], [_]) if typed.is_some() => return Some(Next::Done),
        // The row can be gone from the list while its name is edited.
        ([], []) => None,
        ([row], []) => Some(*row),
        _ => return None,
    };
    let clicked = format!("Clicked {old}");
    if was_done(now, &["Pressed f2", "Clicked Rename", "Clicked Rename (F2)"]) {
        let field = rename_field(now, old, new)?;
        if holds(field, new) || field.name == new {
            return Some(press("enter"));
        }
        let stem = old.rsplit_once('.').map_or(old, |(stem, _)| stem);
        let untouched = is_empty(field) || holds(field, old) || holds(field, stem);
        return untouched.then(|| type_into(field, new));
    }
    let row = row?;
    match now.done.last() {
        Some(last) if last.eq_ignore_ascii_case(&clicked) => Some(press("f2")),
        _ if typed.is_some() || was_done(now, &[&clicked]) => None,
        _ => Some(Next::Click(row.id)),
    }
}

/// The box over the file's name. In the details view every row also has fixed cells that look like inputs.
fn rename_field<'a>(now: &'a Situation, old: &str, new: &str) -> Option<&'a ScreenItem> {
    let cells = now.items.iter().any(|i| i.role == "Edit" && plain(&i.name) == "date modified");
    only(now.items.iter().filter(|i| {
        let name = plain(&i.name);
        i.role == "Edit"
            && !i.password
            && !(cells && name == "name")
            && !name.starts_with("search")
            && !name.starts_with("address")
            && (matches!(name.as_str(), "" | "name" | "rename" | "file name" | "item name" | "new name")
                || i.name.eq_ignore_ascii_case(old)
                || i.name == new
                || holds(i, old)
                || holds(i, new))
    }))
}

fn names(goal: &str) -> Option<(&str, &str)> {
    let rest = after_any(goal, &["rename ", "change the name of ", "change the file name of "])?;
    let rest = after_any(rest, &["the file ", "file ", "the folder ", "folder ", "the document "]).unwrap_or(rest);
    let (old, new) = match quoted(rest) {
        Some((old, new)) => (old, after_any(new, &[" to ", " as "])?),
        None => {
            let (old, new) = around(rest, " to ").or_else(|| around(rest, " as "))?;
            (file_name(old)?.text, new)
        }
    };
    let new = file_name(new)?;
    // Losing or gaining an extension is a question for the person. "to something better" is no name.
    let same_kind = extension(old).is_some() == extension(new.text).is_some();
    let clear = new.quoted
        || extension(new.text).is_some()
        || (!new.text.contains(' ') && new.text.starts_with(|c: char| c.is_uppercase() || c.is_numeric()));
    (same_kind && clear && !old.eq_ignore_ascii_case(new.text)).then_some((old, new.text))
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;

    const SAVE: &str = "Save this as trip plan.txt";

    fn save(done: &[&str], screen: &[&str]) -> Option<Next> {
        step("notepad.exe", SAVE, done, screen)
    }

    #[test]
    fn save_as_requires_an_unambiguous_untitled_document() {
        assert_eq!(save(&[], &["TitleBar: *README - Notepad"]), None);
        assert_eq!(save(&[], &["TabItem: *Untitled", "TabItem: README"]), None);
        assert_eq!(save(&[], &["Document: Text editor", "Text: Untitled"]), None);
        assert_eq!(save(&[], &["TitleBar: *Untitled - Notepad"]), keys("ctrl+s"));
    }

    #[test]
    fn saves_step_by_step() {
        let typed_name = "Typed trip plan.txt into File name:";
        assert_eq!(save(&[], &["TabItem: *Untitled", "Document: Text editor = Rome"]), keys("ctrl+s"));
        let dialog = |value: &str| format!("Edit: File name:{value}");
        let screen = |field: &str| save(&["Pressed ctrl+s"], &["ComboBox: File name:", field, "Button: Save", "Button: Cancel"]);
        assert_eq!(screen(&dialog(" = *.txt")), typed(2, "trip plan.txt"));
        assert_eq!(screen(&dialog("")), typed(2, "trip plan.txt"));
        assert_eq!(screen(&dialog(" = trip plan.txt")), click(3));
        let done = ["Pressed ctrl+s", typed_name, "Clicked Save"];
        assert_eq!(save(&done, &["TabItem: trip plan.txt. Unmodified.", "Document: Text editor = Rome"]), Some(Next::Done));
        assert_eq!(save(&done, &["TabItem: *trip plan.txt", "Document: Text editor = Rome"]), None);
        assert_eq!(save(&done, &["Document: Text editor = Rome"]), None);
    }

    #[test]
    fn enter_confirms_when_save_is_there_twice() {
        let screen = ["Button: Save", "Edit: File name = trip plan.txt", "Button: Save", "Button: Cancel"];
        assert_eq!(save(&["Pressed ctrl+s", "Typed trip plan.txt into File name"], &screen), keys("enter"));
        assert_eq!(save(&["Pressed ctrl+s"], &screen), None);
    }

    #[test]
    fn never_saves_over_a_file() {
        let field = "Edit: File name = trip plan.txt";
        assert_eq!(save(&[], &["TabItem: old.txt", "Document: Text editor"]), None);
        assert_eq!(save(&["Pressed ctrl+s"], &["ListItem: Trip plan.txt", field, "Button: Save", "Button: Cancel"]), None);
        let prompt = ["Text: trip plan.txt already exists.", "Button: Yes", "Button: No"];
        assert_eq!(save(&["Pressed ctrl+s", "Typed trip plan.txt into File name", "Clicked Save"], &prompt), None);
        assert_eq!(save(&["Pressed ctrl+s"], &[field, "Button: Save", "Button: Cancel", "Button: Yes"]), None);
    }

    #[test]
    fn reads_save_goals() {
        for (goal, name) in [
            ("save as a.txt", "a.txt"),
            ("Save the current document under the name Plan", "Plan"),
            ("Save my work as \"Plan for May\"", "Plan for May"),
            ("save the file as a file called plan", "plan"),
            ("Save it and call it b.md", "b.md"),
        ] {
            assert_eq!(save_name(goal), Some(name), "{goal}");
        }
        for goal in [
            "Save it as PDF",
            "Save this as a template",
            "Save it as a.txt and email it to Bo",
            "Save it as a.txt in Documents",
            "Save the attachment as a.txt",
            "Save a.txt",
            "Save",
        ] {
            assert_eq!(save_name(goal), None, "{goal}");
        }
        assert_eq!(step("chrome.exe", SAVE, &[], &["Link: Home"]), None);
    }

    fn rename_step(done: &[&str], screen: &[&str]) -> Option<Next> {
        step("explorer.exe", "Rename the file cat.png to \"Tom at home.png\"", done, screen)
    }

    #[test]
    fn renames_step_by_step() {
        let list = ["Button: Rename", "TreeItem: cat.png", "ListItem: cat.png", "ListItem: dog.png"];
        assert_eq!(rename_step(&[], &list), click(3));
        assert_eq!(rename_step(&["Clicked cat.png"], &list), keys("f2"));
        let started = ["Clicked cat.png", "Pressed f2"];
        assert_eq!(rename_step(&started, &list), None);
        assert_eq!(rename_step(&started, &["Edit: Search Pets", "ListItem: cat.png", "Edit: cat.png"]), typed(3, "Tom at home.png"));
        assert_eq!(rename_step(&started, &["ListItem: cat.png", "Edit: Name = cat"]), typed(2, "Tom at home.png"));
        let done = ["Clicked cat.png", "Pressed f2", "Typed Tom at home.png into cat.png"];
        assert_eq!(rename_step(&done, &["ListItem: cat.png", "Edit: cat.png = Tom at home.png"]), keys("enter"));
        let done = [done[0], done[1], done[2], "Pressed enter"];
        assert_eq!(rename_step(&done, &["ListItem: Tom at home.png", "ListItem: dog.png"]), Some(Next::Done));
        assert_eq!(rename_step(&done, &["ListItem: cat.png"]), None);
    }

    #[test]
    fn rename_leaves_doubt_to_the_model() {
        assert_eq!(rename_step(&[], &["ListItem: dog.png"]), None);
        assert_eq!(rename_step(&[], &["ListItem: Tom at home.png"]), None);
        assert_eq!(rename_step(&[], &["ListItem: cat.png", "ListItem: cat.png"]), None);
        assert_eq!(rename_step(&[], &["ListItem: cat.png", "ListItem: Tom at home.png"]), None);
        let cells = ["ListItem: cat.png", "Edit: Name = cat.png", "Edit: Date modified = 1 May"];
        assert_eq!(rename_step(&["Clicked cat.png", "Pressed f2"], &cells), None);
    }

    #[test]
    fn reads_rename_goals() {
        assert_eq!(names("Change the name of a.txt to b.txt"), Some(("a.txt", "b.txt")));
        assert_eq!(names("rename folder Trips to 2025"), Some(("Trips", "2025")));
        assert_eq!(names("Rename 'road to x.txt' to 'y.txt'"), Some(("road to x.txt", "y.txt")));
        for goal in ["Rename a.txt to b", "Rename a.txt to b.txt and open it", "Rename a.txt", "Rename Trips to something better",
            "Rename a.txt to b.txt to c.txt", "Rename a.txt to A.txt"] {
            assert_eq!(names(goal), None, "{goal}");
        }
    }
}
