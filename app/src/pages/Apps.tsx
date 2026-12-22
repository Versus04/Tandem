import { LockKeyhole, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { inApp, openApps, readWindow, type OpenApp, type Row } from "../bridge";
import { appName } from "../names";
import { Empty } from "../parts";
import { setSettings, useStore } from "../store";

/** Real data: this page uses the phase 0 screen reader. It only reads. */
export function Apps() {
  const { settings } = useStore();
  const [apps, setApps] = useState<OpenApp[]>([]);
  const [picked, setPicked] = useState<OpenApp | null>(null);
  const [rows, setRows] = useState<Row[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  const refresh = useCallback(() => {
    if (inApp) openApps().then(setApps, (e) => setProblem(String(e)));
  }, []);
  useEffect(refresh, [refresh]);

  const userBlocked = (a: OpenApp) => settings.blocked.includes(a.process.toLowerCase());

  function look(app: OpenApp) {
    setPicked(app);
    setRows(null);
    setProblem(null);
    readWindow(app.window).then(setRows, (e) => setProblem(String(e)));
  }
  function toggle(app: OpenApp) {
    const name = app.process.toLowerCase();
    const blocked = userBlocked(app);
    setSettings({ blocked: blocked ? settings.blocked.filter((b) => b !== name) : [...settings.blocked, name] });
    if (!blocked && picked?.process === app.process) {
      setPicked(null);
      setRows(null);
    }
  }

  return (
    <>
      <header>
        <h1 className="grow">Apps</h1>
        <button className="btn" onClick={refresh} disabled={!inApp}><RefreshCw size={14} aria-hidden="true" />Refresh</button>
      </header>
      <div className="page wide">
        <p className="lead">Choose what Tandem may work in, and see exactly what it reads. Nothing you look at here leaves this computer.</p>
        {!inApp && <Empty title="Open the desktop app to see your windows">This page needs the Tandem app. A browser can't list other windows.</Empty>}
        {inApp && (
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
              {problem ? <p className="error-text" role="alert">{problem}</p>
                : !picked ? <Empty title="Pick a window">Tandem reads names and text from an app, like a screen reader does. It never reads password fields.</Empty>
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
