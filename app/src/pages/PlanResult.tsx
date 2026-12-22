import type { PlannedStep, Run } from "../engine";
import { seconds, StatusBadge } from "../parts";
import * as store from "../store";

const ACTIONS: Record<PlannedStep["action"], string> = {
  open_app: "Open", click: "Click", type_text: "Type", press_keys: "Press keys", scroll: "Scroll", wait: "Wait", ask_person: "You do this",
};

/** A model's plan after Tandem checked it. For reading, not for running. */
export function PlanResult({ run }: { run: Run }) {
  const steps = run.steps.flatMap((s) => s.detail ?? []);
  const asks = steps.filter((s) => s.risk === "irreversible").length;
  const guesses = steps.filter(isGuess).length;
  return (
    <>
      <header>
        <div className="row grow"><h1>{run.goal}</h1><StatusBadge run={run} /></div>
        <button className="btn" onClick={() => store.runAgain(run)}>Plan again</button>
      </header>
      <div className="page">
        <section className="progress">
          <p className="now">{steps.length === 1 ? "1 step" : `${steps.length} steps`}, nothing was changed</p>
          <p className="meta">Planned by {run.plannedBy} in {seconds(run.spent)}. Window shared: {run.app === "No window" ? "none" : run.app}.</p>
        </section>
        <PlanSteps run={run} />
        <p className="meta">
          {asks > 0 && `${asks} ${asks === 1 ? "step" : "steps"} would wait for your OK. `}
          {guesses > 0 && `${guesses} ${guesses === 1 ? "target is" : "targets are"} the model's guess. `}
          Tandem can't carry out a plan yet.
        </p>
      </div>
    </>
  );
}

export function PlanSteps({ run }: { run: Run }) {
  const steps = run.steps.flatMap((s) => s.detail ?? []);
  return (
    <ol className="plan">
      {steps.map((s, i) => (
        <li key={i}>
          <div className="row spread">
            <h2>{s.title}</h2>
            {s.risk === "irreversible" && <span className="badge warning">Asks you first</span>}
            {s.action === "ask_person" && <span className="badge info">You do this</span>}
          </div>
          {s.why && <p>{s.why}</p>}
          {s.action !== "ask_person" && (
            <p className="meta">
              {ACTIONS[s.action]}{s.target && <> “{s.target}”</>}{s.text && <>: <q>{s.text}</q></>}
              {isGuess(s) && <span className="guess">Not on screen when planned</span>}
            </p>
          )}
        </li>
      ))}
    </ol>
  );
}

const isGuess = (s: PlannedStep) => !s.seen && (s.action === "click" || s.action === "type_text");
