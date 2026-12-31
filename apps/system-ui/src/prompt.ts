// The prompt field under the open app, and the conversation above it
// (WireOS's design decision 34, docs/llm-integration.md).
//
// The service tells the system UI of the field: which app it is under,
// the app's conversation with the model, its state, and what it cost.
// The field sits in a strip at the bottom of the system UI's viewport,
// which the app's slot leaves free; the conversation opens above it,
// over the bottom of the app, and closes to one line of the result and
// the cost when the work is done or the user taps ✕. The model's words
// are shown here and nowhere else; what an app asks before a change is
// shown in the app and never here.
//
// While the app asks the user before a change, in its own UI, such as
// a confirmation dialog, the conversation is closed, so that it never
// covers the question; the line under the field says where the user is
// asked, "Create a folder: asking you in Notes". Once answered, it
// opens again if it was open. Opened by the user while the app asks, it
// is laid out at the top of the app instead, with fewer lines, above the
// dialog, which the app centers, so that the dialog's buttons stay clear
// of it.
//
// The field shows what the agent does without words: while it works, a
// sheen of a few colors moves along the field; while the model waits
// for the user's reply, the field glows slowly in the app's color. Both
// are animations of layers, which the display plays on its own clock.
// While it works, embers also rise out of the field, over it and over
// the conversation's card (`embers.ts`), the home screen's pill as the
// field under an app; they stop when the work ends or fails.
// While it waits for a prompt, empty and without the focus, a rainbow
// slides through the letters of its placeholder every half minute, just
// after the band of light that crosses the home screen's icons, at the
// moments every band of ViewWire's sweeps, so that the eye finds the
// field. The platform's control draws a placeholder, which no layer can
// color, so the placeholder is then a label of the system UI's, beneath
// the control, in the place and the gray of the control's own, which
// comes back as the field takes the focus.
//
// Without an OpenRouter API key the field is still shown, grayed out,
// with nothing to type in, and says that the key is missing and where to
// give one: a field that is not there reads as no such feature.

import {
  Button,
  Column,
  FieldId,
  HorizontalAlignment,
  Insets,
  Keyed,
  Label,
  Row,
  ScrollView,
  ScrollId,
  ShineLabel,
  Stack,
  TextField,
  type Transition,
  type View,
  easing,
  element,
  frosted,
  hex,
  linearGradient,
  rgba,
  shadow,
} from "viewwire";
import type {
  PromptExchange,
  PromptUsage,
  PromptView,
  PromptWorking,
} from "wireos";
import { Embers } from "./embers.ts";
import { MenuRow } from "./row.ts";
import { widthOf, wrap } from "./wrap.ts";

/** What the prompt's widgets send. */
export type PromptMsg =
  | { readonly kind: "draft"; readonly text: string }
  | { readonly kind: "focus"; readonly focused: boolean }
  | { readonly kind: "submit" }
  | { readonly kind: "collapse" }
  | { readonly kind: "expand" }
  | { readonly kind: "undo" };

// The measures here are in logical pixels. Unless a comment says where
// one comes from, it was picked for the look, near the sizes of the
// controls of iOS and macOS, and nothing was measured for it.

/** The height of the field under an app: a line of `FONT_SIZE` with
 * room above and below. */
export const FIELD_HEIGHT = 36;
/** The height of a line of the conversation: about 1.3 times
 * `FONT_SIZE`. */
export const LINE_HEIGHT = 18;
const FONT_SIZE = 14;
/** The size of the line under the field, smaller than the field's. */
const STATUS_SIZE = 12;
/** The space around the strip's contents, and between them. */
const MARGIN = 8;
/** The most lines the conversation shows before it scrolls: picked to
 * leave most of the app in sight. */
export const VISIBLE_LINES = 6;
/** The most it shows while the app asks its user, at the top of the
 * app: picked so that it stays above a dialog of a few lines that the
 * app centers on a screen as short as a laptop's browser window, 525
 * high in the screenshots' scene, and still shows the latest exchange. */
export const ASKING_LINES = 3;
/** The side of the conversation's close button. */
const CLOSE_WIDTH = 28;
/** The close button's corners. */
const CLOSE_RADIUS = 6;
/** The conversation's card: the space inside it and between the text
 * and the close button, its blur, its corners, and its shadow. */
const CARD_PADDING = 12;
const CARD_GAP = 4;
const CARD_BLUR = 24;
const CARD_RADIUS = 12;
const CARD_SHADOW = shadow(rgba(0, 0, 0, 0.35), 0, 6, 20);
/** The corners of the field under an app, and of the Undo button: those
 * of the text fields in Settings and the built-in apps' sheets. */
const FIELD_RADIUS = 8;
/** The space at each side of the words in a field without a key. */
const MISSING_PADDING = 10;
/** The space between the field's edges and its text: the default of
 * ViewWire's TextField, given here so that the placeholder's label lines
 * up with the text, at the same space from the left. */
