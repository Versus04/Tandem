import { useState } from "react";
import { ago, Empty, MODES, seconds, StatusBadge } from "../parts";
import * as store from "../store";
import { useStore } from "../store";

export function HistoryPage() {
  const { history } = useStore();
  const [sure, setSure] = useState(false);
  return (
    <>
      <header>
        <h1 className="grow">Task history</h1>
        {history.length > 0 && (sure ? (
          <div className="row">
            <span className="meta">Clear all {history.length}? This can't be undone.</span>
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
                <tr key={r.id}>
                  <td><strong>{r.goal}</strong>{r.skillId && <span className="tag">Skill</span>}</td>
                  <td>{MODES[r.mode].name}</td>
                  <td className="num">{r.steps.filter((s) => s.state === "done").length} of {r.steps.length}</td>
                  <td className="num">{seconds(r.spent)}</td>
                  <td>{ago(r.startedAt)}</td>
                  <td><StatusBadge run={r} /></td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
    </>
  );
}
