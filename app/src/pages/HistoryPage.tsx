import { ChevronRight } from "lucide-react";
import { Fragment, useState, type MouseEvent } from "react";
import type { Page } from "../App";
import { stoppedAt, type Run } from "../engine";
import { ago, Empty, MODES, seconds, StatusBadge } from "../parts";
import * as store from "../store";
import { useStore } from "../store";
import { PlanSteps } from "./PlanResult";

/** What happened in one run: each step, and what Tandem logged for it. */
function Record({ run, go }: { run: Run; go: (page: Page) => void }) {
  const last = stoppedAt(run);
  const dry = run.mode === "dry";
  return (
    <div className="record">
      {run.plannedBy ? <PlanSteps run={run} /> : <ol className="plain">
        {run.steps.map((s, i) => (
          <li key={i}>
            <span>{s.title}</span>
            <span className="meta">{dry ? "Not run" : s.state === "done" ? s.log : s === last ? "Stopped here" : s.state === "skipped" ? "Skipped" : "Not run"}</span>
          </li>
        ))}
      </ol>}
      <button className="btn" onClick={() => go(store.runAgain(run) ? "task" : "home")}>{run.plannedBy ? "Plan again" : "Run again"}</button>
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
        <h1 className="grow">Task history</h1>
        {history.length > 0 && (sure ? (
          <div className="row">
            <span className="meta">Clear all {history.length}? You can undo this for 10 seconds.</span>
            <button className="btn" onClick={() => setSure(false)}>Keep history</button>
            <button className="btn danger" onClick={() => { store.clearHistory(); setSure(false); }}>Clear history</button>
          </div>
        ) : <button className="btn" onClick={() => setSure(true)}>Clear history</button>)}
      </header>
      <div className="page wide">
        {history.length === 0 ? (
          <Empty title="No tasks yet">Finished and stopped tasks appear here. They stay on this computer.</Empty>
        ) : (
          <table>
            <thead><tr><th>Task</th><th>Mode</th><th>Steps</th><th>Working time</th><th>Started</th><th>Result</th></tr></thead>
            <tbody>
              {history.map((r) => (
                <Fragment key={r.id}>
                {/* The button is the control for keyboards and screen readers. The row only adds a bigger target. */}
                <tr className={open === r.id ? "task opened" : "task"} onClick={(e) => clickRow(e, r.id)}>
                  <td><button className="row" aria-expanded={open === r.id} onClick={(e) => { e.stopPropagation(); toggle(r.id); }}>
                    <ChevronRight size={14} className="chevron" aria-hidden="true" /><strong>{r.goal}</strong></button>{r.skillId && <span className="tag">Skill</span>}</td>
                  <td>{MODES[r.mode].name}</td>
                  <td className="num">{r.plannedBy ? `${r.steps.length} planned` : `${r.steps.filter((s) => s.state === "done").length} of ${r.steps.length}`}</td>
                  <td className="num">{seconds(r.spent)}</td>
                  <td>{ago(r.startedAt)}</td>
                  <td><StatusBadge run={r} /></td>
                </tr>
                {open === r.id && <tr><td colSpan={6}><Record run={r} go={go} /></td></tr>}
                </Fragment>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </>
  );
}