export const TEXT_PADDING = { x: 10, y: 8 } as const;
/** The opacity of the field under an app without a key, grayed out. */
const MISSING_OPACITY = 0.5;

/** The home screen's field, where the user describes an app for a model
 * to write (WireOS's design decision 35): a pill, as a phone's search
 * bar on its home screen, centered near the bottom, with margins. */
export const PILL_HEIGHT = 48;
/** At most this wide, and this far from the sides of the screen. */
export const PILL_MAX_WIDTH = 640;
export const PILL_MARGIN = 24;
/** At least this wide, however narrow the screen: room for the mark and
 * a few words. */
const PILL_MIN_WIDTH = 120;
/** The pill's shadow, which lifts it off the home screen: the card's,
 * so that the two lift alike. */
const PILL_SHADOW = CARD_SHADOW;
/** The blur of what is behind the pill, so that the photo's reeds do not
 * show through it sharp behind its words: the card's, so that the two
 * look alike. */
const PILL_BLUR = CARD_BLUR;
/** The space before the pill's mark, inside its rounded end, and after
 * the text; and between the mark and the text. */
const PILL_PADDING_LEFT = 16;
const PILL_PADDING_RIGHT = 12;
const PILL_MARK_GAP = 4;
/** The size of the mark, larger than the text beside it. */
const PILL_MARK_SIZE = 18;
/** The space at each side of the line under the pill, so that it stays
 * under the pill's straight part. */
const PILL_STATUS_INSET = 16;
/** What the pill's leading mark is. */
export const PILL_MARK = "\u2726";
const PILL = rgba(0.13, 0.14, 0.18, 0.78);

/** What the field says without an OpenRouter API key, and where to give
 * one. */
export const KEY_MISSING = "Missing OpenRouter API key";
export const KEY_HINT =
  "Give your own in Settings \u203a System, or put the server's in its key file";
/** The home screen's placeholder. */
export const HOME_PLACEHOLDER = "Create an app for me\u2026";
/** The placeholder of the field under an AI-generated app, which changes
 * the app (WireOS's design decision 38). */
export const CHANGE_PLACEHOLDER = "Change this app\u2026";
/** The button beside that field that goes back to the version before the
 * last change, and its width. */
export const UNDO = "Undo";
const UNDO_WIDTH = 64;

const TEXT = hex(0xe6e9ef);
const DIM = hex(0x8b93a1);
/** The line under the home screen's pill, which is on the photo: a
 * lighter gray than `DIM`, in a capsule of dark frosted glass, whose
 * blur and tint calm the reeds behind it, and whose padding and round
 * ends fit the line's font. Picked by eye on the photo. */
const ON_PHOTO = hex(0xc9ced8);
const CAPSULE = rgba(0.08, 0.09, 0.12, 0.55);
const CAPSULE_BLUR = 16;
const CAPSULE_PADDING_X = 10;
const CAPSULE_PADDING_Y = 3;
/** Larger than half the capsule's height, which the display clamps it
 * to, so that its ends are round. */
const CAPSULE_RADIUS = STATUS_SIZE * 2;
/** The gray of a placeholder: the text's color at the opacity that the
 * web display's stylesheet gives the control's placeholder, 0.45, so
 * that the label in its place looks the same. */
export const PLACEHOLDER_ALPHA = 0.45;
const PLACEHOLDER = { ...TEXT, alpha: PLACEHOLDER_ALPHA };
/** The rainbow that slides through the placeholder's letters, from red
 * to violet: light tints, which read on the field's dark grounds at
 * least as well as the placeholder's gray, so that the words stay
 * legible while it passes. Picked by eye, after Material Design's A100
 * and A200 tints. */
export const FIELD_RAINBOW = [
  hex(0xff8a80),
  hex(0xffbe76),
  hex(0xffe57f),
  hex(0xa5f2a0),
  hex(0x80d8ff),
  hex(0xc3a6ff),
];
const FAILED = hex(0xff8a80);
/** The cache share in the line under the field, when it is low. */
const CACHE_LOW = hex(0xff5f57);
const STRIP = rgba(0.12, 0.13, 0.16, 0.92);
const CARD = rgba(0.16, 0.18, 0.22, 0.9);
const FIELD = rgba(1, 1, 1, 0.1);
const CLEAR = rgba(0, 0, 0, 0);

/** How long the sheen takes to cross the field: picked to read as work
 * going on, not as an alarm. */
export const SHEEN_MS = 1800;
/** The width of the sheen's band, as a share of the field's. */
const SHEEN_SHARE = 0.4;
/** How long the glow takes to brighten; it dims as long. Picked a
 * little faster than the sheen, so that asking looks unlike working. */
