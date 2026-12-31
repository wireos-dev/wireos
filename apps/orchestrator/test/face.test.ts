// What the faces of a card show for its size.

import { expect, test } from "bun:test";
import { CARDS, type Section, cardOf } from "../src/cards.ts";
import { GAP, rowsThatFit, sectionHeight } from "../src/face.ts";

/** A section with `count` rows. */
function section(count: number): Section {
  const items = Array.from({ length: count }, (_, index) => ({
    title: `Row ${index}`,
    detail: "",
  }));
  return { title: "Section", items };
}

test("every card has fake content of the same shape", () => {
  expect(CARDS.map((card) => card.id)).toEqual([
    "research",
    "calendar",
    "email",
    "travel",
    "notes",
  ]);
  const colors = new Set(CARDS.map((card) => card.colors[0]));
  expect(colors.size).toBe(CARDS.length);
  for (const card of CARDS) {
    expect(cardOf(card.id)).toBe(card);
    expect(card.sections.length).toBe(2);
    expect(card.sections.every(({ items }) => items.length >= 2)).toBe(true);
    // The two lines of a minimized card are short.
    expect(card.summary.every((line) => line.length <= 17)).toBe(true);
    // Nothing that could pass for an address.
    expect(JSON.stringify(card)).not.toMatch(/@|https?:/);
  }
  expect(() => cardOf("none")).toThrow();
});

test("a card shows all the rows of its sections if they fit", () => {
  const sections = [section(4), section(3)];
  const all = sectionHeight(4) + sectionHeight(3) + GAP;
  expect(rowsThatFit(sections, all)).toEqual([4, 3]);
  expect(rowsThatFit(sections, 10_000)).toEqual([4, 3]);
});

test("rows that do not fit are left out of the section that shows the most", () => {
  const sections = [section(4), section(3)];
  const all = sectionHeight(4) + sectionHeight(3) + GAP;
  expect(rowsThatFit(sections, all - 1)).toEqual([3, 3]);
  // Of two that show as many, the later one loses a row first.
  expect(rowsThatFit(sections, 2 * sectionHeight(3) + GAP - 1)).toEqual([3, 2]);
  expect(rowsThatFit(sections, 2 * sectionHeight(1) + GAP)).toEqual([1, 1]);
  // What is shown fits.
  for (let height = 0; height < all; height += 7) {
    const rows = rowsThatFit(sections, height).filter((count) => count > 0);
    const needed =
      rows.reduce((sum, count) => sum + sectionHeight(count), 0) +
      Math.max(rows.length - 1, 0) * GAP;
    expect(needed).toBeLessThanOrEqual(height);
  }
});

test("a section without room for a row is not shown", () => {
  const sections = [section(2), section(2)];
  expect(rowsThatFit(sections, sectionHeight(1) + 5)).toEqual([1, 0]);
  expect(rowsThatFit(sections, sectionHeight(1) - 1)).toEqual([0, 0]);
  expect(rowsThatFit([], 100)).toEqual([]);
});
