import { expect, test } from "bun:test";
import { Bench } from "viewwire/testing";
import { SettingsAppView } from "../src/settings.tsx";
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
  // The toggle is at the end of its row.
  bench.tap(900 - 16 - 20, y + height / 2);
  await settle(bench);
  expect(editor.asked).toEqual(["setFor notes spellCheck false"]);
  expect(x + width).toBeLessThan(900);
  const field = bench.fields()[0];
  if (field === undefined) {
    throw new Error("no field");
  }
  bench.typeInto(field.layer, "Ann");
  bench.submit();
  await settle(bench);
  expect(editor.asked.at(-1)).toBe('setFor notes signature "Ann"');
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
  bench.tapText("    Theme 120");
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
