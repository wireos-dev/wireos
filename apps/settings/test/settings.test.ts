import { expect, test } from "bun:test";
import { Bench } from "viewwire/testing";
import {
  APP_ROW_INSET,
  PANEL_WIDTH,
  SOURCE_URL,
  SettingsAppView,
} from "../src/settings.tsx";
import { FakeEditor } from "./fake.ts";

/** Lets what the fake answers reach the app, and shows it. */
async function settle(bench: Bench): Promise<void> {
  for (let round = 0; round < 5; round += 1) {
    await new Promise((resolve) => setTimeout(resolve, 0));
    bench.sync();
  }
}

async function open(width = 900, app?: string) {
  const editor = new FakeEditor();
  const view = new SettingsAppView(editor, app === undefined ? {} : { app });
  const bench = new Bench(view, width, 700);
  await settle(bench);
  return { bench, editor, view };
}

test("it lists the apps with settings and shows the first one's", async () => {
  const { bench } = await open();
  const texts = bench.texts();
  expect(texts).toContain("Settings");
  expect(texts).toContain("Terminal");
  expect(texts.filter((text) => text === "Notes").length).toBe(2);
  expect(texts).toContain("Text Size");
  expect(texts).toContain("The size of a note's body text.");
  expect(texts).toContain("16");
  // A choice among few is a row of buttons.
  expect(texts).toContain("Title");
  expect(texts).toContain("Heading");
  // Nothing is set: no Reset, and Restore Defaults cannot be tapped.
  expect(texts).not.toContain("Reset");
  expect(bench.fields().length).toBe(1);
});

test("a number steps within its bounds, and Reset and Restore Defaults undo it", async () => {
  const { bench, editor } = await open();
  bench.tapText("+");
  await settle(bench);
  expect(editor.asked).toEqual(["setFor notes fontSize 17"]);
  expect(bench.texts()).toContain("17");
  expect(bench.texts()).toContain("Reset");
  bench.tapText("Reset");
  await settle(bench);
  expect(bench.texts()).toContain("16");
  bench.tapText("−");
  bench.tapText("Body");
  await settle(bench);
  expect(editor.asked.at(-1)).toBe('setFor notes newNoteStartsWith "body"');
  bench.tapText("Restore Defaults");
  await settle(bench);
  expect(editor.asked.at(-1)).toBe("resetApp notes");
  expect(bench.texts()).toContain("16");
  expect(editor.settings.get("notes")?.[1]?.value).toBe("title");
  expect(bench.texts()).not.toContain("Reset");
});

test("a boolean is a toggle, and a string a field that is set on Enter", async () => {
  const { bench, editor } = await open();
  const [x, y, width, height] = bench.rectOf("Check Spelling");
  // The toggle is at the end of its row, in the panel centered on the
  // screen.
  const end = (900 + PANEL_WIDTH) / 2;
  bench.tap(end - 16 - 20, y + height / 2);
  await settle(bench);
  expect(editor.asked).toEqual(["setFor notes spellCheck false"]);
  expect(x + width).toBeLessThan(end);
  const field = bench.fields()[0];
  if (field === undefined) {
    throw new Error("no field");
  }
  bench.typeInto(field.layer, "Ann");
  bench.submit();
  await settle(bench);
  expect(editor.asked.at(-1)).toBe('setFor notes signature "Ann"');
});

test("a choice of one shows its value, with nothing to tap", async () => {
  const { bench, editor } = await open();
  const model = editor.settings.get("system")?.[0];
  if (model === undefined) {
    throw new Error("no model");
  }
  editor.settings.set("system", [
    {
      ...model,
      enum: ["openai/gpt-6-luna"],
      enumTitles: ["GPT-6 Luna"],
      unavailable: [],
    },
  ]);
  bench.tapText("System");
  await settle(bench);
  const texts = bench.texts();
  expect(texts).toContain("Model");
  expect(texts.filter((text) => text === "GPT-6 Luna").length).toBe(1);
  bench.tapText("GPT-6 Luna");
  await settle(bench);
  expect(editor.asked).toEqual([]);
});

