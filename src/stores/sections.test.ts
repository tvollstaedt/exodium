import { describe, expect, it } from "vitest";
import { createRoot } from "solid-js";
import type { Game } from "../api/tauri";
import { createSectionGrouper, reuseUnchanged } from "./sections";

const game = (id: number, title: string, extra: Partial<Game> = {}) => ({ id, title, favorited: false, ...extra }) as unknown as Game;
const letter = (g: Game) => g.title[0].toUpperCase();

describe("createSectionGrouper", () => {
  it("keeps section objects and their game arrays' items when a page is appended", () => {
    createRoot((dispose) => {
      const group = createSectionGrouper();
      const a1 = game(1, "Alpha"), a2 = game(2, "Apex"), b1 = game(3, "Beta");
      const first = group([a1, a2], letter);
      const sectionA = first[0];

      const second = group([a1, a2, b1], letter);
      expect(second[0]).toBe(sectionA);
      expect(second[0].games()).toEqual([a1, a2]);
      expect(second).toHaveLength(2);

      // The last section grows: same object, new contents, old items shared.
      const a3 = game(4, "Argon");
      const third = group([a1, a2, a3, b1], letter);
      expect(third[0]).toBe(sectionA);
      expect(third[0].games()).toEqual([a1, a2, a3]);
      expect(third[0].games()[0]).toBe(a1);
      dispose();
    });
  });

  it("builds new sections when the labels change", () => {
    createRoot((dispose) => {
      const group = createSectionGrouper();
      const g = [game(1, "Alpha"), game(2, "Beta")];
      const byLetter = group(g, letter);
      const byNothing = group(g, () => "");
      expect(byNothing).toHaveLength(1);
      expect(byNothing[0]).not.toBe(byLetter[0]);
      dispose();
    });
  });
});

describe("reuseUnchanged", () => {
  it("returns the old object for an identical row and the new one for a changed row", () => {
    const old1 = game(1, "Alpha"), old2 = game(2, "Beta");
    const next = reuseUnchanged([old1, old2], [game(1, "Alpha"), game(2, "Beta", { favorited: true }), game(3, "New")]);
    expect(next[0]).toBe(old1);
    expect(next[1]).not.toBe(old2);
    expect(next[1].favorited).toBe(true);
    expect(next[2].id).toBe(3);
  });
});
