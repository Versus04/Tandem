//! Sums with two numbers in Calculator.
//!
//! A sum is written as the buttons to press, like `7*8=`. The steps done give a place in it,
//! and the display has to agree.

use super::goal::{after, after_any};
use super::{apps, only, plain};
use crate::{Next, Situation};

pub fn sum(goal: &str, now: &Situation) -> Option<Next> {
    let buttons = buttons(goal)?;
    if !apps::is_calculator(&now.app) {
        return None;
    }
    let pressed = pressed(&now.done)?;
    if !buttons.starts_with(&pressed) {
        return None;
    }
    let shown = display(now)?;
    let agrees = |count: usize| {
        expected(&buttons[..count]).is_some_and(|e| (e - shown).abs() <= 1e-9 * e.abs().max(1.0))
    };
    // If the display is one step behind, the last press did not arrive.
    let count = [Some(pressed.len()), pressed.len().checked_sub(1)].into_iter().flatten().find(|c| agrees(*c))?;
    let Some(next) = buttons[count..].chars().next() else {
        return Some(Next::Done);
    };
    let button = only(now.items.iter().filter(|i| i.role == "Button" && key(&i.name) == Some(next)))?;
    Some(Next::Click(button.id))
}

fn display(now: &Situation) -> Option<f64> {
    let item = only(now.items.iter().filter(|i| {
        let name = plain(&i.name);
        matches!(i.role.as_str(), "Text" | "Edit") && (name == "display" || name.starts_with("display is "))
    }))?;
    let number = item.value.as_deref().or_else(|| after(item.name.trim(), "display is "))?;
    number.replace([',', ' '], "").parse().ok()
}

/// What the display shows once these buttons were pressed.
fn expected(pressed: &str) -> Option<f64> {
    let Some(at) = pressed.find(['+', '-', '*', '/']) else {
        return if pressed.is_empty() { Some(0.0) } else { pressed.parse().ok() };
    };
    let first: f64 = pressed[..at].parse().ok()?;
    let second = &pressed[at + 1..];
    let Some(second) = second.strip_suffix('=') else {
        return if second.is_empty() { Some(first) } else { second.parse().ok() };
    };
    let second: f64 = second.parse().ok()?;
    Some(match &pressed[at..=at] {
        "+" => first + second,
        "-" => first - second,
        "*" => first * second,
        _ => first / second,
    })
}

/// The buttons already pressed. `None` if something else was done in between.
fn pressed(done: &[String]) -> Option<String> {
    let mut buttons = String::new();
    for step in done {
        let name = after_any(step, &["Clicked ", "Pressed "]).unwrap_or_default();
        match key(name) {
            Some(key) => buttons.push(key),
            None if ["clear", "escape", "esc"].contains(&plain(name).as_str()) => buttons.clear(),
            // Steps on the way to Calculator.
            None if buttons.is_empty() => {}
            None => return None,
        }
    }
    Some(buttons)
}

const DIGITS: [&str; 10] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];

fn key(name: &str) -> Option<char> {
    let name = plain(name);
    if let Some(digit) = DIGITS.iter().position(|d| *d == name) {
        return char::from_digit(digit as u32, 10);
    }
    match name.as_str() {
        "equals" | "=" | "enter" => Some('='),
        "decimal separator" | "decimal point" | "point" | "." => Some('.'),
        _ if name.len() == 1 && name.as_bytes()[0].is_ascii_digit() => name.chars().next(),
        _ => operator(&name),
    }
}

fn operator(words: &str) -> Option<char> {
    match words {
        "+" | "plus" | "add" | "added to" => Some('+'),
        "-" | "−" | "–" | "minus" | "subtract" => Some('-'),
        "*" | "×" | "x" | "times" | "multiply" | "multiply by" | "multiplied by" => Some('*'),
        "/" | "÷" | "divide" | "divide by" | "divided by" => Some('/'),
        _ => None,
    }
}

fn buttons(goal: &str) -> Option<String> {
    let asks = ["work out ", "calculate ", "compute ", "what is ", "what's ", "figure out ", "find ", "solve ", "how much is "];
    let sum = after_any(goal, &asks).unwrap_or(goal).trim_end_matches([' ', '=']);
    let words = split(sum)?;
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let (first, operator, second) = match words[..] {
        ["add", a, "and" | "to", b] => (a, '+', b),
        ["multiply", a, "by" | "and", b] => (a, '*', b),
        ["divide", a, "by", b] => (a, '/', b),
        ["subtract" | "take", b, "from", a] => (a, '-', b),
        [a, ref middle @ .., b] => (a, operator(&middle.join(" "))?, b),
        _ => return None,
    };
    let (first, second) = (number(first)?, number(second)?);
    if operator == '/' && second.parse::<f64>().ok()? == 0.0 {
        return None;
    }
    Some(format!("{first}{operator}{second}="))
}

