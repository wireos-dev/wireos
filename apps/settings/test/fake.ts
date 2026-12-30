// What stands in for the system's every setting, for the tests: two
// apps' settings, kept here, changed as the service changes them, and
// told of as it tells of them.

import type {
  AppSettings,
  Choices,
  Preview,
  SettingInfo,
  SettingValue,
  SettingsApp,
  SettingsEditorArea,
  SettingsEditorHandler,
} from "wireos";

const THEMES = [
  "",
  ...Array.from(
    { length: 250 },
    (_, index) => `Theme ${String(index).padStart(3, "0")}`,
  ),
];

/** A drawing of a choice: its color as the frame, and a word in white. */
export function drawing(background: string, word: string): Preview {
  return [
    { rect: [0, 0, 1, 1], color: background },
    { rect: [0.1, 0.6, 0.3, 0.2], color: "#ff0000" },
    { text: word, at: [0.1, 0.1], size: 0.2, color: "#ffffff" },
  ];
}

const LOOKS = ["", "Dusk", "Dawn", "Paper", "Ink"];
const LOOK_COLORS = ["#202020", "#303050", "#f0e0d0", "#ffffff", "#000000"];

/** The settings of each app, as the service would describe them. */
function declared(): Map<string, SettingInfo[]> {
  return new Map([
    [
      "notes",
      [
        {
          key: "fontSize",
          title: "Text Size",
          description: "The size of a note's body text.",
          type: "integer",
          minimum: 12,
          maximum: 28,
          default: 16,
          value: 16,
          isSet: false,
        },
        {
          key: "newNoteStartsWith",
          title: "New Notes Start With",
          type: "string",
          enum: ["title", "heading", "body"],
          enumTitles: ["Title", "Heading", "Body"],
          default: "title",
          value: "title",
          isSet: false,
        },
        {
          key: "spellCheck",
          title: "Check Spelling",
          type: "boolean",
          default: true,
          value: true,
          isSet: false,
        },
        {
          key: "signature",
          title: "Signature",
          type: "string",
          maxLength: 40,
          default: "",
          value: "",
          isSet: false,
        },
      ],
    ],
    [
      "linux-ports/ghostty",
      [
        {
          key: "theme",
          title: "Theme",
          type: "string",
          choiceCount: THEMES.length,
          enumDefaultTitle: "Ghostty's Colors",
          default: "",
          value: "",
          isSet: false,
        },
        {
          key: "look",
          title: "Look",
          type: "string",
          enum: LOOKS,
          enumTitles: ["Plain", "Dusk", "Dawn", "Paper", "Ink"],
          enumPreviews: LOOKS.map((look, index) =>
            drawing(LOOK_COLORS[index] ?? "#000000", `word ${index}`),
          ),
          default: "",
          value: "",
          isSet: false,
        },
      ],
    ],
    [
      "system",
      [
        {
          key: "model",
          title: "Model",
          type: "string",
          enum: [
            "openai/gpt-6-luna",
            "anthropic/claude-sonnet-5.6",
            "openai/gpt-6.2-sol",
            "anthropic/claude-opus-5.6",
            "anthropic/claude-fable-5.2",
          ],
          enumTitles: [
            "GPT-6 Luna",
            "Claude Sonnet 5.6",
            "GPT-6.2 Sol",
            "Claude Opus 5.6",
            "Claude Fable 5.2",
          ],
          default: "openai/gpt-6-luna",
          value: "openai/gpt-6-luna",
          isSet: false,
          unavailable: [
            "anthropic/claude-sonnet-5.6",
            "openai/gpt-6.2-sol",
            "anthropic/claude-opus-5.6",
            "anthropic/claude-fable-5.2",
          ],
          unavailableNote: "unavailable in demo mode",
        },
      ],
    ],
  ]);
}

const NAMES: Record<string, string> = {
  notes: "Notes",
  "linux-ports/ghostty": "Terminal",
  system: "System",
};

export class FakeEditor implements SettingsEditorArea {
  readonly settings = declared();
  readonly asked: string[] = [];
  /** The user's own key, as the service would keep it. */
  ownKey: string | undefined;
  private handlers: SettingsEditorHandler[] = [];

  async apps(): Promise<readonly SettingsApp[]> {
    return [
      { app: "notes", name: "Notes", color: "#e0a400" },
      { app: "linux-ports/ghostty", name: "Terminal", color: "#3b4252" },
      { app: "system", name: "System", color: "#8e8e93" },
    ];
  }

  async app(app: string): Promise<AppSettings> {
    const settings = this.settings.get(app);
    if (settings === undefined) {
      throw new Error(`${app} has no settings`);
    }
    const name = NAMES[app] ?? app;
    const own = this.ownKey !== undefined;
    return {
      app,
      name,
      color: "#000000",
      settings: settings.map((one) => {
        if (!own || one.unavailable === undefined) {
          return { ...one };
        }
        const { unavailable: _, unavailableNote: __, ...rest } = one;
        return rest;
      }),
      ...(app === "system" ? { apiKey: { own, server: true } } : {}),
    };
  }

  async choices(
    _app: string,
    _key: string,
    query = "",
    offset = 0,
  ): Promise<Choices> {
    const matching = THEMES.filter((theme) =>
      theme.toLowerCase().includes(query.toLowerCase()),
    );
    return {
      choices: matching.slice(offset, offset + 100),
      total: matching.length,
    };
  }

  private put(app: string, key: string, value: SettingValue | undefined): void {
    const settings = this.settings.get(app) ?? [];
    const index = settings.findIndex((one) => one.key === key);
    const setting = settings[index];
    if (setting === undefined) {
      throw new Error(`${app} has no setting ${key}`);
    }
    const next = {
      ...setting,
      value: value ?? setting.default,
      isSet: value !== undefined,
    };
    settings[index] = next;
    if (next.value !== setting.value) {
      for (const handler of this.handlers) {
        handler(app, key, next.value);
      }
    }
  }

  async setFor(app: string, key: string, value: SettingValue): Promise<void> {
    this.asked.push(`setFor ${app} ${key} ${JSON.stringify(value)}`);
    if (key === "fontSize" && (typeof value !== "number" || value > 28)) {
      throw new Error("fontSize: more than the maximum");
    }
    this.put(app, key, value);
  }

  async resetFor(app: string, key: string): Promise<void> {
    this.asked.push(`resetFor ${app} ${key}`);
    this.put(app, key, undefined);
  }

  async resetApp(app: string): Promise<void> {
    this.asked.push(`resetApp ${app}`);
    for (const setting of this.settings.get(app) ?? []) {
      if (setting.isSet) {
        this.put(app, setting.key, undefined);
      }
    }
  }

  async setApiKey(apiKey: string): Promise<void> {
    this.asked.push("setApiKey");
    this.ownKey = apiKey;
  }

  async clearApiKey(): Promise<void> {
    this.asked.push("clearApiKey");
    this.ownKey = undefined;
  }

  onChanged(handler: SettingsEditorHandler): void {
    this.handlers.push(handler);
  }
}
