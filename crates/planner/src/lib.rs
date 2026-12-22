//! Goal + one window -> prompt -> model -> checked steps.
//!
//! The model is not trusted. [`check`] decides which steps are allowed, which need a yes,
//! and which the person must do. Nothing in this crate can act on the computer.

mod check;
mod client;
mod prompt;

pub use check::{Action, Plan, PlannedStep, Risk, check, has_card_number, is_secret_field};
pub use client::{Endpoint, PlannerError, list_models, plan};
pub use prompt::{Prompt, ScreenItem, build, screen_items};
