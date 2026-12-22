use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::Context;
use clap::Parser;
use serde::Serialize;
use tandem_platform::{
    Element, Frame, Platform, WindowId, WindowInfo, WindowsPlatform, find_window,
};

/// Dump a window's element tree and one frame, and time both. Reads only, never sends input.
#[derive(Parser)]
struct Args {
    /// Window by process name, e.g. notepad
    #[arg(long)]
    process: Option<String>,
    /// Window by part of its title
    #[arg(long)]
    title: Option<String>,
    /// Window by handle
    #[arg(long, conflicts_with_all = ["process", "title"])]
    hwnd: Option<isize>,
    /// How often to time each read
    #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u32).range(1..))]
    runs: u32,
    /// Write the tree as JSON. It can contain private text.
    #[arg(long)]
    tree: Option<PathBuf>,
    /// Write the frame as PNG. It can contain private content.
    #[arg(long)]
    frame: Option<PathBuf>,
}

#[derive(Serialize)]
struct Report {
    process: String,
    elements: usize,
    /// On screen, enabled and named: what a planner could act on.
    usable: usize,
    frame_size: [u32; 2],
    tree_ms: Timing,
    capture_ms: Timing,
}

#[derive(Serialize)]
struct Timing {
    first: f64,
    median: f64,
    max: f64,
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();
    let platform = WindowsPlatform::new()?;
    let window = pick(&platform, &args)?;

    let (tree, tree_ms) = time(args.runs, || platform.tree(window.id))?;
    let (frame, capture_ms) = time(args.runs, || platform.capture(window.id))?;

    if let Some(path) = &args.tree {
        std::fs::write(path, serde_json::to_vec_pretty(&tree)?)?;
    }
    if let Some(path) = &args.frame {
        write_png(path, &frame)?;
    }
    let report = Report {
        process: window.process,
        elements: tree.iter().count(),
        usable: tree.iter().filter(|e| is_usable(e)).count(),
        frame_size: [frame.width, frame.height],
        tree_ms,
        capture_ms,
    };
    println!("{}", serde_json::to_string(&report)?);
    Ok(())
}

fn pick(platform: &impl Platform, args: &Args) -> anyhow::Result<WindowInfo> {
    let windows = platform.windows()?;
    if let Some(hwnd) = args.hwnd {
        return windows
            .into_iter()
            .find(|w| w.id == WindowId(hwnd))
            .context("no such window");
    }
    if args.process.is_none() && args.title.is_none() {
        return platform.foreground();
    }
    find_window(&windows, args.process.as_deref(), args.title.as_deref())
        .cloned()
        .context("no visible window matches")
}

fn is_usable(e: &Element) -> bool {
    e.enabled && !e.offscreen && !e.rect.is_empty() && !e.name.is_empty()
}

fn time<T>(runs: u32, mut f: impl FnMut() -> anyhow::Result<T>) -> anyhow::Result<(T, Timing)> {
    let mut times = Vec::new();
    let mut last = None;
    for _ in 0..runs {
        let start = Instant::now();
        last = Some(f()?);
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    Ok((
        last.context("runs must be at least 1")?,
        Timing::from(&times),
    ))
}

impl Timing {
    fn from(times: &[f64]) -> Self {
        let round = |v: f64| (v * 10.0).round() / 10.0;
        let mut sorted = times.to_vec();
        sorted.sort_by(f64::total_cmp);
        let mid = sorted.len() / 2;
        let median = if sorted.len().is_multiple_of(2) {
            (sorted[mid - 1] + sorted[mid]) / 2.0
        } else {
            sorted[mid]
        };
        Self {
            first: round(times[0]),
            median: round(median),
            max: round(sorted[sorted.len() - 1]),
        }
    }
}

fn write_png(path: &Path, frame: &Frame) -> anyhow::Result<()> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, frame.width, frame.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&frame.rgba)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_of_even_and_odd() {
        assert_eq!(Timing::from(&[3.0, 1.0, 2.0]).median, 2.0);
        let t = Timing::from(&[4.0, 1.0, 2.0, 3.0]);
        assert_eq!((t.first, t.median, t.max), (4.0, 2.5, 4.0));
    }
}
