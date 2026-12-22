import { ArrowLeft, LockKeyhole, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { inApp, openApps, readWindow, type OpenApp, type Row } from "../bridge";
import { appName } from "../names";
import { Empty } from "../parts";
import { setSettings, useStore } from "../store";

/** The window the person picked. Its rows are missing until they arrive. */
interface Reading { app: OpenApp; rows?: Row[]; problem?: string }

/** Real data: this page uses the phase 0 screen reader. It only reads. */
export function Apps({ back }: { back: () => void }) {
  const { settings } = useStore();
  const [apps, setApps] = useState<OpenApp[] | null>(null);
  const [busy, setBusy] = useState(inApp);
  const [failed, setFailed] = useState<string | null>(null);
  const [reading, setReading] = useState<Reading | null>(null);

  const refresh = useCallback(() => {
    if (!inApp) return;
    setBusy(true);
    openApps().then((found) => {
      setApps(found);
      setFailed(null);
      setReading((now) => (now?.problem ? null : now));
    }, (e) => setFailed(String(e))).finally(() => setBusy(false));
  }, []);
  useEffect(refresh, [refresh]);

  const userBlocked = (a: OpenApp) => settings.blocked.includes(a.process.toLowerCase());

  function look(app: OpenApp) {
    const asked: Reading = { app };
    // An answer for a window picked earlier is no longer wanted.
    const answer = (a: Partial<Reading>) => setReading((now) => (now === asked ? { ...asked, ...a } : now));
    setReading(asked);
    readWindow(app.window).then((rows) => answer({ rows }), (e) => answer({ problem: String(e) }));
  }
  function toggle(app: OpenApp) {
    const name = app.process.toLowerCase();
    const blocked = userBlocked(app);
    setSettings({ blocked: blocked ? settings.blocked.filter((b) => b !== name) : [...settings.blocked, name] });
    if (!blocked && picked?.process === app.process) setReading(null);
  }

  const picked = reading?.app;
  const rows = reading?.rows;
  // Windows can give the number of a closed window to a new one, so compare the app too.
  const closed = picked && apps && !apps.some((a) => a.window === picked.window && a.process === picked.process);

  return (
    <>
      <header>
        <button className="btn icon" aria-label="Back to Settings" title="Back to Settings" onClick={back}><ArrowLeft size={16} aria-hidden="true" /></button>
        <h1 className="grow">Apps</h1>
        <span className="meta" role="status">
          {busy ? "Looking for open windows" : apps && !failed && (
            <>{apps.length === 1 ? "1 open window" : `${apps.length} open windows`}{closed && <span className="sr-only">. The window you picked is closed.</span>}</>
          )}
        </span>
        <button className="btn refresh" onClick={() => busy || refresh()} disabled={!inApp} aria-disabled={busy || undefined}><RefreshCw size={14} aria-hidden="true" />Refresh</button>
      </header>
      <div className="page wide">
        <p className="lead">Choose what Tandem may work in, and see exactly what it reads. Nothing you look at here leaves this computer.</p>
        {!inApp && <Empty title="Open the desktop app to see your windows">This page needs the Tandem app. A browser can't list other windows.</Empty>}
        {failed && <p className="error-text" role="alert">Tandem couldn't list your windows. Choose Refresh to try again. ({failed})</p>}
        {apps?.length === 0 && <Empty title="No open windows found">Open an app, then choose Refresh.</Empty>}
        {apps && apps.length > 0 && (
          <div className="skills">
            <ul className="list" aria-label="Open windows">
              {apps.map((a) => {
                const off = a.blocked || userBlocked(a);
                return (
                  <li key={a.window} className={picked?.window === a.window ? "app current" : "app"}>
                    <div className="grow">
                      <strong>{a.title}</strong>
                      <span className="meta" title={a.process || undefined}>{appName(a.process)}</span>
                    </div>
                    {a.blocked ? (
                      <span className="meta lock"><LockKeyhole size={12} aria-hidden="true" />Always blocked</span>
                    ) : (
                      <div className="row">
                        {!off && <button className="btn small" onClick={() => look(a)}>See what it reads</button>}
                        <button className="btn small" onClick={() => toggle(a)}>{off ? "Allow" : "Block"}</button>
                      </div>
                    )}
                  </li>
                );
              })}
            </ul>
            <section className="detail">
              {!picked ? <Empty title="Pick a window">Tandem reads names and text from an app, like a screen reader does. It never reads password fields.</Empty>
                : closed ? <Empty title="That window is closed">“{picked.title}” is no longer open. Pick another window.</Empty>
                : reading.problem ? <p className="error-text" role="alert">{reading.problem}</p>
                : !rows ? <p className="meta">Reading {picked.title}</p>
                : <>
                    <h2>{picked.title}</h2>
                    <p className="meta">{rows.length === 200 ? "First 200 items" : `${rows.length} items`} on screen</p>
                    <ul className="reads">
                      {rows.map((r, i) => (
                        <li key={i}><span className="meta">{r.role}</span><span>{r.name}{r.password ? <em> (password, not read)</em> : r.value && r.value !== r.name && <em> {r.value}</em>}</span></li>
                      ))}
                    </ul>
                  </>}
            </section>
          </div>
        )}
      </div>
    </>
  );
}
