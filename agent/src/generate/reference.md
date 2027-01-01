# Writing a WireOS app

A WireOS app is a TypeScript program that runs in a sandbox on a server,
on Bun, and draws on the user's screen through ViewWire: it describes
widgets, and the user's display draws them. Write it with the packages
`viewwire` (the widgets) and `wireos` (the system), and nothing else:
no other package can be imported, there is no `npm install`, no file
system to keep things in, no `fetch`, no `setTimeout` for the UI, and no
browser: there is no DOM and no HTML. JavaScript runs without a JIT, so
keep the work per tick small.

## The shape of an app

`src/main.ts` starts the app. The app is a class that implements
`App<Msg>`: its state is in its fields, `update` changes the state for a
message, and `view` describes the widgets for the state. `view` is
called again after every message and tick, and the library updates only
what changed. A message is a plain value, usually a union of objects
tagged by `kind`.

```ts
import {
  type App,
  Button,
  type ButtonStyle,
  Column,
  Label,
  Stack,
  type View,
  element,
  hex,
  serveOnStdin,
  unreachable,
} from "viewwire";

type Msg = { readonly kind: "add" } | { readonly kind: "reset" };

const BUTTON: ButtonStyle = {
  background: hex(0x2f6fed),
  pressedBackground: hex(0x1f4fb5),
  text: hex(0xffffff),
};

class Counter implements App<Msg> {
  private count = 0;

  update(message: Msg): void {
    switch (message.kind) {
      case "add":
        this.count += 1;
        break;
      case "reset":
        this.count = 0;
        break;
      default:
        unreachable(message);
    }
  }

  view(): View<Msg> {
    // The one widget that view returns fills the screen.
    return element<Msg>(new Stack(), {
      style: { backgroundColor: hex(0x1d2b8f) },
      children: element<Msg>(new Column({ gap: 12 }), {
        children: [
          new Label(String(this.count), {
            font: { size: 48, weight: 700 },
            color: hex(0xffffff),
          }),
          new Button("Add", BUTTON, { onTap: { kind: "add" } }),
          this.count > 0 &&
            new Button("Reset", BUTTON, { onTap: { kind: "reset" } }),
        ],
      }),
    });
  }
}

try {
  await serveOnStdin(new Counter());
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exit(1);
}
```

The rules:

- `update(message, commands)` handles every kind; end the `switch` with
  `default: unreachable(message)`.
- `view` only reads the state and builds a new description each time.
  Views are frozen: build new arrays, `[...rows, row]`, never `push`.
- `false` or `undefined` in a list of children is no widget, so
  `shown && view` works.
- Always write `element<Msg>(...)`, with the app's message type: a
  layout widget such as `new Stack()` sends no message itself, and
  without it TypeScript infers `never` and refuses the children. Write
  `<Msg>` on every generic widget that sends one too: `new
Button<Msg>(...)`, `new TextField<Msg>(...)`, `new Toggle<Msg>(...)`,
  `new Slider<Msg>(...)`, `new Keyed<Msg>(...)`.
- Lengths are logical pixels, x right and y down; times are milliseconds.
- Text that a user sees is in English unless the user wrote in another
  language.

## Views and element

A `View<Msg>` is a widget (`new Label("Hi")`), `element<Msg>(widget, options)`, an array of views, `false`/`undefined`, a `Keyed`, or
`Cell.with(cell, view)` in a grid. `element` takes:

| Option                          | Meaning                                                                                                               |
| ------------------------------- | --------------------------------------------------------------------------------------------------------------------- |
| `children`                      | One view or an array                                                                                                  |
| `sizing`                        | `{ width, height }`, each `"fit"` (default), `"fill"`, or a number; `Sizing.FILL`, `Sizing.FIT`, `Sizing.fixed(w, h)` |
| `style`                         | The look; see Style                                                                                                   |
| `animate`                       | A `Transition`: changes to the style, the widget's colors and values, and its children's frames animate               |
| `enterFrom`                     | A style the widget starts from when it is built, animating to `style`                                                 |
| `itemsEnterFrom`, `itemsExitTo` | Styles (opacity and transform) for children added or removed later, with `animate`                                    |

