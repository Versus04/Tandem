import { CornerDownRight } from "lucide-react";
import type { Page } from "../App";
import { inApp } from "../bridge";
import { isOver } from "../engine";
import { isOrganize } from "../organize";
import { headline, Mark, ModeSelect, RunRail, StatusBadge } from "../parts";
import { findSample, SAMPLES } from "../samples";
import { matchSkill } from "../skills";
import * as store from "../store";
import { useStore } from "../store";

export function Home({ go }: { go: (page: Page, runId?: string) => void }) {
  const { run, draft, skills: saved, settings, error, typed: goal } = useStore();
  // In the app this one is real, and never replayed as a simulated routine.
  const isReal = (task: string) => inApp && isOrganize(task);
  const skills = saved.filter((s) => !isReal(s.triggers[0] ?? ""));
  const skill = isReal(goal) ? null : matchSkill(goal, saved);
  /** Neither a routine nor a sample, so a model has to plan it. */
  const own = goal.trim() !== "" && !skill && !findSample(goal);
  const noModel = !settings.planner.model;
  // A sample that became a routine is not offered twice.
  const samples = SAMPLES.filter((s) => !isReal(s.goal) && !matchSkill(s.goal, skills));
  const real = SAMPLES.filter((s) => isReal(s.goal));
  /** A few things to press instead of typing: your routines first. The rest is on its own page. */
  const ideas = [
    // Routines can only be saved from samples so far, so they are simulated too.
    ...skills.map((s) => ({ name: s.name, task: s.triggers[0]!, sample: true })),
    ...real.map((s) => ({ name: s.goal, task: s.goal, sample: false })),
    ...samples.map((s) => ({ name: s.goal, task: s.goal, sample: true })),
  ].slice(0, 3);

  function begin(task: string, instead = false) {
    if (task.trim() && store.startTask(task, settings.mode, instead)) go("task");
  }
  function submit() {
    if (own && noModel) go("settings");
    else begin(goal);
  }

  return (
    <div className="page home">
      <h1><Mark size={30} />What do you want done?</h1>
      <form className="command" onSubmit={(e) => { e.preventDefault(); submit(); }}>
        <label className="sr-only" htmlFor="goal">Task</label>
        <textarea id="goal" rows={1} autoFocus value={goal} placeholder="Describe it in your own words"
          aria-describedby="goal-note"
          onChange={(e) => store.setTyped(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); submit(); }
          }} />
        <div className={own ? "plan-only" : undefined}>
          <ModeSelect value={settings.mode} onChange={(mode) => store.setSettings({ mode })} />
        </div>
        <button className="btn primary" disabled={!goal.trim()}>
          {skill ? "Run routine" : !own ? "Start" : noModel ? "Set up a model" : "Plan it"}
        </button>
      </form>
      <p id="goal-note" className={error ? "note error-text" : "note"} role="status">
        {error ?? (skill ? "This is one of your routines."
          : isReal(goal) ? "You see the list before anything moves." : !own ? "" : noModel ? "This needs a model. Your text stays here while you set one up."
          : "Tandem will show you the steps. It can't carry them out yet.")}
      </p>
      {error && draft?.waiting && (
        <div className="stack">
          <div className="row">
            <button className="btn" onClick={() => go("task")}>Open the waiting plan</button>
            {goal.trim() && <button className="btn" onClick={() => begin(goal, true)}>Stop waiting and start this</button>}
          </div>
          <p className="meta">The earlier request was already sent. Stopping only ignores its answer.</p>
        </div>
      )}

      {run && !isOver(run) && (
        <section>
          <h2>Running now</h2>
          <button className="card link" onClick={() => go("task")}>
            <span className="row spread"><strong>{run.goal}</strong><StatusBadge run={run} /></span>
            <RunRail run={run} first={saved.find((s) => s.id === run.skillId)?.firstMs} />
            <span className="meta">{headline(run)}</span>
          </button>
        </section>
      )}

      <ul className="ideas" aria-label="Ideas">
        {ideas.map((i) => (
          <li key={i.task}><button onClick={() => begin(i.task)}>
            <CornerDownRight size={15} aria-hidden="true" /><span className="grow">{i.name}</span>{i.sample && <span className="meta">Sample</span>}
          </button></li>
        ))}
      </ul>
    </div>
  );
}