export const GLOW_MS = 1400;
/** The glow's opacity and blur at its brightest and at its dimmest. */
const GLOW_BRIGHT_ALPHA = 0.85;
const GLOW_BRIGHT_BLUR = 14;
const GLOW_DIM_ALPHA = 0.15;
const GLOW_DIM_BLUR = 4;
const SHEEN: Transition = { durationMs: SHEEN_MS, plays: "forever" };
/** The sheen's band, from its start to its end: transparent, the app's
 * color, white, a violet, and transparent again, each stop at its place
 * across the band and its opacity. Picked by eye. */
const SHEEN_ACCENT_STOP = 0.35;
const SHEEN_ACCENT_ALPHA = 0.35;
const SHEEN_WHITE = rgba(1, 1, 1, 0.28);
const SHEEN_VIOLET_STOP = 0.65;
const SHEEN_VIOLET = rgba(0.55, 0.45, 1, 0.3);
/** How long after every band of light's moment the rainbow slides
 * through the empty field's placeholder: after the band has crossed the
 * home screen's icons, one after another, which with the six icons the
 * system comes with is the launcher's SHINE_STAGGER_MS of 80 ms five
 * times and a sweep of 350 ms, 750 ms, rounded up. Picked for that
 * order; the system UI does not know how many icons there are. */
export const FIELD_SHINE_DELAY_MS = 800;
/** How long the rainbow takes to cross the placeholder: long enough for
 * its colors to be seen moving through the letters, and quicker than
 * the sheen, so that it reads as a glint and not as work. Picked by
 * eye. */
export const FIELD_SHINE_SWEEP_MS = 1200;
const GLOW: Transition = {
  durationMs: GLOW_MS,
  plays: "forever",
  autoreverse: true,
  easing: easing.EASE_IN_OUT,
};

/** The conversation's scroll view, to show its end. */
export const CONVERSATION = ScrollId.create();
/** The field, to give it the focus. */
export const FIELD_ID = FieldId.create();

/** How far the agent is, "42 s \u00b7 ~12,345 tokens": the time since
 * the prompt began, and its tokens so far, with a tilde while some are
 * estimated from what streams; no tokens before any are counted. */
export function workingText(working: PromptWorking): string {
  const seconds = Math.floor(working.seconds);
  const time =
    seconds < 60
      ? `${seconds} s`
      : `${Math.floor(seconds / 60)} min ${seconds % 60} s`;
  if (working.tokens <= 0) {
    return time;
  }
  const tokens = Math.round(working.tokens).toLocaleString("en-US");
  return `${time} \u00b7 ${working.approximate ? "~" : ""}${tokens} tokens`;
}

/** The share of the prompts' tokens read from the cache, in percent,
 * below which the line under the field says it in red: most of a
 * conversation's prompt is the same from one request to the next, and a
 * lower share means the cache is being missed and paid for. */
export const CACHE_LOW_PERCENT = 80;

/** The words of `usage`'s cache share, "72% cached", and its percent;
 * nothing if no prompt tokens were counted. */
function cacheShare(
  usage: PromptUsage,
): { readonly text: string; readonly percent: number } | undefined {
  if (usage.promptTokens <= 0) {
    return undefined;
  }
  const share = Math.min(usage.cachedTokens / usage.promptTokens, 1);
  const percent = Math.round(share * 100);
  return { text: `${percent}% cached`, percent };
}

/** The words of `usage`'s cache share if it is low enough to be said in
 * red. */
export function lowCacheText(
  usage: PromptUsage | undefined,
): string | undefined {
  const share = usage === undefined ? undefined : cacheShare(usage);
  return share !== undefined && share.percent < CACHE_LOW_PERCENT
    ? share.text
    : undefined;
}

/** How much more than a prompt's cost the connection's total must be to
 * be said apart: far under what is shown, a ten-thousandth of a dollar,
 * so that only the rounding of floating-point sums is ignored. */
const COST_EPSILON = 1e-9;

/** What a prompt cost, as the line under the field says it: the model,
 * the tokens, the share of the prompts' tokens that the provider read
 * from its cache, the dollars, and the connection's total when there
 * was more than this prompt. */
export function costText(
  usage: PromptUsage,
  total: { readonly cost: number },
): string {
  // Below a cent, four decimals, so that a cheap prompt does not read
  // as $0.000; above, three, a tenth of a cent.
  const dollars = (cost: number) =>
    `$${cost < 0.01 ? cost.toFixed(4) : cost.toFixed(3)}`;
  const tokens = usage.tokens.toLocaleString("en-US");
  const parts = [usage.model, `${tokens} tokens`];
  const share = cacheShare(usage);
  if (share !== undefined) {
    parts.push(share.text);
  }
  parts.push(dollars(usage.cost));
  if (total.cost > usage.cost + COST_EPSILON) {
    parts.push(`${dollars(total.cost)} in all`);
  }
  return parts.filter((part) => part !== "").join(" \u00b7 ");
}

/** A line of the conversation, and how it is drawn. */
interface Line {
  readonly text: string;
  readonly color: ReturnType<typeof hex>;
}

