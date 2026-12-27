# Experiment: a terminal's character grid as layers

**Done:** 2026-12-27\
**For:** the port of `st`, the first of the
[ports of Linux software](../ports.md). This is experiment 1 of
[its list](../ports.md#experiments): how `vw.c`, the ViewWire front end
of `st`, should express the grid of cells with the layers that exist,
and whether ViewWire needs anything new for it.

## Conclusion

**Since then:** the port of `st` exists and draws as the first point
says: a layer for each row, and in it a text layer for each run. The
[Terminal](https://github.com/wireos-dev/linux-ports/blob/main/ports/st/README.md)
is on the launcher app's home screen. Fixed-pitch text, the second and
third points, is not added yet ([TODO](../../TODO.md#ports)).

- **`vw.c` should send one layer for each row, and in it one text layer
  for each run of cells with equal attributes**, the run's background
  being the same layer's background color; and scroll by moving the
  rows' layers, not by sending their text again. Characters that are
  not printable ASCII get a run of one cell each.
- **No protocol change is needed to start.** With the generic family
  `monospace`, a cell width of 0.6 em, and an em size that makes that a
  whole number of pixels, ASCII sits on the grid exactly: the display's
  font here advances 0.6001 em, which is 0.12 logical pixels of drift
  over 80 columns.
- **That is a property of the fonts on this machine, not of the
  protocol.** Nothing tells the app the advance, and every character
  the display takes from a fallback font has another one: box-drawing
  characters advance 0.71 em here, and CJK ideographs 1.0 em where two
  cells are 1.2 em. The first addition to make is **fixed-pitch text**,
  a field of `Text` that gives the advance of a cell. Font metrics
  reported to the app would not fix the fallback fonts.
- **A grid layer is not worth adding now.** Layers cost three to six
  times the bytes of a grid layer for a full screen, and the same order
  of bytes for a typed character or a scrolled line. It becomes worth
  it for large screens with a color for each cell: 12,063 layers at
  200×60, where every frame of the display, a cursor blink included,
  walks all of them and takes 54 ms here.
- **The worst case fits the limits**: 200×60 with a color for each cell
  is 12,063 layers of 50,000 and 1.2 MB of 16 MiB.

A screen of `htop`, 80×24, 209 runs. Bytes are of the encoded
transactions; the last column is the picture, compared pixel by pixel
with the first row's.

| Encoding | Layers | First screen | A typed character | A line scrolled in | Full redraw | Picture |
|---|---|---|---|---|---|---|
| 1. A text layer for each run, a second layer for its background | 231 | 18.3 KB | 618 B | 13.5 KB | 15.4 KB | The reference |
| 1b. A text layer for each run, with the background in it | 211 | 17.6 KB | 138 B | 12.7 KB | 12.1 KB | The same pixels |
| 2. A text layer for each style of a row, spaces elsewhere | 103 | 9.5 KB | 216 B | 8.2 KB | 7.6 KB | Wrong: one fallback glyph moves the rest of its row |
| **3. As 1b, in a layer for each row; scrolling moves layers** | **236** | **17.5 KB** | **138 B** | **308 B** | **11.8 KB** | **The same pixels** |
| 4. A grid layer, on paper | 1 | 3.2 KB | 280 B | 114 B | 2.3 KB | |

## What was built

About 1,400 lines, none of it in this repository: it is in a scratch
directory and is described here well enough to write again.

- **`capture.py`** records real programs on a PTY and writes their last
  screen as cells: a character, a foreground, a background, and
  attribute bits. It uses [pyte](https://github.com/selectel/pyte), a
  terminal emulator in Python, to interpret the escape sequences, with
  one fix: pyte fails on `CSI > … m`, which `vim` sends, so its SGR
  handler is overridden to ignore private sequences.
- **`grid.ts`** splits rows into runs and turns them into layers, in
  the variants below, on the `SceneProxy` of ViewWire's TypeScript
  library. It needs no widget and no input.
- **`measure.ts`** runs every variant on every screen in one process,
  and records the layers, the bytes, and the time.
- **`server.ts`** serves the web display from a copy of `out/web` and
  runs a `SceneProxy` for each WebSocket connection in its own process,
  with Bun. The display passes the page's query string on to the
  WebSocket URL, which chooses the variant and the screen. `GET
  /step?u=type` applies an update to the newest session, so that a
  driver can time it.
- **`drive.py`** drives the page in headless Chromium with Playwright,
  as [`scripts/screenshots.py`](../../scripts/screenshots.py) does,
  with the same flags for software rendering, times each update, takes
  the pictures, and measures the display's font with a 2D canvas.
- **`analyze.py`** compares rows of the pictures pixel by pixel.

The launcher service and the sandbox were not in the path: the app's
transactions went straight to the display over the WebSocket.

## Conditions

| | |
|---|---|
| Machine | AMD EPYC 7B13, 4 logical CPUs, 7.8 GiB, Debian 13, **no GPU** |
| Bun | 1.5.0 |
| Chromium | Playwright's build 1260, headless, WebGPU and WebGL 2 on SwiftShader |
| ViewWire | `5a7c551`, as [`world.lock`](../../world.lock) names it: the TypeScript library from that commit, and the web display as built into `out/web` |
| `st` | `fdaadd5`, read only, for what `xdrawline` and `tscrollup` do |
| Fonts | Noto, from `fonts-noto-core`, and Liberation. `monospace` is Noto Mono. No CJK font |
| Grid | Font 15, cell 9 by 18 logical pixels, unless said otherwise |

Every time below was taken with the GPU emulated on the CPU. Times in
the display are for comparing one row of a table with another, not for
predicting a device.

## Method

### Screens

Each is a pair: what is shown, and what a full redraw replaces it with.

| Name | Shown | Redrawn as | How made |
|---|---|---|---|
| Plain | `ls -l --color=auto` in `/usr/lib` under a colored prompt: 54 runs | `ps aux`: 27 runs | Recorded |
| Colored | `htop`: 209 runs, backgrounds, bold | `vim` with syntax coloring, line numbers, a cursor line, and a search highlight: 101 runs | Recorded |
| Worst | Every cell a random printable ASCII character with a 24-bit foreground and background of its own, a quarter of them bold: 1,920 runs | The same with another seed | Synthesized |
| Colored, 200×60 | `htop`: 562 runs | `vim`: 361 runs | Recorded |
| Worst, 200×60 | 12,000 runs | Another seed | Synthesized |
| Box-drawing | `pstree -U`: 24 runs by attribute, 136 characters that are not ASCII | `pstree -U -p` | Recorded; for the count of layers only |

A run with nothing to draw, blank cells on the default background, is
no layer in any variant, so the counts above are of runs that are
drawn.

### Updates

| Update | What changes |
|---|---|
| A typed character | One cell at the cursor, and the cursor moves. The second character typed is the one measured: the first may start a run |
| A line scrolled in | Every row moves up by one, and a row of the other screen of the pair comes in at the bottom |
| Full redraw | The other screen of the pair |
| Cursor blink | The cursor's opacity: one layer in every variant, 15 bytes |

### Encodings

All of them split a row as `xdrawline` does, where the mode, the
foreground, or the background changes (`ATTRCMP`), with reverse resolved
to two colors first, and a wide character as a run of its own:

```ts
const same =
  run !== undefined &&
  run.bg === bg &&
  run.underline === underline &&
  run.fg === fg && run.bold === bold && run.italic === italic;
const alone = (wide && options.splitWide) ||
  (options.splitNonAscii === true && cell[0] > "~");
if (!same || alone) {
  flush();
}
```

A run is one layer: its frame is its cells, its text the characters, in
`monospace` at weight 400 or 700, left-aligned.

```ts
ui.createLayer({
  frame: { x: run.col * cellWidth, y, width: run.cells * cellWidth, height: cellHeight },
  text: { content: run.text, font: { family: "monospace", size: 15, weight: run.bold ? 700 : 400, italic: run.italic } },
  textColor: color(run.fg),
  backgroundColor: run.bg >= 0 ? color(run.bg) : undefined,
});
```

| # | Name | What differs |
|---|---|---|
| 1 | Runs and rectangles | A second layer under each run that has a background. All layers are children of the root |
| 1b | Runs | The background is the text layer's `background_color` |
| 2 | Styles | For each row, one text layer for each distinct foreground and weight, with spaces in the cells of other styles, over a layer without text for each stretch of background |
| 3 | Rows of runs | As 1b, with a layer for each row that holds the row's runs, and all rows in one layer. A line scrolled in moves that layer up by one row, gives the top row's layer the new last row, and leaves the others alone |
| 3b | Rows, frames | As 3, but a scroll sets every row layer's frame. For bytes only |
| 3c | Rows, ASCII | As 3, with a run of one cell for each character that is not printable ASCII. For the count of layers only |
| 4 | Grid layer | Hypothetical; see [below](#the-grid-layer-on-paper) |

Candidate 2 of [the proposal](../ports.md#text-layers-and-a-grid-of-cells),
one text layer for a row of one style, needs no variant: such a row is
one run, and one layer, in every encoding here. Letting blank cells
join their neighbors whatever their color was tried too, and saved
nothing, 554 layers against 562 on the largest recorded screen, since
blank runs are not layers in the first place.

Every variant keeps the layers of each row, and when a row is drawn
again compares its new runs with the old ones by index, sending only
the properties that differ:

```ts
if (was.col !== run.col || was.cells !== run.cells) props.frame = frame;
if (was.text !== run.text || was.bold !== run.bold || was.italic !== run.italic) props.text = this.text(run);
if (was.fg !== run.fg) props.textColor = color(run.fg);
if (was.bg !== run.bg) props.backgroundColor = run.bg >= 0 ? color(run.bg) : TRANSPARENT;
if (Object.keys(props).length > 0) ui.set(old.text, props);
```

The scroll of encoding 3:

```ts
const top = this.rows.shift()!;
this.scrolled += 1;
top.line = this.scrolled + screen.rows - 1;
this.rows.push(top);
ui.set(top.layer, { frame: this.rowFrame(top.line) });
this.drawRow(screen.rows - 1);
ui.set(this.content, { frame: { x: 0, y: -this.scrolled * cellHeight, width, height: (this.scrolled + screen.rows) * cellHeight } });
```

### What was measured, and how

- **Layers**: `SceneProxy.layerCount`, which includes the root, the
  cursor, and in encoding 3 the layer of each row and the layer that
  holds them.
- **Bytes**: the length of the `AppToDisplay` message that the library
  encodes, exactly what a `Session` sends over a WebSocket:

  ```ts
  const transaction = ui.takeTransaction();
  const body = { case: "transaction" as const, value: transaction };
  return toBinary(AppToDisplaySchema, create(AppToDisplaySchema, { body }));
  ```

- **Time in the app**: from the first call that changes the screen to
  the encoded message, in Bun, the median of 20 runs after 10 to warm
  the JIT compiler up (6 after 3 at 200×60).
- **Time in the display**, with each renderer, in a page of two device
  pixels for each CSS pixel. An init script replaces the page's clock
  and `requestAnimationFrame`, as `screenshots.py` does, so that a
  frame is drawn only when the driver calls for it; it keeps the real
  clock, and wraps the WebSocket's `onmessage` handler to time it.
  Three times come out of it, each the median of 6 to 8 updates:
  - **apply**: the `onmessage` handler, which decodes the transaction
    and applies it to the scene graph;
  - **frame**: the animation frame callback, in which the display
    builds its draw list, rasterizes text it has no texture for, and
    submits to the GPU;
  - **GPU**: from there until the GPU's work is done
    (`device.queue.onSubmittedWorkDone()`, or `gl.finish()` and a
    `readPixels`). On this machine that is SwiftShader filling the
    canvas on the CPU, and it depends on the canvas's size and little
    else.

  The page's clock is coarse: 0.1 ms.
- **The picture**: screenshots at device pixel ratios 1 and 2 with both
  renderers, looked at, and rows of them compared pixel by pixel. The
  display draws two device pixels for each logical pixel whatever the
  ratio, so the two ratios differ in the browser's font rendering, not
  in the scale. A scene of test rows has every case twice: once as one
  run, and once as a run for each cell, which is exact by construction.
  Two foregrounds one unit apart, `d0d0d0` and `d0d0d1`, split a row
  into runs without changing its look.

## Results

### Layers and bytes

Encoding 3, rows of runs.

| Screen | Layers | First screen | Typed character | Line scrolled in | Full redraw |
|---|---|---|---|---|---|
| Plain | 81 | 5.9 KB | 198 B | 295 B | 3.4 KB |
| Colored | 236 | 17.5 KB | 138 B | 308 B | 11.8 KB |
| Worst | 1,947 | 189 KB | 7.8 KB | 6.4 KB | 151 KB |
| Colored, 200×60 | 625 | 51.5 KB | 308 B | 430 B | 39.4 KB |
| Worst, 200×60 | 12,063 | 1,177 KB | 19.6 KB | 15.8 KB | 944 KB |

The other encodings, on three of the screens:

| Screen | Encoding | Layers | First screen | Typed character | Line scrolled in | Full redraw |
|---|---|---|---|---|---|---|
| Plain | 1. Runs and rectangles | 57 | 5.3 KB | 198 B | 4.0 KB | 3.3 KB |
| | 1b. Runs | 56 | 5.3 KB | 198 B | 4.0 KB | 3.3 KB |
| | 2. Styles | 54 | 5.0 KB | 171 B | 3.9 KB | 3.3 KB |
| | 3b. Rows, frames | 81 | 5.9 KB | 198 B | 840 B | 3.4 KB |
| Colored | 1. Runs and rectangles | 231 | 18.3 KB | 618 B | 13.5 KB | 15.4 KB |
| | 1b. Runs | 211 | 17.6 KB | 138 B | 12.7 KB | 12.1 KB |
| | 2. Styles | 103 | 9.5 KB | 216 B | 8.2 KB | 7.6 KB |
| | 3b. Rows, frames | 236 | 17.5 KB | 138 B | 861 B | 11.8 KB |
| Worst | 1. Runs and rectangles | 3,842 | 260 KB | 18.0 KB | 210 KB | 210 KB |
| | 1b. Runs | 1,922 | 197 KB | 11.8 KB | 151 KB | 151 KB |
| | 2. Styles | 3,842 | 260 KB | 19.8 KB | 211 KB | 211 KB |
| | 3b. Rows, frames | 1,947 | 189 KB | 7.8 KB | 6.9 KB | 151 KB |

- **A run costs 84 to 110 bytes**: 84 on the colored screen, where runs
  are short, 98 for a run of one character with a background, 110 on
  the plain screen. [The proposal](../ports.md#text-layers-and-a-grid-of-cells)
  computed the content plus 75.
- **A typed character is 140 to 200 bytes**, of which 102 are the
  cursor: the experiment sends its frame, both colors, and its text
  every time.
- **Scrolling is where the encodings differ.** `st` marks every row
  dirty when it scrolls, and a front end that draws each dirty row in
  its place sends most of the screen again: 12.7 KB a line on the
  colored screen. Moving the rows' layers sends 308 bytes.
- **Without row layers, the root's child list is sent again whenever a
  run appears or disappears**: two to three bytes a layer, so 4 KB on
  the worst screen for one typed character.
- **Runs are matched by index**, so a run that appears or disappears
  sends every later run of its row again. That is the 7.8 KB for a
  character typed into the worst screen's last row, where the new cell
  joins its neighbor and 79 runs shift by one.
- **The rectangles of encoding 1** cost a layer for each background
  and nothing else. Its 618 bytes for a typed character are the
  experiment's: it sends a background layer's frame and color whenever
  its row is drawn.
- **A row of box-drawing characters is expensive under the ASCII
  rule.** The `pstree` screen is 50 layers and 4.7 KB as rows of runs,
  and 162 layers and 12.8 KB with a run for each character that is not
  ASCII. On the plain and the colored screen the rule adds at most one
  layer.

### Time in the app

Milliseconds, in Bun, for encoding 3 and, at 200×60, for encoding 1b.

| Screen | Encoding | First screen | Typed character | Line scrolled in | Full redraw |
|---|---|---|---|---|---|
| Plain | 3 | 0.47 | 0.02 | 0.03 | 0.28 |
| Colored | 3 | 1.13 | 0.02 | 0.03 | 0.74 |
| Worst | 3 | 9.5 | 0.41 | 0.34 | 8.0 |
| Colored, 200×60 | 3 | 3.4 | 0.03 | 0.07 | 2.7 |
| Worst, 200×60 | 3 | 65 | 1.2 | 1.1 | 55 |
| Worst, 200×60 | 1b | 163 | 233 | 57 | 59 |

The app is not the bottleneck with row layers. Without them, the
233 ms for one typed character are `SceneProxy.setChildren` in the
TypeScript library, which looks for duplicates with `indexOf` on each
of the root's 12,000 children: quadratic. A front end in C does not
use that code, but its own must not do the same.

### Time in the display

Milliseconds, for encoding 3. **Software rendering: relative only.**

| Screen | Renderer | Update | Apply | Frame | GPU |
|---|---|---|---|---|---|
| Colored | WebGL 2 | First screen | 7.0 | 39 | 354 |
| | | Typed character | 0.1 | 2.0 | 257 |
| | | Line scrolled in | 0.1 | 3.3 | 331 |
| | | Full redraw | 1.2 | 16 | 411 |
| | | Cursor blink | 0.0 | 1.3 | 331 |
| Colored | WebGPU | First screen | 9.8 | 1,110 | 971 |
| | | Typed character | 0.1 | 10 | 600 |
| | | Line scrolled in | 0.2 | 13 | 615 |
| | | Full redraw | 1.2 | 510 | 729 |
| | | Cursor blink | 0.1 | 3.6 | 588 |
| Worst | WebGL 2 | First screen | 26 | 67 | 579 |
| | | Typed character | 0.3 | 6.6 | 490 |
| | | Full redraw | 4.8 | 6.5 | 653 |
| | | Cursor blink | 0.1 | 7.3 | 656 |
| Worst | WebGPU | First screen | 27 | 874 | 1,314 |
| | | Full redraw | 4.0 | 7.4 | 1,074 |
| | | Cursor blink | 0.1 | 8.3 | 1,074 |
| Colored, 200×60 | WebGL 2 | First screen | 25 | 79 | 2,228 |
| | | Line scrolled in | 0.1 | 8.7 | 1,808 |
| | | Full redraw | 2.7 | 32 | 1,721 |
| | | Cursor blink | 0.1 | 3.5 | 1,825 |
| Colored, 200×60 | WebGPU | First screen | 11 | 2,255 | 4,370 |
| | | Full redraw | 2.5 | 1,250 | 3,896 |
| | | Cursor blink | 0.1 | 28 | 3,672 |
| Worst, 200×60 | WebGL 2 | First screen | 77 | 179 | 4,190 |
| | | Line scrolled in | 0.6 | 63 | 4,045 |
| | | Full redraw | 27 | 43 | 4,093 |
| | | Cursor blink | 0.1 | 54 | 3,089 |
| Worst, 200×60 | WebGPU | First screen | 70 | 975 | 7,610 |
| | | Full redraw | 22 | 41 | 8,390 |
| | | Cursor blink | 0.0 | 58 | 7,487 |

The encodings do not differ in the display beyond their number of
layers: on the colored screen, with WebGL 2, the first frame takes
43 ms with 231 layers, 40 with 211, 27 with 103, and 39 with 236.

- **Applying a transaction is cheap**: 10 ms for the first colored
  screen, 27 ms for 1,947 layers, and a tenth of a millisecond for a
  typed character or a scrolled line.
- **What costs is text the display has no texture for.** The display
  rasterizes each distinct string and font once and caches the texture
  by content, so a scrolled line costs one row's strings, and the worst
  screen, 1,920 runs of one character each, is at most 190 distinct textures
  however often it is redrawn: 6.5 ms for its full redraw against
  16 ms for the colored screen's, which has fewer layers and more
  distinct strings.
- **A new texture costs about 0.1 ms with WebGL 2 and 3 to 8 ms with
  WebGPU**, on SwiftShader: the 100 to 200 new strings of the colored
  screen's full redraw are its 16 ms and its 510 ms. Whether WebGPU on a real
  GPU pays the same for each texture was not measured, and it decides
  how fast `cat` of a large file can scroll: `st` draws up to 30 times
  a second, each time with new strings. The display also frees a
  texture as soon as a frame does not use it, so switching between two
  screens rasterizes both every time.
- **Every frame walks every layer.** A cursor blink, which changes one
  opacity, takes 1.3 ms in the frame callback with 236 layers, 7.3 ms
  with 1,947, and 54 ms with 12,063, with WebGL 2, and as long with
  WebGPU. That part is the display's own code and not the emulated
  GPU: at 12,063 layers the display on this CPU draws fewer than 20
  frames a second whatever changed. This is the cost that a grid layer
  would remove.
- **The GPU column is the canvas being filled in software**: about
  0.25 s for the 80×24 canvas with WebGL 2 whatever changed, twice that
  with WebGPU, and more with thousands of quads. It says nothing about
  a device.

### The grid layer, on paper

A layer type whose content is the cells, changed by rows, as Protocol
Buffers, with a field left out when it has its default:

```proto
message SetGridRows { uint32 layer_id = 1; repeated Row rows = 2; }
message Row { uint32 index = 1; repeated Run runs = 2; }
message Run { string text = 1; uint32 column = 2; fixed32 fg = 3; fixed32 bg = 4; uint32 attrs = 5; }
```

and a scroll operation of five bytes. A run's width follows from its
text, and `column` is sent only when the run does not follow the one
before. The bytes were computed by `gridBytes` in `grid.ts` from the
same screens, with 11 bytes for the envelope, the transaction, the
operation, and the layer's ID. A typed character sends its whole row,
as `xdrawline` hands it over.

| Screen | First screen | Typed character | Line scrolled in | Full redraw | Layers, encoding 3, first screen |
|---|---|---|---|---|---|
| Plain | 1.8 KB | 67 B | 97 B | 2.1 KB | 5.9 KB |
| Colored | 3.2 KB | 280 B | 114 B | 2.3 KB | 17.5 KB |
| Worst | 29.9 KB | 1.2 KB | 1.3 KB | 29.9 KB | 189 KB |
| Colored, 200×60 | 12.1 KB | 415 B | 237 B | 7.0 KB | 51.5 KB |
| Worst, 200×60 | 186 KB | 3.1 KB | 3.1 KB | 186 KB | 1,177 KB |

Raw cells at 16 bytes each are 30.7 KB for 80×24 and 192 KB for
200×60, whatever the content.

Layers cost 3.3 to 6.3 times the bytes of a grid layer for a first
screen. For a typed character and a scrolled line the two are within a
factor of about three of each other on the recorded screens, in bytes that
do not matter: 138 against 280, 308 against 114.

### Alignment

What the display's font is, measured with `measureText` in the page,
at the sizes the display rasterizes at (twice the em size):

| | Noto Mono, which is `monospace` here | Liberation Mono |
|---|---|---|
| Advance of `M`, `i`, a space | 0.6001 em (1229/2048) | 0.6001 em |
| Ten spaces | Ten times one space | The same |
| Bold | 0.6001 em; the bold is synthesized | 0.6001 em; a real bold |
| Italic | 0.6001 em; synthesized | 0.6001 em; a real italic |
| `─`, `│`, `█` | **0.7085 em**, from a fallback font | 0.6001 em |
| `→` | **1.0 em**, fallback | 0.6001 em |
| `中`, `あ`, `Ａ` | **1.0 em**, from the CJK font added for this; two cells are 1.2 em | The same |
| `한` | **0.933 em** | The same |
| An emoji | 1.23 to 1.27 em | The same |
| Line box, ascent plus descent, by size | 1.154 to 1.2 em | 1.107 to 1.156 em |
| A family that is not installed | | `"DejaVu Sans Mono"` falls back to `sans-serif`: `M` 0.889 em, `i` 0.278 em |

The machine has no CJK font and draws a box 0.6 em wide for an
ideograph. For the rows of wide characters, Noto Sans Mono CJK JP was
given to Chromium alone, through a `FONTCONFIG_FILE` of its own.

What the pictures show. Offsets are in logical pixels unless they say
device pixels; a cell is 9 by 18.

- **ASCII is on the grid.** A row of 80 digits as one run and the same
  row as 80 runs differ only in antialiasing, from column 43 on, by at
  most 60 of 255 in a channel: the 0.12 pixels of drift. Nothing is
  visible at either ratio. The two renderers differ by at most 1 of
  255.
- **Runs of spaces keep their width.** Bars ten cells apart with nine
  spaces between them, in one run, are at the same pixels as bars in
  runs of their own. Leading spaces too: `htop`'s right-aligned
  columns are one run each and line up.
- **Bold and italic do not change the advance**, synthesized or real.
- **A cell width that is not 0.6 em drifts at once.** Font 13 with a
  cell of 8, where the font advances 7.8: a bar at column 10 is 2
  pixels left of its cell, at column 20, 4.25, and column 80 would be
  two cells off. Liberation Mono at 16 with a cell of 9.5 against 9.6:
  1 pixel every ten cells.
- **A fractional cell width works.** Font 14, cell 8.4: the long run
  and the single-cell runs agree to half a device pixel, which is the
  display snapping each text layer to a whole device pixel.
- **Adjacent background rectangles leave no gap and do not overlap.**
  80 rectangles of one color, one for each cell, are pixel for pixel
  one rectangle of 80 cells, at a cell of 9 and of 8.4, with both
  renderers.
- **Box-drawing characters in a run are wrong.** A run of `┌`, 38 `─`,
  and `┬` puts the `┬` at column 46 in place of 39, and the frame
  clips the run, so the `┐` at its end is gone. A `│` after 38 spaces,
  which are of the right width, is 1.5 pixels right of the same
  character in a run of its own.
- **Box-drawing characters as a run for each cell are close.** Each
  glyph is clipped to its cell, so horizontal lines are continuous.
  Junctions and vertical lines sit 1 pixel right of the cell's
  center, all alike, so `│` lines up across rows and with `┼`.
- **Vertical lines have seams between rows.** The glyphs are as high
  as the font's line box, 17.5 pixels at this size, and the cell is 18:
  a gap of one device pixel between rows at ratio 2, of two at ratio 1.
  With a cell 17.5 high there is none. The same gap separates rows of
  full blocks, `█`.
- **Full blocks in one run show hairlines** between glyphs, and end
  seven cells late like the lines. As a run for each cell they are
  solid across a row.
- **Wide characters as a run for each one stay on the grid**: the
  glyph is at the left of its two cells with 3 pixels to spare, and
  what follows is in its column. Six ideographs in one run end two
  cells early, and the rest of the run with them.
- **A fallback glyph wider than its run is clipped.** `htop` marks its
  sort column with `▽`, 1.0 em wide: in a run of its own its right 40%
  is cut off. In encoding 2, where it shares a text layer with the
  rest of its row's style, every later header of that row is one cell
  to the right and the last is clipped. That is the one encoding whose
  picture differs: 27,340 pixels on the colored screen, against none
  between encodings 1, 1b, and 3 after the same sequence of 28 updates.
- **An emoji is a silhouette.** The display draws text as a coverage
  mask tinted with the text color, so a color glyph comes out as a
  blob in the foreground color.

## Limits

| Limit | Value | Worst case, 200×60, encoding 3 |
|---|---|---|
| Layers in a display's scene graph ([ViewWire's validation](https://github.com/wireos-dev/viewwire/blob/main/docs/protocol.md#validation)) | 50,000, shared by the launcher service and every app it shows ([security](../security.md)) | 12,063; 24,002 with a second layer for each background |
| Message | 16 MiB | 1.18 MB for the first screen |
| Text of a layer | 4,096 bytes | A row of 200 cells is at most 800 |
| Text texture in the web display | 4,096 device pixels wide; text beyond is cut off | A run of 200 cells is 3,600. **A run of more than 227 cells at this size loses its end**, so runs need a cap |
| Coordinates | 1,000,000 in magnitude | The layer that holds the rows moves up by a row for each line: **at 18 pixels a row it reaches the limit after 55,555 lines**, and must be reset before |
| Depth | 256 ancestors | 3 |

A worst-case grid reaches 50,000 layers at about 49,000 cells, such as
280×175, with nothing else on the display.

## What `vw.c` should do

1. **Encoding 3.** A layer for each row; in it a layer for each run
   that `xdrawline` finds, with text, text color, and the background
   as the layer's own; no layer for a blank run on the default
   background; the default background on the root.
2. **Key the rows' layers on `st`'s `Line` pointers.** `tscrollup` and
   `tscrolldown` rotate the pointers in `term.line` (`st.c:1096-1100`)
   and mark the rows dirty. A front end that remembers which `Line` a
   row layer shows finds, when `xdrawline` hands it that `Line` at
   another row, that only the layer's frame has to change. That also
   covers a scroll region, which moving one layer for the whole screen
   does not: it is encoding 3b, 840 bytes a line at 24 rows and 1.9 KB
   at 60, against 12.7 KB and 30.7 KB for drawing in place.
3. **`monospace`, never a family by name**: a name the display lacks
   falls back to a proportional font. An em size of 10, 15, or 20, so
   that the cell, 0.6 em, is a whole number of pixels.
4. **A run of one cell for each character that is not printable
   ASCII**, two cells for a wide one. It bounds what a fallback font
   can do to the inside of one cell.
5. **Cap a run at 128 cells**, for the text texture.
6. **Diff a row's runs against its cached layers**, and send only the
   properties that changed.

Known defects of this, in the order they will be seen:

- The grid holds only where the display's `monospace` advances 0.6 em.
  It does on this machine. It was not measured anywhere else, and a
  font of 0.55 em would be a cell off after 12 columns of a run.
- Seams between rows in vertical lines and blocks, since the cell's
  height is a guess at the font's line box.
- A frame around the screen is 200 layers or more of one glyph each.
- Fallback glyphs are off-center or clipped; emoji have no color.
- A run that appears in the middle of a row sends the rest of the row
  again.
- Underline and strike-through are a layer each, one pixel high. The
  experiment drew underlines so, and its recorded screens have few.

The second step, without any change to the protocol: **draw the
box-drawing characters and block elements, U+2500 to U+259F, as
rectangles**, as terminals that render with a GPU do. A run of `─` is
then one layer of background color one pixel high, a `█` a rectangle of
its cell, and both seams are gone, since rectangles were measured to
meet exactly. It was not tried here.

## What ViewWire should gain

| Change | When | Why |
|---|---|---|
| **Fixed-pitch text**: a field of `Text` with the advance of a cell, at which the display places each character in place of the font's advance | Next, before the terminal is shown by a display with other fonts | It makes the grid a property of the protocol and not of the fonts installed. It covers a `monospace` of another advance and every fallback glyph, which metrics do not, and it makes rule 4 unnecessary: 162 layers and 12.8 KB become 50 and 4.7 KB on the `pstree` screen. In the web display it is one `fillText` for each character in `renderer/text.rs`. Not tried here |
| A monospace font that comes with the web display | Later | The same pixels on every device, the line box included. A download, and `font-src` in the page's policy |
| Font metrics reported to the app | Not for this | The advance and the line box of one font would let the app choose its cell, at a round trip, but say nothing of the fallback fonts, which are where the grid broke. It stays [ViewWire's open question 5](https://github.com/wireos-dev/viewwire/blob/main/docs/open-questions.md#5-how-does-the-app-ask-the-display-what-it-has) |
| A grid layer | Not now | See below |
| Color glyphs in text | Later | Emoji |
| Keeping text textures for more than one frame | Later, if scrolling is slow on a real GPU | A screen that alternates rasterizes everything each time |

**What doing without a grid layer costs**, as measured: 3.3 to 6.3
times the bytes for a full screen, 17.5 KB against 3.2 KB for `htop`;
as many layers as runs, 236 for `htop` and 1,947 at worst for 80×24;
and a display that walks them all for every frame: 1.3 ms for the 236,
7.3 ms for the 1,947, and 54 ms for the 12,063 of the worst case at
200×60. None of that stops the port.
What would bring the grid layer back: a full-screen program at 200×60
with a color for each cell being a real use and not a test pattern, or
frame times on a real device that follow the layer count as they do
here.

Found on the way, in ViewWire's TypeScript library:
`SceneProxy.setChildren` is quadratic in the number of children.

## Not measured

- **Any real GPU, and any browser but headless Chromium on Linux.**
  All times in the display are software rendering.
- **The fonts of other systems.** That `monospace` advances 0.6 em in
  Safari, in Firefox, on macOS, Windows, iOS, or Android was not
  checked, and it decides whether rule 3 holds anywhere but here.
- **Fixed-pitch text and rectangles for box-drawing**, which this
  document recommends without having built them.
- **The path through the launcher service**, which validates and
  forwards each transaction, and the sandbox.
- **A stream of updates.** Each update was timed alone: not 30 scrolls
  a second, not the network, not the display's frame rate under load.
- **Memory**, of the app and of the display's textures.
- **A front end in C.** The times in the app are Bun's.
- **Resizing the grid**, selection, blinking text, and a cursor of
  another shape.
- **Combining characters, right-to-left text, and ligatures**: whether
  a 2D canvas shapes a run of a programming font's ligatures was not
  looked at.
- **A screen with a frame of box-drawing characters all around**, such
  as a file manager's; the 200 layers above are a count by hand, two
  rows of 80 and two columns of 22.
- Why vertical lines show a gap of two device pixels at ratio 1 and
  one at ratio 2.
