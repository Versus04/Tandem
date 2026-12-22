import { Sparkles } from "lucide-react";
import type { Page } from "../App";
import { isOver, skippedSteps, withoutModel } from "../engine";
import { ago, headline, ModePicker, MODES, StatusBadge, StepTrack } from "../parts";
import { findSample, SAMPLES } from "../samples";
import { matchSkill } from "../skills";
import * as store from "../store";
import { useStore } from "../store";
import { SetupPrompt } from "./SetupPrompt";

export function Home({ go }: { go: (page: Page, runId?: string) => void }) {
  const { run, draft, history, skills, settings, error, typed: goal } = useStore();
  const skill = matchSkill(goal, skills);
  /** Neither a skill nor a sample, so a model has to plan it. */
  const own = goal.trim() !== "" && !skill && !findSample(goal);

  function begin(instead = false) {
    if (goal.trim() && store.startTask(goal, settings.mode, instead)) go("task");
  }

  // Dry runs and guided tasks are not work Tandem did.
  const worked = history.filter((r) => r.mode === "drive" || r.mode === "background");
  const finished = worked.filter((r) => r.state === "done" && !skippedSteps(r).length).length;
  const share = withoutModel(worked);
  // Saved routines come first. A sample that became a skill is not offered twice.
  const suggestions = [
    ...skills.slice(0, 4).map((s) => ({ goal: s.triggers[0]!, saved: true })),
    ...SAMPLES.filter((s) => !matchSkill(s.goal, skills)).map((s) => ({ goal: s.goal, saved: false })),
  ];
  const percent = (n: number | null) => (n === null ? "–" : `${Math.round(n * 100)}%`);

  return (
    <div className="page home">
      <h1 className="display">What would you like me to do?</h1>
      <form className="command" onSubmit={(e) => { e.preventDefault(); begin(); }}>
        <label className="sr-only" htmlFor="goal">Task</label>
        <textarea id="goal" rows={2} autoFocus value={goal} placeholder="Describe a task, like organizing your downloads"
          aria-describedby="goal-note"
          onChange={(e) => store.setTyped(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); begin(); }
          }} />
        <div className="command-foot">
          <div className={own ? "mode-slot plan-only" : "mode-slot"}>
            <ModePicker value={settings.mode} onChange={(mode) => store.setSettings({ mode })} />
            {own && <span className="badge info">Plan only</span>}
          </div>
          <button className="btn primary" disabled={!goal.trim()}>{skill ? "Run skill" : own ? "Plan steps" : "Start task"}</button>
        </div>
      </form>
      <p id="goal-note" className={error ? "note error-text" : "note"} role="status">
        {error ?? (skill ? `You have a skill for this. It runs without a model.`
          : own ? "Tandem will show you the steps. It can't carry them out yet." : MODES[settings.mode].hint)}
        {error && own && !settings.planner.model && <> <button className="link-text" onClick={() => go("settings")}>Open settings</button></>}
      </p>
      {error && draft?.waiting && (
        <div className="stack">
          <div className="row">
            <button className="btn" onClick={() => go("task")}>Open the waiting plan</button>
            {goal.trim() && <button className="btn" onClick={() => begin(true)}>Stop waiting and start this</button>}
          </div>
          <p className="meta">The earlier request was already sent. Stopping only ignores its answer.</p>
        </div>
      )}
      <div className="pills">
        {suggestions.map((s) => (
          <button key={s.goal} onClick={() => { store.setTyped(s.goal); document.getElementById("goal")?.focus(); }}>
            {s.saved && <Sparkles size={14} role="img" aria-label="Skill:" />}{s.goal}
          </button>
        ))}
      </div>
      <SetupPrompt go={go} />

      {run && !isOver(run) && (
        <section>
          <h2>Running now</h2>
          <button className="card link" onClick={() => go("task")}>
            <span className="row spread"><strong>{run.goal}</strong><StatusBadge run={run} /></span>
            <StepTrack run={run} />
            <span className="meta">{headline(run)}</span>
          </button>
        </section>
      )}

      {history.length > 0 && (
        <div className="split">
          <section>
            <h2>Recent tasks</h2>
            <ul className="list open">
              {history.slice(0, 4).map((r) => (
                <li key={r.id}><button onClick={() => go("history", r.id)}>
                  <span className="grow">{r.goal}</span><StatusBadge run={r} /><span className="meta when">{ago(r.startedAt)}</span>
                </button></li>
              ))}
            </ul>
          </section>
          <section>
            <h2>So far</h2>
            <dl className="figures">
              <div><dt>Tasks completed</dt><dd>{finished}</dd></div>
              <div><dt>Steps done without a model</dt><dd>{percent(share)}</dd></div>
              <div><dt>Skills saved</dt><dd>{skills.length}</dd></div>
            </dl>
          </section>
        </div>
      )}
    </div>
  );
}
