// The system UI on the display's real scene, with what stands in for
// the system.

import { Bench, type DisplayTextField } from "viewwire/testing";
import type {
  MenuEntry,
  ShortcutModifier,
  SystemUiArea,
  SystemUiEvent,
} from "wireos";
import { SystemUi } from "../src/system-ui.ts";

/** The Terminal's system menu, with every field, as the service sends it. */
export const TERMINAL: MenuEntry[] = [
  {
    label: "Font Size",
    radio: false,
    items: [
      { id: "font.larger", label: "Larger", checked: false, enabled: true },
      { id: "font.smaller", label: "Smaller", checked: false, enabled: true },
      { id: "font.default", label: "Default", checked: false, enabled: false },
    ],
  },
  {
    label: "Theme",
    radio: true,
    items: [
      { id: "theme.ghostty", label: "Ghostty", checked: true, enabled: true },
      { id: "theme.dracula", label: "Dracula", checked: false, enabled: true },
    ],
  },
];

/** The menu button of an 800 wide screen, in the coordinates of the
 * system UI, whose slot is below the bar. */
export const ANCHOR = { x: 736, y: -48, width: 64, height: 48 };

/** What stands in for the area `systemUi` of the system channel. */
export class FakeSystemUi implements SystemUiArea {
  /** What the system UI said, in order. */
  readonly said: string[] = [];
  private readonly handlers: ((event: SystemUiEvent) => void)[] = [];

  pick(id: string): Promise<void> {
    this.said.push(`pick ${id}`);
    return Promise.resolve();
  }

  dismiss(): Promise<void> {
    this.said.push("dismiss");
    return Promise.resolve();
  }

  /** Why the next prompt is refused, if it is to be. */
  refuse: string | undefined;

  prompt(text: string): Promise<void> {
    this.said.push(`prompt ${text}`);
    const why = this.refuse;
    return why === undefined
      ? Promise.resolve()
      : Promise.reject(new Error(why));
  }

  undo(): Promise<void> {
    this.said.push("undo");
    return Promise.resolve();
  }

  onEvent(handler: (event: SystemUiEvent) => void): void {
    this.handlers.push(handler);
  }

  /** Sends an event, as the service does. */
  emit(event: SystemUiEvent): void {
    for (const handler of this.handlers) {
      handler(event);
    }
  }
}

/** The system UI with its bench and the system it hears. */
export class Harness {
  readonly system = new FakeSystemUi();
  readonly app = new SystemUi(this.system);
  readonly bench = new Bench(this.app, 800, 600);

  /** Opens the system menu of `entries`, as the service does when the menu
   * button is tapped, and lets the panel enter. */
  open(
    entries: MenuEntry[] = TERMINAL,
    shortcutModifier: ShortcutModifier = "control",
  ): void {
    const app = { name: "Terminal", color: 0x3b4252 };
    this.system.emit({
      kind: "opened",
      app,
      entries,
      anchor: ANCHOR,
      shortcutModifier,
    });
    this.bench.sync();
    this.bench.now += 500;
  }

  /** The texts drawn now, but the prompt field's placeholder while the
   * system UI draws it, as the label filled with a rainbow's gradient
   * that `placeholder` gives. */
  texts(): string[] {
    return this.bench
      .draw()
      .filter((drawn) => drawn.kind === "text" && drawn.gradient === undefined)
      .map((drawn) => drawn.text ?? "");
  }

  /** The prompt field's placeholder, if the system UI draws it now
   * beneath the field, in place of the field's own. */
  placeholder(): string | undefined {
    const label = this.bench
      .draw()
      .find((drawn) => drawn.kind === "text" && drawn.gradient !== undefined);
    return label?.text;
  }

  /** The text field that shows `placeholder`, as its own or with the
   * system UI's label beneath it, or whose value it is. */
  field(placeholder: string): DisplayTextField {
    if (this.placeholder() !== placeholder) {
      return this.bench.field(placeholder);
    }
    const [field, ...more] = this.bench.fields();
    if (field === undefined || more.length > 0 || field.placeholder !== "") {
      throw new Error(`no one field beneath ${JSON.stringify(placeholder)}`);
    }
    return field;
  }

  /** Types `value` into the field that `field` names, as `Bench.typeInto`
   * does. */
  typeInto(field: string, value: string): void {
    this.bench.typeInto(this.field(field).layer, value);
  }

  /** Presses a key and lets it go. */
  press(key: string): void {
    this.bench.key(key);
    this.bench.key(key, { phase: "up" });
  }
}
