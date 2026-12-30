import { expect, test } from "bun:test";
import {
  InvalidResult,
  RequestError,
  Settings,
  SettingsEditor,
  SystemChannel,
} from "../src/index.ts";
import { Service } from "./service.ts";

const DEFAULTS = { fontSize: 16, newNoteStartsWith: "title", spell: true };

/** Lets the promises that wait for a message go on. */
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

test("an app reads its settings, of the types of its defaults", async () => {
  const service = new Service();
  const loading = Settings.load(new SystemChannel(service.connect), DEFAULTS);
  expect(service.received()).toEqual([
    { jsonrpc: "2.0", id: 1, method: "settings.get", params: {} },
  ]);
  service.send({
    id: 1,
    result: {
      values: {
        fontSize: 20,
        newNoteStartsWith: 3,
        spell: false,
        other: "x",
        constructor: 1,
      },
    },
  });
  const settings = await loading;
  expect(settings.get("fontSize")).toBe(20);
  // A value of another type, or of a key the app does not know, is not
  // taken.
  expect(settings.get("newNoteStartsWith")).toBe("title");
  expect(settings.get("spell")).toBe(false);
});

test("an app hears its settings change, and only real changes", async () => {
  const service = new Service();
  const loading = Settings.load(new SystemChannel(service.connect), DEFAULTS);
  service.received();
  service.send({ id: 1, result: { values: {} } });
  const settings = await loading;
  const heard: [string, unknown][] = [];
  settings.onChange((key, value) => heard.push([key, value]));
  service.send({
    method: "settings.changed",
    params: { key: "fontSize", value: 24 },
  });
  service.send({
    method: "settings.changed",
    params: { key: "fontSize", value: 24 },
  });
  service.send({
    method: "settings.changed",
    params: { key: "fontSize", value: "24" },
  });
  service.send({
    method: "settings.changed",
    params: { key: "nothing", value: 1 },
  });
  service.send({
    method: "menu.picked",
    params: { key: "fontSize", value: 30 },
  });
  expect(heard).toEqual([["fontSize", 24]]);
  expect(settings.get("fontSize")).toBe(24);
});

test("an app sets a setting through the system, which may refuse it", async () => {
  const service = new Service();
  const loading = Settings.load(new SystemChannel(service.connect), DEFAULTS);
  service.received();
  service.send({ id: 1, result: { values: {} } });
  const settings = await loading;
  const setting = settings.set("fontSize", 18);
  expect(service.received()).toEqual([
    {
      jsonrpc: "2.0",
      id: 2,
      method: "settings.set",
      params: { key: "fontSize", value: 18 },
    },
  ]);
  service.send({ id: 2, result: {} });
  await setting;
  expect(settings.get("fontSize")).toBe(18);
  const refused = settings.set("fontSize", 99);
  service.send({
    id: 3,
    error: { code: -32602, message: "fontSize: more than the maximum" },
  });
  await expect(refused).rejects.toBeInstanceOf(RequestError);
  await settle();
  expect(settings.get("fontSize")).toBe(18);
});

test("without a system channel, or if they cannot be read, the defaults", async () => {
  const local = Settings.local(DEFAULTS);
  expect(local.get("fontSize")).toBe(16);
  const heard: unknown[] = [];
  local.onChange((key, value) => heard.push([key, value]));
  await local.set("fontSize", 22);
  expect(local.get("fontSize")).toBe(22);
  expect(heard).toEqual([["fontSize", 22]]);
  const none = await Settings.load(undefined, DEFAULTS);
  expect(none.get("spell")).toBe(true);
  const service = new Service();
  const loading = Settings.load(new SystemChannel(service.connect), DEFAULTS);
  service.send({ id: 1, error: { code: -32601, message: "no such method" } });
  expect((await loading).get("fontSize")).toBe(16);
});

