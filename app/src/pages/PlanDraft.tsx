import { useEffect, useState } from "react";
import { openApps, previewPlan, type OpenApp, type Preview } from "../bridge";
import { windowName } from "../names";
import * as store from "../store";
import { useStore, type Sent } from "../store";

/** Choose what the model may see, look at the exact request, then send it. */
export function PlanDraft({ close }: { close: () => void }) {
  const { draft, settings } = useStore();
  const [apps, setApps] = useState<OpenApp[]>([]);
  const [noList, setNoList] = useState<string | null>(null);
  const [fresh, setFresh] = useState<Preview | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [attempt, setAttempt] = useState(0);
  const { address, model } = settings.planner;
  const goal = draft?.goal ?? "";
  const window = draft?.app?.window ?? null;
  const waiting = draft?.waiting ?? false;

  useEffect(() => {
    if (waiting) return;
    let current = true;
    openApps().then(
      (all) => {
        if (!current) return;
        setApps(all.filter((a) => !a.blocked && !settings.blocked.includes(a.process.toLowerCase())));
        setNoList(null);
      },
      (e) => { if (current) setNoList(String(e)); },
    );
    return () => { current = false; };
  }, [settings.blocked, waiting, attempt]);

  // Never while waiting: the page then shows the request that was sent.
  useEffect(() => {
    let current = true;
    setFresh(null);
    setProblem(null);
    if (waiting || !goal.trim()) return;
    const wait = setTimeout(() => {
      previewPlan(goal, window, address, model).then(
        (p) => { if (current) setFresh(p); },
        (e) => { if (current) setProblem(String(e)); },
      );
    }, 250);
    return () => { current = false; clearTimeout(wait); };
  }, [goal, window, address, model, waiting, attempt]);

  if (!draft) return null;
  const { sent } = draft;
  const listed = apps.find((a) => a.window === window);
  const app = waiting && sent ? sent.app : listed ?? draft.app;
  const preview = waiting && sent ? sent.preview : fresh;
  const unadded = !waiting && !!draft.question && !!draft.answer?.trim();

  function retry() {
    setAttempt((n) => n + 1);
    document.getElementById("draft-window")?.focus();
  }

  return (
    <>
      <header>
        <h1 className="grow">Plan a task</h1>
        {/* One button, so it keeps the focus when waiting ends. */}
        <button className="btn" onClick={() => { if (waiting) store.stopWaiting(); else { store.cancelDraft(); close(); } }}>
          {waiting ? "Stop waiting" : "Cancel"}
        </button>
      </header>
      <div className="page">
        {draft.question && (
          <section className="callout">
            <div>
              <div role="status"><h2>{sent?.model ?? model} asks</h2><p>{draft.question}</p></div>
              <form className="field" onSubmit={(e) => {
                e.preventDefault();
                store.addAnswer();
                document.getElementById("draft-goal")?.focus();
              }}>
                <label htmlFor="draft-answer">Your answer</label>
                <div className="row">
                  <input id="draft-answer" className="grow" autoComplete="off" aria-describedby="answer-note"
                    value={draft.answer ?? ""} onChange={(e) => store.setAnswer(e.target.value)} />
                  <button className="btn" disabled={!unadded || !goal.trim()}>Add to task</button>
                </div>
                <p id="answer-note" className="meta">This adds your answer to the task below, not the question, so answer in full words. Nothing is sent yet.</p>
              </form>
            </div>
          </section>
        )}
        {draft.stopped && sent && (
          <section className="callout quiet" role="status">
            <div><h2>You stopped waiting</h2><p>{alreadySent(sent)} Tandem will ignore the answer.</p></div>
          </section>
        )}
        {draft.error && <p className="error-text" role="alert">{draft.error}</p>}
        <div className="field">
          <label htmlFor="draft-goal">Your task</label>
          <textarea id="draft-goal" rows={3} value={goal} disabled={waiting} onChange={(e) => store.setDraftGoal(e.target.value)} />
        </div>
        <div className="field">
          <label htmlFor="draft-window">{waiting ? "Window the model was shown" : "Window the model may see"}</label>
          <select id="draft-window" value={app?.window ?? ""} disabled={waiting}
            aria-invalid={problem !== null && app !== null} aria-describedby={problem ? "draft-problem window-note" : "window-note"}
            onChange={(e) => store.setDraftApp(apps.find((a) => a.window === Number(e.target.value)) ?? null)}>
            <option value="">No window, plan from the task alone</option>
            {app && !apps.some((a) => a.window === app.window) && <option value={app.window}>{windowName(app.title, app.process)}</option>}
            {apps.map((a) => <option key={a.window} value={a.window}>{windowName(a.title, a.process)}</option>)}
          </select>
          {noList && !waiting && (
            <p className="error-text" role="alert">
              Tandem couldn't list your open windows. {noList}
              {!problem && <> <button className="link-text" onClick={retry}>Try again</button></>}
            </p>
          )}
          <p id="window-note" className="meta">Pick the app this task starts in. The model gets the names and text in it, never a picture or a password.</p>
        </div>
        <section className="send">
          {/* Only this short part is read aloud, not the whole request. */}
          <div role="status">
            {preview ? (
              <>
                <h2>{heading(preview, waiting)}</h2>
                <p>{app ? `Your task and ${preview.items} items from “${app.title}”.` : "Only your task."}
                  {!waiting && !preview.local && app && " Check it for anything private first."}</p>
              </>
            ) : problem ? (
              <div id="draft-problem">
                <h2>Tandem couldn't prepare the request</h2>
                <p className="error-text">{problem}</p>
                <p className="meta">Nothing was sent. Try again{app && ", or pick another window"}.</p>
              </div>
            ) : <p className="meta">{goal.trim() ? "Reading what the model would see" : "Describe a task first."}</p>}
          </div>
          {!preview && problem && <button className="btn" onClick={retry}>Try again</button>}
          {preview && (
            <>
              <details open={app !== null && !preview.local}>
                <summary>See the exact text</summary>
                <pre tabIndex={0} aria-label="Text for the model">{preview.message}</pre>
              </details>
              <details>
                <summary>See Tandem's instructions to the model</summary>
                <pre tabIndex={0} aria-label="Instructions for the model">{preview.instructions}</pre>
              </details>
            </>
          )}
        </section>
        <div className="actions">
          {waiting
            ? <p className="row" role="status"><span className="pulse" />Waiting for {sent?.model}. This can take a minute or two.</p>
            : <button className="btn primary" disabled={!preview || unadded} onClick={() => preview && store.sendDraft(preview, app)}>
                {preview && !preview.local ? `Send to ${preview.host}` : "Make a plan"}
              </button>}
          {unadded && <p className="meta">Add your answer to the task first, or clear it.</p>}
        </div>
      </div>
    </>
  );
}

function heading({ local, host }: Preview, sent: boolean): string {
  if (sent) return local ? "Sent to the model on this computer" : `Sent to ${host}`;
  return local ? "This stays on your computer" : `This will be sent to ${host}`;
}

function alreadySent({ app, preview }: Sent): string {
  const what = app ? `Your task and the text from “${app.title}” had` : "Your task had";
  return `${what} already been sent to ${preview.local ? "the model on this computer" : preview.host}.`;
}
