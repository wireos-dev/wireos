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
// The field shows what the agent does without words: while it works, a
// sheen of a few colors moves along the field; while the model waits
// for the user's reply, the field glows slowly in the app's color. Both
// are animations of layers, which the display plays on its own clock.

import {
  Button,
  Column,
  FieldId,
  Insets,
  Keyed,
  Label,
  Row,
  ScrollView,
  ScrollId,
  Stack,
  TextField,
  type Transition,
  type View,
  element,
  frosted,
  hex,
  linearGradient,
  rgba,
  shadow,
} from "viewwire";
import type { PromptExchange, PromptUsage, PromptView } from "wireos";
import { MenuRow } from "./row.ts";
import { widthOf, wrap } from "./wrap.ts";

/** What the prompt's widgets send. */
export type PromptMsg =
  | { readonly kind: "draft"; readonly text: string }
  | { readonly kind: "submit" }
  | { readonly kind: "collapse" }
  | { readonly kind: "expand" };

export const FIELD_HEIGHT = 36;
export const LINE_HEIGHT = 18;
const FONT_SIZE = 14;
const STATUS_SIZE = 12;
const MARGIN = 8;
/** The most lines the conversation shows before it scrolls. */
export const VISIBLE_LINES = 6;
const CLOSE_WIDTH = 28;

const TEXT = hex(0xe6e9ef);
const DIM = hex(0x8b93a1);
const FAILED = hex(0xff8a80);
const STRIP = rgba(0.12, 0.13, 0.16, 0.92);
const CARD = rgba(0.16, 0.18, 0.22, 0.9);
const FIELD = rgba(1, 1, 1, 0.1);
const CLEAR = rgba(0, 0, 0, 0);

/** The sheen's colors, and how long it takes to cross the field. */
export const SHEEN_MS = 1800;
/** How long the glow takes to brighten; it dims as long. */
export const GLOW_MS = 1400;
const SHEEN: Transition = { durationMs: SHEEN_MS, plays: "forever" };
const GLOW: Transition = {
  durationMs: GLOW_MS,
  plays: "forever",
  autoreverse: true,
  easing: { x1: 0.42, y1: 0, x2: 0.58, y2: 1 },
};

/** The conversation's scroll view, to show its end. */
export const CONVERSATION = ScrollId.create();
/** The field, to give it the focus. */
export const FIELD_ID = FieldId.create();

/** What a prompt cost, as the line under the field says it: the model,
 * the tokens, the dollars, and the connection's total when there was
 * more than this prompt. */
export function costText(
  usage: PromptUsage,
  total: { readonly cost: number },
): string {
  const dollars = (cost: number) =>
    `$${cost < 0.01 ? cost.toFixed(4) : cost.toFixed(3)}`;
  const tokens = usage.tokens.toLocaleString("en-US");
  const parts = [usage.model, `${tokens} tokens`, dollars(usage.cost)];
  if (total.cost > usage.cost + 1e-9) {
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
    if (exchange.reply !== "") {
      add(exchange.reply, exchange.failed ? FAILED : TEXT);
    }
    for (const done of exchange.done) {
      add(`\u2713 ${done}`, DIM);
    }
    if (exchange.doing !== undefined) {
      add(`${exchange.doing}\u2026`, DIM);
    }
  }
  return lines;
}

/** The prompt field's state that is the system UI's own: what the user
 * is typing, whether the conversation is open, and a refusal. */
export class PromptArea {
  view: PromptView | undefined;
  draft = "";
  expanded = false;
  refusal: string | undefined;

