import { History, House, Play, Plus, Settings2, Zap } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { getState, subscribe, useStore } from "./store";
import * as store from "./store";
import { receive, send, showMain } from "./bridge";
import { isOver, isWaiting } from "./engine";
import { Mark, onDoubleEscape } from "./parts";
import { UndoNotice } from "./UndoNotice";
import { Home } from "./pages/Home";
import { Task } from "./pages/Task";
import { HistoryPage } from "./pages/HistoryPage";
import { Skills } from "./pages/Skills";
import { Apps } from "./pages/Apps";
import { SettingsPage } from "./pages/SettingsPage";

export type Page = "home" | "task" | "history" | "skills" | "apps" | "settings";

type Item = [Page, string, typeof House];
const HOME: Item = ["home", "Home", House];
/** Shown only while there is one. Finished tasks are in History. */
const TASK: Item = ["task", "Current task", Play];
const PLACES: Item[] = [["skills", "Routines", Zap], ["history", "History", History]];
const SETTINGS: Item = ["settings", "Settings", Settings2];

/** The quick bar asks, this window acts and reports back. It is too small to review a
 * request, so a draft opens here. */
function useBar(openDraft: () => void) {
  useEffect(() => {
    const report = () => {
      const { run, settings, error } = getState();
      send("to-bar", { run, mode: settings.mode, error });
    };
    const stops = [
      subscribe(report),
      receive("to-main", (m) => {
        if (m.type === "hello") report();
        else if (m.type === "start") {
          if (store.startTask(m.goal, m.mode) && (getState().draft || getState().organize)) openDraft();
        }
        else store[m.type]();
      }),
    ];
    report();
    return () => stops.forEach((s) => s());
  }, []);
}

export function App() {
  const { run, draft, organize } = useStore();
  const [page, setPage] = useState<Page>("home");
  const [opened, setOpened] = useState<string | null>(null);
  const main = useRef<HTMLElement>(null);
  useBar(openDraft);

  function openDraft() {
    setPage("task");
    if (!document.hasFocus()) showMain();
  }

  function go(next: Page, runId: string | null = null) {
    setOpened(runId);
    setPage(next);
  }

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

  const drafting = draft !== null;
  useEffect(() => {
    if (drafting) openDraft();
  }, [drafting]);

  // When the focused control is gone, carry on from the heading of what replaced it.
  useEffect(() => {
    const heading = main.current?.querySelector("h1");
    if (!heading || document.activeElement !== document.body) return;
    heading.tabIndex = -1;
    heading.focus();
  }, [page, drafting, draft?.waiting]);

  function newTask() {
    setPage("home");
    requestAnimationFrame(() => document.getElementById("goal")?.focus());
  }

  const live = (run && !isOver(run)) || draft?.waiting || organize?.step === "moving" || organize?.step === "undoing";
  const item = ([id, label, Icon]: Item) => (
    <button key={id} aria-label={label} title={label} onClick={() => go(id)}
      aria-current={page === id || (id === "settings" && page === "apps") ? "page" : undefined}>
      <Icon size={16} aria-hidden="true" />
      <span>{label}</span>
      {id === "task" && live && <i className="pulse" />}
    </button>
  );
  return (
    <div className="shell">
      <aside>
        <div className="brand"><Mark size={22} /><span>Tandem</span>
          <small title="Only Organize my downloads folder changes files, after you approve the list. Samples are simulated, and your own tasks get a plan.">Preview</small></div>
        <button className="btn new" aria-label="New task" title="New task (Ctrl K)" onClick={newTask}>
          <Plus size={16} aria-hidden="true" /><span>New task</span><kbd>Ctrl K</kbd>
        </button>
        <nav aria-label="Main">
          {[HOME, ...(live || draft || organize || page === "task" ? [TASK] : []), ...PLACES, SETTINGS].map(item)}
        </nav>
      </aside>
      {/* The key gives each page its own scroll position. */}
      <main key={page} ref={main}>
        {page === "home" && <Home go={go} />}
        {page === "task" && <Task go={go} />}
        {page === "history" && <HistoryPage go={go} opened={opened} />}
        {page === "skills" && <Skills go={go} />}
        {page === "apps" && <Apps back={() => go("settings")} />}
        {page === "settings" && <SettingsPage go={go} />}
      </main>
      <UndoNotice />
    </div>
  );
}
