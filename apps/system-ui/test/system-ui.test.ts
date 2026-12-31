import { expect, test } from "bun:test";
import { Commands, SCROLL_REPORT_INTERVAL } from "viewwire";
import {
  CHECK,
  FONT_SIZE,
  MODIFIER_GAP,
  DOT,
  FADE_HEIGHT,
  PANEL_BLUR,
  PANEL_MARGIN,
  KEY_WIDTH,
  PANEL_WIDTH,
  SHOWN_KEYS,
  shortcutParts,
  shownKey,
} from "../src/system-ui.ts";
import { ROW_HEIGHT } from "../src/row.ts";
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

/** The Terminal's items of its font size, with their shortcuts. */
const FONT_SIZES = [
  { id: "font.larger", label: "Larger", shortcuts: ["=", "+"] },
  { id: "font.smaller", label: "Smaller", shortcuts: ["-"] },
  { id: "font.default", label: "Default", shortcuts: ["0"] },
  { id: "wrap", label: "Wrap", shortcuts: [] },
].map((item) => ({ ...item, checked: false, enabled: true }));

test("an item shows its first shortcut, the modifier and the key apart", () => {
  const harness = new Harness();
  harness.open(FONT_SIZES, "meta");
  expect(harness.texts()).toEqual([
    "Terminal",
    "Larger",
    "\u2318",
    "+",
    "Smaller",
    "\u2318",
    "\u2212",
    "Default",
    "\u2318",
    "0",
    "Wrap",
  ]);
  // The keys are centered in one column, at the right of the panel,
  // with each modifier a gap to their left, at the size of the labels.
  const keys = ["+", "\u2212", "0"].map((key) => harness.bench.rectOf(key));
  for (const [x, , width] of keys) {
    expect(width).toBe(KEY_WIDTH);
    expect(x).toBe(keys[0]?.[0] ?? 0);
    expect(x + width).toBeLessThanOrEqual(800 - PANEL_MARGIN);
  }
  const [modifierX, , modifierWidth] = harness.bench.rectOf("\u2318");
  expect(modifierX + modifierWidth).toBe((keys[0]?.[0] ?? 0) - 4);
  expect(modifierX).toBeGreaterThan(harness.bench.rectOf("Smaller")[0] + 60);
  // Elsewhere the modifier is Control.
  harness.system.emit({
    kind: "changed",
    entries: FONT_SIZES,
    anchor: ANCHOR,
    shortcutModifier: "control",
  });
  harness.bench.sync();
  expect(harness.texts().filter((text) => text === "Ctrl")).toHaveLength(3);
});

test("a key is shown as people know it, and a letter in upper case", () => {
  expect(SHOWN_KEYS).toEqual({ "=": "+", "-": "\u2212" });
  expect([..."=-0f+,"].map(shownKey)).toEqual([
    "+",
    "\u2212",
    "0",
    "F",
    "+",
    ",",
  ]);
  const item = { id: "find", label: "Find", shortcuts: ["f"] };
  expect(shortcutParts(item, "meta")).toEqual({ modifier: "\u2318", key: "F" });
  expect(shortcutParts(item, "control")).toEqual({
    modifier: "Ctrl",
    key: "F",
  });
  expect(shortcutParts({ id: "x", label: "X" }, "control")).toBeUndefined();
});