test("a model a demo does not offer is grayed out until the user gives a key", async () => {
  const { bench, editor } = await open();
  bench.tapText("System");
  await settle(bench);
  const grayed = "Claude Opus 5.6";
  expect(bench.texts()).toContain(grayed);
  expect(bench.texts()).toContain("unavailable in demo mode");
  bench.tapText(grayed);
  await settle(bench);
  expect(editor.asked).toEqual([]);
  expect(bench.texts()).toContain("The server's key is in use.");
  expect(bench.texts()).toContain("With it, every model can be chosen.");

  // The key is typed, or pasted, into a plain field, which shows it.
  const field = bench.fields()[0];
  if (field === undefined) {
    throw new Error("no field");
  }
  bench.typeInto(field.layer, "sk-or-v1-mine");
  await settle(bench);
  expect(bench.fields()[0]?.value).toBe("sk-or-v1-mine");
  bench.submit();
  await settle(bench);
  expect(editor.asked).toEqual(["setApiKey"]);
  expect(editor.ownKey).toBe("sk-or-v1-mine");
  // Once given, the key is not shown: the row says that it is in use.
  expect(bench.texts()).toContain("Remove");
  expect(bench.texts()).toContain("Your own key");
  expect(bench.texts().join("\n")).not.toContain("sk-or-v1-mine");
  expect(bench.fields().map((shown) => shown.value)).not.toContain(
    "sk-or-v1-mine",
  );
  // Every model can be chosen now.
  expect(bench.texts()).not.toContain("unavailable in demo mode");
  bench.tapText("Claude Opus 5.6");
  await settle(bench);
  expect(editor.asked.at(-1)).toBe(
    'setFor system model "anthropic/claude-opus-5.6"',
  );
  bench.tapText("Remove");
  await settle(bench);
  expect(editor.asked.at(-1)).toBe("clearApiKey");
  expect(editor.ownKey).toBeUndefined();
});

test("a list of choices is a group of rows, the chosen one checked at the end", async () => {
  const { bench } = await open();
  bench.tapText("System");
  await settle(bench);
  const [titleX, titleY] = bench.rectOf("GPT-6 Luna");
  const [checkX, checkY, checkWidth] = bench.rectOf("\u2713");
  const [descriptionX] = bench.rectOf("Model");
  // The title starts at the start of the group, not in its middle.
  expect(titleX).toBeLessThan(descriptionX + 20);
  // The check is at the end of the chosen row, in the panel centered on
  // the screen.
  const end = (900 + PANEL_WIDTH) / 2;
  expect(checkX + checkWidth).toBeGreaterThan(end - 50);
  expect(Math.abs(checkY - titleY)).toBeLessThan(10);
  expect(bench.texts().filter((text) => text === "\u2713").length).toBe(1);
});

test("what the system refuses is said", async () => {
  const { bench, editor } = await open();
  const fontSize = editor.settings.get("notes")?.[0];
  if (fontSize === undefined) {
    throw new Error("no fontSize");
  }
  editor.settings
    .get("notes")
    ?.splice(0, 1, { ...fontSize, maximum: 40, value: 28 });
  editor.onChanged(() => {});
  await editor.setFor("notes", "spellCheck", false);
  await settle(bench);
  bench.tapText("+");
  await settle(bench);
  expect(bench.texts()).toContain("fontSize: more than the maximum");
});

test("a choice among many is searched and picked from a list", async () => {
  const { bench, editor, view } = await open();
  bench.tapText("Terminal");
  await settle(bench);
  expect(bench.texts()).toContain("Ghostty's Colors ›");
  bench.tapText("Ghostty's Colors ›");
  await settle(bench);
  expect(bench.texts()).toContain("251 choices");
  // Show More ends the list, scrolled out of sight.
  view.update({ kind: "more" });
  await settle(bench);
  expect(bench.texts()).toContain("Show More (51)");
  const search = bench.field("Search");
  bench.typeInto(search.layer, "theme 12");
  await settle(bench);
  expect(bench.texts()).toContain("10 choices");
  bench.tapText("Theme 120");
  await settle(bench);
  expect(editor.asked).toEqual([
    'setFor linux-ports/ghostty theme "Theme 120"',
  ]);
  // The list closes on a pick, and the value shows.
  expect(bench.texts()).toContain("Theme 120 ›");
  expect(bench.texts()).not.toContain("10 choices");
});