  /** Takes what the service says of the field. The conversation opens
   * while the agent works or waits for a reply, and closes when the
   * work is done, unless the reply is longer than the one line. */
  follow(next: PromptView | undefined, width: number): void {
    const before = this.view;
    this.view = next;
    if (next === undefined) {
      this.expanded = false;
      return;
    }
    if (before?.app.name !== next.app.name) {
      this.draft = "";
      this.refusal = undefined;
    }
    if (next.state !== "idle") {
      this.expanded = true;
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
    if (this.refusal !== undefined) {
      return this.refusal;
    }
    const last = view.exchanges.at(-1);
    const cost = view.usage ? costText(view.usage, view.total) : "";
    switch (view.state) {
      case "working":
        return last?.doing ?? "Working\u2026";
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

  /** The conversation over the app, above the field. */
  private conversation<Msg>(
    view: PromptView,
    width: number,
    wrapIn: (message: PromptMsg) => Msg,
  ): View<Msg> {
    const inner = width - 2 * MARGIN - 24 - CLOSE_WIDTH;
    const lines = conversationLines(view.exchanges, inner);
    const shown = Math.min(Math.max(lines.length, 1), VISIBLE_LINES);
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
        { onTap: wrapIn({ kind: "collapse" }), cornerRadius: 6 },
      ),
      { sizing: { width: CLOSE_WIDTH, height: CLOSE_WIDTH } },
    );
    return element<Msg>(
      new Row({ padding: Insets.all(12), gap: 4, vertical: "start" }),
      {
        sizing: { width: "fill", height: "fit" },
        style: {
          ...frosted({ blur: 24, tint: CARD }),
          cornerRadius: 12,
          shadow: shadow(rgba(0, 0, 0, 0.35), 0, 6, 20),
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
  ): View<Msg> {
    const placeholder =
      view.state === "asking"
        ? "Reply\u2026"
        : view.state === "working"
          ? "Working\u2026"
          : `Ask ${view.app.name}\u2026`;
    const input = element<Msg>(
      new TextField<Msg>(this.draft, {
        id: FIELD_ID,
        placeholder,
        font: { size: FONT_SIZE },
        color: TEXT,
        onChange: (text) => wrapIn({ kind: "draft", text }),
        onSubmit: () => wrapIn({ kind: "submit" }),
      }),
      { sizing: { width: "fill", height: FIELD_HEIGHT } },
    );
    const accent = hex(view.app.color);
    // The cues are keyed by the state, so that each starts its animation
    // as the state begins; the text field is not, so that it stays the
    // same field, and keeps the keyboard focus, from a prompt to the
    // model's question and the reply.
    const cue = (child: View<Msg>, clips: boolean) =>
      element<Msg>(new Stack({ horizontal: "start" }), {
        sizing: { width: "fill", height: FIELD_HEIGHT },
        style: {
          pointerTransparent: true,
          clipsChildren: clips,
          cornerRadius: 10,
        },
        children: new Keyed<Msg>([[view.state, child]]),
      });
    const glow =
      view.state === "asking"
        ? {
            style: { shadow: shadow({ ...accent, alpha: 0.85 }, 0, 0, 14) },
            animate: GLOW,
            enterFrom: { shadow: shadow({ ...accent, alpha: 0.15 }, 0, 0, 4) },
          }
        : {};
    const ground = element<Msg>(new Stack(), {
      sizing: { width: "fill", height: FIELD_HEIGHT },
      ...glow,
      style: { backgroundColor: FIELD, cornerRadius: 10, ...glow.style },
    });
    // A band of colors that moves along the field, again and again.
    const band = Math.round(width * 0.4);
    const sheen =
      view.state === "working"
        ? element<Msg>(new Stack(), {
            sizing: { width: band, height: FIELD_HEIGHT },
            style: {
              backgroundGradient: linearGradient(
                [0, 0.5],
                [1, 0.5],
                [0, rgba(1, 1, 1, 0)],
                [0.35, { ...accent, alpha: 0.35 }],
                [0.5, rgba(1, 1, 1, 0.28)],
                [0.65, rgba(0.55, 0.45, 1, 0.3)],
                [1, rgba(1, 1, 1, 0)],
              ),
              transform: { translate: [width, 0, 0] },
            },
            animate: SHEEN,
            enterFrom: { transform: { translate: [-band, 0, 0] } },
          })
        : element<Msg>(new Stack(), { sizing: { width: 0, height: 0 } });
    return element<Msg>(new Stack({ horizontal: "start" }), {
      sizing: { width: "fill", height: FIELD_HEIGHT },
      children: [cue(ground, false), cue(sheen, true), input],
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
        children: element<Msg>(
          new Label(line ?? "", { font: { size: STATUS_SIZE }, color: DIM }),
          {
            sizing: { width: "fill", height: "fit" },
            style: { pointerTransparent: true },
          },
        ),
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
        children: [status, this.field(view, width - 2 * MARGIN, wrapIn)],
      },
    );
    // Keyed, so that the strip, and the field in it, stay the same
    // widgets as the conversation opens and closes above them.
    const children: [string, View<Msg>][] = [["strip", strip]];
    if (this.expanded) {
      children.unshift([
        "conversation",
        element<Msg>(new Stack({ padding: Insets.symmetric(MARGIN, MARGIN) }), {
          sizing: { width: "fill", height: "fit" },
          style: { pointerTransparent: true },
          children: this.conversation(view, width, wrapIn),
        }),
      ]);
    }
    return element<Msg>(new Column({ vertical: "end" }), {
      sizing: { width: "fill", height: "fill" },
      style: { pointerTransparent: true },
      children: new Keyed<Msg>(children),
    });
  }
}
