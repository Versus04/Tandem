# Tandem

An open source, local-first desktop agent for Windows that learns your routines. Working name, early:
the app plans your tasks with a model you choose, and plays a few simulated samples. It does not control your computer yet.

- `app`: the desktop app (Tauri 2, React). The Apps page and the planner read real windows, sample tasks are simulated
- `crates/planner`: turns a task and one window into checked steps, using the model you choose. It can't act
- `crates/platform`: element tree and window capture behind one trait
- `crates/ui-probe`: times both on a real window (read only)
- `crates/grounding-bench`: tests whether a vision model can find an element on a screenshot
- `crates/eval` and `eval/tasks`: 50 everyday Windows tasks with automatic checks

See `RESULTS.md` for measurements, `DECISIONS.md` for choices and `CLAUDE.md` for the rules and commands.
