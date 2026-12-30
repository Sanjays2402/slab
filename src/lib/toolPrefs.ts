// Which tools someone has starred, and which they used last. Kept in
// localStorage on this computer only.
import { writable } from "svelte/store";

export const RECENT_LIMIT = 6;
const FAVORITES_KEY = "slab.tools.favorites.v1";
const RECENT_KEY = "slab.tools.recent.v1";

/** Add the tool at the end, or take it out if it is already there. */
export function toggled(list: readonly string[], id: string): string[] {
  return list.includes(id) ? list.filter((x) => x !== id) : [...list, id];
}

/** Newest first, no repeats, never longer than the limit. */
export function used(list: readonly string[], id: string): string[] {
  return [id, ...list.filter((x) => x !== id)].slice(0, RECENT_LIMIT);
}

/** Saved values can be stale or damaged: keep only known tools, once each. */
export function readList(raw: string | null, known: ReadonlySet<string>): string[] {
  try {
    const saved: unknown = JSON.parse(raw ?? "[]");
    if (!Array.isArray(saved)) return [];
    return [...new Set(saved)].filter((x): x is string => typeof x === "string" && known.has(x));
  } catch {
    return [];
  }
}

function saved(key: string) {
  const store = writable<string[]>([]);
  return {
    subscribe: store.subscribe,
    load(known: ReadonlySet<string>) {
      try { store.set(readList(localStorage.getItem(key), known)); } catch { /* start empty */ }
    },
    change(next: (list: string[]) => string[]) {
      store.update((list) => {
        const out = next(list);
        try { localStorage.setItem(key, JSON.stringify(out)); } catch { /* keep it for this session */ }
        return out;
      });
    },
  };
}

export const favorites = saved(FAVORITES_KEY);
export const recentTools = saved(RECENT_KEY);

export const toggleFavorite = (id: string) => favorites.change((list) => toggled(list, id));
export const noteUsed = (id: string) => recentTools.change((list) => used(list, id));
