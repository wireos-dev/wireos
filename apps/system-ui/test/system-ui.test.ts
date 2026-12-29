import { expect, test } from "bun:test";
import {
  CHECK,
  DOT,
  PANEL_BLUR,
  PANEL_MARGIN,
  PANEL_WIDTH,
  shortcutText,
} from "../src/system-ui.ts";
import { ANCHOR, Harness, TERMINAL } from "./harness.ts";

test("nothing is drawn until a menu opens, and nothing takes the keys", () => {
  const harness = new Harness();
  expect(harness.texts()).toEqual([]);
  expect(harness.bench.display.keyboardFocus).toBe(0);
  expect(harness.app.menu).toBeUndefined();
});

test("the panel says whose menu it is and shows its groups and marks", () => {
  const harness = new Harness();
  harness.open();
  expect(harness.texts()).toEqual([
    "Terminal",
    "Font Size",
    "Larger",
    "Smaller",
    "Default",
    "Theme",
    DOT,
    "Ghostty",
    "Dracula",
  ]);
  // Under the menu button, its right edge near the button's.
  const [x, y, width] = harness.bench.rectOf("Terminal");
  expect(y).toBeGreaterThan(ANCHOR.y + ANCHOR.height);
  expect(x).toBeGreaterThan(800 - PANEL_WIDTH - PANEL_MARGIN);
  expect(x + width).toBeLessThanOrEqual(800);
  // A check mark, out of a radio group.
  harness.system.emit({ kind: "closed" });
  harness.bench.sync();
  expect(harness.texts()).toEqual([]);
  harness.open([{ id: "wrap", label: "Wrap", checked: true, enabled: true }]);
  expect(harness.texts()).toEqual(["Terminal", CHECK, "Wrap"]);
  // While it is open, it has the keys.
  expect(harness.bench.display.keyboardFocus).not.toBe(0);
});

test("the panel is frosted glass over the app", () => {
  const harness = new Harness();
  harness.open();
  const blurs = harness.bench.draw().filter((one) => one.kind === "backdrop");
  expect(blurs.map((one) => one.sigma)).toEqual([PANEL_BLUR / 2]);
  expect(blurs[0]?.rect?.[2]).toBe(PANEL_WIDTH);
});

test("a tap on an item picks it and the menu goes at once", () => {
  const harness = new Harness();
  harness.open();
  harness.bench.tapText("Dracula");
  expect(harness.system.said).toEqual(["pick theme.dracula"]);
  expect(harness.texts()).toEqual([]);
  expect(harness.bench.display.keyboardFocus).toBe(0);
});

test("an item that cannot be picked and a heading pick nothing", () => {
  const harness = new Harness();
  harness.open();
  harness.bench.tapText("Default");
  harness.bench.tapText("Theme");
  harness.bench.tapText("Terminal");
  expect(harness.system.said).toEqual([]);
  expect(harness.texts()).toContain("Larger");
});

test("a tap outside the panel closes the menu", () => {
  const harness = new Harness();
  harness.open();
  harness.bench.tap(100, 400);
  expect(harness.system.said).toEqual(["dismiss"]);
  expect(harness.texts()).toEqual([]);
  // A tap with no system menu says nothing.
  harness.bench.tap(100, 400);
  expect(harness.system.said).toEqual(["dismiss"]);
});

test("the arrows move over what can be picked, Enter picks, Escape closes", () => {
  const harness = new Harness();
  harness.open();
  harness.press("ArrowDown");
  expect(harness.app.highlight).toBe("font.larger");
  harness.press("ArrowDown");
  harness.press("ArrowDown");
  // Default cannot be picked: it is passed over.
  expect(harness.app.highlight).toBe("theme.ghostty");
  harness.press("ArrowUp");
  expect(harness.app.highlight).toBe("font.smaller");
  harness.press("ArrowUp");
  harness.press("ArrowUp");
  expect(harness.app.highlight).toBe("theme.dracula");
  harness.press("Enter");
  expect(harness.system.said).toEqual(["pick theme.dracula"]);
  harness.open();
  expect(harness.app.highlight).toBeUndefined();
  harness.press("Enter");
  expect(harness.system.said.length).toBe(1);
  harness.press("Escape");
  expect(harness.system.said).toEqual(["pick theme.dracula", "dismiss"]);
});