/// "7x8" and "7 x 8" both give three words.
fn split(sum: &str) -> Option<Vec<String>> {
    let kind = |c: char| match c {
        '0'..='9' | '.' | ',' => Some(1),
        '+' | '-' | '−' | '–' | '*' | '×' | '/' | '÷' => Some(2),
        _ if c.is_alphabetic() => Some(3),
        _ => None,
    };
    let mut words: Vec<String> = Vec::new();
    let mut last = None;
    for c in sum.to_lowercase().chars() {
        if c.is_whitespace() {
            last = None;
            continue;
        }
        let this = Some(kind(c)?);
        match words.last_mut() {
            Some(word) if this == last && this != Some(2) => word.push(c),
            _ => words.push(c.into()),
        }
        last = this;
    }
    Some(words)
}

/// The digits to press for "1,250", "3.5" or "seven".
fn number(word: &str) -> Option<String> {
    if let Some(digit) = DIGITS.iter().position(|d| *d == word) {
        return Some(digit.to_string());
    }
    let (whole, part) = word.split_once('.').map_or((word, None), |(w, p)| (w, Some(p)));
    let mut groups = whole.split(',');
    let first = groups.next()?;
    let grouped = whole.contains(',');
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let fits = digits(first)
        && (!grouped || first.len() <= 3)
        && groups.all(|g| g.len() == 3 && digits(g))
        && part.is_none_or(digits)
        && (first == "0" || !first.starts_with('0'))
        && word.len() <= 15;
    fits.then(|| word.replace(',', ""))
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;

    const PAD: [&str; 14] = ["Button: Zero", "Button: One", "Button: Two", "Button: Three", "Button: Four", "Button: Five", "Button: Six",
        "Button: Seven", "Button: Eight", "Button: Nine", "Button: Decimal separator", "Button: Minus", "Button: Divide by", "Button: Equals"];

    fn calc(goal: &str, done: &[&str], shown: &str) -> Option<Next> {
        let mut screen = PAD.to_vec();
        let text = format!("Text: Display is {shown}");
        screen.push(&text);
        step("CalculatorApp.exe", goal, done, &screen)
    }

    #[test]
    fn works_through_a_whole_sum() {
        let goal = "What is 12.5 - 9?";
        let steps = [("0", 2), ("1", 3), ("12", 11), ("12.", 6), ("12.5", 12), ("12.5", 10), ("9", 14)];
        let mut done = vec!["Opened Calculator"];
        for (shown, id) in steps {
            assert_eq!(calc(goal, &done, shown), click(id), "{done:?}");
            done.push(["Clicked One", "Clicked Two", "Clicked Decimal separator", "Clicked Five", "Clicked Minus", "Clicked Nine",
                "Clicked Equals"][done.len() - 1]);
        }
        assert_eq!(calc(goal, &done, "3.5"), Some(Next::Done));
    }

    #[test]
    fn believes_the_display() {
        let goal = "Divide 1,000 by 3 using the calculator";
        assert_eq!(calc(goal, &["Clicked One"], "0"), click(2));
        assert_eq!(calc(goal, &["Clicked One"], "55"), None);
        assert_eq!(calc(goal, &[], "7"), None);
        let done = ["Clicked One", "Clicked Zero", "Clicked Zero", "Clicked Zero", "Clicked Divide by", "Clicked Three", "Pressed enter"];
        assert_eq!(calc(goal, &done, "333.3333333333333"), Some(Next::Done));
        assert_eq!(calc(goal, &done, "3"), click(14));
        assert_eq!(calc(goal, &done[..5], "1,000"), click(4));
        assert_eq!(calc(goal, &["Clicked One", "Clicked Memory add"], "1"), None);
        assert_eq!(calc(goal, &["Clicked Five", "Clicked Clear"], "0"), click(2));
    }

    #[test]
    fn needs_calculator_its_display_and_the_button() {
        assert_eq!(step("chrome.exe", "7 - 2", &[], &["Text: Display is 0", "Button: Seven"]), None);
        assert_eq!(step("CalculatorApp.exe", "7 - 2", &[], &["Button: Seven"]), None);
        assert_eq!(step("CalculatorApp.exe", "7 - 2", &[], &["Text: Display is 0", "Button: Seven", "Button: 7"]), None);
    }

    #[test]
    fn reads_sums() {
        for (goal, wanted) in [("Work out 6x7", "6*7="), ("calculate seven plus 20", "7+20="), ("Subtract 3 from 10", "10-3="),
            ("Add 4 and 5", "4+5="), ("9 ÷ 2 =", "9/2="), ("Multiply 0.5 by 8", "0.5*8=")] {
            assert_eq!(buttons(goal).as_deref(), Some(wanted), "{goal}");
        }
        for goal in ["Work out 1 + 2 + 3", "15% of 80", "4 / 0", "5 * -3", "Work out 7 times 8 and copy it", "1,25 + 1", "007 + 1",
            "Work out my taxes", "7"] {
            assert_eq!(buttons(goal), None, "{goal}");
        }
    }
}
