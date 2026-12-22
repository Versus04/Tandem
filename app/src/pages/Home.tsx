import { FolderOpen, Mail, Zap } from "lucide-react";
import type { ReactNode } from "react";
import type { Page } from "../App";
import { inApp } from "../bridge";
import { isOver } from "../engine";
import { isOrganize } from "../organize";
import { ago, headline, ModeSelect, seconds, StatusBadge, StepTrack } from "../parts";
import { findSample, SAMPLES } from "../samples";
import { average, matchSkill } from "../skills";
import * as store from "../store";
import { useStore } from "../store";

export function Home({ go }: { go: (page: Page, runId?: string) => void }) {
  const { run, draft, history, skills: saved, settings, error, typed: goal } = useStore();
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

  function begin(task: string, instead = false) {
    if (task.trim() && store.startTask(task, settings.mode, instead)) go("task");
  }
  function submit() {
    if (own && noModel) go("settings");
    else begin(goal);
  }

  return (
    <div className="page home">
      <h1>What do you want done?</h1>
      <form className="command" onSubmit={(e) => { e.preventDefault(); submit(); }}>
        <label className="sr-only" htmlFor="goal">Task</label>
        <textarea id="goal" rows={1} autoFocus value={goal} placeholder="Describe it in your own words"
          aria-describedby="goal-note"
          onChange={(e) => store.setTyped(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); submit(); }
          }} />
        <div className={own ? "mode-slot plan-only" : "mode-slot"}>
          <ModeSelect value={settings.mode} onChange={(mode) => store.setSettings({ mode })} />
          {own && <span className="meta">Plan only</span>}
        </div>
        <button className="btn primary" disabled={!goal.trim()}>
          {skill ? "Run routine" : !own ? "Start" : noModel ? "Set up a model" : "Plan it"}
        </button>
      </form>
      <p id="goal-note" className={error ? "note error-text" : "note"} role="status">
        {error ?? (skill ? "This is one of your routines."
          : isReal(goal) ? "You see the list before anything moves." : !own ? "" : noModel ? "Tandem needs a model to plan your own tasks. Your text stays here while you set one up."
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
            <StepTrack run={run} plain />
            <span className="meta">{headline(run)}</span>
          </button>
        </section>
      )}

      {skills.length > 0 && (
        <section>
          <div className="row spread heading">
            <h2>Your routines</h2>
            {skills.length > 4 && <button className="link-text" onClick={() => go("skills")}>See all {skills.length}</button>}
          </div>
          <ul className="list open">
            {skills.slice(0, 4).map((s) => (
              <Choice key={s.id} icon={<Zap size={16} />} title={s.name} action="Run" onClick={() => begin(s.triggers[0]!)}
                hint={s.replays.length ? <Faster first={s.firstMs} now={average(s.replays)} /> : "Ready to run"} />
            ))}
          </ul>
        </section>
      )}

      {real.length > 0 && (
        <section>
          <h2>Ready to use</h2>
          <ul className="list open">
            {real.map((s) => (
              <Choice key={s.goal} icon={<FolderOpen size={16} />} title={s.goal} action="Open"
                hint="You see the list before anything moves" onClick={() => begin(s.goal)} />
            ))}
          </ul>
        </section>
      )}

      {samples.length > 0 && (
        <section>
          <div className="heading">
            <h2>Try a sample</h2>
            <p className="meta">Simulated, so nothing on your computer changes.</p>
          </div>
          <ul className="list open">
            {samples.map((s) => (
              <Choice key={s.goal} icon={s.app === "Outlook" ? <Mail size={16} /> : <FolderOpen size={16} />}
                title={s.goal} hint={`${s.steps.length} steps in ${s.app}`} action="Try" onClick={() => begin(s.goal)} />
            ))}
          </ul>
        </section>
      )}

      {history.length > 0 && (
        <section>
          <div className="row spread heading">
            <h2>Recent</h2>
            <button className="link-text" onClick={() => go("history")}>See all</button>
          </div>
          <ul className="list open">
            {history.slice(0, 3).map((r) => (
              <li key={r.id}><button onClick={() => go("history", r.id)}>
                <span className="grow">{r.goal}</span><StatusBadge run={r} /><span className="meta when">{ago(r.startedAt)}</span>
              </button></li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}

function Faster({ first, now }: { first: number; now: number }) {
  return (
    <span className="row num">
      {seconds(now)}, first time {seconds(first)}
      <span className="duo" aria-hidden="true">
        <i className="bar-first" /><i className="bar-skill" style={{ width: `${Math.min(Math.max((now / first) * 100, 4), 100)}%` }} />
      </span>
    </span>
  );
}

function Choice({ icon, title, hint, action, onClick }: {
  icon: ReactNode; title: string; hint: ReactNode; action: string; onClick: () => void;
}) {
  return (
    <li>
      <button onClick={onClick}>
        <span className="row" aria-hidden="true">{icon}</span>
        <span className="grow">{title}</span>
        <span className="meta hint">{hint}</span>
        <span className="go">{action}</span>
      </button>
    </li>
  );
}
