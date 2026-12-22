use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, bail, ensure};
use base64::Engine;
use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tandem_platform::{Element, Platform, Rect, WindowsPlatform, find_window};

/// Can a vision model point at one named element on a screenshot?
#[derive(Parser)]
struct Args {
    /// Folder with samples.json and the images. Git ignores data/, because screenshots are private.
    #[arg(long, default_value = "data/grounding")]
    data: PathBuf,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Add samples from an open window. The element tree supplies the correct boxes.
    Collect {
        #[arg(long, required_unless_present = "title")]
        process: Option<String>,
        #[arg(long)]
        title: Option<String>,
        /// Samples to take from this window
        #[arg(long, default_value_t = 3)]
        count: usize,
    },
    /// Ask a model to find every target
    Run {
        /// OpenAI-compatible base URL. The default is a local Ollama.
        #[arg(long, default_value = "http://localhost:11434/v1")]
        endpoint: String,
        #[arg(long)]
        model: String,
        /// Name of the environment variable that holds the API key, if the server needs one
        #[arg(long)]
        key_env: Option<String>,
        /// Screenshots leave this computer when the endpoint is not local. Say yes to that here.
        #[arg(long)]
        allow_upload: bool,
        /// Ask a thinking model to answer straight away
        #[arg(long)]
        no_think: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Sample {
    image: String,
    width: u32,
    height: u32,
    role: String,
    name: String,
    /// Correct box in image pixels
    target: Rect,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    match args.command {
        Cmd::Collect {
            process,
            title,
            count,
        } => collect(&args.data, process.as_deref(), title.as_deref(), count),
        Cmd::Run {
            endpoint,
            model,
            key_env,
            allow_upload,
            no_think,
        } => {
            ensure!(
                allow_upload || is_local(&endpoint),
                "{endpoint} is not this computer. Add --allow-upload to send it the screenshots."
            );
            let key = key_env
                .map(|name| std::env::var(&name).with_context(|| format!("{name} is not set")))
                .transpose()?;
            run(&args.data, &endpoint, &model, key.as_deref(), no_think)
        }
    }
}

fn is_local(endpoint: &str) -> bool {
    let host = endpoint.split("://").nth(1).unwrap_or(endpoint);
    let host = host.split('/').next().unwrap_or("");
    let host = if host.starts_with('[') {
        host
    } else {
        host.split(':').next().unwrap_or("")
    };
    host == "localhost" || host == "127.0.0.1" || host == "[::1]" || host.starts_with("[::1]:")
}

fn load(data: &Path) -> anyhow::Result<Vec<Sample>> {
    let path = data.join("samples.json");
    if !path.exists() {
        return Ok(Vec::new());
    }
    Ok(serde_json::from_slice(&std::fs::read(path)?)?)
}

fn collect(
    data: &Path,
    process: Option<&str>,
    title: Option<&str>,
    count: usize,
) -> anyhow::Result<()> {
    let platform = WindowsPlatform::new()?;
    let windows = platform.windows()?;
    let window = find_window(&windows, process, title).context("no visible window matches")?;
    let tree = platform.tree(window.id)?;
    let frame = platform.capture(window.id)?;
    let targets = pick_targets(&tree, frame.bounds, count);
    ensure!(
        !targets.is_empty(),
        "this window has no usable named elements"
    );

    std::fs::create_dir_all(data)?;
    let mut samples = load(data)?;
    let image = format!(
        "{:03}.png",
        samples
            .iter()
            .map(|s| &s.image)
            .collect::<std::collections::HashSet<_>>()
            .len()
    );
    let file = std::io::BufWriter::new(std::fs::File::create(data.join(&image))?);
    let mut encoder = png::Encoder::new(file, frame.width, frame.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&frame.rgba)?;

    let added = targets.len();
    samples.extend(targets.into_iter().map(|e| Sample {
        image: image.clone(),
        width: frame.width,
        height: frame.height,
        role: e.role.clone(),
        name: e.name.clone(),
        target: Rect {
            x: e.rect.x - frame.bounds.x,
            y: e.rect.y - frame.bounds.y,
            ..e.rect
        },
    }));
    std::fs::write(
        data.join("samples.json"),
        serde_json::to_vec_pretty(&samples)?,
    )?;
    println!("added {added} samples, {} in total", samples.len());
    Ok(())
}

/// Clickable elements with a unique name, spread evenly over the window.
fn pick_targets(tree: &Element, bounds: Rect, count: usize) -> Vec<&Element> {
    const ROLES: [&str; 11] = [
        "Button",
        "CheckBox",
        "ComboBox",
        "Edit",
        "Hyperlink",
        "ListItem",
        "MenuItem",
        "RadioButton",
        "SplitButton",
        "TabItem",
        "TreeItem",
    ];
    let all: Vec<_> = tree
        .iter()
        .filter(|e| ROLES.contains(&e.role.as_str()) && e.enabled && !e.offscreen && !e.password)
        .filter(|e| !e.name.trim().is_empty() && e.name.chars().count() <= 60)
        .filter(|e| e.rect.width >= 8 && e.rect.height >= 8 && bounds.encloses(&e.rect))
        .collect();
    let unique: Vec<_> = all
        .iter()
        .copied()
        .filter(|e| all.iter().filter(|o| o.name == e.name).count() == 1)
        .collect();
    let n = count.min(unique.len());
    (0..n).map(|i| unique[i * unique.len() / n]).collect()
}

fn run(
    data: &Path,
    endpoint: &str,
    model: &str,
    key: Option<&str>,
    no_think: bool,
) -> anyhow::Result<()> {
    let samples = load(data)?;
    ensure!(
        !samples.is_empty(),
        "no samples yet, run `grounding-bench collect` first"
    );
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(120)))
        .build()
        .into();