`new Keyed<Msg>([[key, view], ...])` matches children by key (a string or
number), so rows keep their widgets when the list changes: use it for
every list that grows, shrinks, or reorders.

## Layout widgets

| Widget      | Constructor                                          | Options                                                                                                                                                    |
| ----------- | ---------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Stack       | `new Stack(options)`                                 | children on top of each other; `padding`, `horizontal`, `vertical` (each `"start"`, `"center"`, `"end"`; center by default)                                |
| Row, Column | `new Row(options)`, `new Column(options)`            | `gap`, `padding`, `horizontal`, `vertical`. A child that fills along the axis, or a `Spacer`, takes an equal share of the room left                        |
| Spacer      | `new Spacer()`                                       |                                                                                                                                                            |
| Grid        | `new Grid(rows, columns, gap, { padding })`          | cells of equal size, filled in order; `Cell.with(Cell.at(row, column), view)` or `Cell.with(Cell.span(Cell.at(r, c), rows, columns), view)`                |
| ScrollView  | `new ScrollView("vertical" \| "horizontal", { id })` | exactly one child, which is usually a Column with `sizing: { width: "fill", height: "fit" }`; give the scroll view `sizing: Sizing.FILL` or a fixed height |

`Insets.all(n)`, `Insets.symmetric(horizontal, vertical)`, or `{ left,
top, right, bottom }`. In a Row, `horizontal` places the children as a
group and `vertical` each child; in a Column the other way round. A Row
or Column fits its children unless one fills. To center something on
the screen, put it in a Stack, which centers by default.

## Content and controls

| Widget    | Constructor                                                                                     | Notes                                                                                                                                                                                                                                                                                                                                                  |
| --------- | ----------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Label     | `new Label(text, { font, color, alignment })`                                                   | one line, clipped; `font: { size, weight, family, italic }` (default 16, weight 400, `"sans-serif"`; `"monospace"` exists); `alignment: HorizontalAlignment.LEFT \| CENTER \| RIGHT`; color black by default, so always give one on a dark background. For more lines, use a Column of Labels                                                          |
| Button    | `new Button<Msg>(text, style, { onTap, font, padding, cornerRadius })`                          | `style: { background, pressedBackground, text }`, three colors; `onTap` is the message                                                                                                                                                                                                                                                                 |
| TextField | `new TextField<Msg>(text, { placeholder, onChange, onSubmit, kind, purpose, font, color, id })` | the app keeps the text: pass back what `onChange: (text) => msg` sent, and clear it by passing `""`. `onSubmit: (text) => msg` for Enter. `kind: "singleLine" \| "multiLine"`; `purpose: "text" \| "number" \| "search" \| "email" \| "url"`. It draws no background: give one with `style`, and `sizing: { width: "fill", height: "fit" }` or a width |
| Toggle    | `new Toggle<Msg>(on, { off, on, knob }, { onChange: (on) => msg })`                             | 52 by 32                                                                                                                                                                                                                                                                                                                                               |
| Slider    | `new Slider<Msg>(value, { track, fill, knob }, { onChange: (value) => msg })`                   | value from 0 to 1; 200 wide unless sized                                                                                                                                                                                                                                                                                                               |
| Image     | `new Image(path)`                                                                               | a picture at a path on the WireOS server, such as one that `net.image` gives; it fills the space it is given, so size it                                                                                                                                                                                                                               |
| Keys      | `new Keys<Msg>({ onKey: (event) => msg })`                                                      | takes the keyboard focus and sends each key: `event.key` ("ArrowLeft", "a", " "), `event.phase` ("down" \| "up"), `event.text`, `event.repeat`                                                                                                                                                                                                         |
| Particles | `new Particles(count, [colors], seed, { scattered })`                                           | glowing particles that drift over their area; they burst when `scattered` becomes true                                                                                                                                                                                                                                                                 |

Text is measured by the display: a label that fits its text is a guess
until the display reports its width. Give a fixed or filling width to
text that must line up.

## Style

