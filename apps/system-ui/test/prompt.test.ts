import { expect, test } from "bun:test";
import { SHINE_PERIOD_MS } from "viewwire";
import type { Drawn } from "viewwire/testing";
import type { PromptExchange, PromptView } from "wireos";
import {
  ASKING_LINES,
  CHANGE_PLACEHOLDER,
  FIELD_HEIGHT,
  FIELD_RAINBOW,
  FIELD_SHINE_DELAY_MS,
  FIELD_SHINE_SWEEP_MS,
  GLOW_MS,
  KEY_HINT,
  KEY_MISSING,
  LINE_HEIGHT,
  PILL_MARGIN,
  PILL_MARK,
  PILL_MAX_WIDTH,
  PLACEHOLDER_ALPHA,
  SHEEN_MS,
  TEXT_PADDING,
  UNDO,
  VISIBLE_LINES,
  conversationLines,
  costText,
  doneSteps,
  workingText,
} from "../src/prompt.ts";
import { Harness } from "./harness.ts";

const CALENDAR = { name: "Calendar", color: 0xff3b30 };

function view(
  state: PromptView["state"],
  exchanges: PromptExchange[] = [],
  usage?: PromptView["usage"],
): PromptView {
  return {
    app: CALENDAR,
    model: "anthropic/claude-sonnet-5.6",
    height: 64,
    state,
    exchanges,
    ...(usage === undefined ? {} : { usage }),
    total: { cost: usage?.cost ?? 0, requests: usage?.requests ?? 0 },
  };
}

function exchange(prompt: string, reply: string, more = {}): PromptExchange {
  return { prompt, reply, done: [], failed: false, ...more };
}

function show(harness: Harness, prompt: PromptView | undefined): void {
  harness.system.emit({ kind: "prompt", prompt });
  harness.bench.sync();
}

const USAGE = {
  model: "Claude Sonnet 5.6",
  tokens: 1240,
  cost: 0.004,
  promptTokens: 0,
  cachedTokens: 0,
  requests: 2,
};

test("the field is at the bottom, in its strip, and sends what is typed", async () => {
  const harness = new Harness();
  show(harness, view("idle"));
  const field = harness.field("Ask Calendar\u2026");
  const [, y, , height] = field.rect;
  expect(height).toBe(FIELD_HEIGHT);
  expect(y).toBeGreaterThan(600 - 64);
  expect(y + height).toBeLessThanOrEqual(600);
  harness.typeInto("Ask Calendar\u2026", "Lunch with Amy on Friday");
  harness.bench.submit();
  harness.bench.sync();
  expect(harness.system.said).toEqual(["prompt Lunch with Amy on Friday"]);
  // The field is cleared, and an empty one sends nothing.
  expect(harness.field("Ask Calendar\u2026").value).toBe("");
  harness.bench.submit();
  expect(harness.system.said.length).toBe(1);
});

test("presses above the strip go through to the app, and nothing is drawn there", () => {
  const harness = new Harness();
  show(harness, view("idle"));
  expect(harness.bench.display.hitTest(400, 200, harness.bench.now)).toBe(0);
  expect(harness.bench.display.hitTest(400, 580, harness.bench.now)).not.toBe(
    0,
  );
});

test("the conversation opens over the app while the model works, and wraps", () => {
  const harness = new Harness();
  const long =
    "Your week has a standup every morning at nine, lunch with Amy on Friday at noon, and the dentist on Thursday afternoon at three.";
  show(
    harness,
    view("working", [
      exchange("What do I have next week?", long, { doing: "List events" }),
    ]),
  );
  const texts = harness.texts();
  expect(texts).toContain("\u203a What do I have next week?");
  expect(texts).toContain("List events\u2026");
  // The reply is on more than one line, none of them wider than the screen.
  const replyLines = texts.filter((text) => long.includes(text) && text !== "");
  expect(replyLines.length).toBeGreaterThan(1);
  expect(replyLines.join(" ")).toBe(long);
  for (const line of replyLines) {
    const [x, , width] = harness.bench.rectOf(line);
    expect(x + width).toBeLessThanOrEqual(800);
  }
  // The conversation says what is being done, and the strip's line does
  // not say it again: it names the model.
  expect(texts.filter((text) => text.startsWith("List events")).length).toBe(1);
  expect(texts).toContain("anthropic/claude-sonnet-5.6");
});