test("it follows a change made elsewhere, and opens at the app it is asked for", async () => {
  const { bench, editor } = await open(900, "linux-ports/ghostty");
  expect(bench.texts()).toContain("Ghostty's Colors ›");
  await editor.setFor("linux-ports/ghostty", "theme", "Theme 007");
  await settle(bench);
  expect(bench.texts()).toContain("Theme 007 ›");
});

test("a narrow screen shows the apps, then an app's settings", async () => {
  const { bench } = await open(400);
  expect(bench.texts()).not.toContain("Text Size");
  bench.tapText("Notes");
  await settle(bench);
  expect(bench.texts()).toContain("Text Size");
  bench.tapText("‹ Settings");
  expect(bench.texts()).not.toContain("Text Size");
});

/** The rectangles filled with the color `rgb`, as `0xrrggbb`. */
function filled(bench: Bench, rgb: number): [number, number, number, number][] {
  const want = [rgb >> 16, (rgb >> 8) & 0xff, rgb & 0xff];
  return bench
    .draw()
    .filter(
      (one) =>
        one.kind === "fill" &&
        want.every(
          (channel, index) =>
            Math.abs((one.color?.[index] ?? -1) * 255 - channel) < 0.5,
        ),
    )
    .flatMap((one) => (one.rect === undefined ? [] : [one.rect]));
}

/** Where the card titled `title` has its title: the last text so. */
function titleOf(bench: Bench, title: string): [number, number] {
  const found = bench
    .draw()
    .filter((one) => one.kind === "text" && one.text === title)
    .at(-1)?.rect;
  if (found === undefined) {
    throw new Error(`no card ${title}`);
  }
  return [found[0], found[1]];
}

test("choices with previews are cards in rows, the chosen one ringed, and a tap picks one", async () => {
  const { bench, editor } = await open(900, "linux-ports/ghostty");
  // The title of what is chosen is at the end of the setting's row.
  expect(bench.texts().filter((text) => text === "Plain").length).toBe(2);
  // Each card draws its preview: its words, and its rectangles in their
  // colors, in fractions of a frame of 4:3.
  expect(bench.texts()).toContain("word 3");
  const [frame] = filled(bench, 0x202020);
  if (frame === undefined) {
    throw new Error("the frame of the first card is not drawn");
  }
  const [x, y, width, height] = frame;
  expect(width / height).toBeCloseTo(4 / 3, 1);
  // Edges are whole logical pixels, which every renderer draws alike.
  const near = (got: number | undefined, want: number) =>
    expect(Math.abs((got ?? Number.NaN) - want)).toBeLessThanOrEqual(0.5);
  const [wordX, wordY] = bench.rectOf("word 0");
  near(wordX, x + 0.1 * width);
  near(wordY, y + 0.1 * height);
  const red = filled(bench, 0xff0000);
  expect(red.length).toBe(5);
  near(red[0]?.[0], x + 0.1 * width);
  near(red[0]?.[1], y + 0.6 * height);
  near(red[0]?.[2], 0.3 * width);
  for (const edge of [height, ...(red[0] ?? [])]) {
    expect(Number.isInteger(edge)).toBe(true);
  }
  // A pane of 507, in the panel of 760, holds three cards of at least
  // 150 in a row.
  const [plainX, plainY] = titleOf(bench, "Plain");
  const [paperX, paperY] = titleOf(bench, "Paper");
  const [dawnX, dawnY] = titleOf(bench, "Dawn");
  expect(dawnY).toBe(plainY);
  expect(dawnX).toBeGreaterThan(plainX + 2 * 150);
  expect(paperY).toBeGreaterThan(plainY + 100);
  expect(paperX).toBe(plainX);
  expect(titleOf(bench, "Ink")[1]).toBe(paperY);
  // The one chosen is ringed in the accent color, the others are not.
  const rings = () => filled(bench, 0x007aff).filter((one) => one[3] > 100);
  expect(rings().map((one) => one[0])).toEqual([plainX]);
  bench.tap(paperX + 40, paperY - 50);
  await settle(bench);
  expect(editor.asked).toEqual(['setFor linux-ports/ghostty look "Paper"']);
  expect(rings().map((one) => one[0])).toEqual([paperX]);
  expect(bench.texts().filter((text) => text === "Paper").length).toBe(2);
});

