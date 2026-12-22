use std::fmt;
use std::time::Duration;

use serde_json::{Value, json};
use ureq::http::Response;
use url::{Host, Url};

use crate::check::{Plan, check};
use crate::prompt::Prompt;

/// An OpenAI-compatible service. Plain HTTP is allowed only on this computer.
#[derive(Debug, Clone)]
pub struct Endpoint(Url);

impl Endpoint {
    pub fn parse(address: &str) -> Result<Self, PlannerError> {
        let bad = |m: &str| PlannerError(m.into());
        let url = Url::parse(address.trim().trim_end_matches('/'))
            .map_err(|_| bad("That address isn't valid. It should look like https://api.example.com/v1."))?;
        if url.host().is_none() || !matches!(url.scheme(), "http" | "https") {
            return Err(bad("The address must start with https://."));
        }
        if !url.username().is_empty() || url.password().is_some() || url.query().is_some() {
            return Err(bad("Leave keys out of the address. Use the key field."));
        }
        let endpoint = Self(url);
        if endpoint.0.scheme() == "http" && !endpoint.is_local() {
            return Err(bad("Use https:// for a service that isn't on this computer."));
        }
        Ok(endpoint)
    }

    pub fn is_local(&self) -> bool {
        match self.0.host() {
            Some(Host::Domain(d)) => d == "localhost",
            Some(Host::Ipv4(ip)) => ip.is_loopback(),
            Some(Host::Ipv6(ip)) => ip.is_loopback(),
            None => false,
        }
    }

    /// Keys are stored per origin, so one service's key never goes to another.
    pub fn origin(&self) -> String {
        self.0.origin().ascii_serialization()
    }

    pub fn host(&self) -> &str {
        self.0.host_str().unwrap_or_default()
    }

    fn at(&self, path: &str) -> String {
        format!("{}/{path}", self.0.as_str().trim_end_matches('/'))
    }
}

/// A message for the person. It never contains the key.
#[derive(Debug, Clone, PartialEq)]
pub struct PlannerError(pub String);

impl fmt::Display for PlannerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for PlannerError {}

fn agent(seconds: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(seconds)))
        // A redirect would send the screen and key somewhere the person did not choose.
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .into()
}

