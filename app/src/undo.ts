import { useSyncExternalStore } from "react";

/** How long a person can take a deletion back. Hover and focus stop the clock. */
export const UNDO_MS = 10_000;

export interface Notice {
  id: number;
  text: string;
  /** Missing once the deletion was taken back. */
  undo?: () => void;
}
type Hold = "hover" | "focus";

let notice: Notice | null = null;
let shown = 0;
let left = 0;
let since = 0;
let timer: ReturnType<typeof setTimeout> | undefined;
const holds = new Set<Hold>();
const listeners = new Set<() => void>();

function show(next: Omit<Notice, "id"> | null) {
  clearTimeout(timer);
  notice = next && { ...next, id: ++shown };
  left = UNDO_MS;
  if (notice && !holds.size) count();
  listeners.forEach((l) => l());
}

function count() {
  since = Date.now();
  timer = setTimeout(() => show(null), left);
}

export const getNotice = () => notice;
const subscribe = (l: () => void) => (listeners.add(l), () => void listeners.delete(l));
export const useNotice = () => useSyncExternalStore(subscribe, getNotice);

/** Only the latest deletion can be undone, so this replaces an earlier offer. */
export function offerUndo(text: string, restored: string, restore: () => void) {
  show({
    text,
    undo: () => {
      restore();
      // The focused button goes away with the offer, and browsers may not report that.
      holds.delete("focus");
      show({ text: restored });
    },
  });
}

export function hold(why: Hold, on: boolean) {
  const held = holds.size > 0;
  if (on) holds.add(why);
  else holds.delete(why);
  if (!notice || held === holds.size > 0) return;
  if (held) return count();
  clearTimeout(timer);
  left -= Date.now() - since;
}

/**
 * Puts deleted items back where they were in `before`. New items are always added at the front,
 * so an item goes just before the next one that is still there, or else at the end.
 */
export function putBack<T extends { id: string }>(now: T[], before: T[], deleted: T[]): T[] {
  const list = [...now];
  const place = (id: string) => list.findIndex((x) => x.id === id);
  for (const item of [...deleted].reverse()) {
    if (place(item.id) >= 0) continue;
    const next = before.slice(before.indexOf(item) + 1).find((x) => place(x.id) >= 0);
    list.splice(next ? place(next.id) : list.length, 0, item);
  }
  return list;
}
