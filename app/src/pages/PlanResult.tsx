import { Check, Copy } from "lucide-react";
import { useEffect, useState } from "react";
import type { PlannedStep, Run } from "../engine";
import { appName } from "../names";
import { seconds, StatusBadge } from "../parts";
import { ASKS, describeStep, GUESS, isGuess, planSteps, planText, YOURS } from "../plan";
import * as store from "../store";

/** A model's plan after Tandem checked it. For reading, not for running. */
export function PlanResult({ run }: { run: Run }) {
  const [copied, setCopied] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const steps = planSteps(run);
  const asks = steps.filter((s) => s.risk === "irreversible").length;
  const guesses = steps.filter(isGuess).length;

  useEffect(() => {
    if (!copied) return;
    const wait = setTimeout(() => setCopied(false), 3000);
    return () => clearTimeout(wait);
  }, [copied]);

  async function copy() {
    setCopied(false);
    setProblem(null);
    try {
      await navigator.clipboard.writeText(planText(run));
      setCopied(true);
    } catch {
      setProblem("Tandem couldn't copy the plan. Select the steps below and press Ctrl+C instead.");
    }
  }
  function edit() {
    setProblem(store.runAgain(run) ? null : store.getState().error);
  }

  return (
    <>
      <header>
        <div className="row grow"><h1>{run.goal}</h1><StatusBadge run={run} /></div>
        <div className="row">
          <button className="btn" onClick={edit}>Edit and plan again</button>
          <button className="btn primary" onClick={copy}>
            {copied ? <Check size={14} aria-hidden="true" /> : <Copy size={14} aria-hidden="true" />}{copied ? "Copied" : "Copy plan"}
          </button>
          <span className="sr-only" role="status">{copied && "Plan copied"}</span>
        </div>
      </header>
      <div className="page">
        {problem && <p className="error-text" role="alert">{problem}</p>}
        <section className="progress">
          <p className="now">{steps.length === 1 ? "1 step" : `${steps.length} steps`}, nothing was changed</p>
          <p className="meta">Planned by {run.plannedBy} in {seconds(run.spent)}. Window shared: {run.app === "No window" ? "none" : <span title={run.app}>{appName(run.app)}</span>}.</p>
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
  return (
    <ol className="plan">
      {planSteps(run).map((s, i) => (
        <li key={i}>
          <div className="row spread">
            <h2>{s.title}</h2>
            {s.risk === "irreversible" && <span className="badge warning">{ASKS}</span>}
            {s.action === "ask_person" && <span className="badge info">{YOURS}</span>}
          </div>
          {s.why && <p>{s.why}</p>}
          {s.action !== "ask_person" && <Action step={s} />}
        </li>
      ))}
    </ol>
  );
}

function Action({ step }: { step: PlannedStep }) {
  const { does, text } = describeStep(step);
  return (
    <p className="meta">
      {does}{text && <>: <q>{text}</q></>}
      {isGuess(step) && <span className="guess">{GUESS}</span>}
    </p>
  );
}