`style` is a plain object; a property a later view leaves out keeps its
value, so name its default to reset it (`opacity: 1`).

| Property                     | Value                                                                                                                                                    |
| ---------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `backgroundColor`            | `hex(0x2f6fed)`; with an alpha, `{ ...hex(0x2f6fed), alpha: 0.2 }`; `rgba(r, g, b, a)`, all four 0 to 1; `TRANSPARENT`                                   |
| `backgroundGradient`         | `linearGradient([x0, y0], [x1, y1], [0, color], [1, color])`, `radialGradient([cx, cy], [rx, ry], ...stops)`, in fractions of the frame, at most 8 stops |
| `backgroundImage`            | a path, as for `Image`                                                                                                                                   |
| `cornerRadius`               | a number; add `clipsChildren: true` to clip the children to it                                                                                           |
| `shadow`                     | `shadow(color, offsetX, offsetY, radius)`                                                                                                                |
| `opacity`                    | 0 to 1                                                                                                                                                   |
| `transform`                  | `{ translate: [x, y, z], rotateX, rotateY, rotateZ, scale: [x, y], anchor: [x, y] }`, degrees, anchor in fractions                                       |
| `childPerspective`           | a distance such as 800, which gives the children's 3D rotations depth                                                                                    |
| `childLight`                 | `{ direction: [x, y, z], diffuse, ambient, specular, shininess, highlightBrightness }`, light on the children                                            |
| `backfaceVisible`            | false hides a layer turned away, for cards with two faces                                                                                                |
| `pointerTransparent`         | presses go through to what is beneath                                                                                                                    |
| `...frosted({ blur, tint })` | frosted glass over what is behind                                                                                                                        |

Transforms and opacity do not affect layout.

## Animation and time

A `Transition` is `{ durationMs, delayMs, easing, plays, autoreverse }`,
with `easing.EASE_OUT`, `EASE_IN_OUT`, `EASE_OUT_BACK`, `LINEAR`, and
`plays: "forever"` for a loop. The display plays it on its own clock:
give the target style and `animate`, and send nothing while it plays.
Animate with transitions, never by changing a style every tick.

- `commands.after(ms, message)` sends a message later, for timeouts and
  for a countdown's next second. The app holds no timer of its own.
- `tickInterval()` returning a number of milliseconds, and `tick()`,
  update state that changes with time, such as a clock. Return
  `undefined` while nothing changes, so that the app stays idle; never
  tick faster than every 50 ms.
- `connect(send)` gives the app `send`, for messages from outside the
  display, such as the answer of a request: call `send` when a promise
  settles.
- The current time is `new Date()`; `Date.now()` for intervals.

```ts
import {
  type App,
  Button,
  type ButtonStyle,
  type Commands,
  Column,
  HorizontalAlignment,
  Label,
  Stack,
  type View,
  easing,
  element,
  hex,
  serveOnStdin,
  unreachable,
} from "viewwire";

type Msg =
  | { readonly kind: "toggle" }
  | { readonly kind: "second"; readonly run: number };

const BUTTON: ButtonStyle = {
  background: hex(0x2e9e5b),
  pressedBackground: hex(0x1f7a45),
  text: hex(0xffffff),
};

class Countdown implements App<Msg> {
  private left = 25 * 60;
  private running = false;
  /** Counts the starts, so that a second of an earlier run is dropped. */
  private run = 0;

  update(message: Msg, commands: Commands<Msg>): void {
    switch (message.kind) {
      case "toggle":
        this.running = !this.running;
        this.run += 1;
        if (this.running) {
          commands.after(1000, { kind: "second", run: this.run });
        }
        break;
      case "second":
        if (message.run !== this.run || !this.running) {
          break;
        }
        this.left = Math.max(this.left - 1, 0);
        if (this.left === 0) {
          this.running = false;
        } else {
          commands.after(1000, { kind: "second", run: this.run });
        }
        break;
      default:
        unreachable(message);
    }
  }

  view(): View<Msg> {
    const minutes = Math.floor(this.left / 60);
    const seconds = String(this.left % 60).padStart(2, "0");
    return element<Msg>(new Stack(), {
      style: { backgroundColor: hex(0x0f6b5c) },
      children: element<Msg>(new Column({ gap: 16 }), {
        children: [
          element<Msg>(
            new Label(`${minutes}:${seconds}`, {
              font: { size: 64, weight: 600, family: "monospace" },
              alignment: HorizontalAlignment.CENTER,
              color: hex(0xffffff),
            }),
            {
              sizing: { width: 240, height: "fit" },
              style: { opacity: this.running ? 1 : 0.6 },
              animate: { durationMs: 300, easing: easing.EASE_OUT },
            },
          ),
          new Button(this.running ? "Pause" : "Start", BUTTON, {
            onTap: { kind: "toggle" },
          }),
        ],
      }),
    });
  }
}

await serveOnStdin(new Countdown());
```