test("done, a short answer closes to one line with the cost, and a tap opens it", () => {
  const harness = new Harness();
  show(harness, view("working", [exchange("Lunch at noon", "")]));
  show(
    harness,
    view(
      "idle",
      [
        exchange("Lunch at noon", "Created 'Lunch'.", {
          done: ["Create an event"],
        }),
      ],
      USAGE,
    ),
  );
  const line =
    "Created 'Lunch'. \u00b7 Claude Sonnet 5.6 \u00b7 1,240 tokens \u00b7 $0.0040";
  expect(harness.texts()).toEqual([line]);
  harness.bench.tapText(line);
  harness.bench.sync();
  expect(harness.texts()).toContain("\u2713 Create an event");
  // ✕ closes it again.
  harness.bench.tapText("\u2715");
  harness.bench.sync();
  expect(harness.texts()).toEqual([line]);
});

test("a reply too long for the line beside the cost stays open, and once closed is cut", () => {
  const harness = new Harness();
  show(harness, view("working", [exchange("Lunch at noon", "")]));
  // It would fit in the line alone, but not beside the cost.
  const long = `Added "Lunch with Amy" on Friday, January 1, 2027, 12:00 to 13:00, in your calendar.`;
  show(harness, view("idle", [exchange("Lunch at noon", long)], USAGE));
  expect(harness.texts()).toContain("\u2715");
  expect(harness.texts().join(" ")).toContain("in your calendar.");
  // Closed with ✕, the reply is cut and the cost kept whole.
  harness.bench.tapText("\u2715");
  harness.bench.sync();
  const [line] = harness.texts();
  expect(
    line?.endsWith(
      "\u2026 \u00b7 Claude Sonnet 5.6 \u00b7 1,240 tokens \u00b7 $0.0040",
    ),
  ).toBe(true);
});

test("a reply in Chinese that does not fit beside the cost stays open", () => {
  const harness = new Harness();
  show(
    harness,
    view("working", [exchange("\u660e\u5e74\u8cb7\u725b\u5976", "")]),
  );
  const reply =
    "\u5df2\u5efa\u7acb\u63d0\u9192\u4e8b\u9805\u300c\u8cb7\u725b\u5976\u300d\uff0c\u5230\u671f\u65e5\u8a2d\u70ba 2027 \u5e74 1 \u6708 1 \u65e5\u3002\u5982\u9700\u6539\u6210\u660e\u5e74\u7684\u5176\u4ed6\u65e5\u671f\uff0c\u8acb\u544a\u8a34\u6211\u3002";
  show(
    harness,
    view("idle", [exchange("\u660e\u5e74\u8cb7\u725b\u5976", reply)], USAGE),
  );
  expect(harness.texts()).toContain("\u2715");
});

test("the cost names the connection's total once there was more than one prompt", () => {
  expect(costText(USAGE, { cost: 0.004 })).toBe(
    "Claude Sonnet 5.6 \u00b7 1,240 tokens \u00b7 $0.0040",
  );
  expect(costText({ ...USAGE, cost: 0.02 }, { cost: 0.125 })).toBe(
    "Claude Sonnet 5.6 \u00b7 1,240 tokens \u00b7 $0.020 \u00b7 $0.125 in all",
  );
});

test("the cost says the share of the prompts' tokens read from the cache", () => {
  const cached = { ...USAGE, promptTokens: 1000, cachedTokens: 716 };
  expect(costText(cached, { cost: 0.004 })).toBe(
    "Claude Sonnet 5.6 \u00b7 1,240 tokens \u00b7 72% cached \u00b7 $0.0040",
  );
  expect(costText({ ...cached, cachedTokens: 0 }, { cost: 0.004 })).toBe(
    "Claude Sonnet 5.6 \u00b7 1,240 tokens \u00b7 0% cached \u00b7 $0.0040",
  );
});

