import { Check, ChevronRight, Cloud, Minus, Pause, Play, Square } from "lucide-react";
import { useState } from "react";
import type { Page } from "../App";
import { isAsking, isOver, skippedSteps, stoppedAt, type Run, type Step } from "../engine";
import { ConfirmCard, Empty, HANDLERS, headline, Legend, MODES, seconds, StatusBadge, StepTrack } from "../parts";
import { average, canSave } from "../skills";
import * as store from "../store";
import { useStore } from "../store";
import { Organize } from "./Organize";
import { PlanDraft } from "./PlanDraft";
import { PlanResult } from "./PlanResult";

export function Task({ go }: { go: (page: Page) => void }) {
  const { run, draft, organize } = useStore();
  if (draft) return <PlanDraft close={() => go("home")} />;
  if (organize) return <Organize now={organize} close={() => go("home")} />;
  if (run?.plannedBy) return <PlanResult run={run} />;
  if (!run)
    return (
      <>
        <header><h1>Current task</h1></header>
        <div className="page">
          <Empty title="Nothing is running">
            Describe a task on the home page and follow it here, step by step.
          </Empty>
          <button className="btn primary" onClick={() => go("home")}>New task</button>
        </div>
      </>
    );

  const paused = run.state === "paused";
  const over = isOver(run);
  const acts = run.mode === "drive" || run.mode === "background";
  const last = stoppedAt(run);
  const done = run.steps.filter((s) => s.state === "done").length;
  return (
    <>
      <header>
        <div className="row grow"><h1>{run.goal}</h1><StatusBadge run={run} live /></div>
        {!over && (
          <div className="row">
            <button className="btn" onClick={store.pause} disabled={run.state === "guide"}>
              {paused ? <Play size={16} aria-hidden="true" /> : <Pause size={16} aria-hidden="true" />}
              {paused ? "Resume" : "Pause"}
            </button>
            <button className="btn danger" onClick={store.stop} title="Or press Escape twice">
              <Square size={14} aria-hidden="true" />Stop
            </button>
          </div>
        )}
      </header>
      <div className="page wide">
        <section className="progress">
          <div className="row spread">
            <p className="now">{isAsking(run) ? "Waiting for your OK" : run.state === "guide" ? "Waiting for you" : headline(run)}</p>
            <span className="meta num">{done} of {run.steps.length} steps, {seconds(run.spent)}</span>
          </div>
          <StepTrack run={run} />
          <Legend run={run} />
        </section>
        <ConfirmCard run={run} onYes={store.confirm} onNo={store.deny} />
        {run.state === "guide" && (
          <section className="confirm">
            <div><h2>Your turn: {headline(run)}</h2><p>Do this in {run.app}, then carry on.</p></div>
            <button className="btn primary" onClick={store.stepDone}>I've done it</button>
          </section>
        )}
        <Finished run={run} go={go} />
        <div className="split">
          <section>
            <h2>Steps</h2>
            <ol className="steps">{run.steps.map((s, i) => <StepRow key={i} step={s} dry={run.mode === "dry"} stopped={s === last} />)}</ol>
          </section>
          <section>
            <h2>Details</h2>
            <dl className="details">
              <div><dt>App</dt><dd>{run.app}</dd></div>
              <div><dt>Mode</dt><dd>{MODES[run.mode].name}{!over && <small>{MODES[run.mode].hint}</small>}</dd></div>
              {!over && acts && <div><dt>Asks first</dt><dd>Before it sends, deletes, pays or submits</dd></div>}
              {!over && <div><dt>Stop any time</dt><dd>Press <kbd>Esc</kbd> twice in Tandem</dd></div>}
            </dl>
          </section>
        </div>
      </div>
    </>
  );
}

