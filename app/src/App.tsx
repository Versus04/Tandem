import { AppWindow, History, House, Play, Plus, Settings2, Sparkles } from "lucide-react";
import { useEffect, useState } from "react";
import { getState, subscribe, useStore } from "./store";
import * as store from "./store";
import { receive, send, showMain } from "./bridge";
import { isOver, isWaiting } from "./engine";
import { Mark, onDoubleEscape } from "./parts";
import { Home } from "./pages/Home";
import { Task } from "./pages/Task";
import { HistoryPage } from "./pages/HistoryPage";
import { Skills } from "./pages/Skills";
import { Apps } from "./pages/Apps";
import { SettingsPage } from "./pages/SettingsPage";

export type Page = "home" | "task" | "history" | "skills" | "apps" | "settings";

const NAV: [Page, string, typeof House][] = [
  ["home", "Home", House],
  ["task", "Current task", Play],
  ["history", "Task history", History],
  ["skills", "Skills", Sparkles],
  ["apps", "Apps", AppWindow],
  ["settings", "Settings", Settings2],
];

/** The quick bar asks, this window acts and reports back. */
function useBar() {
  useEffect(() => {
    const report = () => {
      const { run, settings, error } = getState();
      send("to-bar", { run, mode: settings.mode, error });
    };
    const stops = [
      subscribe(report),
      receive("to-main", (m) => {
        if (m.type === "hello") report();
        else if (m.type === "start") store.startTask(m.goal, m.mode);
        else store[m.type]();
      }),
    ];
    report();
    return () => stops.forEach((s) => s());
  }, []);
}

export function App() {
  const { run, skills } = useStore();
  const [page, setPage] = useState<Page>("home");
  useBar();

  useEffect(() => {
    const escape = onDoubleEscape();
    const keys = (e: KeyboardEvent) => {
      escape(e);
      if (e.ctrlKey && e.key.toLowerCase() === "k") {
        e.preventDefault();
        newTask();
      }
    };
    addEventListener("keydown", keys);
    return () => removeEventListener("keydown", keys);
  }, []);

  // Someone has to answer, so bring the question to them.
  const asking = run ? isWaiting(run) : false;
  useEffect(() => {
    if (!asking) return;
    setPage("task");
    if (document.hidden) showMain();
  }, [asking]);

  function newTask() {
    setPage("home");
    requestAnimationFrame(() => document.getElementById("goal")?.focus());
  }

  const live = run && !isOver(run);
  return (
    <div className="shell">
      <aside>
        <div className="brand"><Mark /><span>Tandem</span></div>
        <button className="btn primary new" onClick={newTask}>
          <Plus size={16} aria-hidden="true" /><span>New task</span><kbd>Ctrl K</kbd>
        </button>
        <nav aria-label="Main">
          {NAV.map(([id, label, Icon]) => (
            <button key={id} aria-label={label} title={label} aria-current={page === id ? "page" : undefined}
              onClick={() => setPage(id)}>
              <Icon size={16} aria-hidden="true" />
              <span>{label}</span>
              {id === "task" && live && <i className="pulse" />}
              {id === "skills" && skills.length > 0 && <b>{skills.length}</b>}
            </button>
          ))}
        </nav>
        <p className="preview" title="Tasks are simulated. Nothing on your computer is clicked or changed.">
          <strong>Preview</strong><span>Tasks are simulated. Nothing on your computer is clicked or changed.</span>
        </p>
      </aside>
      <main>
        {page === "home" && <Home go={setPage} />}
        {page === "task" && <Task go={setPage} />}
        {page === "history" && <HistoryPage />}
        {page === "skills" && <Skills go={setPage} />}
        {page === "apps" && <Apps />}
        {page === "settings" && <SettingsPage />}
      </main>
    </div>
  );
}