test("while the app asks its user, the conversation is closed off its question, and opens after", () => {
  const harness = new Harness();
  const asking = exchange("Add a folder N7", "", {
    doing: "Create a folder: asking you in Notes",
  });
  show(harness, view("working", [exchange("Add a folder N7", "")]));
  expect(harness.texts()).toContain("\u2715");
  show(harness, { ...view("working", [asking]), appAsks: true });
  // Nothing over the app but the strip: its line says where the user is
  // asked.
  expect(harness.texts()).toEqual(["Create a folder: asking you in Notes"]);
  expect(harness.bench.display.hitTest(400, 300, harness.bench.now)).toBe(0);
  // Answered, it opens again, as it was.
  show(harness, view("working", [exchange("Add a folder N7", "Added")]));
  expect(harness.texts()).toContain("\u2715");
  expect(harness.texts()).toContain("Added");
});

test("a conversation the user closed stays closed after the app asked, and they may open it while it asks", () => {
  const harness = new Harness();
  const asking = exchange("Add a folder", "", {
    doing: "Create a folder: asking you in Notes",
  });
  show(harness, view("working", [exchange("Add a folder", "")]));
  harness.bench.tapText("\u2715");
  harness.bench.sync();
  // A step of the same work does not open it again.
  show(harness, view("working", [exchange("Add a folder", "Adding")]));
  expect(harness.texts()).not.toContain("\u2715");
  show(harness, { ...view("working", [asking]), appAsks: true });
  show(harness, view("working", [exchange("Add a folder", "Added")]));
  expect(harness.texts()).not.toContain("\u2715");
  // While the app asks, a tap on the line opens it, and it stays open.
  show(harness, { ...view("working", [asking]), appAsks: true });
  harness.bench.tapText("Create a folder: asking you in Notes");
  harness.bench.sync();
  expect(harness.texts()).toContain("\u2715");
  show(harness, { ...view("working", [asking]), appAsks: true });
  expect(harness.texts()).toContain("\u2715");
});

test("opened while the app asks, the conversation is at the top, clear of the app's dialog below it", () => {
  const harness = new Harness();
  const long =
    "Which day would you like to have lunch with Amy and the whole design team, and at what time? The new Italian place by the river is open every day.";
  const asking = exchange("Lunch with Amy", long, {
    doing: "Add an event: asking you in Calendar",
  });
  show(harness, { ...view("working", [asking]), appAsks: true });
  harness.bench.tapText("Add an event: asking you in Calendar");
  harness.bench.sync();
  const [, closeY] = harness.bench.rectOf("\u2715");
  expect(closeY).toBeLessThan(2 * FIELD_HEIGHT);
  // It shows fewer lines than above the field, and presses below its
  // card go through to the app, down to the strip: the card of
  // ASKING_LINES, with its padding and margin, ends above `below`,
  // which one of VISIBLE_LINES would reach.
  expect(conversationLines([asking], 800).length).toBeGreaterThan(ASKING_LINES);
  const below = (ASKING_LINES + 3) * LINE_HEIGHT;
  expect(below).toBeLessThanOrEqual(VISIBLE_LINES * LINE_HEIGHT);
  expect(
    harness.bench.display.hitTest(400, closeY, harness.bench.now),
  ).not.toBe(0);
  for (const y of [below, 300, 400, 500]) {
    expect(harness.bench.display.hitTest(400, y, harness.bench.now)).toBe(0);
  }
  // Answered, it is above the field again.
  show(harness, view("working", [exchange("Lunch with Amy", "Added")]));
  const [, belowY] = harness.bench.rectOf("\u2715");
  expect(belowY).toBeGreaterThan(300);
});

/** The color of the first text equal to `text`, as `0xrrggbb`. */
function colorOf(harness: Harness, text: string): number {
  const drawn = harness.bench
    .draw()
    .find((one) => one.kind === "text" && one.text === text);
  const [r, g, b] = drawn?.color ?? [0, 0, 0];
  return (
    (Math.round(r * 255) << 16) |
    (Math.round(g * 255) << 8) |
    Math.round(b * 255)
  );
}