## A list the user adds to

```ts
import {
  type App,
  Button,
  type ButtonStyle,
  Column,
  Insets,
  Keyed,
  Label,
  Row,
  ScrollId,
  ScrollView,
  Sizing,
  Spacer,
  Stack,
  TextField,
  Toggle,
  type View,
  easing,
  element,
  hex,
  rgba,
  serveOnStdin,
  unreachable,
} from "viewwire";

interface Item {
  readonly id: number;
  readonly title: string;
  readonly done: boolean;
}

type Msg =
  | { readonly kind: "draft"; readonly text: string }
  | { readonly kind: "add" }
  | { readonly kind: "done"; readonly id: number; readonly done: boolean }
  | { readonly kind: "remove"; readonly id: number };

const WHITE = hex(0xffffff);
const ADD: ButtonStyle = {
  background: hex(0x5e5ce6),
  pressedBackground: hex(0x4644b8),
  text: WHITE,
};
const REMOVE: ButtonStyle = {
  background: rgba(1, 1, 1, 0),
  pressedBackground: rgba(1, 1, 1, 0.1),
  text: { ...WHITE, alpha: 0.6 },
};

class List implements App<Msg> {
  private items: readonly Item[] = [];
  private draft = "";
  private next = 1;
  private readonly scroll = ScrollId.create();

  update(message: Msg): void {
    switch (message.kind) {
      case "draft":
        this.draft = message.text;
        break;
      case "add": {
        const title = this.draft.trim();
        if (title !== "") {
          this.items = [...this.items, { id: this.next, title, done: false }];
          this.next += 1;
          this.draft = "";
        }
        break;
      }
      case "done":
        this.items = this.items.map((item) =>
          item.id === message.id ? { ...item, done: message.done } : item,
        );
        break;
      case "remove":
        this.items = this.items.filter((item) => item.id !== message.id);
        break;
      default:
        unreachable(message);
    }
  }

  private row(item: Item): View<Msg> {
    return element<Msg>(
      new Row({ gap: 12, padding: Insets.symmetric(14, 10) }),
      {
        sizing: { width: "fill", height: "fit" },
        style: {
          backgroundColor: { ...hex(0xffffff), alpha: 0.14 },
          cornerRadius: 12,
        },
        children: [
          new Toggle<Msg>(
            item.done,
            { off: hex(0x3a4254), on: hex(0x32d74b), knob: WHITE },
            { onChange: (done) => ({ kind: "done", id: item.id, done }) },
          ),
          element<Msg>(
            new Label(item.title, {
              color: item.done ? { ...WHITE, alpha: 0.6 } : WHITE,
            }),
            { sizing: { width: "fill", height: "fit" } },
          ),
          new Button("\u2715", REMOVE, {
            onTap: { kind: "remove", id: item.id },
          }),
        ],
      },
    );
  }

  view(): View<Msg> {
    const field = element<Msg>(
      new TextField<Msg>(this.draft, {
        placeholder: "New item",
        color: WHITE,
        onChange: (text) => ({ kind: "draft", text }),
        onSubmit: () => ({ kind: "add" }),
      }),
      {
        sizing: { width: "fill", height: "fit" },
        style: {
          backgroundColor: { ...hex(0xffffff), alpha: 0.2 },
          cornerRadius: 10,
        },
      },
    );
    const rows = element<Msg>(new Column({ gap: 8 }), {
      sizing: { width: "fill", height: "fit" },
      animate: { durationMs: 250, easing: easing.EASE_OUT },
      itemsEnterFrom: { opacity: 0, transform: { scale: [0.9, 0.9] } },
      itemsExitTo: { opacity: 0 },
      children: new Keyed<Msg>(
        this.items.map((item): [number, View<Msg>] => [
          item.id,
          this.row(item),
        ]),
      ),
    });
    const done = this.items.filter((item) => item.done).length;
    return element<Msg>(new Column({ gap: 12, padding: Insets.all(20) }), {
      sizing: Sizing.FILL,
      style: { backgroundColor: hex(0x5a2a9e) },
      children: [
        element<Msg>(new Row({ gap: 8 }), {
          sizing: { width: "fill", height: "fit" },
          children: [
            new Label("Today", {
              font: { size: 28, weight: 700 },
              color: WHITE,
            }),
            new Spacer(),
            new Label(`${done} of ${this.items.length}`, {
              color: { ...WHITE, alpha: 0.6 },
            }),
          ],
        }),
        element<Msg>(new Row({ gap: 8 }), {
          sizing: { width: "fill", height: "fit" },
          children: [field, new Button("Add", ADD, { onTap: { kind: "add" } })],
        }),
        element<Msg>(new ScrollView("vertical", { id: this.scroll }), {
          sizing: Sizing.FILL,
          children: rows,
        }),
      ],
    });
  }
}

await serveOnStdin(new List());
```