test("a shortcut is not cut off by wider fonts, such as a Mac's", () => {
  const harness = new Harness();
  harness.open(FONT_SIZES, "control");
  const key = harness.bench.rectOf("0");
  // "Ctrl" in fonts twice as wide is laid out by what the display
  // reports, and the key's column stays where it was.
  for (const letter of "Ctrl") {
    harness.bench.advance(letter, 1);
  }
  harness.bench.now += 500;
  const [x, , width] = harness.bench.rectOf("Ctrl");
  expect(width).toBe("Ctrl".length * FONT_SIZE);
  expect(x + width).toBe(key[0] - MODIFIER_GAP);
  expect(harness.bench.rectOf("0")).toEqual(key);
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
  harness.app.update({ kind: "pick", id: "font.larger" }, new Commands());
  harness.app.update({ kind: "dismiss" }, new Commands());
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

/** A system menu taller than the screen, as Notes' is: five groups of
 * twenty items. */
const TALL = ["Note", "Format", "Style", "Lists", "Edit"].map((label) => ({
  label,
  items: [1, 2, 3, 4].map((n) => ({
    id: `${label}.${n}`,
    label: `${label} ${n}`,
  })),
}));

test("a menu taller than the screen scrolls under the app's name, no row squeezed", () => {
  const harness = new Harness();
  harness.open(TALL);
  // Every row is as high as ever, the last ones beyond the screen.
  const [, first] = harness.bench.rectOf("Note 1");
  const [, second] = harness.bench.rectOf("Note 2");
  expect(second - first).toBe(ROW_HEIGHT);
  expect(harness.bench.rectOf("Edit 4")[1]).toBeGreaterThan(600);
  // The panel stays on the screen.
  const panel = harness.bench.draw().find((one) => one.kind === "backdrop");
  const [, top, , height] = panel?.rect ?? [0, 0, 0, 0];
  expect(top + height).toBeLessThanOrEqual(600 - PANEL_MARGIN);
  // Scrolled to its end, the last item is on the panel, and picked with a tap.
  const [nameX, nameY] = harness.bench.rectOf("Terminal");
  harness.bench.wheel(nameX, 300, 0, 2000);
  harness.bench.now += 2000;
  harness.bench.sync();
  expect(harness.bench.rectOf("Terminal")[1]).toBe(nameY);
  const [, last, , lastHeight] = harness.bench.rectOf("Edit 4");
  expect(last + lastHeight).toBeLessThanOrEqual(top + height);
  harness.bench.tapText("Edit 4");
  expect(harness.system.said).toEqual(["pick Edit.4"]);
});

/** The fades drawn over the entries, each as `[y, height]`: gradients
 * that are not clear. */
function fadesDrawn(harness: Harness): [number, number][] {
  return harness.bench
    .draw()
    .filter((one) => one.kind === "gradient" && (one.opacity ?? 1) > 0)
    .map((one) => [one.rect?.[1] ?? 0, one.rect?.[3] ?? 0]);
}

/** The time the widgets read, as `performance.now`, while a test of the
 * fades runs: a scroll view tells where it is once a second at most. */
let clock = 0;

/** Runs `body` with `clock` as the widgets' time. */
function withClock(body: () => void): void {
  const realNow = performance.now.bind(performance);
  clock = 0;
  performance.now = () => clock;
  try {
    body();
  } finally {
    performance.now = realNow;
  }
}

/** Lets a second pass, so that the scroll view tells where it is, and a
 * fade come or go. */
function settle(harness: Harness): void {
  clock += SCROLL_REPORT_INTERVAL;
  harness.bench.tick();
  harness.bench.now += 1000;
  harness.bench.sync();
}

test("a tall menu fades at the edges beyond which there is more", () =>
  withClock(() => {
    const harness = new Harness();
    harness.open(TALL);
    settle(harness);
    // At the start, only the bottom fades, at the panel's bottom edge.
    expect(harness.app.fades).toEqual({ top: false, bottom: true });
    const panel = harness.bench.draw().find((one) => one.kind === "backdrop");
    const [, top, , height] = panel?.rect ?? [0, 0, 0, 0];
    const [bottom] = fadesDrawn(harness);
    expect(fadesDrawn(harness)).toHaveLength(1);
    expect(bottom?.[1]).toBe(FADE_HEIGHT);
    expect((bottom?.[0] ?? 0) + FADE_HEIGHT).toBeGreaterThan(top + height - 10);
    // Scrolled partway, both edges fade.
    const [nameX] = harness.bench.rectOf("Terminal");
    harness.bench.wheel(nameX, 300, 0, 200);
    settle(harness);
    expect(harness.app.fades).toEqual({ top: true, bottom: true });
    expect(fadesDrawn(harness)).toHaveLength(2);
    // At the end, only the top. The fades take no tap: the row under the
    // top one is picked.
    harness.bench.wheel(nameX, 300, 0, 2000);
    settle(harness);
    expect(harness.app.fades).toEqual({ top: true, bottom: false });
    const [fade] = fadesDrawn(harness);
    expect(fadesDrawn(harness)).toHaveLength(1);
    const under = harness.bench
      .draw()
      .filter((one) => one.kind === "text" && one.text?.includes(" "))
      .find((one) => {
        const [, y = 0, , h = 0] = one.rect ?? [];
        const middle = y + h / 2;
        return (
          middle > (fade?.[0] ?? 0) && middle < (fade?.[0] ?? 0) + FADE_HEIGHT
        );
      });
    expect(under?.text).toBeDefined();
    harness.bench.tapText(under?.text ?? "");
    expect(harness.system.said).toEqual([
      `pick ${under?.text?.replace(" ", ".")}`,
    ]);
  }));

test("a menu that fits does not fade, and a new one starts at its top", () =>
  withClock(() => {
    const harness = new Harness();
    harness.open(TALL);
    harness.bench.wheel(harness.bench.rectOf("Terminal")[0], 300, 0, 200);
    settle(harness);
    harness.system.emit({ kind: "closed" });
    harness.open();
    settle(harness);
    expect(harness.app.fades).toEqual({ top: false, bottom: false });
    expect(fadesDrawn(harness)).toEqual([]);
  }));
