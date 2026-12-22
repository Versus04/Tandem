import { useEffect, useState } from "react";
import { openApps, previewPlan, type OpenApp, type Preview } from "../bridge";
import { windowName } from "../names";
import * as store from "../store";
import { useStore } from "../store";

/** Choose what the model may see, look at the exact request, then send it. */
export function PlanDraft({ close }: { close: () => void }) {
  const { draft, settings } = useStore();
  const [apps, setApps] = useState<OpenApp[]>([]);
  const [window, setWindow] = useState<number | null>(null);
  const [preview, setPreview] = useState<Preview | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const { address, model } = settings.planner;
  const goal = draft?.goal ?? "";

  useEffect(() => {
    openApps().then(
      (all) => setApps(all.filter((a) => !a.blocked && !settings.blocked.includes(a.process.toLowerCase()))),
      (e) => setProblem(String(e)),
    );
  }, [settings.blocked]);

  useEffect(() => {
    let current = true;
    setPreview(null);
    if (!goal.trim()) return;
    const wait = setTimeout(() => {
      previewPlan(goal, window, address, model).then(
        (p) => { if (current) { setPreview(p); setProblem(null); } },
        (e) => { if (current) setProblem(String(e)); },
      );
    }, 250);
    return () => { current = false; clearTimeout(wait); };
  }, [goal, window, address, model]);

  if (!draft) return null;
  const app = apps.find((a) => a.window === window);
  const place = preview?.local ? "this computer" : preview?.host;

  return (
    <>
      <header>
        <h1 className="grow">Plan a task</h1>
        <button className="btn" onClick={() => { store.dropDraft(); close(); }}>{draft.waiting ? "Stop waiting" : "Cancel"}</button>
      </header>
      <div className="page">
        {draft.question && (
          <section className="callout" role="status">
            <div><h2>{model} asks</h2><p>{draft.question}</p><p className="meta">Add the answer to your task below, then ask again.</p></div>
          </section>
        )}
        {(draft.error ?? problem) && <p className="error-text" role="alert">{draft.error ?? problem}</p>}
        <div className="field">
          <label htmlFor="draft-goal">Your task</label>
          <textarea id="draft-goal" rows={3} value={goal} disabled={draft.waiting} onChange={(e) => store.setDraftGoal(e.target.value)} />
        </div>
        <div className="field">
          <label htmlFor="draft-window">Window the model may see</label>
          <select id="draft-window" value={window ?? ""} disabled={draft.waiting}
            onChange={(e) => setWindow(e.target.value ? Number(e.target.value) : null)}>
            <option value="">No window, plan from the task alone</option>
            {apps.map((a) => <option key={a.window} value={a.window}>{windowName(a.title, a.process)}</option>)}
          </select>
          <p className="meta">Pick the app this task starts in. The model gets the names and text in it, never a picture or a password.</p>
        </div>
        <section className="send" aria-live="polite">
          {preview ? (
            <>
              <h2>{preview.local ? "This stays on your computer" : `This will be sent to ${preview.host}`}</h2>
              <p>{app ? `Your task and ${preview.items} items from “${app.title}”.` : "Only your task."}
                {!preview.local && app && " Check it for anything private first."}</p>
              <details open={window !== null && !preview.local}>
                <summary>See the exact text</summary>
                <pre tabIndex={0} aria-label="Text for the model">{preview.message}</pre>
              </details>
              <details>
                <summary>See Tandem's instructions to the model</summary>
                <pre tabIndex={0} aria-label="Instructions for the model">{preview.instructions}</pre>
              </details>
            </>
          ) : <p className="meta">{goal.trim() ? "Reading what the model would see" : "Describe a task first."}</p>}
        </section>
        <div className="row">
          {draft.waiting
            ? <p className="row" role="status"><span className="pulse" />Waiting for {model}. This can take a minute or two.</p>
            : <button className="btn primary" disabled={!preview}
                onClick={() => preview && store.sendDraft(preview, app?.process ?? "No window")}>
                {preview && !preview.local ? `Send to ${place}` : "Make a plan"}
              </button>}
        </div>
      </div>
    </>
  );
}
