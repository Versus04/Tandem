// "Organize my downloads folder": read, show, move after a click, undo.
import { moveDownloads, readDownloads, undoDownloads, type CanUndo, type Moved, type Problem, type Sorting, type Undone } from "./bridge";
import { findSample } from "./samples";

/** In the app this sample is replaced by the real thing. */
export const isOrganize = (goal: string) => findSample(goal)?.goal === "Organize my downloads folder";

export type Organize =
  | { step: "reading" }
  | { step: "unread"; error: string }
  | { step: "shown"; list: Sorting; error?: string }
  | { step: "moving"; count: number }
  | { step: "moved"; count: number; result: Moved; error?: string }
  | { step: "undoing"; count: number }
  | { step: "undone"; result: Undone; error?: string };

/** `get` and `set` reach the state in the store. */
export function organizer(get: () => Organize | null, set: (now: Organize | null) => void) {
  return {
    async read() {
      const reading: Organize = { step: "reading" };
      set(reading);
      let next: Organize;
      try {
        next = { step: "shown", list: await readDownloads() };
      } catch (e) {
        next = { step: "unread", error: String(e) };
      }
      // Another task, or a second reading, may have taken over.
      if (get() === reading) set(next);
    },
    /** Moves what the page shows. */
    async move() {
      const before = get();
      if (before?.step !== "shown") return;
      const { list } = before;
      const count = countFiles(list);
      if (!count) return;
      set({ step: "moving", count });
      try {
        set({ step: "moved", count, result: await moveDownloads(list.id) });
      } catch (e) {
        set({ ...before, error: String(e) });
      }
    },
    /** Undoes the run on screen, or the earlier one that the list mentions. */
    async undo() {
      const before = get();
      const target = undoable(before);
      if (!before || !target) return;
      set({ step: "undoing", count: target.files });
      try {
        set({ step: "undone", result: await undoDownloads(target.id) });
      } catch (e) {
        set({ ...before, error: String(e) } as Organize);
      }
    },
    close() {
      const step = get()?.step;
      if (step !== "moving" && step !== "undoing") set(null);
    },
  };
}

export function undoable(now: Organize | null): CanUndo | null {
  if (now?.step === "shown") return now.list.last;
  if (now?.step === "moved" && now.result.undo !== null) return { id: now.result.undo, files: now.result.moved };
  if (now?.step === "undone") return now.result.again;
  return null;
}

export const countFiles = (list: Sorting) => list.groups.reduce((sum, g) => sum + g.files.length, 0);

export const files = (n: number) => `${n} ${n === 1 ? "file" : "files"}`;

/** One line for the top of the page. Also what a screen reader hears. */
export function headline(now: Organize): string {
  switch (now.step) {
    case "reading": return "Reading your Downloads folder";
    case "unread": return "Tandem couldn't read the folder";
    case "shown": {
      const count = countFiles(now.list);
      return count ? `${files(count)} can be sorted into folders` : "Nothing to organize";
    }
    case "moving": return `Moving ${files(now.count)}`;
    case "moved": return outcome("Moved", now.result.moved, now.count);
    case "undoing": return `Putting ${files(now.count)} back`;
    case "undone": return outcome("Put back", now.result.back, now.result.back + now.result.problems.length);
  }
}

/** Says "all" only when it is true. */
function outcome(did: string, done: number, of: number): string {
  if (done === of) return `${did} ${files(done)}`;
  return done ? `${did} ${done} of ${files(of)}` : did === "Moved" ? "No files were moved" : "No files were put back";
}

export function problemLine(problems: Problem[]): string {
  const failed = problems.filter((p) => p.failed).length;
  const skipped = problems.length - failed;
  return [skipped && `${files(skipped)} skipped`, failed && `${files(failed)} failed`].filter(Boolean).join(", ");
}

/** Files with the same reason together, biggest group first. */
export function byReason(items: { name: string; reason: string }[]): { reason: string; names: string[] }[] {
  const groups = new Map<string, string[]>();
  for (const { name, reason } of items) groups.set(reason, [...(groups.get(reason) ?? []), name]);
  return [...groups].map(([reason, names]) => ({ reason, names })).sort((a, b) => b.names.length - a.names.length);
}

/** Some invisible characters can reorder a name, so "gpj.exe" can look like "exe.jpg". */
export const plainName = (name: string) =>
  name.replace(/[\p{Cc}\u061c\u200e\u200f\u202a-\u202e\u2066-\u2069]/gu, "\ufffd");
