import { createSignal, untrack, type Accessor } from "solid-js";
import type { Game } from "../api/tauri";

export interface Section {
  label: string;
  index: number;
  games: Accessor<Game[]>;
}

type Entry = { section: Section; set: (games: Game[]) => void };

/// Groups the loaded games into consecutive labelled sections. A section keeps
/// its object identity while its position and label stay, and only its `games`
/// signal changes: a keyed `<For>` over the sections then leaves every mounted
/// card alone when a page is appended, instead of disposing and rebuilding all
/// of them (#24).
export function createSectionGrouper() {
  let cache = new Map<string, Entry>();
  return (games: Game[], groupKey: (g: Game) => string): Section[] => {
    const groups: { label: string; games: Game[] }[] = [];
    for (const g of games) {
      const label = groupKey(g);
      const last = groups[groups.length - 1];
      if (last && last.label === label) {
        last.games.push(g);
      } else {
        groups.push({ label, games: [g] });
      }
    }
    const next = new Map<string, Entry>();
    const sections = groups.map((group, index) => {
      const key = `${index}\u0000${group.label}`;
      let entry = cache.get(key);
      if (!entry) {
        const [get, set] = createSignal<Game[]>(group.games);
        entry = { section: { label: group.label, index, games: get }, set: (v) => set(() => v) };
      } else {
        const current = untrack(entry.section.games);
        if (current.length !== group.games.length || current.some((g, i) => g !== group.games[i])) {
          entry.set(group.games);
        }
      }
      next.set(key, entry);
      return entry.section;
    });
    cache = next;
    return sections;
  };
}

/// A refetched list reusing the previous object for every row whose fields did
/// not change, so a library refresh rebuilds only the cards that differ.
export function reuseUnchanged(prev: Game[], next: Game[]): Game[] {
  const byId = new Map<number | null, Game>();
  for (const g of prev) {
    byId.set(g.id, g);
  }
  return next.map((g) => {
    const old = byId.get(g.id);
    if (!old) {
      return g;
    }
    const keys = Object.keys(g) as (keyof Game)[];
    const same = keys.length === Object.keys(old).length && keys.every((k) => old[k] === g[k]);
    return same ? old : g;
  });
}