test("a narrow screen holds fewer cards in a row", async () => {
  const { bench } = await open(400, "linux-ports/ghostty");
  const [plainX, plainY] = titleOf(bench, "Plain");
  expect(titleOf(bench, "Dusk")[1]).toBe(plainY);
  expect(titleOf(bench, "Dawn")).toEqual([plainX, expect.any(Number)]);
  expect(titleOf(bench, "Dawn")[1]).toBeGreaterThan(plainY);
});

test("on a wide screen the panel is bounded and centered, and so is a slider", async () => {
  const { bench } = await open(1600);
  const [panel] = filled(bench, 0xe5e5ea).filter((one) => one[3] === 700);
  expect(panel).toEqual([(1600 - PANEL_WIDTH) / 2, 0, PANEL_WIDTH, 700]);
  // The slider's track, under the text size, is as wide as the page in
  // the panel, not as the screen.
  const tracks = filled(bench, 0xe5e5ea).filter(
    (one) => one[3] < 20 && one[2] > 100,
  );
  expect(tracks.length).toBe(1);
  expect(tracks[0]?.[2]).toBeLessThanOrEqual(PANEL_WIDTH - 220 - 1 - 32);
  expect(tracks[0]?.[0]).toBeGreaterThan((1600 - PANEL_WIDTH) / 2 + 220);
  // On a screen narrower than the panel, the panel is the screen.
  const narrow = await open(700);
  const [whole] = filled(narrow.bench, 0xe5e5ea).filter(
    (one) => one[3] === 700,
  );
  expect(whole).toEqual([0, 0, 700, 700]);
});

test("the apps' names start at the left of their rows, which are tapped whole", async () => {
  const { bench, editor } = await open();
  // The sidebar starts at the panel's left, and has a padding of 12.
  const left = (900 - PANEL_WIDTH) / 2 + 12;
  const [x, y, , height] = bench.rectOf("Terminal");
  expect(x).toBe(left + APP_ROW_INSET);
  expect(bench.rectOf("System")[0]).toBe(left + APP_ROW_INSET);
  // A tap at the row's right, past the name, selects the app.
  bench.tap(left + 180, y + height / 2);
  await settle(bench);
  expect(bench.texts()).toContain("Theme");
  // And so does a tap on the name, which lets it through.
  bench.tapText("Notes");
  await settle(bench);
  expect(bench.texts()).toContain("Text Size");
  expect(editor.asked).toEqual([]);
});

test("About says what WireOS is and links to its source", async () => {
  const { bench } = await open();
  expect(bench.texts()).toContain("About");
  bench.tapText("About");
  await settle(bench);
  const texts = bench.texts();
  expect(texts).toContain("Source Code");
  expect(texts).toContain("github.com/wireos-dev/wireos");
  // The whole row is the link, which the display opens in the browser.
  for (const text of ["Source Code", "github.com/wireos-dev/wireos"]) {
    const [x, y, width, height] = bench.rectOf(text);
    expect(bench.linkAt(x + width / 2, y + height / 2)).toBe(SOURCE_URL);
  }
  // An app's settings are shown again when it is selected.
  bench.tapText("Terminal");
  await settle(bench);
  expect(bench.texts()).not.toContain("Source Code");
});

test("on a phone, About is a page of its own with Back", async () => {
  const { bench } = await open(390);
  bench.tapText("About");
  await settle(bench);
  expect(bench.texts()).toContain("Source Code");
  expect(bench.texts()).not.toContain("Terminal");
  bench.tapText("‹ Settings");
  await settle(bench);
  expect(bench.texts()).toContain("Terminal");
});