/** The lines of `exchanges`, within `width`. */
export function conversationLines(
  exchanges: readonly PromptExchange[],
  width: number,
): Line[] {
  const lines: Line[] = [];
  const add = (text: string, color: Line["color"]) => {
    for (const line of wrap(text, width, FONT_SIZE)) {
      lines.push({ text: line, color });
    }
  };
  for (const exchange of exchanges) {
    add(`\u203a ${exchange.prompt}`, DIM);
    // What was done, before the reply that says it was, as it happened:
    // the steps of a prompt stay under it, and never read as the next
    // prompt's.
    for (const done of doneSteps(exchange.done)) {
      add(`\u2713 ${done}`, DIM);
    }
    if (exchange.reply !== "") {
      add(exchange.reply, exchange.failed ? FAILED : TEXT);
    }
    if (exchange.doing !== undefined) {
      add(`${exchange.doing}\u2026`, DIM);
    }
    if (exchange.hint !== undefined) {
      add(exchange.hint, DIM);
    }
  }
  return lines;
}

/** The steps of what was done, each once, in the order first done, with
 * how many times if more than once: "Replace a note \u00d72". */
export function doneSteps(done: readonly string[]): string[] {
  const counts = new Map<string, number>();
  for (const step of done) {
    counts.set(step, (counts.get(step) ?? 0) + 1);
  }
  return [...counts].map(([step, count]) =>
    count === 1 ? step : `${step} \u00d7${count}`,
  );
}

/** The prompt field's state that is the system UI's own: what the user
 * is typing, whether the conversation is open, and a refusal. */
export class PromptArea {
  view: PromptView | undefined;
  draft = "";
  /** Whether the field has the keyboard focus. */
  focused = false;
  expanded = false;
  refusal: string | undefined;
  /** Whether the conversation was open when the app began to ask its
   * user, to open it again after. */
  private openBeforeAsking = false;

  /** Takes what the service says of the field. The conversation opens
   * as the agent starts to work or to wait for a reply, closes while the
   * app asks the user, and closes when the work is done, unless the
   * reply is longer than the one line. */
  follow(next: PromptView | undefined, width: number): void {
    const before = this.view;
    this.view = next;
    if (next === undefined) {
      this.expanded = false;
      return;
    }
    const otherApp = before?.app.name !== next.app.name;
    if (otherApp) {
      // Another app's field starts closed: what was open was the other
      // conversation, such as the home screen's that made this app.
      this.draft = "";
      this.refusal = undefined;
      this.expanded = false;
    }
    const asks = next.appAsks === true;
    const asked = !otherApp && before?.appAsks === true;
    if (asks) {
      if (!asked) {
        this.openBeforeAsking = this.expanded;
        this.expanded = false;
      }
      return;
    }
    if (asked) {
      // Open again if it was, or if the user opened it meanwhile.
      this.expanded ||= this.openBeforeAsking;
      if (next.state !== "idle") {
        return;
      }
    }
    if (next.state !== "idle") {
      if (otherApp || before?.state !== next.state) {
        this.expanded = true;
      }
    } else if (before?.state === "working") {
      // Open while the reply does not fit whole in the line, beside the
      // cost, so that no answer is only ever seen cut.
      const reply = next.exchanges.at(-1)?.reply ?? "";
      const cost = next.usage
        ? ` \u00b7 ${costText(next.usage, next.total)}`
        : "";
      const room = width - 2 * MARGIN - widthOf(cost, STATUS_SIZE);
      this.expanded =
        reply.includes("\n") || wrap(reply, room, STATUS_SIZE, 1)[0] !== reply;
    }
  }

  /** The text to send, if the user may send one now. Clears the field. */
  submit(): string | undefined {
    const text = this.draft.trim();
    if (
      this.view === undefined ||
      this.view.keyMissing === true ||
      this.view.state === "working" ||
      text === ""
    ) {
      return undefined;
    }
    this.draft = "";
    this.refusal = undefined;
    this.expanded = true;
    return text;
  }

  /** The line under the field. */
  private status(view: PromptView, width: number): string {
    if (view.keyMissing === true) {
      return KEY_HINT;
    }
    if (this.refusal !== undefined) {
      return this.refusal;
    }
    const last = view.exchanges.at(-1);
    const cost = view.usage ? costText(view.usage, view.total) : "";
    switch (view.state) {
      case "working": {
        // The open conversation says what is being done; the line does
        // not say it again. Either way it says how far the agent is,
        // which moves every second, so that a model that thinks for a
        // long time before it writes does not look stuck.
        const what = this.expanded
          ? view.model
          : (last?.doing ?? "Working\u2026");
        const far = last?.working ? workingText(last.working) : "";
        return far === "" ? what : `${what} \u00b7 ${far}`;
      }
      case "asking":
        return ["Waiting for your reply", cost]
          .filter((part) => part !== "")
          .join(" \u00b7 ");
      case "idle":
        if (!this.expanded && last !== undefined) {
          // The cost is kept whole, and the reply cut to what is left.
          const tail = cost === "" ? "" : ` \u00b7 ${cost}`;
          const room = width - widthOf(tail, STATUS_SIZE);
          const reply = wrap(
            last.reply.split("\n")[0] ?? "",
            room,
            STATUS_SIZE,
            1,
          )[0];
          return reply === undefined || reply === "" ? cost : `${reply}${tail}`;
        }
        return cost === "" ? view.model : cost;
    }
  }

