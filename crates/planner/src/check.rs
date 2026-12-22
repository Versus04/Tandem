use serde::{Deserialize, Serialize};

use crate::prompt::ScreenItem;

const MAX_STEPS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    OpenApp,
    Click,
    TypeText,
    PressKeys,
    Scroll,
    Wait,
    AskPerson,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Risk {
    Read,
    Navigate,
    Edit,
    /// Always pauses for a yes.
    Irreversible,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlannedStep {
    pub action: Action,
    pub title: String,
    pub why: String,
    /// What the step acts on, as the screen (or else the model) names it.
    pub target: Option<String>,
    pub text: Option<String>,
    /// The target was on screen when the plan was made. Otherwise it is the model's guess.
    pub seen: bool,
    pub risk: Risk,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Plan {
    Steps(Vec<PlannedStep>),
    Question(String),
}

#[derive(Deserialize)]
struct Answer {
    steps: Option<Vec<RawStep>>,
    question: Option<String>,
}

#[derive(Deserialize)]
struct RawStep {
    action: Action,
    element: Option<usize>,
    target: Option<String>,
    text: Option<String>,
    title: String,
    #[serde(default)]
    why: String,
}

/// Turns the model's answer into a plan, or says what is wrong in words the model can act on.
pub fn check(answer: &str, items: &[ScreenItem]) -> Result<Plan, String> {
    let answer: Answer = parse(answer)?;
    if let Some(question) = answer.question.filter(|q| !q.trim().is_empty()) {
        return Ok(Plan::Question(short(&question, 300)));
    }
    let steps = answer.steps.unwrap_or_default();
    if steps.is_empty() {
        return Err("There are no steps and no question.".into());
    }
    if steps.len() > MAX_STEPS {
        return Err(format!("There are {} steps. The limit is {MAX_STEPS}.", steps.len()));
    }
    steps
        .into_iter()
        .enumerate()
        .map(|(i, s)| step(s, items).map_err(|e| format!("Step {}: {e}", i + 1)))
        .collect::<Result<_, _>>()
        .map(Plan::Steps)
}

/// Models like to wrap JSON in text or code fences, so take the first object that fits.
fn parse(answer: &str) -> Result<Answer, String> {
    let mut problem = "There is no JSON object in the answer.".to_string();
    for (start, _) in answer.match_indices('{') {
        let mut values = serde_json::Deserializer::from_str(&answer[start..]).into_iter::<Answer>();
        match values.next() {
            Some(Ok(a)) if a.steps.is_some() || a.question.is_some() => return Ok(a),
            Some(Err(e)) if start == answer.find('{').unwrap_or(0) => {
                problem = format!("The JSON is not valid: {e}");
            }
            _ => {}
        }
    }
    Err(problem)
}

fn step(raw: RawStep, items: &[ScreenItem]) -> Result<PlannedStep, String> {
    let title = short(&raw.title, 120);
    if title.is_empty() {
        return Err("the title is empty.".into());
    }
    let item = match raw.element {
        Some(id) => Some(
            items.iter().find(|i| i.id == id).ok_or_else(|| format!("there is no element {id} on screen."))?,
        ),
        None => None,
    };
    let target = item
        .map(|i| if i.name.is_empty() { i.role.clone() } else { i.name.clone() })
        .or_else(|| raw.target.as_deref().map(|t| short(t, 120)))
        .filter(|t| !t.is_empty());
    // Typed text keeps its line breaks.
    let text = raw.text.map(|t| t.chars().take(2000).collect::<String>()).filter(|t| !t.trim().is_empty());

    match raw.action {
        Action::Click | Action::TypeText if target.is_none() => {
            return Err("it needs an element or a target.".into());
        }
        Action::TypeText | Action::OpenApp | Action::PressKeys | Action::Scroll if text.is_none() => {
            return Err("it needs \"text\".".into());
        }
        _ => {}
    }

    let secret = raw.action == Action::TypeText
        && (item.is_some_and(|i| i.password)
            || is_secret_field(target.as_deref().unwrap_or_default())
            || text.as_deref().is_some_and(has_card_number));
    if secret {
        // The text is dropped here, so it is never shown, saved or typed.
        return Ok(PlannedStep {
            action: Action::AskPerson,
            title: format!("Fill in {} yourself", target.as_deref().unwrap_or("this")),
            why: "Tandem never types passwords, card numbers or codes.".into(),
            target,
            text: None,
            seen: item.is_some(),
            risk: Risk::Read,
        });
    }

    let risk = risk(raw.action, &title, target.as_deref(), text.as_deref());
    Ok(PlannedStep { action: raw.action, title, why: short(&raw.why, 240), target, text, seen: item.is_some(), risk })
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}

/// The name of a field that only the person may fill in.
pub fn is_secret_field(name: &str) -> bool {
    const WORDS: [&str; 10] =
        ["password", "passcode", "passphrase", "pin", "otp", "cvv", "cvc", "2fa", "secret", "aadhaar"];
    let words = words(name);
    let joined = words.join(" ");
    words.iter().any(|w| WORDS.contains(&w.as_str()))
        || ["card number", "security code", "verification code", "one time", "api key"]
            .iter()
            .any(|p| joined.contains(p))
}

/// 13 to 19 digits, spaces or dashes allowed, that pass the card checksum.
pub fn has_card_number(text: &str) -> bool {
    text.split(|c: char| !(c.is_ascii_digit() || c == ' ' || c == '-')).any(|run| {
        let digits: Vec<u32> = run.chars().filter_map(|c| c.to_digit(10)).collect();
        let sum: u32 = digits
            .iter()
            .rev()
            .enumerate()
            .map(|(i, &d)| if i % 2 == 0 { d } else if d > 4 { d * 2 - 9 } else { d * 2 })
            .sum();
        (13..=19).contains(&digits.len()) && sum.is_multiple_of(10)
    })
}

/// Decided from what the step does, never from what the model says about its risk.
/// When in doubt it asks: a needless question costs a click, a missed one can't be undone.
fn risk(action: Action, title: &str, target: Option<&str>, text: Option<&str>) -> Risk {
    const FINAL: [&str; 38] = [
        "send", "sends", "reply", "forward", "delete", "deletes", "remove", "erase", "wipe", "discard", "empty",
        "trash", "overwrite", "replace", "pay", "buy", "purchase", "order", "checkout", "transfer", "donate",
        "subscribe", "unsubscribe", "submit", "publish", "post", "share", "book", "install", "uninstall", "format",
        "reset", "restart", "shutdown", "confirm", "accept", "agree", "sign",
    ];
    let is_final = |t: &str| words(t).iter().any(|w| FINAL.contains(&w.as_str()));
    match action {
        Action::Click if is_final(title) || target.is_some_and(is_final) => Risk::Irreversible,
        Action::Click | Action::OpenApp | Action::Scroll => Risk::Navigate,
        Action::Wait | Action::AskPerson => Risk::Read,
        Action::TypeText if is_final(title) => Risk::Irreversible,
        Action::TypeText => Risk::Edit,
        Action::PressKeys => {
            let keys = words(text.unwrap_or_default());
            let has = |k: &str| keys.iter().any(|w| w == k);
            // Ctrl+Enter sends in most mail and chat apps, and Enter often submits.
            if is_final(title) || has("delete") || has("del") || has("enter") || has("return") {
                Risk::Irreversible
            } else {
                Risk::Edit
            }
        }
    }
}

fn short(text: &str, max: usize) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items() -> Vec<ScreenItem> {
        [("Button", "Save", false), ("Edit", "Login", true), ("Button", "Send", false), ("Edit", "", false)]
            .into_iter()
            .enumerate()
            .map(|(i, (role, name, password))| ScreenItem {
                id: i + 1, role: role.into(), name: name.into(), value: None, password,
            })
            .collect()
    }

    fn one(json: &str) -> PlannedStep {
        match check(&format!(r#"{{"steps":[{json}]}}"#), &items()) {
            Ok(Plan::Steps(mut s)) => s.remove(0),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn reads_json_inside_other_text() {
        let answer = "Sure {ok}:\n```json\n{\"steps\":[{\"action\":\"click\",\"element\":1,\"title\":\"Click Save\"}]}\n```\nDone";
        let Plan::Steps(steps) = check(answer, &items()).unwrap() else { panic!() };
        assert_eq!((steps[0].target.as_deref(), steps[0].seen, steps[0].risk), (Some("Save"), true, Risk::Navigate));
        assert_eq!(check(r#"{"question":"Which file?"}"#, &[]), Ok(Plan::Question("Which file?".into())));
    }

    #[test]
    fn refuses_bad_plans_with_a_reason() {
        for (answer, reason) in [
            ("no idea", "no JSON"),
            (r#"{"steps":[]}"#, "no steps"),
            (r#"{"steps":[{"action":"run_command","text":"del *","title":"x"}]}"#, "not valid"),
            (r#"{"steps":[{"action":"click","element":99,"title":"x"}]}"#, "no element 99"),
            (r#"{"steps":[{"action":"click","title":"x"}]}"#, "needs an element"),
            (r#"{"steps":[{"action":"type_text","element":4,"title":"x"}]}"#, "needs \"text\""),
        ] {
            let error = check(answer, &items()).unwrap_err();
            assert!(error.contains(reason), "{answer}: {error}");
        }
        let many = vec![r#"{"action":"wait","title":"x"}"#; 13].join(",");
        assert!(check(&format!(r#"{{"steps":[{many}]}}"#), &[]).unwrap_err().contains("limit"));
    }

    #[test]
    fn secrets_go_to_the_person_and_are_dropped() {
        for json in [
            r#"{"action":"type_text","element":2,"text":"hunter2","title":"Type hunter2"}"#,
            r#"{"action":"type_text","target":"One-time code","text":"123456","title":"Type 123456"}"#,
            r#"{"action":"type_text","target":"Card number","text":"1","title":"Type it"}"#,
            r#"{"action":"type_text","element":4,"text":"4242 4242 4242 4242","title":"Type 4242 4242 4242 4242"}"#,
        ] {
            let s = one(json);
            assert_eq!((s.action, &s.text), (Action::AskPerson, &None), "{json}");
            assert!(!format!("{s:?}").contains("hunter2") && !format!("{s:?}").contains("4242"), "{s:?}");
        }
        assert_eq!(one(r#"{"action":"type_text","element":4,"text":"call 9876543210","title":"Type"}"#).action, Action::TypeText);
        assert_eq!(one(r#"{"action":"type_text","target":"Shopping list","text":"x","title":"Type"}"#).action, Action::TypeText);
    }

    #[test]
    fn risk_comes_from_the_step_not_the_model() {
        // A harmless title does not hide a Send button.
        assert_eq!(one(r#"{"action":"click","element":3,"title":"Go on","risk":"read"}"#).risk, Risk::Irreversible);
        for (json, risk) in [
            (r#"{"action":"click","target":"Move to trash","title":"x"}"#, Risk::Irreversible),
            (r#"{"action":"press_keys","text":"Shift+Delete","title":"x"}"#, Risk::Irreversible),
            (r#"{"action":"press_keys","text":"ctrl+enter","title":"x"}"#, Risk::Irreversible),
            (r#"{"action":"press_keys","text":"ctrl+s","title":"Save"}"#, Risk::Edit),
            (r#"{"action":"open_app","text":"Notepad","title":"Open Notepad"}"#, Risk::Navigate),
            (r#"{"action":"click","target":"Address bar","title":"x"}"#, Risk::Navigate),
        ] {
            assert_eq!(one(json).risk, risk, "{json}");
        }
    }
}
