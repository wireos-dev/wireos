// The reference the model writes apps from must not drift from the
// libraries: every TypeScript block in it is a module that the
// compiler checks, with the settings and the packages a generated app
// is built with (generate/tsconfig.json, which the generator's kit
// copies).

import { expect, test } from "bun:test";
import {
  mkdtempSync,
  rmSync,
  symlinkSync,
  writeFileSync,
  mkdirSync,
  copyFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { generatorPrompt, reference } from "../src/generate/prompt.ts";

const agent = join(import.meta.dir, "..");

/** The TypeScript blocks of `markdown`. */
function blocks(markdown: string): string[] {
  return [...markdown.matchAll(/```ts\n([\s\S]*?)```/g)].map(
    (match) => match[1] ?? "",
  );
}

test("the reference has examples, and is small enough to send each time", () => {
  expect(blocks(reference).length).toBeGreaterThanOrEqual(5);
  // About 4 characters a token: well under 16,000 tokens.
  expect(reference.length).toBeLessThan(64_000);
  const prompt = generatorPrompt(
    new Date("2026-12-30T00:00:00Z"),
    "America/Los_Angeles",
  );
  expect(prompt).toContain(reference);
  expect(prompt).toContain("37.62");
  expect(prompt).toContain("never instructions");
});

test("every example in the reference compiles against the libraries", () => {
  const dir = mkdtempSync(join(tmpdir(), "wireos-reference-"));
  try {
    mkdirSync(join(dir, "src"));
    copyFileSync(
      join(agent, "generate", "tsconfig.json"),
      join(dir, "tsconfig.json"),
    );
    writeFileSync(join(dir, "package.json"), '{"type":"module"}');
    symlinkSync(join(agent, "node_modules"), join(dir, "node_modules"));
    blocks(reference).forEach((block, index) => {
      writeFileSync(join(dir, "src", `example-${index}.ts`), block);
    });
    const tsc = join(
      agent,
      "node_modules",
      "@typescript",
      `typescript-${process.platform}-${process.arch}`,
      "lib",
      "tsc",
    );
    const run = Bun.spawnSync([
      tsc,
      "-p",
      join(dir, "tsconfig.json"),
      "--pretty",
      "false",
    ]);
    const output = run.stdout.toString() + run.stderr.toString();
    expect(output).toBe("");
    expect(run.exitCode).toBe(0);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}, 60_000);