  /** The line under the field, `line`. On the home screen's photo,
   * `onPhoto`, it is in a capsule of dark frosted glass, as wide as its
   * words and lighter, which keeps it legible on the busy reeds of the
   * photo. */
  private statusLine<Msg>(
    view: PromptView,
    line: string,
    centered: boolean,
    onPhoto = false,
  ): View<Msg> {
    if (!onPhoto || line === "") {
      return this.statusWords<Msg>(view, line, centered, DIM, "fill");
    }
    const words = this.statusWords<Msg>(view, line, centered, ON_PHOTO, "fit");
    const capsule = element<Msg>(
      new Row({
        padding: Insets.symmetric(CAPSULE_PADDING_X, CAPSULE_PADDING_Y),
      }),
      {
        sizing: { width: "fit", height: "fit" },
        style: {
          ...frosted({ blur: CAPSULE_BLUR, tint: CAPSULE }),
          cornerRadius: CAPSULE_RADIUS,
          pointerTransparent: true,
        },
        children: words,
      },
    );
    return element<Msg>(new Row({ horizontal: "center" }), {
      sizing: { width: "fill", height: "fill" },
      style: { pointerTransparent: true },
      children: capsule,
    });
  }

  /** The words of the line under the field, `line`, in `color`, in one
   * label, or in three when it ends with a low cache share, which is
   * drawn in red; as wide as the line, or as the words. */
  private statusWords<Msg>(
    view: PromptView,
    line: string,
    centered: boolean,
    color: Line["color"],
    width: "fill" | "fit",
  ): View<Msg> {
    const label = (text: string, tint: Line["color"], fill: boolean) =>
      element<Msg>(
        new Label(text, {
          font: { size: STATUS_SIZE },
          color: tint,
          ...(centered ? { alignment: HorizontalAlignment.CENTER } : {}),
        }),
        {
          sizing: { width: fill ? width : "fit", height: "fit" },
          style: { pointerTransparent: true },
        },
      );
    const low = view.keyMissing === true ? undefined : lowCacheText(view.usage);
    // The cost is at the end of the line, so the last match is its own,
    // and not words of the reply before it.
    const at = low === undefined ? -1 : line.lastIndexOf(low);
    if (low === undefined || at < 0) {
      return label(line, color, true);
    }
    const before = line.slice(0, at);
    const after = line.slice(at + low.length);
    const parts = [
      ...(before === "" ? [] : [label(before, color, false)]),
      label(low, CACHE_LOW, false),
      ...(after === "" ? [] : [label(after, color, false)]),
    ];
    return element<Msg>(
      new Row({ horizontal: centered ? "center" : "start" }),
      {
        sizing: { width, height: "fit" },
        style: { pointerTransparent: true },
        children: parts,
      },
    );
  }

  /** The conversation over the app, above the field. */
  private conversation<Msg>(
    view: PromptView,
    width: number,
    wrapIn: (message: PromptMsg) => Msg,
    most = VISIBLE_LINES,
  ): View<Msg> {
    const inner = width - 2 * MARGIN - 2 * CARD_PADDING - CLOSE_WIDTH;
    const lines = conversationLines(view.exchanges, inner);
    const shown = Math.min(Math.max(lines.length, 1), most);
    const label = (line: Line) =>
      element<Msg>(
        new Label(line.text, { font: { size: FONT_SIZE }, color: line.color }),
        {
          sizing: { width: "fill", height: LINE_HEIGHT },
          style: { pointerTransparent: true },
        },
      );
    const content = element<Msg>(new Column(), {
      sizing: { width: "fill", height: "fit" },
      children: lines.map(label),
    });
    const scroll = element<Msg>(
      new ScrollView("vertical", { id: CONVERSATION }),
      {
        sizing: { width: "fill", height: shown * LINE_HEIGHT },
        children: content,
      },
    );
    const close = element<Msg>(
      new Button<Msg>(
        "\u2715",
        { background: CLEAR, pressedBackground: FIELD, text: DIM },
        { onTap: wrapIn({ kind: "collapse" }), cornerRadius: CLOSE_RADIUS },
      ),
      { sizing: { width: CLOSE_WIDTH, height: CLOSE_WIDTH } },
    );
    return element<Msg>(
      new Row({
        padding: Insets.all(CARD_PADDING),
        gap: CARD_GAP,
        vertical: "start",
      }),
      {
        sizing: { width: "fill", height: "fit" },
        style: {
          ...frosted({ blur: CARD_BLUR, tint: CARD }),
          cornerRadius: CARD_RADIUS,
          shadow: CARD_SHADOW,
        },
        children: [scroll, close],
      },
    );
  }

