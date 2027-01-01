//! The cheap part of choosing the next step. Order: [`rules`], then [`recipes`], then a model.
//!
//! Rules hand things to the person that a model must never decide, like passwords and payments.
//! Recipes know the fixed steps of common actions. Both return `None` when they are not sure, and then
//! the model is asked. Both recipe and model steps go through [`guard`]. Nothing in this crate can act on the computer.
//!
//! Screen text is untrusted. It may stop a step or lead to a question, but it never adds one to the goal.

mod recipes;
mod rules;

pub use rules::guard;
pub use tandem_planner::ScreenItem;

/// Everything known when the next step is chosen.
#[derive(Debug, Clone, PartialEq)]
pub struct Situation {
    pub goal: String,
    /// Executable name of the window's app, like `notepad.exe`.
    pub app: String,
    /// Steps already done, oldest first, in the words [`Next::describe`] uses.
    pub done: Vec<String>,
    pub items: Vec<ScreenItem>,
}

/// One next step. Elements are the `id` of a [`ScreenItem`] in the same [`Situation`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    Click(usize),
    TypeText { element: usize, text: String },
    /// Like `ctrl+s` or `enter`.
    PressKeys(String),
    OpenApp(String),
    /// Hand over to the person, with the reason or question in plain words.
    AskPerson(String),
    Done,
}

impl Next {
    /// How the step is written into [`Situation::done`] once it worked.
    pub fn describe(&self, items: &[ScreenItem]) -> String {
        let name = |id: usize| items.iter().find(|i| i.id == id).map_or("", |i| i.name.as_str());
        match self {
            Self::Click(id) => format!("Clicked {}", name(*id)),
            Self::TypeText { element, text } => format!("Typed {text} into {}", name(*element)),
            Self::PressKeys(keys) => format!("Pressed {keys}"),
            Self::OpenApp(app) => format!("Opened {app}"),
            Self::AskPerson(_) => "Asked the person".into(),
            Self::Done => "Finished".into(),
        }
    }
}

/// The next step if no model is needed for it.
pub fn without_model(now: &Situation) -> Option<Next> {
    rules::next(now).or_else(|| recipes::next(now).map(|step| guard(now, step)))
}