pub fn list_models(endpoint: &Endpoint, key: Option<&str>) -> Result<Vec<String>, PlannerError> {
    let mut call = agent(20).get(endpoint.at("models"));
    if let Some(key) = key {
        call = call.header("Authorization", format!("Bearer {key}"));
        // Anthropic's model list is not part of its OpenAI-compatible layer.
        if endpoint.host() == "api.anthropic.com" {
            call = call.header("x-api-key", key).header("anthropic-version", "2023-06-01");
        }
    }
    let reply = read(endpoint, key, call.call())?;
    let mut models: Vec<String> = reply["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["id"].as_str())
        .map(|id| id.trim_start_matches("models/").to_string())
        .collect();
    models.sort();
    if models.is_empty() {
        return Err(PlannerError(format!("{} answered, but listed no models.", endpoint.host())));
    }
    Ok(models)
}

/// Asks for a plan. If the answer breaks the rules, the model gets one chance to fix it.
pub fn plan(endpoint: &Endpoint, key: Option<&str>, model: &str, prompt: &Prompt) -> Result<Plan, PlannerError> {
    let mut messages = vec![
        json!({ "role": "system", "content": prompt.system }),
        json!({ "role": "user", "content": prompt.user }),
    ];
    let mut problem = String::new();
    for _ in 0..2 {
        let mut call = agent(180).post(endpoint.at("chat/completions"));
        if let Some(key) = key {
            call = call.header("Authorization", format!("Bearer {key}"));
        }
        // No temperature or response_format: services disagree on them and answer with errors.
        let reply = read(endpoint, key, call.send_json(json!({ "model": model, "messages": messages })))?;
        let answer = reply["choices"][0]["message"]["content"].as_str().unwrap_or_default().to_string();
        match check(&answer, &prompt.items) {
            Ok(plan) => return Ok(plan),
            Err(p) => problem = p,
        }
        if !answer.is_empty() {
            messages.push(json!({ "role": "assistant", "content": answer }));
        }
        messages.push(json!({
            "role": "user",
            "content": format!("That plan can't be used. {problem} Answer again with only the corrected JSON object."),
        }));
    }
    Err(PlannerError(format!("{model} didn't give a usable plan. {problem} Try again or pick another model.")))
}

fn read(endpoint: &Endpoint, key: Option<&str>, result: Result<Response<ureq::Body>, ureq::Error>) -> Result<Value, PlannerError> {
    let host = endpoint.host();
    let mut response = result.map_err(|e| {
        PlannerError(match e {
            ureq::Error::Timeout(_) => format!("{host} took too long to answer."),
            _ if endpoint.is_local() => {
                "No model server is running at this address. Start it, then try again.".into()
            }
            _ => format!("Can't reach {host}. Check your internet connection and the address."),
        })
    })?;
    let status = response.status().as_u16();
    let body: Value = response.body_mut().read_json().unwrap_or(Value::Null);
    let mut detail = body["error"]["message"].as_str().or(body["error"].as_str()).unwrap_or_default().to_string();
    if let Some(key) = key {
        detail = detail.replace(key, "(your key)");
    }
    let detail: String = detail.chars().take(200).collect();
    Err(PlannerError(match status {
        200..=299 if !body.is_null() => return Ok(body),
        200..=299 => format!("{host} sent an answer that isn't JSON. Check the address."),
        300..=399 => format!("{host} redirects to another address. Enter that address instead."),
        // Services often echo part of the key here, so their message stays out.
        401 | 403 => format!("{host} didn't accept the key."),
        404 => format!("{host} doesn't know this model or address. {detail}"),
        429 => format!("{host} says you've reached a limit. Wait a moment, or check your credit there."),
        500..=599 => format!("{host} has a problem right now ({status}). Try again later."),
        _ => format!("{host} refused the request ({status}). {detail}"),
    }.trim().to_string()))
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use super::*;

    /// Answers one request per reply, and returns what it received.
    fn serve(replies: Vec<(u16, String)>) -> (Endpoint, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = Endpoint::parse(&format!("http://{}/v1/", listener.local_addr().unwrap())).unwrap();
        let handle = std::thread::spawn(move || {
            replies.into_iter().map(|(status, body)| {
                let (mut stream, _) = listener.accept().unwrap();
                let mut got = Vec::new();
                let mut buffer = [0; 65536];
                loop {
                    let n = stream.read(&mut buffer).unwrap();
                    got.extend_from_slice(&buffer[..n]);
                    let text = String::from_utf8_lossy(&got).to_string();
                    if let Some((head, rest)) = text.split_once("\r\n\r\n") {
                        let length = head.lines()
                            .find_map(|l| l.to_lowercase().strip_prefix("content-length: ").map(|v| v.parse().unwrap()))
                            .unwrap_or(0);
                        if rest.len() >= length || n == 0 { break; }
                    }
                }
                write!(stream, "HTTP/1.1 {status} X\r\nLocation: http://example.invalid/\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
                String::from_utf8_lossy(&got).to_string()
            }).collect()
        });
        (endpoint, handle)
    }

    fn says(content: &str) -> (u16, String) {
        (200, json!({ "choices": [{ "message": { "content": content } }] }).to_string())
    }
    const GOOD: &str = r#"{"steps":[{"action":"open_app","text":"Notepad","title":"Open Notepad"}]}"#;

    #[test]
    fn a_broken_answer_gets_one_retry_with_the_reason() {
        let prompt = crate::build("Open Notepad", None);
        let (endpoint, server) = serve(vec![says("hmm"), says(GOOD)]);
        assert!(matches!(plan(&endpoint, Some("k1"), "m", &prompt), Ok(Plan::Steps(s)) if s.len() == 1));
        let requests = server.join().unwrap();
        assert!(requests[0].starts_with("POST /v1/chat/completions"));
        assert!(requests[0].to_lowercase().contains("authorization: bearer k1"));
        assert!(requests[1].contains("There is no JSON object"));

        let (endpoint, server) = serve(vec![says("hmm"), says("hmm")]);
        assert!(plan(&endpoint, None, "m", &prompt).unwrap_err().0.contains("usable plan"));
        assert!(!server.join().unwrap()[0].to_lowercase().contains("authorization"));
    }

    #[test]
    fn errors_are_plain_and_hide_the_key() {
        let prompt = crate::build("x", None);
        for (status, expected) in [(401, "accept the key"), (429, "limit"), (302, "redirects"), (400, "(your key)"), (503, "problem")] {
            let (endpoint, server) = serve(vec![(status, r#"{"error":{"message":"bad key sk-123"}}"#.into())]);
            let error = plan(&endpoint, Some("sk-123"), "m", &prompt).unwrap_err().0;
            assert!(error.contains(expected) && !error.contains("sk-123"), "{status}: {error}");
            server.join().unwrap();
        }
        let closed = Endpoint::parse("http://127.0.0.1:9/v1").unwrap();
        assert!(list_models(&closed, None).unwrap_err().0.contains("No model server"));
    }

    #[test]
    fn lists_models() {
        let (endpoint, server) = serve(vec![(200, r#"{"data":[{"id":"models/b"},{"id":"a"}]}"#.into())]);
        assert_eq!(list_models(&endpoint, None).unwrap(), ["a", "b"]);
        assert!(server.join().unwrap()[0].starts_with("GET /v1/models"));
    }

    #[test]
    fn only_safe_addresses() {
        for bad in ["http://api.example.com/v1", "http://localhost.example.com", "ftp://localhost", "nonsense",
            "https://user:key@example.com", "https://example.com/v1?key=1", "http://192.168.1.5:11434/v1"] {
            assert!(Endpoint::parse(bad).is_err(), "{bad}");
        }
        for (address, local) in [("http://localhost:11434/v1", true), ("http://[::1]:1/v1", true),
            ("http://127.0.0.1:1", true), ("https://api.example.com/v1", false)] {
            assert_eq!(Endpoint::parse(address).unwrap().is_local(), local, "{address}");
        }
        assert_eq!(Endpoint::parse("https://api.example.com/v1/").unwrap().origin(), "https://api.example.com");
    }
}