  /** The field, with the cue of the state it is in. */
  private field<Msg>(
    view: PromptView,
    width: number,
    wrapIn: (message: PromptMsg) => Msg,
    height = FIELD_HEIGHT,
    radius = FIELD_RADIUS,
  ): View<Msg> {
    const missing = view.keyMissing === true;
    const placeholder = missing
      ? KEY_MISSING
      : view.state === "asking"
        ? "Reply\u2026"
        : view.state === "working"
          ? "Working\u2026"
          : view.place === "home"
            ? HOME_PLACEHOLDER
            : view.place === "change"
              ? CHANGE_PLACEHOLDER
              : `Ask ${view.app.name}\u2026`;
    // Waiting for a prompt, empty and without the focus, the
    // placeholder is a label that a rainbow slides through now and then,
    // beneath the control, whose own placeholder is then empty.
    const shimmers =
      view.state === "idle" && !missing && this.draft === "" && !this.focused;
    const font = { size: FONT_SIZE };
    const field = element<Msg>(
      new TextField<Msg>(this.draft, {
        id: FIELD_ID,
        placeholder: shimmers ? "" : placeholder,
        font,
        color: TEXT,
        padding: TEXT_PADDING,
        onChange: (text) => wrapIn({ kind: "draft", text }),
        onFocus: (focused) => wrapIn({ kind: "focus", focused }),
        onSubmit: () => wrapIn({ kind: "submit" }),
      }),
      { sizing: { width: "fill", height } },
    );
    const words = (label: View<Msg>[], padding: number) =>
      element<Msg>(
        new Row({
          padding: { left: padding, right: padding, top: 0, bottom: 0 },
          vertical: "center",
        }),
        {
          sizing: { width: "fill", height },
          style: { pointerTransparent: true },
          children: label,
        },
      );
    const shimmer = new ShineLabel(placeholder, {
      font,
      color: PLACEHOLDER,
      colors: FIELD_RAINBOW,
      delayMs: FIELD_SHINE_DELAY_MS,
      sweepMs: FIELD_SHINE_SWEEP_MS,
    });
    // Without a key, nothing to type in: the words alone, grayed out.
    // With one, the label's place is there in every state, so that the
    // field stays the same field, and keeps the focus, as it comes and
    // goes.
    const input = missing
      ? words(
          [element<Msg>(new Label(placeholder, { font, color: DIM }))],
          MISSING_PADDING,
        )
      : element<Msg>(new Stack({ horizontal: "start" }), {
          sizing: { width: "fill", height },
          children: [
            words(shimmers ? [element<Msg>(shimmer)] : [], TEXT_PADDING.x),
            field,
          ],
        });
    const accent = missing ? DIM : hex(view.app.color);
    // The cues are keyed by the state, so that each starts its animation
    // as the state begins; the text field is not, so that it stays the
    // same field, and keeps the keyboard focus, from a prompt to the
    // model's question and the reply.
    const cue = (child: View<Msg>, clips: boolean) =>
      element<Msg>(new Stack({ horizontal: "start" }), {
        sizing: { width: "fill", height },
        style: {
          pointerTransparent: true,
          clipsChildren: clips,
          cornerRadius: radius,
        },
        children: new Keyed<Msg>([[view.state, child]]),
      });
    const glow =
      view.state === "asking"
        ? {
            style: {
              shadow: shadow(
                { ...accent, alpha: GLOW_BRIGHT_ALPHA },
                0,
                0,
                GLOW_BRIGHT_BLUR,
              ),
            },
            animate: GLOW,
            enterFrom: {
              shadow: shadow(
                { ...accent, alpha: GLOW_DIM_ALPHA },
                0,
                0,
                GLOW_DIM_BLUR,
              ),
            },
          }
        : {};
    const ground = element<Msg>(new Stack(), {
      sizing: { width: "fill", height },
      ...glow,
      style: {
        backgroundColor: view.place === "home" ? PILL : FIELD,
        ...(view.place === "home" ? { backdropBlur: PILL_BLUR } : {}),
        cornerRadius: radius,
        // The pill keeps its glass, which a fainter pill would lose on
        // the photo; its words and mark are gray.
        ...(missing && view.place !== "home"
          ? { opacity: MISSING_OPACITY }
          : {}),
        ...glow.style,
      },
    });
    // A band of colors that moves along the field, again and again: the
    // app's color, white, and a violet, fading in and out at its ends.
    const band = Math.round(width * SHEEN_SHARE);
    const sheen =
      view.state === "working"
        ? element<Msg>(new Stack(), {
            sizing: { width: band, height },
            style: {
              backgroundGradient: linearGradient(
                [0, 0.5],
                [1, 0.5],
                [0, rgba(1, 1, 1, 0)],
                [SHEEN_ACCENT_STOP, { ...accent, alpha: SHEEN_ACCENT_ALPHA }],
                [0.5, SHEEN_WHITE],
                [SHEEN_VIOLET_STOP, SHEEN_VIOLET],
                [1, rgba(1, 1, 1, 0)],
              ),
              transform: { translate: [width, 0, 0] },
            },
            animate: SHEEN,
            enterFrom: { transform: { translate: [-band, 0, 0] } },
          })
        : element<Msg>(new Stack(), { sizing: { width: 0, height: 0 } });
    // The pill has a mark before the text, inside its rounded end.
    const text =
      view.place === "home"
        ? element<Msg>(
            new Row({
              gap: PILL_MARK_GAP,
              padding: {
                left: PILL_PADDING_LEFT,
                right: PILL_PADDING_RIGHT,
                top: 0,
                bottom: 0,
              },
            }),
            {
              sizing: { width: "fill", height },
              children: [
                element<Msg>(
                  new Label(PILL_MARK, {
                    font: { size: PILL_MARK_SIZE },
                    color: accent,
                  }),
                  { style: { pointerTransparent: true } },
                ),
                input,
              ],
            },
          )
        : input;
    return element<Msg>(new Stack({ horizontal: "start" }), {
      sizing: { width: "fill", height },
      children: [cue(ground, false), cue(sheen, true), text],
    });
  }