test("a menu that changes while it is open is drawn anew", () => {
  const harness = new Harness();
  harness.open();
  harness.press("ArrowDown");
  const theme = TERMINAL[1];
  if (!theme || !("items" in theme)) {
    throw new Error("the second entry is a group");
  }
  const [ghostty, dracula] = theme.items;
  const changed = [
    {
      ...theme,
      items: [
        { ...ghostty!, checked: false },
        { ...dracula!, checked: true },
      ],
    },
  ];
  harness.system.emit({
    kind: "changed",
    entries: changed,
    anchor: ANCHOR,
    shortcutModifier: "control",
  });
  harness.bench.sync();
  expect(harness.texts()).toEqual([
    "Terminal",
    "Theme",
    "Ghostty",
    DOT,
    "Dracula",
  ]);
  // The highlighted item is gone, and so is the highlight.
  expect(harness.app.highlight).toBeUndefined();
  // A change with no system menu open opens none.
  harness.system.emit({ kind: "closed" });
  harness.system.emit({
    kind: "changed",
    entries: changed,
    anchor: ANCHOR,
    shortcutModifier: "control",
  });
  harness.bench.sync();
  expect(harness.texts()).toEqual([]);
});

test("an item shows its first shortcut, with the modifier of the platform", () => {
  const harness = new Harness();
  const entries = [
    {
      id: "font.larger",
      label: "Larger",
      checked: false,
      enabled: true,
      shortcuts: ["=", "+"],
    },
    { id: "wrap", label: "Wrap", checked: false, enabled: true, shortcuts: [] },
  ];
  harness.open(entries, "meta");
  expect(harness.texts()).toEqual(["Terminal", "Larger", "\u2318=", "Wrap"]);
  // Right of its label, inside the panel.
  const [labelX] = harness.bench.rectOf("Larger");
  const [x, , width] = harness.bench.rectOf("\u2318=");
  expect(x).toBeGreaterThan(labelX + 60);
  expect(x + width).toBeLessThanOrEqual(800 - PANEL_MARGIN);
  harness.system.emit({
    kind: "changed",
    entries,
    anchor: ANCHOR,
    shortcutModifier: "control",
  });
  harness.bench.sync();
  expect(harness.texts()).toContain("Ctrl+=");
  const item = { id: "find", label: "Find", shortcuts: ["f"] };
  expect(shortcutText(item, "meta")).toBe("\u2318F");
  expect(shortcutText({ id: "x", label: "X" }, "control")).toBe("");
});

test("other keys, and picks and dismissals with no menu open, do nothing", () => {
  const harness = new Harness();
  harness.open();
  harness.press("ArrowDown");
  harness.press("a");
  harness.press("Tab");
  expect(harness.app.highlight).toBe("font.larger");
  harness.press("Escape");
  // Once the menu is gone, a pick or a dismissal that was on its way,
  // such as a second tap, asks the system for nothing.
  harness.app.update({ kind: "pick", id: "font.larger" });
  harness.app.update({ kind: "dismiss" });
  expect(harness.system.said).toEqual(["dismiss"]);
});

test("the scrim under the panel covers the screen to its corners", () => {
  const harness = new Harness();
  harness.open();
  const { display, now } = harness.bench;
  const scrim = display
    .draw(now)
    .find((one) => one.kind === "fill" && one.rect?.[2] === 800);
  expect(scrim?.rect).toEqual([0, 0, 800, 600]);
  expect(scrim?.cornerRadius ?? 0).toBe(0);
});
