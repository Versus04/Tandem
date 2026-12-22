import { Mic } from "lucide-react";
import { useState } from "react";
import type { Page } from "../App";
import { isOver, withoutModel } from "../engine";
import { ago, headline, ModePicker, MODES, StatusBadge, StepTrack } from "../parts";
import { SAMPLES } from "../samples";
import { matchSkill } from "../skills";
import * as store from "../store";
import { useStore } from "../store";

export function Home({ go }: { go: (page: Page) => void }) {
  const { run, history, skills, settings, error } = useStore();
  const [goal, setGoal] = useState("");
  const skill = matchSkill(goal, skills);

  function begin() {
    if (goal.trim() && store.startTask(goal)) go("task");
  }

  // Dry runs and guided tasks are not work Tandem did.
  const worked = history.filter((r) => r.mode === "drive" || r.mode === "background");
  const finished = worked.filter((r) => r.state === "done").length;
  const share = withoutModel(worked);
  const percent = (n: number | null) => (n === null ? "–" : `${Math.round(n * 100)}%`);

  return (
    <div className="page home">
      <h1 className="display">What would you like me to do?</h1>
      <form className="command" onSubmit={(e) => { e.preventDefault(); begin(); }}>
        <label className="sr-only" htmlFor="goal">Task</label>
        <textarea id="goal" rows={2} autoFocus value={goal} placeholder="Describe a task, like organizing your downloads"
          aria-describedby="goal-note"
          onChange={(e) => { setGoal(e.target.value); store.clearError(); }}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) { e.preventDefault(); begin(); }
          }} />
        <div className="command-foot">
          <ModePicker value={settings.mode} onChange={(mode) => store.setSettings({ mode })} />
          <div className="row">
            <button type="button" className="btn icon" disabled aria-label="Voice input, not available yet" title="Voice isn't available yet">
              <Mic size={16} aria-hidden="true" />
            </button>
            <button className="btn primary" disabled={!goal.trim()}>{skill ? "Run skill" : "Start task"}</button>
          </div>
        </div>
      </form>
      <p id="goal-note" className={error ? "note error-text" : "note"} role="status">
        {error ?? (skill ? `You have a skill for this. It runs without a model.` : MODES[settings.mode].hint)}
      </p>
      <div className="pills">
        {SAMPLES.map((s) => (
          <button key={s.goal} onClick={() => { setGoal(s.goal); store.clearError(); document.getElementById("goal")?.focus(); }}>
            {s.goal}
          </button>
        ))}
      </div>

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
            <ul className="list">
              {history.slice(0, 4).map((r) => (
                <li key={r.id}><span className="grow">{r.goal}</span><StatusBadge run={r} /><span className="meta when">{ago(r.startedAt)}</span></li>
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