test("a cache share under 80% is said in red, and the rest of the line as before", () => {
  const harness = new Harness();
  const low = { ...USAGE, promptTokens: 1000, cachedTokens: 790 };
  show(harness, view("idle", [], low));
  expect(harness.texts()).toEqual([
    "Claude Sonnet 5.6 \u00b7 1,240 tokens \u00b7 ",
    "79% cached",
    " \u00b7 $0.0040",
  ]);
  const red = colorOf(harness, "79% cached");
  const dim = colorOf(harness, " \u00b7 $0.0040");
  expect(red).toBe(0xff5f57);
  expect(dim).not.toBe(red);
  // The three pieces read as one line, left to right.
  const [x1, y1, w1] = harness.bench.rectOf("79% cached");
  const [x2, y2] = harness.bench.rectOf(" \u00b7 $0.0040");
  expect(x2).toBeGreaterThanOrEqual(x1 + w1 - 1);
  expect(y2).toBe(y1);
  // At 80% it is one line in one color.
  show(harness, view("idle", [], { ...low, cachedTokens: 800 }));
  expect(harness.texts()).toEqual([
    "Claude Sonnet 5.6 \u00b7 1,240 tokens \u00b7 80% cached \u00b7 $0.0040",
  ]);
  // On the home screen as well, centered.
  show(harness, { ...view("idle", [], low), place: "home", height: 96 });
  expect(colorOf(harness, "79% cached")).toBe(0xff5f57);
  const [x, , width] = harness.bench.rectOf("79% cached");
  expect(Math.abs(x + width / 2 - 400)).toBeLessThan(200);
});

test("a question of the model asks for a reply in the same field", () => {
  const harness = new Harness();
  show(
    harness,
    view("asking", [exchange("Lunch with Amy", "Which day?")], USAGE),
  );
  expect(harness.texts()).toContain("Which day?");
  harness.bench.typeInto("Reply\u2026", "Friday");
  harness.bench.submit();
  expect(harness.system.said).toEqual(["prompt Friday"]);
});

test("the field keeps the keyboard focus while the model works and asks, for the reply", () => {
  const harness = new Harness();
  show(harness, view("idle"));
  harness.typeInto("Ask Calendar\u2026", "Lunch with Amy");
  harness.bench.submit();
  harness.bench.sync();
  const focused = harness.bench.display.keyboardFocus;
  expect(focused).not.toBe(0);
  show(harness, view("working", [exchange("Lunch with Amy", "")]));
  expect(harness.bench.display.keyboardFocus).toBe(focused);
  show(harness, view("asking", [exchange("Lunch with Amy", "Which day?")]));
  // The same field, now asking for the reply, still has the focus.
  expect(harness.bench.field("Reply\u2026").layer).toBe(focused);
  expect(harness.bench.display.keyboardFocus).toBe(focused);
});

test("a refusal is said in the line", async () => {
  const harness = new Harness();
  harness.system.refuse =
    "systemUi.prompt: a prompt in this app is not done yet";
  show(harness, view("idle"));
  harness.typeInto("Ask Calendar\u2026", "Again");
  harness.bench.submit();
  await Promise.resolve();
  await Promise.resolve();
  harness.bench.sync();
  expect(harness.texts()).toContain(
    "systemUi.prompt: a prompt in this app is not done yet",
  );
});

/** The rectangles of the gradients drawn now, but the embers', which
 * are blended additively (`embers.test.ts`). */
function gradients(harness: Harness): number[] {
  return harness.bench
    .draw()
    .filter((drawn) => drawn.kind === "gradient" && drawn.blend !== "add")
    .map((drawn) => drawn.rect?.[0] ?? Number.NaN);
}

/** The placeholder's label at `time`, if the system UI draws it, and
 * where the middle of its rainbow is across it, in fractions of its
 * width. */
function rainbow(
  harness: Harness,
  time: number,
): { readonly drawn: Drawn; readonly center: number } | undefined {
  harness.bench.now = time;
  const drawn = harness.bench
    .draw()
    .find((one) => one.kind === "text" && one.gradient !== undefined);
  const shape = drawn?.gradient?.shape;
  if (drawn === undefined || shape === undefined) {
    return undefined;
  }
  const { start = [Number.NaN], end = [Number.NaN] } = shape;
  return { drawn, center: ((start[0] ?? 0) + (end[0] ?? 0)) / 2 };
}