test("the Settings app lists apps, reads one's settings, and changes them", async () => {
  const service = new Service();
  const editor = new SettingsEditor(new SystemChannel(service.connect));
  const apps = editor.apps();
  service.send({
    id: 1,
    result: { apps: [{ app: "notes", name: "Notes", color: "#e0a400" }] },
  });
  expect(await apps).toEqual([
    { app: "notes", name: "Notes", color: "#e0a400" },
  ]);
  const notes = editor.app("notes");
  const fontSize = {
    key: "fontSize",
    title: "Text Size",
    type: "integer" as const,
    minimum: 12,
    maximum: 28,
    default: 16,
    value: 20,
    isSet: true,
  };
  service.send({
    id: 2,
    result: {
      app: "notes",
      name: "Notes",
      color: "#e0a400",
      settings: [fontSize],
    },
  });
  expect((await notes).settings).toEqual([fontSize]);
  const page = editor.choices("linux-ports/ghostty", "theme", "dra");
  service.send({
    id: 3,
    result: { choices: ["Dracula", "Dracula+"], total: 2 },
  });
  expect(await page).toEqual({ choices: ["Dracula", "Dracula+"], total: 2 });
  void editor.setFor("notes", "fontSize", 22);
  void editor.resetFor("notes", "fontSize");
  void editor.resetApp("notes");
  void editor.setApiKey("sk-or-v1-mine");
  void editor.clearApiKey();
  const methods = (
    service.received() as { method: string; params: unknown }[]
  ).map((request) => [request.method, request.params]);
  expect(methods).toEqual([
    ["settings.apps", {}],
    ["settings.app", { app: "notes" }],
    [
      "settings.choices",
      { app: "linux-ports/ghostty", key: "theme", query: "dra", offset: 0 },
    ],
    ["settings.setFor", { app: "notes", key: "fontSize", value: 22 }],
    ["settings.resetFor", { app: "notes", key: "fontSize" }],
    ["settings.resetApp", { app: "notes" }],
    ["settings.setApiKey", { apiKey: "sk-or-v1-mine" }],
    ["settings.clearApiKey", {}],
  ]);
  const heard: unknown[] = [];
  editor.onChanged((app, key, value) => heard.push([app, key, value]));
  service.send({
    method: "settings.changed",
    params: { app: "notes", key: "fontSize", value: 22 },
  });
  service.send({
    method: "settings.changed",
    params: { key: "fontSize", value: 22 },
  });
  expect(heard).toEqual([["notes", "fontSize", 22]]);
});

test("the Settings app refuses a result that is not as it must be", async () => {
  const service = new Service();
  const editor = new SettingsEditor(new SystemChannel(service.connect));
  const apps = editor.apps();
  service.send({ id: 1, result: { apps: [{ app: "notes" }] } });
  await expect(apps).rejects.toBeInstanceOf(InvalidResult);
  const app = editor.app("notes");
  service.send({
    id: 2,
    result: {
      app: "notes",
      name: "Notes",
      color: "#000000",
      settings: [
        {
          key: "k",
          title: "K",
          type: "object",
          default: 1,
          value: 1,
          isSet: false,
        },
      ],
    },
  });
  await expect(app).rejects.toBeInstanceOf(InvalidResult);
  await settle();
});

test("the Settings app is given the previews of choices, checked", async () => {
  const service = new Service();
  const editor = new SettingsEditor(new SystemChannel(service.connect));
  const theme = (enumPreviews: unknown) => ({
    app: "linux-ports/ghostty",
    name: "Terminal",
    color: "#000000",
    settings: [
      {
        key: "theme",
        title: "Theme",
        type: "string",
        enum: ["", "Dracula"],
        enumPreviews,
        default: "",
        value: "",
        isSet: false,
      },
    ],
  });
  const background: unknown = { rect: [0, 0, 1, 1], color: "#282a36" };
  const prompt: Record<string, unknown> = {
    text: "user$ ls",
    at: [0.1, 0.1],
    size: 0.14,
    font: "monospace",
    color: "#f8f8f2",
  };
  const good = editor.app("linux-ports/ghostty");
  service.send({ id: 1, result: theme([[background], [background, prompt]]) });
  const given: unknown = (await good).settings[0]?.enumPreviews;
  expect(given).toEqual([[background], [background, prompt]]);
  for (const [index, bad] of [
    [[background]],
    [[background], [{ rect: [0, 0, 1, 1], color: "red" }]],
    [[background], [{ rect: [0, 0, 2, 1], color: "#000000" }]],
    [[background], [{ ...prompt, font: "Comic Sans" }]],
    [[background], [{ ...prompt, size: 0 }]],
    [[background], [{ circle: [0.5, 0.5, 0.1], color: "#000000" }]],
    [[background], "rect"],
  ].entries()) {
    const refused = editor.app("linux-ports/ghostty");
    service.send({ id: index + 2, result: theme(bad) });
    await expect(refused).rejects.toBeInstanceOf(InvalidResult);
  }
  await settle();
});

test("the system's page says whose key is used and what cannot be chosen", async () => {
  const service = new Service();
  const editor = new SettingsEditor(new SystemChannel(service.connect));
  const system = editor.app("system");
  const model = {
    key: "model",
    title: "Model",
    type: "string" as const,
    enum: ["openai/gpt-6-luna", "anthropic/claude-opus-5.6"],
    default: "openai/gpt-6-luna",
    value: "openai/gpt-6-luna",
    isSet: false,
    unavailable: ["anthropic/claude-opus-5.6"],
    unavailableNote: "unavailable in demo mode",
  };
  service.send({
    id: 1,
    result: {
      app: "system",
      name: "System",
      color: "#8e8e93",
      settings: [model],
      apiKey: { own: false, server: true },
    },
  });
  const page = await system;
  expect(page.settings).toEqual([model]);
  expect(page.apiKey).toEqual({ own: false, server: true });
  const bad = editor.app("system");
  service.send({
    id: 2,
    result: {
      app: "system",
      name: "System",
      color: "#8e8e93",
      settings: [],
      apiKey: "sk",
    },
  });
  await expect(bad).rejects.toThrow("apiKey");
});