    let mut hits = 0;
    let mut unreadable = 0;
    let mut times = Vec::new();
    for (i, sample) in samples.iter().enumerate() {
        let image = std::fs::read(data.join(&sample.image))?;
        let mut body = request(model, sample, &image);
        if no_think {
            body["reasoning_effort"] = json!("none");
        }
        let mut call = agent.post(format!(
            "{}/chat/completions",
            endpoint.trim_end_matches('/')
        ));
        if let Some(key) = key {
            call = call.header("Authorization", format!("Bearer {key}"));
        }
        let start = Instant::now();
        let reply: Value = call
            .send_json(&body)
            .context("ask the model")?
            .body_mut()
            .read_json()?;
        times.push(start.elapsed().as_secs_f64());
        let text = reply["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or_default();
        let verdict = match parse_point(text) {
            Some((x, y)) => {
                let px = (x / 1000.0 * f64::from(sample.width)) as i32;
                let py = (y / 1000.0 * f64::from(sample.height)) as i32;
                let hit = sample.target.contains(px, py);
                hits += usize::from(hit);
                if hit { "hit" } else { "miss" }
            }
            None => {
                unreadable += 1;
                "unreadable"
            }
        };
        let said = if verdict == "unreadable" { text.trim() } else { "" };
        println!("{:>3} {verdict:<10} {:>6.2} s  {said:.120}", i + 1, times[i]);
    }
    let first = times[0];
    times.sort_by(f64::total_cmp);
    println!(
        "\n{model}: {hits}/{} hit, {unreadable} unreadable, median {:.2} s, first call {first:.2} s",
        samples.len(),
        times[times.len() / 2]
    );
    if hits + unreadable == 0 && samples.len() >= 5 {
        bail!("every answer missed. Check that this model uses 0-1000 coordinates.");
    }
    Ok(())
}

fn request(model: &str, sample: &Sample, png: &[u8]) -> Value {
    let image = base64::engine::general_purpose::STANDARD.encode(png);
    json!({
        "model": model,
        "temperature": 0,
        "messages": [{"role": "user", "content": [
            {"type": "image_url", "image_url": {"url": format!("data:image/png;base64,{image}")}},
            {"type": "text", "text": format!(
                "Find the {} named {:?} in this screenshot. Answer only with JSON for its centre: \
                 {{\"x\": X, \"y\": Y}}. X and Y go from 0 to 1000, relative to the image width and height.",
                sample.role, sample.name
            )}
        ]}]
    })
}

/// Takes the last `{"x":..,"y":..}` in the answer, so text around it does no harm.
fn parse_point(text: &str) -> Option<(f64, f64)> {
    text.rmatch_indices('{').find_map(|(start, _)| {
        let end = start + text[start..].find('}')?;
        let v: Value = serde_json::from_str(&text[start..=end]).ok()?;
        // Qwen models like to answer with a box. Its centre is where a click would land.
        let side = |i: usize| v["bbox_2d"][i].as_f64();
        let point = match (side(0), side(1), side(2), side(3)) {
            (Some(x1), Some(y1), Some(x2), Some(y2)) => ((x1 + x2) / 2.0, (y1 + y2) / 2.0),
            _ => (v["x"].as_f64()?, v["y"].as_f64()?),
        };
        let valid = |n: f64| (0.0..=1000.0).contains(&n);
        (valid(point.0) && valid(point.1)).then_some(point)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_points() {
        assert_eq!(parse_point(r#"{"x": 10, "y": 20.5}"#), Some((10.0, 20.5)));
        assert_eq!(
            parse_point("Sure!\n```json\n{\"x\":1,\"y\":2}\n```"),
            Some((1.0, 2.0))
        );
        assert_eq!(parse_point(r#"{"x": 1500, "y": 2}"#), None);
        assert_eq!(parse_point("no idea"), None);
        assert_eq!(parse_point(r#"[{"bbox_2d": [10, 20, 30, 40], "label": "Save"}]"#), Some((20.0, 30.0)));
    }

    #[test]
    fn only_this_computer_counts_as_local() {
        for url in [
            "http://localhost:11434/v1",
            "http://127.0.0.1/v1",
            "http://[::1]:80/v1",
        ] {
            assert!(is_local(url), "{url}");
        }
        for url in [
            "https://api.example.com/v1",
            "http://localhost.example.com",
            "http://127.0.0.1.example.com",
        ] {
            assert!(!is_local(url), "{url}");
        }
    }

    #[test]
    fn targets_are_unique_visible_and_inside() {
        let e = |name: &str, x: i32| Element {
            role: "Button".into(),
            name: name.into(),
            automation_id: String::new(),
            rect: Rect {
                x,
                y: 0,
                width: 10,
                height: 10,
            },
            enabled: true,
            offscreen: false,
            password: false,
            value: None,
            children: vec![],
        };
        let mut root = e("root", 0);
        root.role = "Window".into();
        root.children = vec![
            e("Save", 0),
            e("Same", 20),
            e("Same", 40),
            e("Outside", 95),
            e("Open", 60),
        ];
        let bounds = Rect {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        };
        let names: Vec<_> = pick_targets(&root, bounds, 9)
            .iter()
            .map(|e| e.name.as_str())
            .collect();
        assert_eq!(names, ["Save", "Open"]);
    }
}
