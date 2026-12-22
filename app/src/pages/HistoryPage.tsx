import { ChevronRight, History } from "lucide-react";
import { Fragment, useState, type MouseEvent } from "react";
import type { Page } from "../App";
import { stoppedAt, type Run } from "../engine";
import { ago, Empty, MODES, seconds, StatusBadge } from "../parts";
import { canSave } from "../skills";
import * as store from "../store";
import { useStore } from "../store";
import { PlanSteps } from "./PlanResult";

/** What happened in one run: each step, and what Tandem logged for it. */
function Record({ run, go }: { run: Run; go: (page: Page) => void }) {
  const last = stoppedAt(run);
  const dry = run.mode === "dry";
  const { skills } = useStore();
  const done = run.steps.filter((s) => s.state === "done").length;
  return (
    <div className="record">
      <p className="meta">{MODES[run.mode].name}, {run.plannedBy ? `${run.steps.length} planned` : `${done} of ${run.steps.length}`} steps, {seconds(run.spent)}</p>
      {run.plannedBy ? <PlanSteps run={run} /> : <ol className="plain">
        {run.steps.map((s, i) => (
          <li key={i}>
            <span>{s.title}</span>
            <span className="meta">{dry ? "Not run" : s.state === "done" ? s.log : s === last ? "Stopped here" : s.state === "skipped" ? "Skipped" : "Not run"}</span>
          </li>
        ))}
      </ol>}
      <div className="row">
        <button className="btn" onClick={() => go(store.runAgain(run) ? "task" : "home")}>{run.plannedBy ? "Plan again" : "Run again"}</button>
        {canSave(run, skills) && <button className="btn" onClick={() => { store.saveSkill(run); go("skills"); }}>Save as routine</button>}
      </div>
    </div>
  );
}

export function HistoryPage({ go, opened }: { go: (page: Page) => void; opened: string | null }) {
  const [open, setOpen] = useState(opened);
  const { history } = useStore();
  const [sure, setSure] = useState(false);
  const toggle = (id: string) => setOpen((now) => (now === id ? null : id));
  /** Dragging selects text. A double click selects a word, so its second click takes back the first. */
  function clickRow(e: MouseEvent, id: string) {
    if (e.detail === 2 || !getSelection()?.toString()) toggle(id);
  }
  return (
    <>
      <header>
        <h1 className="grow">History</h1>
        {history.length > 0 && (sure ? (
          <div className="row">
            <span className="meta">Clear all {history.length}? You can undo this for 10 seconds.</span>
            <button className="btn" onClick={() => setSure(false)}>Keep history</button>
            <button className="btn danger" onClick={() => { store.clearHistory(); setSure(false); }}>Clear history</button>
          </div>
        ) : <button className="btn" onClick={() => setSure(true)}>Clear history</button>)}
      </header>
      <div className="page">
        {history.length === 0 ? (
          <Empty icon={<History aria-hidden="true" />} title="No tasks yet">Everything Tandem does is listed here. It stays on this computer.</Empty>
        ) : (
          <div className="history"><table>
            <thead><tr><th>Task</th><th>When</th><th>Took</th><th>Result</th></tr></thead>
            <tbody>
              {history.map((r) => (
                <Fragment key={r.id}>
                {/* The button is the control for keyboards and screen readers. The row only adds a bigger target. */}
                <tr className={open === r.id ? "task opened" : "task"} onClick={(e) => clickRow(e, r.id)}>
                  <td><button className="row" aria-expanded={open === r.id} onClick={(e) => { e.stopPropagation(); toggle(r.id); }}>
                    <ChevronRight size={14} className="chevron" aria-hidden="true" /><strong>{r.goal}</strong></button>{r.skillId && <span className="tag">Routine</span>}</td>
                  <td>{ago(r.startedAt)}</td>
                  <td className="num">{seconds(r.spent)}</td>
                  <td><StatusBadge run={r} /></td>
                </tr>
                {open === r.id && <tr><td colSpan={4}><Record run={r} go={go} /></td></tr>}
                </Fragment>
              ))}
            </tbody>
          </table></div>
        )}
      </div>
    </>
  );
}