## The internet: Net

The app has no network of its own: `Net`, from the package `wireos`,
asks the system to fetch for it. Only `https://` URLs of public hosts;
the user is asked once to allow each host, so list the hosts in
`finish`. `net.text(url)` gives the body as text (at most 48 KiB),
`net.json(url)` parses it, and `net.image(url)` gives a picture (PNG,
JPEG, GIF, or WebP, at most 8 MiB) as `{ path, width, height }`, where
`path` is for `new Image(path)` or `backgroundImage`. Each throws a
`NetError` with a message to show when the user did not allow the host,
the host failed, or the answer was too large. There are no cookies, no
headers of your own, no POST, and no keys: use public APIs that need
none, such as Open-Meteo (`https://api.open-meteo.com/v1/forecast`) for
weather, NASA GIBS (`https://gibs.earthdata.nasa.gov/wms/epsg4326/best/wms.cgi`,
WMS 1.1.1, `BBOX=minLon,minLat,maxLon,maxLat`, and a `TIME` of two days
before today, since the newest day is not complete) for satellite
imagery, RainViewer (`https://api.rainviewer.com/public/weather-maps.json`)
for radar. While `build_and_try` tries the app, every fetch fails, as
if the user did not allow it: show the error, and a way to try again.

Connect once, before serving, and give the app its answers through
`connect(send)`:

