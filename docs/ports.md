# Ports of Linux software: what the sources say

**Read:** 2026-12-27

WireOS is to run existing Linux software as ports
([principle 4](philosophy.md#4-apps-from-any-platform-a-small-core-in-rust-tbd),
[open question 8](open-questions.md#8-does-wireos-need-ports-and-ports-of-android-apps)):
a recipe in the
[linux-ports](https://github.com/wireos-dev/linux-ports) repository
names an upstream commit and holds the patches that make the software a
ViewWire app. The plan was `st`, then GTK 4 with a GDK backend and a GSK
renderer modeled on Broadway, then Ghostty. That plan was made from
memory. This document replaces it with what the sources say, at the
commits named in each section, and marks where the plan was wrong.

**Since then**, on the same day, the port of `st` was written, and the
launcher service starts it as the Terminal
([design decisions 18 to 21](design-decisions.md#18-ports-are-a-repository-of-recipes-and-their-sources-are-under-out)).
This document is kept as what was read beforehand, and is not
rewritten. Where the port has settled something, a note marked
**Done** or **Answered** says so; what the port does is in
[its README](https://github.com/wireos-dev/linux-ports/blob/main/ports/st/README.md).

Nothing here was built or run from the upstream sources: they were read.
A claim about upstream is cited as `path:line` at the commit its section
names. What could not be verified is marked **not verified** and
collected [at the end](#not-verified).

## Why existing software must be ported

WireOS does not show existing software as it is. A program written for
Linux draws pixels: through X11 or Wayland, with a toolkit such as GTK,
or on the GPU with OpenGL or Vulkan. ViewWire carries a scene graph of
layers, which the display renders at its own resolution and animates on
its own clock. A program's pixels could be captured and sent as video,
as VNC and RDP do, but that is what WireOS exists to avoid: text blurs
on a poor connection, and every frame of every animation costs
bandwidth.

So existing software runs only as a port: a recipe that fetches the
upstream source at a named commit and patches it to send layers in
place of pixels. How large the patch is depends on where the software
draws:

- **A program with a front end of its own**, as `st` is, needs that
  front end written again for ViewWire, and nothing else: `st.c` is
  unchanged in the port, and `vw.c` replaces `x.c`.
- **A program on a toolkit** is ported with its toolkit: one backend
  for GTK would bring every GTK program over, at the cost of a large
  patch to GTK itself ([GTK 4](#gtk-4)).
- **A program that draws its content itself on the GPU**, as Ghostty
  draws its terminal, keeps that content as pixels whatever is done to
  its toolkit, unless its core can be used without its renderer
  ([Ghostty](#ghostty)).

What a port gains is what native apps have: sharp text at any pixel
density, animations played by the display, and a few bytes for each
change; the Terminal sends about 100 bytes for a typed character. What
it costs is the work of each port, and features of the protocol that
the software needs and ViewWire does not have yet
([What ViewWire must gain](#what-viewwire-must-gain)).

## Conclusions

1. **`st` is the right first port**, and its front end is small: `st.c`
   (the terminal, 2,712 lines) calls 16 functions of `x.c` (the X11
   front end, 2,111 lines), declared in `win.h`. A ViewWire front end
   `vw.c` replaces `x.c` with an estimated 700 to 900 lines of C, with
   selection, clipboard, mouse reporting, IME, and font fallback left
   out.
2. **Nothing can be ported before ViewWire has keyboard input.** The
   protocol carries the viewport, pointer events, and gesture events,
   and nothing else. Keyboard events are the first thing to add, and
   they can be built and tested with a TypeScript app before any port
   exists. **Done:** ViewWire has key events and a keyboard focus, and
   the launcher service gives both to the app in front
   ([design decision 21](design-decisions.md#21-the-launcher-service-gives-keys-and-the-keyboard-focus-to-the-app-in-front)).
3. **The first experiment is not a port.** How a grid of 80×24 cells is
   best expressed with layers can be measured today with a TypeScript
   app that draws fake terminal contents. Its result decides what `vw.c`
   draws, and whether the protocol needs fixed-pitch text or a grid
   layer. **Done:** [the experiment](experiments/terminal-grid.md).
4. **A C program speaks the protocol directly, in C, with the protobuf
   code generated from ViewWire's `.proto` files.** There is no C ABI
   today, and a port does not get one: a C ABI over the Rust library
   would be one more layer, would put a Rust toolchain into the build of
   every port, and would be written again for the next language. The
   widgets are in TypeScript and are not reused by a port either way.
   **Done:** `lib/viewwire-c` of linux-ports
   ([design decision 20](design-decisions.md#20-a-port-in-c-speaks-the-protocol-in-generated-c)).
5. **A terminal needs more from the sandbox than from the protocol.** A
   PTY can be allocated in today's sandbox, but `st` exits at startup
   because the UID has no passwd entry, and the shell it would start has
   no `HOME`, no writable file system, and no network. **Done**, but
   for the network: the port runs in a container image with a passwd
   entry and a home directory on a tmpfs
   ([design decision 19](design-decisions.md#19-a-port-is-built-in-a-container-image-and-run-from-its-root-file-system)).
6. **Ghostty should not be ported through GTK.** Its GTK front end does
   not draw the terminal with GTK: an OpenGL 4.3 renderer draws it into
   a texture, which GTK shows. Through a GTK port the terminal would be
   pixels, and would need EGL in the sandbox. The realistic path is
   `libghostty-vt`, the terminal core as a C library that neither draws
   nor opens a PTY, under the same kind of front end as `vw.c`. That is
   a new app, not a patch series against Ghostty.
7. **GTK 4 is the riskiest of the three, and should not be second.**
   Broadway exists and is the right model, but it is deprecated (the
   backend since 4.18, the renderer since 4.20, to be removed in GTK 5),
   it rasterizes 22 of the 38 render node types to PNG textures, and
   text is one of them. GSK text nodes hold glyph indices of a font on
   the server, not strings, so they do not map to ViewWire's text
   layers. A GTK port needs image layers from bytes first, and an
   experiment that shows how much of a real GTK app would remain a
   scene graph.

Recommended order: keyboard events in ViewWire; the grid experiment;
the protocol in C; the `st` port; a terminal on `libghostty-vt` that reuses
its front end; GTK only after
[the experiments](#experiments) on it.

### Where the plan was wrong

| Assumption | What the source says |
|---|---|
| Ghostty's GTK front end draws the terminal in a `GtkGLArea` | It does not. The terminal is a `GhosttyRenderSurface` inside a `GtkGraphicsOffload`; the renderer has an EGL context of its own, draws offscreen, and gives GTK each frame as a DMABUF or as RGBA pixels. `GtkGLArea` is used only by the inspector |
| Porting GTK 4 brings Ghostty along | Only its window, tabs, and dialogs. The terminal would be a texture, frame after frame |
| Ghostty has an `embedded` runtime next to `gtk` | The build option `app_runtime` has two values, `none` and `gtk`. `embedded` is what a build of the library uses, with a Metal or OpenGL renderer |
| A renderer that emits text layers could be one more Ghostty renderer beside Metal and OpenGL | Metal and OpenGL are GPU APIs under one generic renderer that builds cell buffers and a glyph atlas. A renderer of layers would replace the generic renderer, not join the two |
| Broadway is a maintained backend to model a port on | It works in 4.25.2, and is deprecated: "will be removed in GTK 5" |
| Broadway sends text as nodes | It sends text as pixels: `GSK_TEXT_NODE` is drawn with Cairo and uploaded as a PNG |
| Broadway runs in the app's process or in a daemon | Only the daemon: the GDK backend connects to `gtk4-broadwayd` over a Unix domain socket |
| `st` needs only the display and a PTY | It also needs a passwd entry for its UID, and has no scrollback of its own |
| The protocol has a scroll event | It has none. A wheel moves gesture values on the display; the app sees a `GestureEvent`, not the wheel. Pointer events carry no button and no modifiers |

## st

Repository `https://git.suckless.org/st`, commit
`fdaadd5b1e1bc900769b3c38031c0a658e5cd4da` (2026-10-16), version 0.9.3
(`config.mk:2`).

### Size, license, build

| File | Lines | Contents |
|---|---|---|
| `st.c` | 2,712 | The terminal: escape sequences, the screen, selection, the PTY |
| `x.c` | 2,111 | The X11 front end: window, fonts, drawing, keyboard, mouse, clipboard, the main loop |
| `config.def.h` | 474 | Configuration, compiled into `x.c` (`x.c:64`): font, colors, shortcuts, the key table |
| `st.h` | 126 | What `st.c` exports |
| `win.h` | 41 | What `x.c` exports |
| `arg.h` | 50 | Argument parsing |

The license is MIT/X Consortium (`LICENSE`). The build is a POSIX
`Makefile` of 51 lines that compiles two files; `config.mk:16-21` names
the dependencies: libX11, libXft, fontconfig, freetype2, libm, librt,
and libutil. All but libutil, for `openpty`, are used by `x.c` only.

`st` has no scrollback: it relies on an external program named by
`scroll` (`config.def.h:22`, `st.c:680-682`), or on a multiplexer.

### The interface between `st.c` and `x.c`

What `st.c` calls in `x.c` (`win.h:26-41`):

| Function | Called at `st.c` | What it does in `x.c` | In `vw.c` |
|---|---|---|---|
| `xstartdraw` | 2686 | Returns whether the window is visible | Return 1 |
| `xdrawline(line, x1, y, x2)` | 2677 | Draws one row of glyphs | Needed |
| `xdrawcursor` | 2698 | Erases the old cursor, draws the new one | Needed: one layer that moves |
| `xfinishdraw` | 2702 | Copies the back buffer to the window | Send the transaction |
| `xsetmode(set, flags)` | 1494-1594, 2370-2377 | Sets bits of `win.mode`: app cursor, app keypad, reverse video, hide cursor, mouse modes, focus reporting, bracketed paste | Needed: a few lines |
| `xsetcursor(shape)` | 1829 | Sets the cursor shape (DECSCUSR) | Needed |
| `xloadcols` | 1967, 2369 | Loads the palette | Needed, without X color names |
| `xsetcolorname`, `xgetcolor` | 1948-1987, 1876 | Change and query a palette color (OSC 4, 10, 11, 12, 104) | Needed, short |
| `xsettitle`, `xseticontitle` | 1914-1924, 1996, 2664 | Set the window title | Stub: the protocol has no title |
| `xbell` | 2235 | Rings the bell, sets the urgency hint | Stub |
| `xsetpointermotion` | 1520-1535 | Asks X for motion events | Stub |
| `xsetsel`, `xclipcopy` | 1930-1931 | Set the selection and copy it (OSC 52) | Stub at first |
| `xximspot` | 2704 | Tells the input method where the cursor is | Stub |

What `x.c` calls in `st.c` (`st.h:80-112`):

| Function | Called at `x.c` | Purpose |
|---|---|---|
| `tnew`, `selinit` | 2104, 2107 | Create the terminal |
| `ttynew` | 1952 | Start the shell on a PTY; returns the file descriptor to poll |
| `ttyread` | 1975 | Read from the PTY and interpret |
| `ttywrite` | 328, 433, 591-594, 1791-1797, 1875, 1894 | Send bytes to the PTY: keys, pasted text, mouse and focus reports |
| `tresize`, `ttyresize` | 742, 744 | Resize the grid, and tell the PTY (`TIOCSWINSZ`) |
| `ttyhangup` | 1912 | The window was closed |
| `draw`, `redraw` | 2023, 310, 1713, 1743 | Draw dirty rows; mark all dirty and draw |
| `tattrset`, `tsetdirtattr` | 2011, 2017 | Blinking text: is there any, and mark its rows dirty |
| `selstart`, `selextend`, `selclear`, `selected`, `getsel` | 359-361, 502, 616, 688, 1528-1551, 1670 | Selection |
| `resettitle` | 1231 | Reset the title |
| `utf8encode`, `xmalloc`, `xrealloc`, `xstrdup`, `die` | several | Utilities |
| `printscreen`, `printsel`, `sendbreak`, `toggleprinter` | through `config.def.h:192-195` | Shortcuts |

### Drawing

- **Cells.** A `Glyph` is a code point, a 16-bit `mode`, and a 32-bit
  foreground and background (`st.h:62-68`). A color is an index into
  the palette, or 24-bit RGB marked by bit 24 (`st.h:20-21`,
  `st.c:1312-1335`). The attributes are bold, faint, italic, underline,
  blink, reverse, invisible, struck, wrap, wide, and the dummy cell
  after a wide one (`st.h:23-37`).
- **Dirty rows.** `term.dirty` is one flag for each row (`st.c:118`). A
  cell that changes sets its row's flag (`st.c:1228`), and scrolling and
  clearing set a range (`tsetdirt`, `st.c:969-981`). `draw` calls
  `xdrawline` for each dirty row, over all its columns, then
  `xdrawcursor` and `xfinishdraw` (`st.c:2667-2705`). There is nothing
  finer than a row.
- **Runs.** `xdrawline` splits a row into runs of cells with equal mode,
  foreground, and background (`ATTRCMP`, `st.h:13-14`), with reverse
  toggled for selected cells, and draws each run with
  `xdrawglyphfontspecs` (`x.c:1658-1687`). A run is a background
  rectangle, then the glyphs, then a rectangle for an underline or a
  strike-through (`x.c:1485-1507`). Reverse, faint, blink, and invisible
  are resolved to two colors before drawing (`x.c:1395-1467`). A
  ViewWire front end can take this split as it is: one run is what a
  layer can hold.
- **The cursor.** `xdrawcursor` redraws the cell under the old cursor,
  then draws a block, an underline, or a bar by DECSCUSR shape, or a
  hollow box when the window has no focus (`x.c:1523-1608`).
- **Cell size.** The cell's width is the font's average advance over the
  printable ASCII characters, rounded up (`x.c:965-978`, `x.c:1032`).
  `st` measures the font. A ViewWire app cannot (see
  [Text layers](#text-layers-and-a-grid-of-cells)).
- **How often.** The main loop waits on the PTY and the X connection
  with `pselect`. After the first byte or event it waits for 2 ms of
  silence, with the wait shrinking, and draws after 33 ms at the latest
  (`x.c:1989-2023`, `config.def.h:56-57`): about 30 frames a second
  under `cat` of a large file, and one draw for each key otherwise.
  Blinking text is redrawn every 800 ms (`config.def.h:63`). For
  ViewWire this is already right: one transaction for each `draw`.

### What `vw.c` has to implement

| Part | In `x.c` | Lines there | In `vw.c` |
|---|---|---|---|
| Main loop, `main`, options | `run`, `main`, `usage` | 1927-2111 | The same loop with standard input, which is the socket to the launcher service, in place of the X connection; about 150 lines |
| Session | `xinit`, hints, geometry | 852-910, 1130-1245 | Read the viewport, derive columns and rows, call `cresize`; about 60 |
| Drawing rows | `xmakeglyphfontspecs`, `xdrawglyphfontspecs`, `xdrawline` | 1246-1521, 1652-1697 | Runs to layers, with a cache of the layers of each row; about 250 |
| Cursor | `xdrawcursor` | 1523-1608 | One layer; about 40 |
| Colors | `xloadcolor`, `xloadcols`, `xgetcolor`, `xsetcolorname` | 764-851 | The 6×6×6 cube and the gray ramp are computed (`x.c:764-792`); the 16 named colors need a table; `#rrggbb` parsing; about 80 |
| Keyboard | `kmap`, `kpress`, `match` | 1802-1896 | A key event to a keysym and a mask, then the same code; about 120, most of it the table of key names |
| Modes, resize | `xsetmode`, `xsetcursor`, `cresize`, `xresize` | 728-763, 1731-1755 | The same; about 60 |
| Stubs | title, bell, selection, IME | | About 40 |
| Fonts | `xloadfont`, `xloadfonts`, font cache | 911-1075 | Nothing: the display has the fonts |
| Selection, clipboard, mouse | `mousesel` to `bmotion` | 258-727 | Nothing at first |
| IME | `ximopen` to `xicdestroy` | 1076-1129 | Nothing at first |

That is 700 to 900 lines, an estimate, plus the binding to the protocol.
`st.c` needs one change, in `execsh` (see
[The PTY and the sandbox](#the-pty-and-the-sandbox)); everything else is
`files/vw.c`, a `config.h`, and a patch to the `Makefile` and
`config.mk`.

What can be dropped at first, and what each costs later:

| Dropped | Needs, to come back |
|---|---|
| Selection and copy | Pointer events exist; the clipboard does not |
| Paste | The clipboard, display to app |
| Mouse reporting (`mousereport`, `x.c:365-434`) | A button and modifiers in pointer events, and the wheel as an event |
| IME (`XmbLookupString`, `x.c:1859`) | Composition events |
| Font fallback (`x.c:1246-1377`) | Nothing: the display does it. But a fallback glyph of another advance breaks the grid |
| Zoom (`x.c:296-323`) | Nothing: a font size |
| Title, bell, urgency | A request on the system channel, or nothing |

### Keyboard

`kpress` (`x.c:1845-1896`) gets three things from X for each key press:
a **keysym**, the **modifier state**, and a **string** of up to 64 bytes
that the key composes to, from `XmbLookupString` with an input method or
`XLookupString` without (`x.c:1858-1864`). Releases are not handled:
only `KeyPress` is in the handler table (`x.c:192-203`). A repeat
arrives as another press. It then tries, in order:

1. **Shortcuts**, by keysym and modifiers (`config.def.h:190-204`):
   zoom, copy, paste, print, break.
2. **The key table**, `key[]` (`config.def.h:243` to the end, 214
   entries), searched by `kmap` (`x.c:1808-1842`). An entry matches a
   keysym and a modifier mask, with Num Lock and the layout switch
   ignored (`config.def.h:237`), and two terminal modes: application
   keypad and application cursor. It gives the escape sequence, such as
   `\033[A` or `\033OA` for Up. Only keysyms from `0xFD00` up, the
   function and cursor keys, are looked up, unless listed in
   `mappedkeys` (`x.c:1815-1822`).
3. **The string.** With Alt and one byte, it is prefixed with ESC, or
   has bit 7 set in 8-bit mode (`x.c:1882-1893`); then it is written to
   the PTY.

Control characters are in neither table: Ctrl+C becomes `0x03` inside
`XLookupString` (Xlib's behavior, **not verified** from its source).
`vw.c` has to do that mapping itself.

So a keyboard event in ViewWire's protocol must carry, for a terminal:

| Field | Why |
|---|---|
| Phase: down, repeat, up | `st` uses down and repeat. Ghostty's key encoder takes all three (`include/ghostty/vt/key/event.h:33-37`), for the Kitty keyboard protocol |
| A named key for keys that produce no text: arrows, Home, F1, Enter, Backspace, keypad keys | The key table is indexed by it. The names of the W3C `KeyboardEvent.key` map to keysyms with a table |
| The physical key, as in `KeyboardEvent.code` | Not for `st`. Ghostty's encoder takes a physical key and an unshifted code point (`event.h:452`, `event.h:605`) |
| Modifiers: Shift, Control, Alt, Meta | The masks of the key table; Alt as ESC prefix |
| Text: the UTF-8 the key produces under the user's layout, after dead keys | Step 3. The app cannot know the layout, which is the device's |

A terminal needs every key, including Tab, Escape, and Ctrl+W, which a
browser or the system otherwise takes. Which keys the web display can
keep from the browser is **not verified**.

### The PTY and the sandbox

`ttynew` (`st.c:761-818`) calls `openpty`, forks, and in the child
calls `setsid`, makes the slave its standard input, output, and error,
takes it as the controlling terminal with `TIOCSCTTY`, and calls
`execsh`. `execsh` (`st.c:661-710`) looks the user up with `getpwuid`,
and **exits with "who are you?" if there is no entry** (`st.c:667-672`).
The shell is `$SHELL`, or the user's shell in passwd, or `/bin/sh`
(`config.def.h:19`). It sets `LOGNAME`, `USER`, `SHELL`, `HOME`, and
`TERM=st-256color` (`config.def.h:77`) and calls `execvp`.

What [the sandbox](security.md#the-sandbox-step-by-step) gives today
(`crates/wireos-launcher/src/sandbox.rs:92-131`), checked on this
machine by running a script under `bwrap` 0.12.0 with the same
arguments:

| Need | Today |
|---|---|
| `/dev/ptmx` and `/dev/pts` | Present: `--dev /dev` mounts a devpts of the sandbox's own. `openpty` succeeds and gives `/dev/pts/0` |
| `fork`, `setsid`, `TIOCSCTTY` | Work. `--new-session` takes the launcher's terminal away and does not keep a child from taking the PTY |
| A shell | `/bin/sh` of the host, read-only, with the host's `/usr`. With an image for each app (step 3) the port has to bring a shell and the tools |
| A passwd entry | Absent: there is no `/etc/passwd`, and `getpwuid` finds nothing. `st` exits. The port patches `execsh` to go on without one |
| `HOME`, `TERM`, `LANG` | Absent: `--clearenv`. `st` sets `TERM` and `HOME` itself; `HOME` has to exist |
| The terminfo entry `st-256color` | Not on this machine. The port installs `st.info`, or sets `termname` to an entry the image has |
| A writable file system | Absent. The shell cannot create a file, and has no `/tmp` |
| The network | Absent, until step 4 |
| The ViewWire stream | Standard input, a socket (`docs/security.md:58-60`). `st` does not read standard input unless given `-l`, and the child replaces it with the PTY, so the two do not conflict |

A shell that can write nothing and reach nothing shows that the port
works, and is of no use beyond that. What a terminal in WireOS is for,
which storage it sees, and whether it may reach the network, are
questions for [open-questions.md](open-questions.md), not answered
here. An app that runs a shell runs any program the image holds, so
resource limits (step 2) and the syscall filter (step 5) matter more
for it than for any app so far.

## ViewWire

Read from `world/viewwire` at commit
`5a7c5517498a8c603b95aa03a9457cd4d805cd78` (2026-12-27).

### Input today

The display sends three messages (`proto/viewwire/v1/viewwire.proto:29-35`,
`docs/protocol.md:848-875`):

| Message | Carries | Lacks |
|---|---|---|
| `Viewport` | Width and height in logical pixels (`viewwire.proto:830-833`) | Pixel density |
| `PointerEvent` | Phase (down, up, cancel, move, leave), pointer ID, position, the layer under it (`viewwire.proto:875-914`) | The button, the modifiers, the pointer type |
| `GestureEvent` | A gesture value that a pointer or a wheel changed on the display | |

A wheel is not reported. The web display turns it into a change of the
gesture values that take the wheel (`crates/viewwire-web/src/lib.rs:212-226`,
`crates/viewwire-sdk/src/ui/mod.rs:408`), and the app sees the
`GestureEvent`.

Absent, and confirmed absent by `docs/protocol.md:926-940`, which lists
"keyboard input" as not yet in the protocol, and by a search of the
proto, the crates, and the TypeScript library: **key events, text
input, focus, the clipboard, and IME**. The web display listens for
`pointerdown`, `pointerup`, `pointermove`, `pointercancel`,
`pointerleave`, and `wheel`, and for nothing from the keyboard
(`crates/viewwire-web/src/lib.rs:484-532`).

Where each would be added:

| What | Files |
|---|---|
| The message | `proto/viewwire/v1/viewwire.proto`: a body of `DisplayToApp`. `docs/protocol.md`: Input, and Validation for what the app must check |
| The web display | `crates/viewwire-web/src/lib.rs`: listeners for `keydown` and `keyup` beside the pointer listeners at 484-532, on a canvas that can take focus; for IME and for the on-screen keyboard of a phone, a hidden input element, as Broadway has (`gdk/broadway/broadway.js:3354` in GTK) |
| The display's state | `crates/viewwire-display/src/scene/`: only if focus is a layer the display knows, as hit testing is |
| The Rust library | `crates/viewwire-sdk/src/session.rs:65-135`, which decodes and validates the three bodies, and a method of `SceneGraphApp` (`crates/viewwire-sdk/src/lib.rs:47-77`); `embed.rs` and `remote.rs`, which pass input to an embedded app |
| The TypeScript library | `ts/src/session.ts:105-145`, the generated code in `ts/gen`, and the widgets that take keys |
| WireOS | `crates/wireos-launcher/src/service/`: the launcher service passes input to the app in front (`pointers.rs`); keys go to the open app, or to the home app |
| The clipboard | The same path in both directions. A browser gives a page the clipboard only after a user's action and with permission, so paste is a request by the app that the display may refuse |

[ViewWire's open question 6](https://github.com/wireos-dev/viewwire/blob/main/docs/open-questions.md#6-how-does-the-display-show-editable-text)
is about text fields edited on the display. A terminal is the other
case: every key goes to the app, and the round trip is accepted, as it
is over SSH.

### Text layers and a grid of cells

A layer shows **one line of text in one style**
(`docs/protocol.md:113-134`, `viewwire.proto:448-476`): the content, at
most 4,096 bytes; one font, with a family, a size, a weight, and
italic; one color, `text_color`; an alignment. There are no spans, no
underline, and no wrapping. The family may be the generic `monospace`.
**The app cannot learn any metric**: not a string's width, not a cell's
advance (`docs/protocol.md:138-142`, and "Text measurement reported to
the app" at `docs/protocol.md:937`). The web display rasterizes each
distinct string and font into a texture of its own with a 2D canvas,
and caches it by content, font, and pixel density
(`crates/viewwire-web/src/renderer/text.rs:1-5`).

What the attributes of a cell map to:

| Attribute | With layers that exist |
|---|---|
| Foreground, incl. 24-bit | `text_color` |
| Background | `background_color` of the run's layer, or a layer under it |
| Bold, italic | `Font.weight` 700, `Font.italic` |
| Faint, reverse, invisible | Resolved to colors by the app, as `x.c` does |
| Underline, struck | A layer one pixel high |
| Blink | The app changes the color on a timer, as `st` does |
| Wide | A run of its own, two cells wide; the display's font decides whether the glyph fits |

The candidates for a full screen of 80×24. The bytes are computed by
hand from the proto (a `SetLayer` with a frame, a text of N bytes with
a font, and a color is about N + 75 bytes; one with a frame and a
background color about 53), **not measured**:

| Candidate | Layers | Bytes, full screen | What decides it |
|---|---|---|---|
| 1. One text layer for each row | 24 | 3.7 KB | Only for rows of one foreground color. The row's cells are placed by the display's font, so a column drifts from the cell width the app assumed, by the difference in advance times the column |
| 2. One text layer for each run, with its background, and thin layers for underlines | 24 for plain output; about 150 to 200 for a colored listing or an editor, at 6 runs a row; 3,840 at worst, one cell a run | 3.7 KB; about 15 KB; about 250 KB | Each run starts at its exact column, so drift is bounded by the run's length. The worst case is under the limit of 50,000 layers, and is one texture for each distinct string |
| 3. A new grid layer: cells as runs of code points with a style, drawn by the display from a glyph atlas | 1 | 2 to 6 KB with run-length coding; 31 KB at 16 bytes a cell, raw | Exact, and one layer however the colors fall. A new layer type in every display |

For comparison, the same screen as pixels, at 8×16 pixels a cell, is
983 KB uncompressed.

A change of one row is one row's layers in each candidate: under 200
bytes for a typed character. Moving the cursor is one `frame`
property.

**Measure candidate 2 first**, with rows of one run falling out as
candidate 1. It needs nothing new in the protocol, `xdrawline` already
produces the runs, and it exposes the two unknowns: whether the
display's monospace font keeps a grid when the app assumes an advance
(0.6 em is common, **not verified**), and what a full redraw of 200
text textures costs in the web display. If the drift is visible, the
smallest fix is not the grid layer but **fixed-pitch text**: a field
of `Text` that gives the advance of a cell, which the display then
uses in place of the font's. The grid layer is for the case that the
number of layers, not the drift, is the problem.

### Pixels

An app cannot send pixels. The only image is `background_image`, a
path on the origin the session came from, which the display downloads
with HTTP GET (`viewwire.proto:224-232`, `docs/protocol.md:368-372`).
An app in the sandbox has no way to put a file on that origin.
`docs/protocol.md:934-935` lists "images other than backgrounds" and
"custom drawing" as not in the protocol. This is the same gap as
[open question 7](open-questions.md#7-how-does-an-app-show-a-web-browser).

### How a program in C speaks the protocol

There is no C ABI: no `extern "C"`, no `staticlib`, no header in any
crate. The two `cdylib` crates are the WebAssembly modules. An app is a
process whose standard input is a Unix domain socket to the launcher
service; each message is a protobuf envelope prefixed with its length
as a 32-bit little-endian integer, at most 16 MiB
(`docs/protocol.md:17-28`, `crates/viewwire-sdk/src/stream.rs:15`).

What the Rust library offers at the level of layers
(`crates/viewwire-sdk/src/lib.rs:1-16`):

| Part | What it is |
|---|---|
| `SceneProxy` (`ui/mod.rs:647-1021`) | The app's copy of the tree: `create_layer`, `set`, `set_children`, `remove`, `set_root`, `animate`, `set_looks`, `set_gesture_value`, and `take_transaction`. It assigns layer IDs and checks values before they are sent |
| `Props` (`ui/mod.rs:76-177`) | A builder for the 17 layer properties |
| `Session` (`session.rs:37-149`) | `handle_message(bytes)`, `tick`, `take_message() -> bytes`. It does no I/O, so it fits a loop that the program owns, such as `st`'s `pselect` |
| `stream::frame`, `Frames` (`stream.rs:41-79`) | The length prefix, both ways |
| `serve_on_stdin` (`serve.rs:29`) | A blocking loop that owns the process. Of no use to `st`, which has its own |
| `Embedded`, `RemoteApp` (`embed.rs`, `remote.rs`) | Running another app inside one's layers. Not needed by a port |

A C ABI, `libviewwire`, as a `staticlib` with a header, would expose:

- a session: `vw_session_new`, `vw_session_feed(bytes)`,
  `vw_session_take(bytes)`, with the framing inside, and no file
  descriptor;
- layers: create, set, set children, remove, set root, with the
  properties as a plain struct with a mask of the fields that are set;
  `animate` when GTK needs it;
- events: a function that returns the next viewport, pointer, gesture,
  or key event as a tagged struct, in place of the `SceneGraphApp`
  trait, so that C keeps its own loop.

That is an estimated 500 to 800 lines of Rust and a header of 200.

The alternative is the wire format by hand in C. `st` needs to encode
`Transaction`, `Operation`, `SetLayer`, `RemoveLayer`, `SetRoot`, and
five of the properties, and to decode `Viewport`, `PointerEvent`, and
the key event: varints, fixed 32-bit floats, and length-delimited
fields, with the framing, in an estimated 400 to 600 lines of C with no
dependency.

**Decided (2026-12-27): the wire format in C, generated.** The first
recommendation here was `libviewwire`, and it was overruled for these
reasons:

- **It is one more layer.** A port would depend on a Rust library behind
  a C header, and a defect could be in either. The protocol itself is
  small: a length prefix and protobuf messages.
- **It does not save the next language the work.** A port in Zig, Go, or
  Kotlin would bind the C ABI or write the protocol in its own language;
  protobuf has a generator for each of them, so the second is no more
  work than the first.
- **Nothing above the layers is reused in any case.** The widgets are in
  TypeScript, and a port does not use them: it has a toolkit of its own.
  What a C ABI would share is the copy of the tree and the checks, not
  the widgets.
- **Each port is built in a container image of its own.** A Rust
  `staticlib` would have to be built in that image, or against its libc,
  for every port.

To keep a port from carrying a copy of the protocol that goes stale, the
messages are not encoded by hand: the C code is generated from
ViewWire's `.proto` files, at the revision `world.lock` names, when the
port is built. [nanopb](https://jpa.kapsi.fi/nanopb/) is the likely
generator: plain C with no allocation of its own, under the zlib
license. Not verified: that nanopb handles every construct the `.proto`
files use. What the port still writes itself is the framing, layer IDs,
and its copy of the tree, an estimated 200 to 300 lines of C, shared by
the ports that are in C.

What is given up: the checks of `SceneProxy`. A port that sends an
invalid transaction is stopped by the launcher service, which validates
everything an app sends; the port finds its mistakes there, in tests.
The protocol still has no version
([ViewWire's open question 10](https://github.com/wireos-dev/viewwire/blob/main/docs/open-questions.md#10-how-is-the-protocol-versioned)),
which matters less while every port is built with the system from one
lock.

## GTK 4

Repository `https://gitlab.gnome.org/GNOME/gtk`, branch `main`, commit
`9fae511e7704325280fa6e5a3ad2d48a6bb5ed52` (2026-12-22), version 4.25.2
(`meson.build:2`).

### Broadway

Broadway exists in this version, behind the build option
`broadway-backend` (`meson.options:17-20`). It is deprecated: the
backend since 4.18, "will be removed in GTK 5"
(`gdk/broadway/gdkdisplay-broadway.c:316`; `NEWS:3609-3611`, under
4.17.4), and the renderer since 4.20
(`gsk/broadway/gskbroadwayrenderer.c:1046`; `NEWS:2504-2505`, under
4.19.3). Its own document calls it "an experiment" that "may not be
up-to-date" (`docs/reference/gtk/broadway.md:7-9`).

| Part | Files | Lines |
|---|---|---|
| The GDK backend: display, surface, seat, device, keys, event source, draw contexts, drag and drop, monitor, cursor | 12 `.c` files in `gdk/broadway` | 3,874 |
| Its connection to the daemon | `gdk/broadway/gdkbroadway-server.c` | 772 |
| Headers, incl. the protocol (`broadway-protocol.h`, 370) | `gdk/broadway/*.h` | 1,374 |
| The daemon `gtk4-broadwayd`: HTTP and WebSocket server, the tree of nodes of each surface, the diff | `broadwayd.c`, `broadway-server.c`, `broadway-output.c` | 3,518 |
| The page in the browser | `gdk/broadway/broadway.js` | 3,363 |
| The GSK renderer | `gsk/broadway/gskbroadwayrenderer.c` | 1,052 |
| The input method | `gtk/gtkimcontextbroadway.c` | 100 |

How it works:

- **Processes.** The app does not serve the browser. The GDK backend
  connects to `gtk4-broadwayd` over a Unix domain socket,
  `broadwayN.socket` (`gdk/broadway/gdkbroadway-server.c:120-139`), and
  the daemon serves HTTP and a WebSocket on port 8080 + N
  (`gdk/broadway/broadwayd.c:587-594`). There is no in-process server.
  The daemon is to Broadway what the launcher service is to WireOS.
- **Rendering.** For each frame the renderer walks the tree of render
  nodes and writes a flat array of 32-bit words: a node type, an ID, and
  the node's values (`gskbroadwayrenderer.c:603-971`). It handles 15
  node types itself, one conditionally, and **draws the other 22 with
  Cairo into a texture** (`gskbroadwayrenderer.c:907-970`). A texture
  is sent as a PNG through shared memory
  (`gdk/broadway/gdkbroadway-server.c:627`).
- **Text is sent as pixels.** `GSK_TEXT_NODE` is in the fallback list
  (`gskbroadwayrenderer.c:909`).
- **Diffing, in two places.** In the app, a node object that was in the
  previous frame is sent as `BROADWAY_NODE_REUSE` with its old ID, by
  pointer identity (`gskbroadwayrenderer.c:407-424`): GTK caches the
  render nodes of widgets that did not change. In the daemon, the new
  tree is compared with the old by hash and value, and the browser gets
  operations: insert, remove, move after a child, patch a texture, patch
  a transform (`gdk/broadway/broadway-output.c:396-600`,
  `broadway-protocol.h:28-32`).
- **The browser** makes a `div` or an `img` for each node and lets CSS
  draw it (`gdk/broadway/broadway.js:638-900`).
- **Input.** Pointer, button, scroll, touch, key press and release,
  and focus (`broadway-protocol.h:53-67`). A key event carries a GDK
  key value, computed in the browser, and the modifier state
  (`broadway-protocol.h:135-140`).

### Render node types

`GskRenderNodeType` has 38 values (`gsk/gskenums.h:167-205`). "Fallback"
means drawn with Cairo and sent as a texture.

| GSK node | Broadway | Closest in ViewWire |
|---|---|---|
| `CONTAINER` | Container | A layer with children |
| `CAIRO` | Texture | None: needs an image from bytes |
| `COLOR` | Color | `frame` and `background_color` |
| `LINEAR_GRADIENT` | Linear gradient | `background_gradient`, linear, up to 8 stops |
| `REPEATING_LINEAR_GRADIENT` | Fallback | None |
| `RADIAL_GRADIENT` | Fallback | `background_gradient`, radial, up to 8 stops; GSK's start and end radius only in part |
| `REPEATING_RADIAL_GRADIENT` | Fallback | None |
| `CONIC_GRADIENT` | Fallback | None |
| `BORDER` | Border | None: no borders. Four thin layers for a rectangular one |
| `TEXTURE` | Texture | None: needs an image from bytes |
| `INSET_SHADOW` | Inset shadow | None |
| `OUTSET_SHADOW` | Outset shadow | `shadow`, without GSK's spread, and with one radius for all corners |
| `TRANSFORM` | Translation, or a 4×4 matrix | A translation is the frame's origin. `transform` holds translation, rotation about three axes, and scale; a general matrix: none |
| `OPACITY` | Opacity | `opacity` |
| `COLOR_MATRIX` | A recolored texture if the child is a texture; else fallback | None |
| `REPEAT` | Fallback | None |
| `CLIP` | Clip | A layer with `clips_children` |
| `ROUNDED_CLIP` | Rounded clip | `clips_children` with `corner_radius`, if the four corners are equal and circular; else none |
| `SHADOW` | Shadow | None: a layer's shadow is that of its frame, not of its content |
| `BLEND` | Fallback | `blend_mode` for add; the other modes: none |
| `CROSS_FADE` | Fallback | Two layers with opacities, approximately |
| `TEXT` | Fallback: pixels | None as it is: see below |
| `BLUR` | Fallback | None |
| `DEBUG` | Debug, with its child | Its child |
| `GL_SHADER` | Fallback | None |
| `TEXTURE_SCALE` | Fallback | None |
| `MASK` | Fallback | None |
| `FILL`, `STROKE` | Fallback | None: paths are custom drawing ([ViewWire's open question 1](https://github.com/wireos-dev/viewwire/blob/main/docs/open-questions.md#1-how-does-an-app-describe-custom-drawing-inside-a-layer)) |
| `SUBSURFACE` | Its child | Its child |
| `COMPONENT_TRANSFER`, `COPY`, `PASTE`, `COMPOSITE`, `ISOLATION`, `DISPLACEMENT`, `ARITHMETIC`, `TURBULENCE` | Fallback | None |

**Text is the hard one.** A text node holds a `PangoFont` and glyphs:
indices into that font with positions (`gsk/gsktextnode.c:36-50`,
`gsk/gsktextnode.c:199-202`). The string is gone by then, and the
layout, with its line breaks and widths, was computed with a font on
the server. A ViewWire text layer is the opposite: a string, shaped and
measured by the display with a font the app cannot name exactly
(`docs/protocol.md:138-147` in ViewWire). The ways out, none of them
small:

1. Rasterize text on the server and send pixels, as Broadway does.
   Needs images from bytes, and gives up sharp text at any density,
   which is what a scene graph is for.
2. Carry the string to the renderer in a node of our own, added where
   `GtkSnapshot` still has the layout, and give the server and the
   display the same font files, so that Pango's layout on the server
   matches what the display draws. Apps may not send fonts in ViewWire;
   the system providing a fixed set to both sides is a new decision.
   Whether Pango and a browser place the same glyphs with the same font
   is **not verified**.
3. Send glyph outlines or an atlas. A new kind of content in the
   protocol.

Which node types real GTK apps produce, and how many of them, was
**not verified**; it is [experiment 4](#experiments).

### What a ViewWire backend would consist of

By analogy with Broadway:

| Part | Broadway | ViewWire | Estimate |
|---|---|---|---|
| GDK backend | 3,874 + 772 lines, with 1,374 of headers | The same classes: `GdkDisplay` (21 virtual functions, `gdk/gdkdisplayprivate.h`), `GdkSurface` (14, `gdk/gdksurfaceprivate.h`), seat, devices, keys, event source, monitor. The stream to the launcher service on standard input takes the place of the daemon's socket | 4,000 to 5,000 lines of C |
| Surfaces | Each toplevel and popup is a surface in the daemon (`broadway-protocol.h:73-80`) | An app has one root layer: each surface, popups included, is a subtree of it, placed by the backend | In the above |
| Renderer | 1,052 lines, with pixels for 22 node types | Layers for what maps, textures for the rest; stable layer IDs across frames by node identity, as `add_new_node` does; the diff to transactions, which Broadway leaves to its daemon (620 lines in `broadway-output.c`) | 2,000 to 3,000 lines of C |
| Daemon, JavaScript | 3,518 + 3,363 lines | None: the launcher service and the display exist | 0 |
| Input method | 100 lines | Needed with text input | 100 to 300 |
| In GTK itself | `gdk/gdkdisplaymanager.c`, `gsk/gskrenderer.c`, `gtk/gtkimmodule.c`, the build files | The same places | Under 100 |

**It must be a patch to GTK.** A backend cannot be built out of tree:
the table of backends is a static array filled at compile time
(`gdk/gdkdisplaymanager.c:268-289`); the classes a backend subclasses
are declared in private headers that are not installed
(`gdk/gdkdisplayprivate.h`, `gdk/gdksurfaceprivate.h`,
`gsk/gskrendererprivate.h:36`); and the renderer is chosen by code that
names each backend (`gsk/gskrenderer.c:491-493`,
`gsk/gskrenderer.c:568-573`). That fits a port: a patch series on a
GTK tag. The precedent for a backend added in the tree is
`gdk/android`, 11,095 lines.

**Animations arrive as frames.** A GTK animation is a tick callback on
the frame clock (`gtk/gtkwidget.c:3201`), which runs at 60 Hz
(`gdk/gdkframeclockidle.c:35`). Each tick, the widget queues a redraw,
new render nodes are made for what changed, and the renderer is called
with the whole tree (`gtk/gtknative.c:182`). The renderer sees
positions and opacities, not a duration and an easing curve. Over a
network that is 60 transactions a second for as long as anything
moves, each late by the latency and its jitter: the opposite of
ViewWire's rule that animations run on the display
(`docs/scene-graph.md:138` in ViewWire). The same holds for scrolling,
which in ViewWire runs on the display through a gesture value. The
means at hand are coarse: a slower frame clock, or the setting
`gtk-enable-animations` (`gtk/gtksettings.c:561-565`) turned off.
Recovering a CSS transition as an `Animate` would be a patch inside
GTK's CSS machinery, and was not sized.

### Size, dependencies, license

| | |
|---|---|
| Source | `gtk/` 726,069 lines of C and headers, `gdk/` 211,128, `gsk/` 83,909 |
| Required (`meson.build:482-520`) | glib, gobject, gio, and gmodule ≥ 2.89.3 (`meson.build:21`); pango, pangocairo, and pangoft2 ≥ 1.59; cairo and cairo-gobject ≥ 1.18.2; harfbuzz and harfbuzz-subset ≥ 8.4.0; fribidi ≥ 1.0.6; gdk-pixbuf ≥ 2.30; graphene ≥ 1.10; libepoxy ≥ 1.4; libpng, libjpeg, libtiff |
| Epoxy | Required whatever the backend (`meson.build:518`), so OpenGL headers are needed to build even with no GL at run time |
| For a backend | Broadway asks for nothing beyond cairo (`meson.build:571`); Wayland and X11 bring their own lists |
| License | LGPL, version 2 or later: the source headers say "either version 2 of the License, or (at your option) any later version" (`gtk/gtkwidget.c:5-7`). `COPYING` is the text of the GNU Library General Public License, version 2 |
| Built size | **Not verified**: nothing was built |

Each dependency is a port of its own under
[principle 3](philosophy.md#3-everything-is-built-from-source), and
glib 2.89 is newer than what a stable distribution has.

## Ghostty

Repository `https://github.com/ghostty-org/ghostty`, branch `main`,
commit `277bf810a6c08c4e8460c2afd7d2d00ce92bfb6d` (2026-12-26), version
1.4.1-dev (`build.zig.zon:3`).

### License, language, build

MIT (`LICENSE`). Written in Zig; `build.zig.zon:7` requires Zig 0.17.0
at least. The build is `zig build` (`build.zig`), with dependencies
named in `build.zig.zon`. The Linux app links GTK 4 and libadwaita as
system libraries (`src/build/SharedDeps.zig:747`,
`src/build/SharedDeps.zig:755`). Sizes: `src/terminal` 216,209 lines of
Zig, tests included; `src/renderer` 14,077; `src/apprt/gtk` 26,600.

### How the GTK front end draws the terminal

Not with a `GtkGLArea`, which only the inspector uses
(`src/apprt/gtk/ui/1.0/imgui-widget.blp:10`). The terminal is a custom
widget, `GhosttyRenderSurface`, inside a `GtkGraphicsOffload`
(`src/apprt/gtk/ui/1.0/surface.blp:23-41`). The OpenGL renderer makes
an EGL context of its own, OpenGL 4.3 core profile
(`src/renderer/OpenGL.zig:39-40`, `src/renderer/OpenGL.zig:61-68`),
draws each frame offscreen on a render thread, and hands it over as a
DMABUF, or, when that fails, as RGBA8 pixels read back into memory
(`src/renderer/OpenGL.zig:277-300`, `src/renderer/Dmabuf.zig:1-9`). GTK
shows the frame as a texture.

So under a GTK port to ViewWire, Ghostty's window, tabs, and dialogs
would be layers and its terminal a texture node, updated whenever the
terminal changes: the pixel stream that ViewWire exists to avoid. It
would also need EGL in the sandbox, in software; whether Mesa's
software renderer runs there is **not verified**.

### The apprt and the renderer

- **Runtimes.** The build option has two values, `none` and `gtk`
  (`src/apprt/runtime.zig:5-12`). The implementation is chosen at
  compile time (`src/apprt.zig`, the `runtime` switch): an executable
  uses `none` or `gtk`; a build of the library uses `embedded`
  (`src/apprt/embedded.zig`, 2,717 lines), which is how the macOS app
  embeds Ghostty; a WebAssembly module uses `browser`, a stub of 4
  lines.
- **What an apprt implements.** No interface is written down; it is
  whatever the core calls on `App` and `Surface`. In `embedded.zig`
  that is, for `App`: `performAction` (`:303`), which gets every one of
  about 70 actions in `src/apprt/action.zig` (new window, new tab, set
  title, ring bell, and so on), `performIpc`, and `wakeup`; for
  `Surface`: the content scale, the size, the cursor position,
  clipboard requests, `close`, the environment of the shell, and the
  options of the render device (`:824-1131`, `:1352-1390`); and it
  calls the core for keys, text, preedit, mouse, scroll, and focus
  (`:1189-1307`). The list is inferred from that one file and is
  **not verified** against the core.
- **Renderers.** `Backend` is `opengl` or `metal`
  (`src/renderer/backend.zig:5-7`). Both are a `GraphicsAPI` under one
  generic renderer, `GenericRenderer(GraphicsAPI)`
  (`src/renderer.zig:37-42`; `src/renderer/generic.zig`, 3,693 lines).
  The generic renderer reads the terminal's state, rebuilds buffers of
  cells for the GPU (`generic.zig:2630`), keeps the glyph atlas
  textures in step with the font grid (`generic.zig:1889-1904`), and
  draws. What a `GraphicsAPI` gets is textures, buffers, and
  pipelines, not cells.
- **A renderer that emits layers** is therefore not a third
  `GraphicsAPI`. It would be a second renderer in place of
  `generic.zig`, reading the same state and producing runs, with an
  apprt beside it: feasible, an estimated 1,500 to 2,500 lines of Zig
  for the renderer and as much again for the apprt, and a fork to
  maintain, since the renderer is one compile-time switch with two
  cases.

### libghostty and libghostty-vt

- **`libghostty-vt`** exists as a C library today: `include/ghostty/vt.h`
  and 31 headers under `include/ghostty/vt/`. It is "a whole terminal
  emulator" with the screen, scrollback, cursor, styles, and modes that
  "doesn't draw and it doesn't talk to a pty. Both of those are yours"
  (`include/ghostty/vt/terminal.h:33-37`). It has what a front end
  needs:
  - a **render state**: a copy of the rows, cells, cursor, and colors
    for one frame, with a dirty flag for the whole and for each row
    (`include/ghostty/vt/render.h:24-49`, `render.h:903`), and for each
    cell its graphemes, style, resolved foreground and background, and
    whether it is selected (`render.h:1001-1075`);
  - a **key encoder**, from a key event (action, key, modifiers, UTF-8
    text, unshifted code point) to the bytes for the PTY, by the
    terminal's modes, with the Kitty keyboard protocol
    (`include/ghostty/vt/key/encoder.h:168`,
    `include/ghostty/vt/key/event.h:429-605`);
  - mouse and focus encoding, paste, selection, search, and Kitty
    graphics (`include/ghostty/vt/mouse.h`, `paste.h`, `selection.h`,
    `search.h`, `kitty_graphics.h`).
- It is released apart from the app, with tags `vt-X.Y.Z`, needs
  exactly one Zig release to build (`PACKAGING-LIBGHOSTTY.md:99-113`),
  and builds for Linux, macOS, Windows, and WebAssembly. Upstream calls
  the functionality stable and the API signatures "still in flux"
  (`README.md:157-160`).
- **`libghostty`**, the whole of it, is `include/ghostty.h` (1,317
  lines): the embedding API over the `embedded` apprt, with Ghostty's
  own Metal or OpenGL renderer. It draws pixels, and is of no use here.

"The terminal core from `libghostty-vt` and a ViewWire front end" is
realistic, and is the same shape as the `st` port: where `st.c` gives
`xdrawline` a row and `x.c` splits it into runs, `libghostty-vt` gives
an iterator over dirty rows and cells; where `x.c` maps a keysym with
`kmap`, the key encoder does it. The front end still owns the PTY, the
loop, and the layers. Upstream points to
[Ghostling](https://github.com/ghostty-org/ghostling) as a minimal
complete program of this kind (`README.md:35`); it was not read.

### The realistic path

1. Do the `st` port first. It settles the grid of layers, the key
   event, the PTY, and the protocol in C, on 2,712 lines of C that need no
   toolchain but a C compiler.
2. Put the same front end over `libghostty-vt` at a `vt-` tag. This
   brings scrollback, the Kitty keyboard protocol, selection, and
   better Unicode. It needs Zig in `tools.lock`. In linux-ports it is
   a recipe with `files/` and no patches, or an app in `builtin-apps`
   that links a library built by a recipe; which, is a question about
   what a port is.
3. Leave Ghostty the GTK app alone. Nothing in it beyond the core is
   worth the cost of GTK, and its terminal would be pixels.

**Done**, on 2026-12-28: `linux-ports/ghostty` is a recipe with
`files/` and no patches, at the tag `vt-1.1.0`; Zig is in its build
image, not in `tools.lock`, and the Terminal is started from it
([its README](https://github.com/wireos-dev/linux-ports/blob/main/ports/ghostty/README.md)).
What was decided along the way, and is not yet confirmed, is
[below](#proposed-for-linux-portsghostty-2026-12-28-not-yet-decided).

## What ViewWire must gain

In the order the ports need it.

| # | What | Needed by | Notes |
|---|---|---|---|
| 1 | Key events: phase, named key, physical key, modifiers, text | st, libghostty-vt, GTK | [Keyboard](#keyboard). The web display must take focus and keep keys from the browser |
| 2 | Which app gets the keys | st, all | In WireOS: the app in front. Inside an app, the app decides. Focus in and out as an event, for focus reporting (`x.c:1778-1798` in st) |
| 3 | The protocol in C, generated from the `.proto` files | st, GTK | [Above](#how-a-program-in-c-speaks-the-protocol) |
| 4 | The on-screen keyboard: a way for an app to request it on a device without keys | st on a phone or tablet | Broadway has it: `BROADWAY_OP_SET_SHOW_KEYBOARD` (`gdk/broadway/broadway-protocol.h:83` in GTK) |
| 5 | Fixed-pitch text, or text metrics reported to the app | st, libghostty-vt | Only if [experiment 1](#experiments) shows drift. Metrics are [ViewWire's open question 5](https://github.com/wireos-dev/viewwire/blob/main/docs/open-questions.md#5-how-does-the-app-ask-the-display-what-it-has) |
| 6 | The clipboard, both ways | st (selection, paste, OSC 52), libghostty-vt, GTK | |
| 7 | The button and modifiers in pointer events; the wheel as an event | st (mouse reporting), libghostty-vt, GTK | |
| 8 | IME composition | Text in CJK in any of them; GTK entries | After 1 |
| 9 | Images from bytes | GTK (22 node types, icons, text unless solved), Kitty graphics, [the browser](open-questions.md#7-how-does-an-app-show-a-web-browser) | The largest addition, and shared with open question 7 |
| 10 | A grid layer | st, libghostty-vt | Only if experiment 1 shows that layers for runs are too many |
| 11 | Pixel density in `Viewport` | GTK, for the scale of fallback textures | Listed as not yet in the protocol |
| 12 | Borders, a radius for each corner, inset shadows, a shadow's spread, a general matrix, repeating and conic gradients | GTK | Each is one row of [the table](#render-node-types) |
| 13 | A title, the bell | st, GTK | Requests on the system channel, if wanted |

And in WireOS, for a terminal: a passwd entry or the patch to `execsh`;
`HOME` on storage the user can write; a shell and tools in the app's
image; resource limits.

## Experiments

Each would be a document in [`experiments/`](experiments).

1. **A grid with layers.** A TypeScript app that shows recorded
   terminal contents (a plain listing, a colored one, an editor with
   syntax coloring, a worst case of one color for each cell) at 80×24
   and 200×60 as text layers for runs, and replays scrolling at 30
   updates a second. Measure, in the web display with both renderers
   and in three browsers: the drift of column 80 from the assumed cell
   width; whether runs of spaces and wide characters keep their
   columns; the bytes of each update; the frame time of a full redraw.
   Decides between candidates 1 to 3 and whether fixed-pitch text is
   needed. Needs nothing new.
2. **Keys in the web display.** Which keys a page can keep from the
   browser and the system (Tab, Escape, Ctrl+W, Ctrl+T, Alt, function
   keys), what a phone's on-screen keyboard reports, and the round trip
   of a key over a real network. Decides the fields of the key event.
3. **`st` in the sandbox.** Build `st` unchanged outside WireOS, run it
   under the sandbox's `bwrap` arguments with a virtual X server, and
   list what the shell lacks: the passwd entry, `HOME`, terminfo,
   `/tmp`, job control. Confirms [the table](#the-pty-and-the-sandbox),
   of which only the PTY rows were run.
4. **What GTK draws.** Run `gtk4-demo`, a libadwaita app, and a text
   editor with the Broadway backend as it is, and count, for each
   frame, the nodes of each type and the bytes of PNG against the bytes
   of nodes; then the transactions a second during an animation and a
   scroll. Shows how much of GTK would be a scene graph and how much
   pixels, before any line of a backend is written.
5. **The same font on both sides.** Lay out paragraphs with Pango on
   the server and draw them in a browser with the same font file;
   measure where glyphs differ. Decides whether way 2 for
   [GTK's text](#render-node-types) is open.
6. **`libghostty-vt` under a front end.** After the `st` port: the
   size of the library, its memory for each terminal, and the time of a
   render state update, against `st.c`.

## Proposed for linux-ports/ghostty (2026-12-28), not yet decided

The port `linux-ports/ghostty` was written while the owner was away,
and these choices were made to get it running. Each is a proposal: it
is what the code does now, with the alternatives and why this one was
taken. None is in [the design decisions](design-decisions.md) until it
is confirmed. Numbers are from the port's image tests and a trial in
headless Chromium with ViewWire's web display; the port's
[README](https://github.com/wireos-dev/linux-ports/blob/main/ports/ghostty/README.md)
says what it does.

### 1. A front end in C over libghostty-vt's C API

**Proposed:** the front end is C99, `files/wireos/` of the port, 2,200
lines with its tests, linked statically to `libghostty-vt.a` and to
`lib/viewwire-c`.

**The evidence on the C API**, at `vt-1.1.0`: 31 headers under
`include/ghostty/vt/`, about 16,000 lines with their documentation,
and some 30 example programs in C (`example/c-vt-*`). Everything the
front end needed is there, and nothing had to be patched:

- the render state: a row iterator with each row's dirty flag and an
  identity that stays with the row as it moves
  (`GHOSTTY_RENDER_STATE_ROW_DATA_ID`), the cells' graphemes, style,
  and resolved colors, the cursor's place, style, visibility, and
  blinking, and the palette;
- the key encoder, set from the terminal's modes, with the Kitty
  keyboard protocol; the key names are the W3C codes that ViewWire's
  `KeyEvent` carries;
- the effects a front end gives: writing to the PTY, the size, the
  answer to `XTVERSION`, synchronized output, title, and bell;
- the default colors and the palette as options of the terminal.

The static library needs `-DGHOSTTY_STATIC` and links with gcc and
the C library alone. The one thing found wanting is that "every row is
currently marked dirty after the viewport scrolls"
(`include/ghostty/vt/render.h`): the front end compares what a row
shows with what its layers have, so this costs CPU, not bytes.

**Alternatives.** A Zig front end that imports the module and calls
`libviewwire.a`: it would reach the terminal's internals, which the C
API already exposes as much as a front end needs, and it would put Zig
into the front end too, with nanopb's C reached through `translate-c`,
and without the AddressSanitizer build that st's front end has. A Zig
front end that speaks the protocol itself would carry a second copy of
the protocol, which
[design decision 20](design-decisions.md#20-a-port-in-c-speaks-the-protocol-in-generated-c)
avoids. **Why C:** it keeps `lib/viewwire-c`, the discipline of st's
port (C99, every warning an error, ASan and UBSan in the image tests),
and the Zig toolchain confined to compiling upstream's library.

### 2. Zig and its packages, downloaded by the build image

**Proposed:** the `Containerfile`'s build stage downloads Zig 0.17.1
from ziglang.org and `libghostty-vt-1.1.0-deps.tar.gz` from Ghostty's
release, each checked against a SHA-256 written in the `Containerfile`,
while `port.sh image` builds the image with the network. The recipe
then compiles with `zig build --system`, with no network, from an
empty Zig cache. The hashes were taken from ziglang.org's `index.json`
(and match Ghostty's `flatpak/dependencies.yml`) and from the
release's `SHA256SUMS`; the minisign signatures of Zig's archive, of
`SHA256SUMS`, and of the deps archive were verified, with the keys
published by Zig and by Ghostty, when the hashes were written down.

This bends a rule of linux-ports, that the network is used for the
source and for Debian's packages only; its `CLAUDE.md` and README now
say so and point here.

**Alternatives.** Zig in `tools.lock`, downloaded by
`scripts/tools.sh` here and given to the container: it would make
WireOS know how a port is built, which
[design decision 10](design-decisions.md#10-every-repository-is-built-and-checked-through-three-scripts)
keeps out. `zig build --fetch` in a stage with the network, over the
source: the packages would come from their own hosts at the hashes in
`build.zig.zon`, which Zig verifies, but upstream's build file would be
read with the network on. Zig from Debian: trixie has none at 0.17.
Building Zig from source: hours, for no gain in trust over a pinned
hash. **Why this one:** each download is one file, pinned and
verified before it is unpacked, and nothing of upstream runs while the
network is on.

### 3. The tag `vt-1.1.0`

**Proposed:** `port.toml` pins commit
`58deb5fb92503433c9da25047f9e7932b0ef1a2c`, the tag `vt-1.1.0` of
2026-12-10, with the SHA-256 of its tree as every port has, not a
commit of `main`. A released tag has a signed archive of its Zig
packages, which `main` has not, and an API that upstream released.
Moving on is `port.sh rebase ghostty COMMIT` and two new hashes in
the `Containerfile`.

### 4. st stays in linux-ports, and is not registered

**Proposed:** the Terminal is `linux-ports/ghostty`. `linux-ports/st`
is kept as the reference port, with its image tests, and the registry
no longer names it: `make-world.sh` does not build it, and
`make-ports.sh linux-ports/st` does.

**Alternatives.** Both registered, st as a second terminal in the
Demo folder: two terminals on the home screen that differ in ways a
user cannot see, two images to build with the system, and the tests
of the Terminal run twice. st as the Terminal and ghostty in a folder:
the port with scrollback in its core, the Kitty keyboard protocol, and
a blinking cursor would be the one users do not find. **Why:** one
Terminal; st remains a smaller program to compare with and to try a
change of the protocol on first. Its image, left in `out/images` by an
earlier build, is not removed; that is the TODO on images no longer
named.

### 5. Rows keyed by libghostty-vt's identity, and scrolling by the container

**Proposed:** as st's port, `content` holds the rows and moves when the
screen scrolls; a row's frame is sent only when it moved otherwise.
What differs from the guidance: the row that came in takes the layer
of the row that left, which is then given the new text, instead of a
new layer being created and the old one removed. Measured: a new layer
for each row, from a pool of two for each row of the screen, cost 185
bytes a scrolled line, since the content's list of children changes
each time; reusing the layer that left costs 151, against 146 for st.
No text of a row that stays on screen is sent again. The cost is that
a row that comes back, as when a full-screen program exits, is drawn
again: leaving vi is 465 bytes.

### 6. The cell from the display's capabilities

**Proposed:** the cell is the display's `monospace` advance of `0` and
its line height at 15 logical pixels, the first rounded to a whole
pixel of the screen and the second rounded up to one: 9 by 18 with the web display's Noto Mono (advance 0.600,
line 1.170 em, ratio 2). The program waits for `Capabilities` after
the first `Viewport`, at most 200 ms, then uses st's 0.6 by 1.2 em; a
later `Capabilities` gives a new grid. Without the feature
`fixed-pitch-text`, only ASCII joins a run. **Alternative:** whole
logical pixels always, as st: the same with this font, and a row
taller than the font's line where a ratio of 2 allows a half pixel.

### 7. The cursor blinks on the display, and starts again when it moves

**Proposed:** the cursor's opacity is an `Animate` from 1 to 0 over
1,200 ms with keyframes that make it a step, repeated forever, which
the display plays. It is sent again when the cursor moves, so that a
cursor that moves shows at once, as Ghostty's does while one types.
That is 54 bytes of the 150 a typed character costs; st's cursor does
not blink, and a character costs it 96. **Alternatives:** not starting
it again (about 96 bytes a character, and a cursor that may be hidden
for up to 600 ms after a key); starting it again on keys only, not on
output (the same cost for typing, less for programs that move the
cursor); or a property in the protocol that restarts a layer's
animations in fewer bytes.

### 8. One built-in theme, and how Ghostty's could be read

**Proposed:** Ghostty's default colors, background `#282c34` and
foreground `#ffffff`, and libghostty-vt's palette, set as the
terminal's defaults. A change of colors costs no text: when a program
changes the palette and the background (OSC 4 and 11), the layers get
their new colors only; the test's change, with the new line it
prints, was 795 bytes. Ghostty's theme files are `key = value` lines
(`background`, `foreground`, `cursor-color`, `palette = N=#rrggbb`,
`selection-background`), which a front end can read in a few dozen
lines and give to libghostty-vt as `GHOSTTY_TERMINAL_OPT_COLOR_*`.
**Open:** where a theme would come from, a file in the image or a
setting of the user passed by the launcher service; neither exists.

Since then (2026-12-28): the Terminal's menu chooses one of five
themes built in, Ghostty's default, Dracula, Nord, Solarized Dark, and
Solarized Light, and sets its font size, through the system UI
([design decision 23](design-decisions.md#23-an-apps-menu-is-data-and-the-system-ui-draws-it),
proposed). Neither is kept when the Terminal closes.

### 9. What the protocol could gain for a terminal

Proposed only; nothing was changed in ViewWire.

- **Box drawing to the cell's edges.** Ghostty draws box-drawing and
  block characters itself, to fill the cell. Here they are glyphs of
  the display's font, and the vertical lines of a box show gaps where
  the cell is taller than the glyph, as with st. A text layer with a
  cell width could ask the display to draw U+2500 to U+259F as
  shapes.
- **A border on a layer**, for the hollow block cursor, which is now a
  block.
- **Underline styles** (double, curly, dotted, dashed), now all one
  line.
- The pointer's buttons, modifiers, and wheel, which scrolling back,
  selection, and mouse reporting need, already in
  [What ViewWire must gain](#what-viewwire-must-gain).

### 10. Keys as Ghostty encodes them

**Proposed:** the port gives libghostty-vt the key, the text, and the
key unshifted, as Ghostty's GTK front end does, and sends what the
encoder answers. So Ctrl+[, Ctrl+I, and Ctrl+M are `CSI 91;5u`,
`CSI 105;5u`, and `CSI 109;5u`, and Ctrl+Shift and a letter is
`CSI code;6u`, as in Ghostty, not `ESC`, `Tab`, `CR`, and the control
character, as in st and xterm. **Alternative:** map those few keys to
the legacy bytes in the front end, as a user of st would expect.

## Not verified

Three of these are **answered** for `st` by its port, one in part, and are marked;
the rest stand.

- Nothing was built: no binary size, build time, or memory use of
  `st`, GTK, or Ghostty. **Answered in part for `st`:** it is built and runs;
  its exported image is 91 MB with the base image, and a build with
  podman's cache takes 11 seconds. Its memory use was not measured.
- The bytes for each candidate of the grid are computed by hand from
  the proto.
- That monospace fonts commonly advance 0.6 em, and that a 2D canvas
  keeps runs of spaces.
- Xlib's mapping of Control with a letter to a control character, which
  was not read from Xlib's source. **Answered:** the port has no Xlib and
  does the mapping itself, by the table in
  [its README](https://github.com/wireos-dev/linux-ports/blob/main/ports/st/README.md).
- Which keys a browser lets a page keep.
- The sandbox was tried for `openpty`, `fork`, `setsid`, `TIOCSCTTY`,
  `getpwuid`, the environment, and writing a file, with a script, not
  with `st`. **Answered:** `st` runs in the sandbox of its image, and
  tests here and in linux-ports start it there and type into its
  shell.
- What an apprt in Ghostty must implement, inferred from
  `src/apprt/embedded.zig` alone; the count of actions is approximate.
- Whether EGL with a software renderer works in the sandbox.
- Which render nodes real GTK 4 apps produce; `broadway.js` beyond the
  list of nodes it handles; the Android backend, whose size alone was
  counted.
- GSK's parameters for outset shadows and radial gradients in the
  table of node types are from the API as remembered, not from the
  lines of this commit.
- Ghostling, and the WebAssembly builds of `libghostty-vt`.
  **Answered in part:** the port of Ghostty builds libghostty-vt
  1.1.0 and runs it; Ghostling was read as a model for the front end.
  The image is 91 MB, as st's, most of it the base; the program is
  2.8 MB stripped; a build from nothing takes about 6 minutes on 4
  cores. Its memory use was not measured.