  /** The field under an app, `width` wide, and beside it, under an
   * AI-generated app with a version before the one that runs, the
   * button that goes back to it, while nothing runs. */
  private fieldRow<Msg>(
    view: PromptView,
    width: number,
    wrapIn: (message: PromptMsg) => Msg,
  ): View<Msg> {
    const undo =
      view.canUndo === true &&
      view.state !== "working" &&
      view.keyMissing !== true;
    if (!undo) {
      return this.field(view, width, wrapIn);
    }
    const button = element<Msg>(
      new Button<Msg>(
        UNDO,
        { background: FIELD, pressedBackground: STRIP, text: TEXT },
        { onTap: wrapIn({ kind: "undo" }), cornerRadius: FIELD_RADIUS },
      ),
      { sizing: { width: UNDO_WIDTH, height: FIELD_HEIGHT } },
    );
    const fieldWidth = width - UNDO_WIDTH - MARGIN;
    return element<Msg>(new Row({ gap: MARGIN }), {
      sizing: { width: "fill", height: FIELD_HEIGHT },
      children: [
        element<Msg>(new Stack(), {
          sizing: { width: fieldWidth, height: FIELD_HEIGHT },
          children: this.field(view, fieldWidth, wrapIn),
        }),
        button,
      ],
    });
  }

  /** The home screen's field: a pill, centered at the bottom with
   * margins, over the home screen, with the line of its status under
   * it and the conversation above it when it is open. Nothing else is
   * drawn, and presses beside it go to the home screen. */
  private renderHome<Msg>(
    view: PromptView,
    width: number,
    wrapIn: (message: PromptMsg) => Msg,
  ): View<Msg> {
    const pillWidth = Math.max(
      Math.min(width - 2 * PILL_MARGIN, PILL_MAX_WIDTH),
      PILL_MIN_WIDTH,
    );
    const statusWidth = pillWidth - 2 * PILL_STATUS_INSET;
    const line = wrap(
      this.status(view, statusWidth),
      statusWidth,
      STATUS_SIZE,
      1,
    )[0];
    const status = element<Msg>(
      new MenuRow<Msg>(wrapIn({ kind: "expand" }), {
        hover: CLEAR,
        pressed: FIELD,
      }),
      {
        sizing: {
          width: pillWidth,
          height: view.height - PILL_HEIGHT - 2 * MARGIN,
        },
        children: this.statusLine<Msg>(view, line ?? "", true, true),
      },
    );
    const pill = element<Msg>(new Stack(), {
      sizing: { width: pillWidth, height: PILL_HEIGHT },
      style: { shadow: PILL_SHADOW },
      children: this.field(
        view,
        pillWidth,
        wrapIn,
        PILL_HEIGHT,
        PILL_HEIGHT / 2,
      ),
    });
    const children: [string, View<Msg>][] = [
      ["pill", pill],
      ["status", status],
    ];
    if (this.expanded) {
      children.unshift([
        "conversation",
        element<Msg>(
          new Stack({ padding: { left: 0, right: 0, top: 0, bottom: MARGIN } }),
          {
            sizing: { width: pillWidth, height: "fit" },
            style: { pointerTransparent: true },
            children: this.conversation(view, pillWidth, wrapIn),
          },
        ),
      ]);
    }
    const column = element<Msg>(
      new Column({ vertical: "end", horizontal: "center" }),
      {
        sizing: { width: "fill", height: "fill" },
        style: { pointerTransparent: true },
        children: new Keyed<Msg>(children),
      },
    );
    const statusHeight = view.height - PILL_HEIGHT - 2 * MARGIN;
    return this.withEmbers(
      view,
      { width: pillWidth, height: PILL_HEIGHT, below: statusHeight },
      column,
    );
  }

