//! Commands for choosing a model and making a plan. Plans only, nothing here acts.

use std::sync::Mutex;

use serde::Serialize;
use tandem_planner::{Endpoint, Plan, Prompt, build};
use tauri::State;

use crate::eyes::Eyes;

/// The request the person is looking at. `make_plan` sends this and nothing else,
/// so what was shown and what is sent can't differ.
#[derive(Default)]
pub struct Pending(Mutex<Option<Request>>);

#[derive(Clone)]
struct Request {
    id: u32,
    endpoint: Endpoint,
    model: String,
    prompt: Prompt,
}

#[derive(Serialize)]
pub struct Preview {
    id: u32,
    host: String,
    local: bool,
    items: usize,
    instructions: String,
    message: String,
}

#[derive(Serialize)]
pub struct Service {
    host: String,
    local: bool,
    has_key: bool,
}

/// Windows Credential Manager holds the keys. They never go back to the UI.
fn entry(endpoint: &Endpoint) -> Result<keyring::Entry, String> {
    keyring::Entry::new("Tandem", &endpoint.origin()).map_err(no_store)
}

fn no_store(e: keyring::Error) -> String {
    format!("Windows Credential Manager didn't answer: {e}")
}

fn key(endpoint: &Endpoint) -> Result<Option<String>, String> {
    match entry(endpoint)?.get_password() {
        Ok(key) => Ok(Some(key)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(no_store(e)),
    }
}

fn endpoint(address: &str) -> Result<Endpoint, String> {
    Endpoint::parse(address).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn service(address: &str) -> Result<Service, String> {
    let endpoint = endpoint(address)?;
    Ok(Service {
        host: endpoint.host().into(),
        local: endpoint.is_local(),
        has_key: key(&endpoint)?.is_some(),
    })
}

/// An empty key removes the saved one.
#[tauri::command(async)]
pub fn save_key(address: &str, key: &str) -> Result<(), String> {
    let entry = entry(&endpoint(address)?)?;
    match key.trim() {
        "" => match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(no_store(e)),
        },
        k if !k.chars().all(|c| c.is_ascii_graphic()) => Err("That doesn't look like a key. Copy it again.".into()),
        k => entry.set_password(k).map_err(no_store),
    }
}

#[tauri::command(async)]
pub fn list_models(address: &str) -> Result<Vec<String>, String> {
    let endpoint = endpoint(address)?;
    tandem_planner::list_models(&endpoint, key(&endpoint)?.as_deref()).map_err(|e| e.to_string())
}

/// Where the text ends up. Ollama runs models tagged "cloud" on its own servers, even though
/// the request goes to this computer first.
fn destination(endpoint: &Endpoint, model: &str) -> (String, bool) {
    if endpoint.is_local() && model.to_lowercase().ends_with("cloud") {
        return ("Ollama's cloud".into(), false);
    }
    (endpoint.host().into(), endpoint.is_local())
}

/// Reads the chosen window and shows what would be sent. Sends nothing.
#[tauri::command(async)]
pub fn preview_plan(
    eyes: State<'_, Eyes>,
    pending: State<'_, Pending>,
    goal: &str,
    window: Option<isize>,
    address: &str,
    model: &str,
) -> Result<Preview, String> {
    let endpoint = endpoint(address)?;
    let seen = window.map(|w| eyes.look(w)).transpose().map_err(|e| format!("{e:#}"))?;
    let prompt = build(goal, seen.as_ref().map(|(w, items)| (w, items.clone())));

    let mut pending = pending.0.lock().expect("no panic while locked");
    let id = pending.as_ref().map_or(1, |r| r.id.wrapping_add(1));
    let (host, local) = destination(&endpoint, model);
    let preview = Preview {
        id,
        host,
        local,
        items: prompt.items.len(),
        instructions: prompt.system.clone(),
        message: prompt.user.clone(),
    };
    *pending = Some(Request { id, endpoint, model: model.into(), prompt });
    Ok(preview)
}

#[tauri::command(async)]
pub fn make_plan(pending: State<'_, Pending>, id: u32) -> Result<Plan, String> {
    let request = pending.0.lock().expect("no panic while locked").clone();
    let Some(r) = request.filter(|r| r.id == id) else {
        return Err("The request changed. Look at it again before you send it.".into());
    };
    tandem_planner::plan(&r.endpoint, key(&r.endpoint)?.as_deref(), &r.model, &r.prompt).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cloud_model_behind_a_local_address_is_not_local() {
        let ollama = endpoint("http://localhost:11434/v1").unwrap();
        assert_eq!(destination(&ollama, "qwen3:4b"), ("localhost".into(), true));
        for model in ["gpt-oss:120b-cloud", "some-model:cloud"] {
            assert!(!destination(&ollama, model).1, "{model}");
        }
    }
}