/** The colors of the shadows drawn now. */
function shadows(harness: Harness): string[] {
  return harness.bench
    .draw()
    .filter((drawn) => drawn.kind === "shadow")
    .map((drawn) => JSON.stringify(drawn.color));
}

test("while the model works, a sheen moves along the field, and stops after", () => {
  const harness = new Harness();
  show(harness, view("idle"));
  harness.bench.now += 1000;
  expect(gradients(harness)).toEqual([]);
  show(harness, view("working", [exchange("x", "")]));
  harness.bench.now += SHEEN_MS / 4;
  const early = gradients(harness);
  harness.bench.now += SHEEN_MS / 2;
  const later = gradients(harness);
  expect(early.length).toBe(1);
  expect(later[0]).toBeGreaterThan(early[0] ?? 0);
  // Forever, until the work is done.
  expect(harness.bench.display.isAnimating(harness.bench.now + 60_000)).toBe(
    true,
  );
  show(harness, view("idle", [exchange("x", "Done.")], USAGE));
  harness.bench.now += 1000;
  expect(gradients(harness)).toEqual([]);
});

test("while the field waits for a prompt, a rainbow slides through its placeholder every half minute", () => {
  const harness = new Harness();
  show(harness, view("idle"));
  // The placeholder is the system UI's label, beneath the field, whose
  // own is empty, where the field's own would be.
  expect(harness.placeholder()).toBe("Ask Calendar\u2026");
  const field = harness.field("Ask Calendar\u2026");
  expect(field.placeholder).toBe("");
  // After every band's moment, at a whole multiple of the period, and
  // the icons' bands; across the middle of the words halfway through.
  const middle = SHINE_PERIOD_MS + FIELD_SHINE_DELAY_MS;
  const crossing = rainbow(harness, middle + FIELD_SHINE_SWEEP_MS / 2);
  expect(crossing?.center).toBeCloseTo(0.5, 3);
  const [x, y, , height] = crossing?.drawn.rect ?? [];
  const [fieldX = 0, fieldY = 0, , fieldHeight = 0] = field.rect;
  expect(x).toBe(fieldX + TEXT_PADDING.x);
  expect((y ?? 0) + (height ?? 0) / 2).toBeCloseTo(fieldY + fieldHeight / 2, 0);
  // The words in the gray of a placeholder, but for the rainbow's six
  // colors between.
  const stops = crossing?.drawn.gradient?.stops ?? [];
  expect(stops.length).toBe(FIELD_RAINBOW.length + 2);
  expect(stops[0]?.[1][3]).toBeCloseTo(PLACEHOLDER_ALPHA, 6);
  expect(stops[1]?.[1][0]).toBeCloseTo(FIELD_RAINBOW[0]?.red ?? 0, 6);
  // Out of sight the rest of the time.
  const after = rainbow(harness, middle + FIELD_SHINE_SWEEP_MS + 100);
  expect(after?.center).toBeGreaterThan(1.5);
  // No band of light crosses the field.
  expect(gradients(harness)).toEqual([]);
  // A field shown again, later, slides it at the same moments.
  show(harness, undefined);
  harness.bench.now = 12_345;
  show(harness, view("idle"));
  const again = rainbow(harness, middle + FIELD_SHINE_SWEEP_MS / 2);
  expect(again?.center).toBeCloseTo(crossing?.center ?? Number.NaN, 6);
  // With the focus, the field's own placeholder is back, and the label
  // gone, until it loses the focus.
  const shown = harness.field("Ask Calendar\u2026").layer;
  harness.bench.typeInto(shown, "");
  expect(harness.placeholder()).toBeUndefined();
  expect(harness.bench.field("Ask Calendar\u2026").layer).toBe(shown);
  harness.bench.blurField();
  harness.bench.sync();
  expect(harness.placeholder()).toBe("Ask Calendar\u2026");
  // Not while there is a draft, while the model works or asks, or
  // without a key.
  harness.typeInto("Ask Calendar\u2026", "lunch");
  harness.bench.blurField();
  expect(rainbow(harness, middle)).toBeUndefined();
  show(harness, view("working", [exchange("x", "")]));
  expect(rainbow(harness, middle)).toBeUndefined();
  show(harness, view("asking", [exchange("x", "Which day?")], USAGE));
  expect(rainbow(harness, middle)).toBeUndefined();
  const harnessWithoutKey = new Harness();
  show(harnessWithoutKey, { ...view("idle"), model: "", keyMissing: true });
  expect(rainbow(harnessWithoutKey, middle)).toBeUndefined();
});