```ts
import {
  type App,
  Button,
  type ButtonStyle,
  Column,
  Image,
  Label,
  Stack,
  type View,
  element,
  hex,
  serveOnStdin,
  unreachable,
} from "viewwire";
import { Net, type NetImage } from "wireos";

type Msg =
  | { readonly kind: "load" }
  | {
      readonly kind: "loaded";
      readonly picture: NetImage;
      readonly degrees: number;
    }
  | { readonly kind: "failed"; readonly why: string };

const WHITE = hex(0xffffff);
const BUTTON: ButtonStyle = {
  background: hex(0x2f6fde),
  pressedBackground: hex(0x2556b0),
  text: WHITE,
};
// San Francisco International Airport, and a box of 4 degrees around it.
const [LAT, LON] = [37.62, -122.38];

function day(daysAgo: number): string {
  return new Date(Date.now() - daysAgo * 86_400_000).toISOString().slice(0, 10);
}

class Clouds implements App<Msg> {
  private picture: NetImage | undefined;
  private degrees: number | undefined;
  private status = "Loading\u2026";
  private send: (message: Msg) => void = () => {};

  constructor(private readonly net: Net) {}

  connect(send: (message: Msg) => void): void {
    this.send = send;
    send({ kind: "load" });
  }

  private async load(): Promise<void> {
    try {
      const weather = await this.net.json(
        `https://api.open-meteo.com/v1/forecast?latitude=${LAT}&longitude=${LON}&current=temperature_2m`,
      );
      const degrees = (weather as { current: { temperature_2m: number } })
        .current.temperature_2m;
      const box = [LON - 2, LAT - 2, LON + 2, LAT + 2].join(",");
      const picture = await this.net.image(
        "https://gibs.earthdata.nasa.gov/wms/epsg4326/best/wms.cgi?SERVICE=WMS&REQUEST=GetMap" +
          "&VERSION=1.1.1&LAYERS=VIIRS_NOAA20_CorrectedReflectance_TrueColor&SRS=EPSG:4326" +
          `&BBOX=${box}&WIDTH=512&HEIGHT=512&FORMAT=image/jpeg&TIME=${day(2)}`,
      );
      this.send({ kind: "loaded", picture, degrees });
    } catch (error) {
      this.send({
        kind: "failed",
        why: error instanceof Error ? error.message : String(error),
      });
    }
  }

  update(message: Msg): void {
    switch (message.kind) {
      case "load":
        this.status = "Loading\u2026";
        void this.load();
        break;
      case "loaded":
        this.picture = message.picture;
        this.degrees = message.degrees;
        this.status = `${message.degrees} \u00b0C at SFO`;
        break;
      case "failed":
        this.status = message.why;
        break;
      default:
        unreachable(message);
    }
  }

  view(): View<Msg> {
    return element<Msg>(new Stack(), {
      style: { backgroundColor: hex(0x0b4f8a) },
      children: element<Msg>(new Column({ gap: 16 }), {
        children: [
          this.picture !== undefined &&
            element<Msg>(new Image(this.picture.path), {
              sizing: { width: 360, height: 360 },
              style: { cornerRadius: 16, clipsChildren: true },
            }),
          new Label(this.status, { color: WHITE }),
          new Button<Msg>("Reload", BUTTON, { onTap: { kind: "load" } }),
        ],
      }),
    });
  }
}

await serveOnStdin(new Clouds(await Net.connect()));
```

## Taps on anything

`Button` is the one widget that sends a message for a tap. To make a
card, a row, or a tile tappable, lay a clear Button that fills it over
it, last in a Stack:

```ts
import { Button, Sizing, type View, element, rgba } from "viewwire";

/** A clear button that fills its parent and sends `message` when
 * tapped: put it last in a Stack, over what is to be tapped. */
export function tapArea<Msg>(message: Msg): View<Msg> {
  const clear = rgba(0, 0, 0, 0);
  return element<Msg>(
    new Button<Msg>(
      "",
      {
        background: clear,
        pressedBackground: rgba(1, 1, 1, 0.08),
        text: clear,
      },
      { onTap: message },
    ),
    { sizing: Sizing.FILL },
  );
}
```

## Dragging

`Draggable` lets the user drag its content anywhere in an area, such as
cards on a board. Give it `Sizing.FILL` in a `Stack` that is the area,
the content a size of its own, and keep where each item is in the
state: the display moves the content under the finger by itself, and
the app hears only the drop, from `onDrop`, with the new top left
corner. Several draggables share one Stack; the one last is drawn on
top, so put a dropped item last, with `Keyed`. Buttons and text fields
inside the content still work, but a text field takes the presses on it:
leave part of the content outside any field, such as a header strip, to
drag it by.

```ts
import {
  type App,
  Draggable,
  Keyed,
  Label,
  Sizing,
  Stack,
  type View,
  element,
  hex,
} from "viewwire";

interface Card {
  readonly id: number;
  readonly title: string;
  readonly x: number;
  readonly y: number;
}

type Msg = {
  readonly kind: "moved";
  readonly id: number;
  readonly x: number;
  readonly y: number;
};