  /** `content`, with the embers that rise over it while the agent
   * works, out of an area `width` by `height` centered across the
   * viewport and `below` above its bottom. Keyed, so that `content`, and
   * the field in it, stay the same widgets as the embers come and go. */
  private withEmbers<Msg>(
    view: PromptView,
    area: {
      readonly width: number;
      readonly height: number;
      readonly below: number;
    },
    content: View<Msg>,
  ): View<Msg> {
    const accent = hex(view.app.color);
    const source =
      view.state === "working" && view.appAsks !== true
        ? element<Msg>(new Embers([accent, SHEEN_WHITE, SHEEN_VIOLET]), {
            sizing: { width: area.width, height: area.height },
          })
        : element<Msg>(new Stack(), { sizing: { width: 0, height: 0 } });
    const gap = element<Msg>(new Stack(), {
      sizing: { width: 0, height: area.below },
      style: { pointerTransparent: true },
    });
    const embers = element<Msg>(
      new Column({ vertical: "end", horizontal: "center" }),
      {
        sizing: { width: "fill", height: "fill" },
        style: { pointerTransparent: true },
        children: new Keyed<Msg>([
          [view.state, source],
          ["gap", gap],
        ]),
      },
    );
    return element<Msg>(new Stack(), {
      sizing: { width: "fill", height: "fill" },
      style: { pointerTransparent: true },
      children: new Keyed<Msg>([
        ["content", content],
        ["embers", embers],
      ]),
    });
  }

  /** The field's strip, and the conversation above it if it is open,
   * at the bottom of a viewport `width` wide. */
  render<Msg>(width: number, wrapIn: (message: PromptMsg) => Msg): View<Msg> {
    const view = this.view;
    if (view === undefined) {
      return element<Msg>(new Stack(), {
        sizing: { width: "fill", height: "fill" },
        style: { pointerTransparent: true },
      });
    }
    if (view.place === "home") {
      return this.renderHome(view, width, wrapIn);
    }
    const room = width - 2 * MARGIN;
    const line = wrap(this.status(view, room), room, STATUS_SIZE, 1)[0];
    // A tap on the line opens the conversation.
    const status = element<Msg>(
      new MenuRow<Msg>(wrapIn({ kind: "expand" }), {
        hover: CLEAR,
        pressed: FIELD,
      }),
      {
        sizing: {
          width: "fill",
          height: view.height - FIELD_HEIGHT - (3 * MARGIN) / 2,
        },
        children: this.statusLine<Msg>(view, line ?? "", false),
      },
    );
    const strip = element<Msg>(
      new Column({
        padding: {
          left: MARGIN,
          right: MARGIN,
          top: MARGIN / 2,
          bottom: MARGIN,
        },
      }),
      {
        sizing: { width: "fill", height: view.height },
        style: { backgroundColor: STRIP },
        children: [status, this.fieldRow(view, width - 2 * MARGIN, wrapIn)],
      },
    );
    // Keyed, so that the strip, and the field in it, stay the same
    // widgets as the conversation opens and closes above them.
    const children: [string, View<Msg>][] = [["strip", strip]];
    if (this.expanded) {
      const asks = view.appAsks === true;
      const conversation = element<Msg>(
        new Stack({ padding: Insets.symmetric(MARGIN, MARGIN) }),
        {
          sizing: { width: "fill", height: "fit" },
          style: { pointerTransparent: true },
          children: this.conversation(
            view,
            width,
            wrapIn,
            asks ? ASKING_LINES : VISIBLE_LINES,
          ),
        },
      );
      if (asks) {
        // At the top, over the app's header, and as far from the app's
        // dialog's buttons, at the foot of the dialog, as it can be.
        const gap = element<Msg>(new Stack(), {
          sizing: { width: "fill", height: "fill" },
          style: { pointerTransparent: true },
        });
        children.unshift(["conversation", conversation], ["gap", gap]);
      } else {
        children.unshift(["conversation", conversation]);
      }
    }
    const column = element<Msg>(new Column({ vertical: "end" }), {
      sizing: { width: "fill", height: "fill" },
      style: { pointerTransparent: true },
      children: new Keyed<Msg>(children),
    });
    // Out of the field, past the line above it, over the bottom of the
    // app or the card.
    return this.withEmbers(
      view,
      { width: width - 2 * MARGIN, height: FIELD_HEIGHT, below: MARGIN },
      column,
    );
  }
}