test("while the model waits for a reply, the field glows slowly in the app's color", () => {
  const harness = new Harness();
  show(harness, view("asking", [exchange("x", "Which day?")], USAGE));
  harness.bench.now += 10;
  const dim = shadows(harness);
  harness.bench.now += GLOW_MS - 20;
  const bright = shadows(harness);
  expect(dim).not.toEqual(bright);
  expect(gradients(harness)).toEqual([]);
  expect(harness.bench.display.isAnimating(harness.bench.now + 60_000)).toBe(
    true,
  );
  show(harness, undefined);
  harness.bench.now += 1000;
  expect(harness.bench.display.isAnimating(harness.bench.now)).toBe(false);
  expect(harness.texts()).toEqual([]);
});

test("on the home screen the field is a pill, centered near the bottom, that asks for an app", () => {
  const harness = new Harness();
  show(harness, { ...view("idle"), place: "home", height: 96 });
  const field = harness.field("Create an app for me\u2026");
  const [x, y, width] = field.rect;
  // Centered with margins, near the bottom, and never under a screen's edge.
  expect(x).toBeGreaterThanOrEqual(PILL_MARGIN);
  expect(x + width).toBeLessThanOrEqual(800 - PILL_MARGIN);
  expect(y).toBeGreaterThan(600 - 96);
  expect(harness.texts()).toContain(PILL_MARK);
  const [pillX, , pillWidth] = harness.bench.rectOf(PILL_MARK);
  expect(pillX).toBeGreaterThanOrEqual((800 - PILL_MAX_WIDTH) / 2);
  expect(pillWidth).toBeLessThan(40);
  // Presses beside the pill go through to the home screen.
  expect(harness.bench.display.hitTest(10, 580, harness.bench.now)).toBe(0);
  expect(harness.bench.display.hitTest(400, 300, harness.bench.now)).toBe(0);
  harness.typeInto("Create an app for me\u2026", "a tip calculator");
  harness.bench.submit();
  harness.bench.sync();
  expect(harness.system.said).toEqual(["prompt a tip calculator"]);
});

test("without a key the field is shown grayed out, says so, and takes nothing", () => {
  const harness = new Harness();
  show(harness, { ...view("idle"), model: "", keyMissing: true });
  const texts = harness.texts();
  expect(texts).toContain(KEY_MISSING);
  expect(texts).toContain(KEY_HINT);
  // Nothing to type in, and nothing is sent.
  expect(harness.bench.fields()).toEqual([]);
  // So on the home screen too.
  show(harness, {
    ...view("idle"),
    model: "",
    keyMissing: true,
    place: "home",
    height: 96,
  });
  expect(harness.texts()).toContain(KEY_MISSING);
  expect(harness.bench.fields()).toEqual([]);
});

test("each step is listed once, under its own prompt, before the reply", () => {
  expect(
    doneSteps(["Replace a note", "Create a folder", "Replace a note"]),
  ).toEqual(["Replace a note \u00d72", "Create a folder"]);
  const lines = conversationLines(
    [
      exchange("Summarize my notes", "I added three bullets.", {
        done: ["Replace a note", "Replace a note"],
      }),
      exchange("Make a folder", "", { doing: "Create a folder: asking you" }),
    ],
    700,
  ).map((line) => line.text);
  expect(lines).toEqual([
    "\u203a Summarize my notes",
    "\u2713 Replace a note \u00d72",
    "I added three bullets.",
    "\u203a Make a folder",
    "Create a folder: asking you\u2026",
  ]);
});