class Board implements App<Msg> {
  private cards: readonly Card[] = [
    { id: 1, title: "First", x: 24, y: 24 },
    { id: 2, title: "Second", x: 220, y: 120 },
  ];

  update(message: Msg): void {
    const { id, x, y } = message;
    const moved = this.cards.find((card) => card.id === id);
    if (moved) {
      // Remembered where it was dropped, and put last: on top.
      const others = this.cards.filter((card) => card.id !== id);
      this.cards = [...others, { ...moved, x, y }];
    }
  }

  view(): View<Msg> {
    const items = this.cards.map((card) => {
      const face = element<Msg>(new Stack(), {
        sizing: Sizing.fixed(160, 110),
        style: { backgroundColor: hex(0xffcf4d), cornerRadius: 14 },
        children: new Label(card.title, { font: { size: 18 } }),
      });
      const draggable = element<Msg>(
        new Draggable({
          x: card.x,
          y: card.y,
          onDrop: (x, y) => ({ kind: "moved", id: card.id, x, y }),
        }),
        { sizing: Sizing.FILL, children: face },
      );
      return [card.id, draggable] as const;
    });
    return element<Msg>(new Stack(), {
      sizing: Sizing.FILL,
      style: { backgroundColor: hex(0x1f3b73) },
      children: new Keyed(items),
    });
  }
}

export const board = new Board();
```

Try it with a `drag` action of build_and_try, from the card's text to a
point, such as `{"kind": "drag", "text": "First", "to_x": 400, "to_y":
300}`: the screen after it shows where the card went.

## 3D and motion

A Stack with `childPerspective` gives depth to its children's 3D
rotations; `childLight` lights them. A card that flips is two faces in a
Stack, each with `backfaceVisible: false`, the back turned 180 degrees;
the card's own `transform` turns, with `animate`.

```ts
import {
  type App,
  Button,
  Label,
  Row,
  Sizing,
  Stack,
  type View,
  easing,
  element,
  hex,
  rgba,
  serveOnStdin,
  shadow,
} from "viewwire";

type Msg = { readonly kind: "flip"; readonly index: number };

const COLORS = [0x2f6fde, 0xe0a400, 0x2e9e5b];
const CLEAR = rgba(0, 0, 0, 0);

class Cards implements App<Msg> {
  private flipped: readonly boolean[] = COLORS.map(() => false);

  update(message: Msg): void {
    this.flipped = this.flipped.map((on, index) =>
      index === message.index ? !on : on,
    );
  }

  private face(text: string, color: number, back: boolean): View<Msg> {
    return element<Msg>(new Stack(), {
      sizing: Sizing.FILL,
      style: {
        backgroundColor: hex(color),
        cornerRadius: 18,
        backfaceVisible: false,
        transform: { rotateY: back ? 180 : 0 },
        shadow: shadow(rgba(0, 0, 0, 0.4), 0, 10, 24),
      },
      children: new Label(text, {
        font: { size: 40, weight: 700 },
        color: hex(0xffffff),
      }),
    });
  }

  view(): View<Msg> {
    const cards = COLORS.map((color, index) =>
      element<Msg>(new Stack(), {
        sizing: { width: 160, height: 220 },
        style: { transform: { rotateY: this.flipped[index] ? 180 : 0 } },
        animate: { durationMs: 600, easing: easing.EASE_IN_OUT },
        children: [
          this.face(String(index + 1), color, false),
          this.face("\u2605", 0x3d5a80, true),
          element<Msg>(
            new Button<Msg>(
              "",
              { background: CLEAR, pressedBackground: CLEAR, text: CLEAR },
              { onTap: { kind: "flip", index } },
            ),
            { sizing: Sizing.FILL },
          ),
        ],
      }),
    );
    return element<Msg>(new Stack(), {
      style: {
        backgroundColor: hex(0x0b0e14),
        childPerspective: 900,
        childLight: { direction: [0.3, -0.6, 1], diffuse: 0.8, ambient: 0.4 },
      },
      children: element<Msg>(new Row({ gap: 24 }), { children: cards }),
    });
  }
}

await serveOnStdin(new Cards());
```
