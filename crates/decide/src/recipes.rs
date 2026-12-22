//! Fixed steps of common actions.
//!
//! Each recipe reads the goal strictly, finds its place from the screen, and gives one step.
//! Anything extra in the goal or odd on the screen means `None`, and then the model is asked.
//! The text to type always comes from the goal. Screen text is only compared with what is expected.

mod apps;
mod calculator;
mod files;
mod goal;
mod keys;

use crate::{Next, ScreenItem, Situation};

pub fn next(now: &Situation) -> Option<Next> {
    if interrupted(now) {
        return None;
    }
    let goal = goal::tidy(&now.goal);
    // The place is dropped only when it names the app in front, so "in Word" stops a recipe in Notepad.
    let goal = apps::without_app(goal, &now.app);
    let recipes = [files::save_as, files::rename, apps::website, apps::open, apps::write, calculator::sum, keys::one_key];
    let step = recipes.iter().find_map(|recipe| recipe(goal, now))?;
    if matches!(step, Next::Click(_) | Next::Done) {
        return Some(step);
    }
    // The same step twice without effect will not work a third time.
    let words = step.describe(&now.items);
    let tries = now.done.iter().rev().take_while(|d| **d == words).count();
    (tries < 2).then_some(step)
}

/// A dialog or a message is in the way. The save dialog has a Cancel button of its own.
fn interrupted(now: &Situation) -> bool {
    let saving = files::name_field(now).is_some();
    let browser = apps::is_browser(&now.app);
    now.items.iter().any(|item| {
        let name = plain(&item.name);
        match item.role.as_str() {
            "Dialog" | "Window" => !(saving && name.starts_with("save")),
            "Button" => {
                let known = ["ok", "yes", "no", "retry", "try again", "ignore", "abort", "leave", "stay", "overwrite",
                    "not now", "allow", "block", "continue"];
                known.contains(&name.as_str())
                    || (name == "cancel" && !saving)
                    || ["replace", "skip", "don't", "keep "].iter().any(|start| name.starts_with(start))
            }
            // Pages are full of questions, windows of other apps are not.
            "Text" if !browser => {
                let known = ["already", "can't", "cannot", "couldn't", "unable to", "error", "denied", "replace", "overwrite"];
                name.ends_with('?') || known.iter().any(|part| name.contains(part))
            }
            _ => false,
        }
    })
}

/// For comparing names: "File name:" and "file name" are the same.
fn plain(name: &str) -> String {
    name.trim().trim_end_matches(':').to_lowercase().replace('’', "'")
}

/// The item, if there is exactly one.
fn only<'a>(mut found: impl Iterator<Item = &'a ScreenItem>) -> Option<&'a ScreenItem> {
    found.next().filter(|_| found.next().is_none())
}

/// The one input with a fitting name. Windows often wraps an Edit in a ComboBox of the same name.
fn input(now: &Situation, fits: impl Fn(&str) -> bool) -> Option<&ScreenItem> {
    let named = |role: &'static str| {
        let fits = &fits;
        now.items.iter().filter(move |i| i.role == role && !i.password && fits(&plain(&i.name)))
    };
    if named("Edit").next().is_some() { only(named("Edit")) } else { only(named("ComboBox")) }
}

/// What is in an input. The screen reader folds spaces, so they are folded on both sides.
fn holds(item: &ScreenItem, text: &str) -> bool {
    item.value.as_deref().is_some_and(|v| v.split_whitespace().eq(text.split_whitespace()))
}

fn is_empty(item: &ScreenItem) -> bool {
    item.value.as_deref().is_none_or(|v| v.trim().is_empty())
}

fn type_into(item: &ScreenItem, text: &str) -> Next {
    Next::TypeText { element: item.id, text: text.into() }
}

fn press(keys: &str) -> Next {
    Next::PressKeys(keys.into())
}

/// Where in `done` this text was last typed.
fn typed_at(now: &Situation, text: &str) -> Option<usize> {
    let start = format!("Typed {text} into ");
    now.done.iter().rposition(|d| d.starts_with(&start))
}

fn was_done(now: &Situation, steps: &[&str]) -> bool {
    now.done.iter().any(|d| steps.iter().any(|s| d.eq_ignore_ascii_case(s)))
}

#[cfg(test)]
mod testing {
    use super::*;

    /// Screen lines are "Role: name" or "Role: name = value". Ids start at 1.
    pub fn at(app: &str, goal: &str, done: &[&str], screen: &[&str]) -> Situation {
        let items = screen.iter().enumerate().map(|(i, line)| {
            let (role, rest) = line.split_once(": ").unwrap();
            let (name, value) = rest.split_once(" = ").map_or((rest, None), |(n, v)| (n, Some(v.to_string())));
            ScreenItem { id: i + 1, role: role.into(), name: name.into(), value, password: false }
        });
        Situation {
            goal: goal.into(),
            app: app.into(),
            done: done.iter().map(|d| d.to_string()).collect(),
            items: items.collect(),
        }
    }

    pub fn step(app: &str, goal: &str, done: &[&str], screen: &[&str]) -> Option<Next> {
        next(&at(app, goal, done, screen))
    }

    pub fn click(id: usize) -> Option<Next> {
        Some(Next::Click(id))
    }

    pub fn keys(keys: &str) -> Option<Next> {
        Some(press(keys))
    }

    pub fn typed(element: usize, text: &str) -> Option<Next> {
        Some(Next::TypeText { element, text: text.into() })
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;

    #[test]
    fn a_message_in_the_way_goes_to_the_model() {
        for extra in ["Button: OK", "Button: Don’t save", "Dialog: Update", "Text: Save changes to Untitled?", "Text: An error occurred"] {
            assert_eq!(step("notepad.exe", "Undo", &[], &["Document: Text editor = a", extra]), None, "{extra}");
        }
    }

    #[test]
    fn the_same_step_is_not_tried_forever() {
        let typed_once = "Typed example.org into Address and search bar";
        let bar = ["Edit: Address and search bar"];
        assert_eq!(step("chrome.exe", "Go to example.org", &[typed_once], &bar), typed(1, "example.org"));
        assert_eq!(step("chrome.exe", "Go to example.org", &[typed_once, typed_once], &bar), None);
    }
}
