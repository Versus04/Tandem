// The only file that talks to Tauri. In a plain browser (npm run dev) the app still works,
// without the real window list.
import { invoke, isTauri } from "@tauri-apps/api/core";
import { emit, listen } from "@tauri-apps/api/event";
import type { Mode, PlannedStep, Run } from "./engine";

export const inApp = isTauri();

export interface OpenApp { window: number; title: string; process: string; blocked: boolean }
export interface Row { role: string; name: string; value: string | null; password: boolean }

export const openApps = () => invoke<OpenApp[]>("open_apps");
export const readWindow = (window: number) => invoke<Row[]>("read_window", { window });

export interface Service { host: string; local: boolean; has_key: boolean }
/** Exactly what a plan request holds. `makePlan` sends the one with this id. */
export interface Preview { id: number; host: string; local: boolean; items: number; instructions: string; message: string }
export type PlanAnswer = { steps: PlannedStep[] } | { question: string };

export const service = (address: string) => invoke<Service>("service", { address });
export const saveKey = (address: string, key: string) => invoke<void>("save_key", { address, key });
export const listModels = (address: string) => invoke<string[]>("list_models", { address });
export const previewPlan = (goal: string, window: number | null, address: string, model: string) =>
  invoke<Preview>("preview_plan", { goal, window, address, model });
export const makePlan = (id: number) => invoke<PlanAnswer>("make_plan", { id });

/** What would happen to the Downloads folder. `moveDownloads` does exactly this, once. */
export interface Sorting {
  id: number;
  path: string;
  groups: { folder: string; new: boolean; files: { name: string; renamed: string | null }[] }[];
  left: { name: string; reason: string }[];
  last: CanUndo | null;
}
/** A run with files that can still go back. */
export interface CanUndo { id: number; files: number }
/** `failed` is false when Tandem chose to leave the file alone. */
export interface Problem { name: string; failed: boolean; reason: string }
export interface Moved { moved: number; problems: Problem[]; undo: number | null }
export interface Undone { back: number; problems: Problem[]; again: CanUndo | null }

export const readDownloads = () => invoke<Sorting>("read_downloads");
export const moveDownloads = (id: number) => invoke<Moved>("move_downloads", { id });
export const undoDownloads = (id: number) => invoke<Undone>("undo_downloads", { id });

/** Whether the desktop is blurred behind the windows. */
export const hasGlass = () => (inApp ? invoke<boolean>("glass") : Promise.resolve(false));

/** Keys that open the quick bar, or null when other apps own them all. */
export const barShortcut = () => (inApp ? invoke<string | null>("bar_shortcut") : Promise.resolve(null));
const call = (name: string, args?: Record<string, unknown>) => {
  if (inApp) invoke(name, args).catch(console.error);
};
export const showMain = () => call("show_main");
export const showBar = () => call("show_bar");
export const hideBar = () => call("hide_bar");
export const resizeBar = (height: number) => call("resize_bar", { height });

/** The main window owns the run. The quick bar sends requests and shows what comes back. */
export type ToMain =
  | { type: "hello" }
  | { type: "start"; goal: string; mode: Mode }
  | { type: "pause" | "stop" | "confirm" | "deny" | "stepDone" };
export interface ToBar { run: Run | null; mode: Mode; error: string | null }

interface Messages { "to-main": ToMain; "to-bar": ToBar }

const channel = inApp ? null : new BroadcastChannel("tandem");

export function send<K extends keyof Messages>(name: K, message: Messages[K]) {
  if (channel) channel.postMessage({ name, message });
  else emit(name, message).catch(console.error);
}

export function receive<K extends keyof Messages>(name: K, handle: (message: Messages[K]) => void): () => void {
  if (channel) {
    const on = (e: MessageEvent) => e.data.name === name && handle(e.data.message);
    channel.addEventListener("message", on);
    return () => channel.removeEventListener("message", on);
  }
  const stop = listen<Messages[K]>(name, (e) => handle(e.payload));
  return () => void stop.then((f) => f());
}