test("a hint of the system's ends its exchange", () => {
  const lines = conversationLines(
    [
      exchange("a tip calculator", "Stopped after 40 rounds.", {
        hint: "Another model may do better.",
      }),
    ],
    700,
  ).map((line) => line.text);
  expect(lines.at(-1)).toBe("Another model may do better.");
});

test("under an AI-generated app the field changes it, and an undo beside it goes back a version", async () => {
  const harness = new Harness();
  const change = { ...view("idle"), place: "change" as const };
  show(harness, change);
  // No undo before a change.
  expect(harness.texts()).not.toContain(UNDO);
  const whole = harness.field(CHANGE_PLACEHOLDER).rect[2];
  harness.typeInto(CHANGE_PLACEHOLDER, "make the background yellow");
  harness.bench.submit();
  harness.bench.sync();
  expect(harness.system.said).toEqual(["prompt make the background yellow"]);
  // Not while the change is made.
  show(harness, { ...change, state: "working", canUndo: true });
  expect(harness.texts()).not.toContain(UNDO);
  show(harness, { ...change, canUndo: true });
  expect(harness.texts()).toContain(UNDO);
  const [x, y, width] = harness.field(CHANGE_PLACEHOLDER).rect;
  expect(width).toBeLessThan(whole);
  const [undoX, undoY] = harness.bench.rectOf(UNDO);
  expect(undoX).toBeGreaterThan(x + width);
  expect(Math.abs(undoY - y)).toBeLessThan(FIELD_HEIGHT);
  harness.bench.tapText(UNDO);
  await Promise.resolve();
  expect(harness.system.said.at(-1)).toBe("undo");
});

test("while the model works, the line says the time and the tokens so far", () => {
  expect(workingText({ tokens: 0, approximate: false, seconds: 3 })).toBe(
    "3 s",
  );
  expect(workingText({ tokens: 12345, approximate: true, seconds: 42 })).toBe(
    "42 s \u00b7 ~12,345 tokens",
  );
  expect(workingText({ tokens: 2000, approximate: false, seconds: 125 })).toBe(
    "2 min 5 s \u00b7 2,000 tokens",
  );
  const harness = new Harness();
  const working = { tokens: 12345, approximate: true, seconds: 42 };
  // Open, beside the model's name.
  show(
    harness,
    view("working", [exchange("Lunch", "", { doing: "List events", working })]),
  );
  expect(harness.texts()).toContain(
    "anthropic/claude-sonnet-5.6 \u00b7 42 s \u00b7 ~12,345 tokens",
  );
  // Closed, beside what is being done.
  harness.bench.tapText("\u2715");
  harness.bench.sync();
  expect(harness.texts()).toContain(
    "List events \u00b7 42 s \u00b7 ~12,345 tokens",
  );
  // And under the home screen's pill.
  const home = new Harness();
  show(home, {
    ...view("working", [exchange("a moon phase app", "", { working })]),
    place: "home",
    height: 96,
  });
  expect(home.texts()).toContain(
    "anthropic/claude-sonnet-5.6 \u00b7 42 s \u00b7 ~12,345 tokens",
  );
});

test("an app opened after another's conversation was open shows its field closed", () => {
  const harness = new Harness();
  const home = {
    ...view("working", [exchange("a daylight app", "")]),
    app: { name: "New app", color: 0x5e5ce6 },
    place: "home" as const,
    height: 96,
  };
  show(harness, home);
  // Done, with a reply too long for the line: the conversation stays open.
  const reply =
    "Daylight is on your home screen with the hours of daylight for each month of the year in San Francisco.";
  show(harness, {
    ...home,
    state: "idle",
    exchanges: [exchange("a daylight app", reply)],
    usage: USAGE,
  });
  expect(harness.texts()).toContain("\u2715");
  // The app it made opens, with a field of no conversation yet.
  show(harness, {
    ...view("idle"),
    app: { name: "Daylight", color: 0x0e7490 },
    place: "change",
  });
  expect(harness.texts()).not.toContain("\u2715");
  expect(harness.texts()).toContain("anthropic/claude-sonnet-5.6");
});