function StepRow({ step, dry, stopped }: { step: Step; dry: boolean; stopped: boolean }) {
  const [open, setOpen] = useState(false);
  const started = step.state === "done" && !dry;
  return (
    <li className={step.state}>
      <button onClick={() => setOpen(!open)} disabled={!started} aria-expanded={started ? open : undefined}>
        <span className={`node ${step.handler}`}>
          {step.state === "done" && <Check size={12} aria-hidden="true" />}
          {step.state === "skipped" && <Minus size={12} aria-hidden="true" />}
        </span>
        <span className="grow">{step.title}{step.state === "skipped" && <span className="meta"> ({stopped ? "stopped here" : "skipped"})</span>}</span>
        <span className="meta by">{step.handler === "cloud" && <Cloud size={12} aria-hidden="true" />}{HANDLERS[step.handler]}</span>
        <ChevronRight size={14} className="chevron" aria-hidden="true" />
      </button>
      {open && <p className="log">{step.log}<span>{seconds(step.spent)}</span></p>}
    </li>
  );
}

/** The point of Tandem: after a task works once, keep it. */
function Finished({ run, go }: { run: Run; go: (page: Page) => void }) {
  const { skills, settings } = useStore();
  if (!isOver(run)) return null;
  const again = (mode = run.mode) => { if (!store.runAgain(run, mode)) go("home"); };
  const skipped = skippedSteps(run);
  if (run.state === "stopped")
    return (
      <section className="callout quiet">
        <div><h2>Try again?</h2><p>Steps that finished stay done. Running again starts from the first step.</p></div>
        <button className="btn primary" onClick={() => again()}>Run again</button>
      </section>
    );
  if (run.mode === "dry") {
    const mode = settings.mode === "background" ? "background" : "drive";
    return (
      <section className="callout quiet">
        <div><h2>Do it for real?</h2><p>{MODES[mode].hint} It still asks before anything that can't be undone.</p></div>
        <button className="btn primary" onClick={() => again(mode)}>Run in {MODES[mode].name}</button>
      </section>
    );
  }
  if (skipped.length)
    return (
      <section className="callout quiet">
        <div>
          <h2>Not done: {skipped.map((s) => s.title).join(", ")}</h2>
          <p>The other steps finished. Running again starts from the first step.</p>
        </div>
        <button className="btn primary" onClick={() => again()}>Run again</button>
      </section>
    );
  const skill = skills.find((s) => s.id === run.skillId);
  if (skill && skill.replays.length > 0)
    return (
      <section className="callout">
        <div>
          <h2>Done in {seconds(run.spent)}, without a model</h2>
          <p>The first time took {seconds(skill.firstMs)}.</p>
          <Compare first={skill.firstMs} replay={average(skill.replays)} />
        </div>
      </section>
    );
  if (skills.some((s) => s.id === `skill-${run.id}`))
    return (
      <section className="callout">
        <div><h2>Skill saved</h2><p>Ask for “{run.goal}” again and it runs without a model.</p></div>
        <div className="row">
          <button className="btn" onClick={() => go("skills")}>View skills</button>
          <button className="btn primary" onClick={() => store.startTask(run.goal)}>Run skill</button>
        </div>
      </section>
    );
  if (!canSave(run, skills)) return null;
  return (
    <section className="callout">
      <div>
        <h2>Do this often?</h2>
        <p>Save these {run.steps.length} steps as a skill. Next time they run without a model.</p>
      </div>
      <button className="btn primary" onClick={() => store.saveSkill(run)}>Save as skill</button>
    </section>
  );
}

export function Compare({ first, replay }: { first: number; replay: number | null }) {
  return (
    <dl className="compare">
      <div><dt>First run</dt><dd><i className="bar-first" style={{ width: "100%" }} /></dd><dd className="num">{seconds(first)}</dd></div>
      <div>
        <dt>Skill</dt>
        <dd>{replay !== null && <i className="bar-skill" style={{ width: `${Math.max((replay / first) * 100, 2)}%` }} />}</dd>
        <dd className="num">{replay === null ? "Not run yet" : seconds(replay)}</dd>
      </div>
    </dl>
  );
}
