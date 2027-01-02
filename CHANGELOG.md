# Changelog

Notable changes to the system: the server, the launcher, and the apps
that come with it. Changes to the library that apps are written with are
in [ViewWire's changelog](https://github.com/wireos-dev/viewwire/blob/main/CHANGELOG.md).

A version is a version of the whole system, the same in all five
repositories
([design decision 13](docs/design-decisions.md#13-all-repositories-carry-the-version-of-the-system)),
and follows [Semantic Versioning](https://semver.org/). Before 1.0, a
minor version may contain breaking changes. Each version opens with a
one-line summary.

## [Unreleased]

### Added

- AI-generated apps can let the user drag things: the generator's
  reference shows ViewWire's new `Draggable` with a card that remembers
  where it was dropped, and `build_and_try` can drag, from a text or a
  point to another point, so that the model checks that it works.
- A link to WireOS's source on GitHub: at the bottom right of the home
  screen, over the photo, and in About, new in the Settings app, on
  every screen; a phone has it only in About. A tap opens it in a new
  window of the browser, with a layer's new `link`, which any app may
  set to an `https:` address
  ([design decision 42](docs/design-decisions.md#42-an-app-may-link-to-a-web-page-which-opens-in-a-new-window-of-the-browser)).

### Fixed

- With `WIREOS_BROWSER_GPU=1`, the scripts' Chromium draws small and
  tilted text alike with both renderers, now that ViewWire's WebGL 2
  renderer makes its mipmaps as its WebGPU renderer does
  ([the experiment](docs/experiments/gpu-in-headless-chromium.md)).
- In Notes, the checklist on a title line makes it a checklist item,
  not a list inside the title drawn as large and bold as it; body on one
  line of a title of several, and a list then, no longer draws it bold
  with no way to take the bold away; a block of the toolbar on lines of
  several kinds, a title, body text, a list, and code, keeps them in
  their order and leaves no list inside a title; and bold in monospaced
  text, which was lost when the note was opened again, is no longer
  drawn. The commands keep each line one block, as ViewWire's
  changelog says.
  `scripts/test-rich-text.py` checks that what the editor draws is what
  its Markdown says, and runs every block changed into every other, one
  line and two, with a style across, and each block on lines of four
  kinds at once.

## [0.9.2] - 2027-01-01

The home screen shows a daytime photo of Mount Fuji, with labels and a
prompt field that read on it, and embers rise from the field while the
AI agent works; what an app writes reaches the log marked and limited,
and an app that cannot start is grayed out and says why.

### Changed

- The home screen's background is a daytime photo of Mount Fuji over
  Lake Kawaguchi, by Justin Chuang under CC BY 4.0, in place of the
  Andromeda galaxy. The server downloads it from the `media` repository
  on GitHub, at `raw.githubusercontent.com`, instead of Wikimedia
  Commons, and checks its SHA-256 as before. For the bright sky, the
  icons' names are white over a soft dark shadow, as on iOS and macOS,
  instead of light gray, and a light shade over the top of the photo
  replaces the dark vignette at its edges. The glowing particles no
  longer drift behind the icons all the time.
- The home screen's prompt field blurs the photo behind it, and keeps
  its glass without an OpenRouter API key instead of being made
  fainter; the line under it is lighter, in a capsule of dark frosted
  glass. Both stay legible on the photo's reeds.
- A few embers, small glows in the colors of the field's sheen, rise
  out of the prompt field, under an app or on the home screen, while
  the AI agent works on a prompt, and stop when it is done or fails, or
  while the app asks its user. They take the place of the particles
  that drifted behind the home screen's icons all the time.
- The AI agent is asked to give an AI-generated app a vibrant color
  theme, a background of rich color with bright accents, instead of a
  near-black one, and the reference's examples show such colors.
- The Terminal takes how far a finger may move and still tap from the
  display, which now says so in its capabilities
  ([ViewWire's design decision 39](https://github.com/wireos-dev/viewwire/blob/main/docs/design-decisions.md#39-the-display-says-how-far-a-pointer-may-move-and-still-tap)):
  a selection, and a drag of the row of keys above a soft keyboard,
  start only past it, so a tap that brings up the keyboard selects
  nothing on any display. 10 logical pixels stays as the fallback for a
  display that does not say.

### Fixed

- What an app writes to its standard output and standard error, a
  program run in the Terminal's shell included, no longer reaches the
  server's log as it is: each line is marked with the app's name, its
  control characters and escape sequences are made visible, it is cut
  at 1024 bytes, and no more than 100 lines of an app are logged in 10
  seconds, with one line that says how many were dropped.
- An app from a container image that cannot be started, the Terminal
  when its image is not built or is incomplete or when the server runs
  with `WIREOS_SANDBOX=none`, is grayed out on the home screen, and a tap
  on it says why and what to do, such as "Terminal's image is not built:
  run scripts/make-ports.sh linux-ports/ghostty.", instead of opening an
  empty app with the reason only in the server's log. `apps.list` says
  so in the new optional field `unavailable`, and `apps.open` of such an
  app is refused with the same sentence, which the launcher service then
  shows in a notice of its own, above everything, the bar and the home
  screen's prompt field included, as it shows the demo's.

## [0.9.1] - 2027-01-01

The AI agent asks before it books over an event or makes up a list, as
each app's own instructions now tell it; the Terminal runs under a
seccomp filter and shows a row of keys above an iPad's or a phone's
keyboard, which its last line now stays above; Notes draws its
checklist as Apple Notes does and fits its toolbar on a phone.

### Added

- An app tells the AI agent how to use its tools in MCP's
  `instructions`, which its `server/discover` returns and the launcher
  service now passes on: the agent gives them to the model at the end
  of the system prompt, framed as the app's own and under the system's
  rules, 2048 characters at most. Calendar says to look the day up for
  an event at the same time before adding or moving one, and to make a
  change in one call; Reminders, to ask which reminders when the user
  does not say
  ([design decision 41](docs/design-decisions.md#41-an-app-tells-the-agent-how-to-use-its-tools-in-mcps-instructions-which-the-model-is-given-as-the-apps)).
- Calendar's `create_event` and `update_event` list in `overlaps` the
  events at the same time, and the question in Calendar names them, so
  that the user sees a clash before saying yes.
- The agent's system prompt tells the model to ask, before it changes
  anything, for what only the user can say, such as which items they
  want, and not to choose for them, and to end a reply that asks with
  its question, which is how the system UI knows it waits for a reply.
- The Terminal shows a row of keys above an iPad's or a phone's
  on-screen keyboard, as Termius does: Esc, Ctrl, Alt, Tab, the arrows,
  Shift, `|`, `~`, `/`, `-`, Home, End, PgUp, and PgDn, 44 points high,
  dragged sideways where it is wider than the screen. Ctrl, Alt, and
  Shift lock: a tap turns one on, blue, for every key that follows,
  until it is tapped again. Arrows held repeat. The row shows only
  while a soft keyboard is up, which the display now reports to every
  app, with the height it covers (ViewWire's design decision 37), and
  the Terminal's rows end above it.
- While the field where the user talks to the AI agent waits for a
  prompt, under an app or on the home screen, a rainbow slides through
  the letters of its placeholder every half minute, just after the band
  of light that crosses the home screen's icons, so that the eye finds
  it; the letters stay gray around the rainbow, so they read all
  along. All the bands sweep in step with the display's clock, so an
  icon made again, such as after a folder closes, no longer starts its
  own band anew.
- Calendar's glossy "+" button glints at the same moment as the
  rainbow through the field under it, after the home screen's icons,
  instead of at the moment of the first icon.
- The server keeps the home screen's background photo on disk, so
  that a restart does not download its 11 MB again, and starts with it
  while Wikimedia Commons cannot be reached: in `/var/cache/wireos`,
  the unit's new `CacheDirectory=`, when installed, and in `out/cache`
  with `scripts/start-world.sh`, which passes the server's new
  `--cache-dir`. The photo's SHA-256 is pinned in the code: a download
  or a cached file with another hash is refused, and a cached one
  removed and downloaded again
  ([Security](docs/security.md#the-cache-of-the-background-photo)).
- The server's log says how many displays are connected each time a
  launcher service starts or ends, such as `2 connections open`.
- `scripts/make-world.sh --release VERSION` builds a release exactly
  as it was tagged, such as for a demo, whatever `world.lock` names on
  main since: `scripts/checkout-release.sh` checks every repository's
  tag against the release's lock and detaches every checkout at it,
  refusing uncommitted changes instead of dropping them.

- The Terminal runs under a seccomp filter, a denylist after Docker's
  default profile, which bubblewrap installs before its shell starts:
  loading kernels and modules, `bpf`, `perf_event_open`,
  `userfaultfd`, the keyrings, mounting, new namespaces, `io_uring`,
  files by handle, the clock, and other calls of administration fail
  with `EPERM`, and a system call of another architecture kills the
  program. Programs of the image work as before, but `setarch -R`
  ([design decision 40](docs/design-decisions.md#40-the-terminal-runs-under-a-seccomp-denylist-after-dockers-default-profile)).

### Changed

- A wheel or a trackpad settles a toggle, a pager, or any gesture value
  with snap points on one of them half a second after it stops turning,
  instead of leaving it between two, and the app hears the snap point
  ([ViewWire's design decision 38](https://github.com/wireos-dev/viewwire/blob/main/docs/design-decisions.md#38-a-wheel-settles-a-value-with-snap-points-once-it-stops-turning)).
- Notes fits its toolbar on a phone. Where its two rows do not fit,
  as at 390 logical pixels wide or beside the lists on a tablet, the
  editor shows the toolbar of Apple Notes on an iPhone: one row of the
  back button, Aa, the checklist, and Delete, and Aa opens a panel of
  the blocks, each in a font like its own, the styles, and the lists
  with outdent and indent. It fits down to 320 wide, and on a phone
  every button is 44 high. Undo and redo are in the system menu there.
- Notes' checklist button is a ring with a check, as Apple Notes' is,
  to match the round items it makes, instead of "☐". It is drawn with
  views, so it looks the same in every font and renderer.
- Notes' checklist boxes are drawn as Apple Notes draws them: a thin
  gray ring a little taller than a capital, centered on the item's
  first line, and, checked, a disc of Notes' yellow with a white check
  beside gray text, instead of a small ○ or ◉. On a touch screen the
  place a tap checks an item is 44 pixels wide and high at the body
  text of 16. The web display draws them so in every rich text field,
  in the color of the field's new accent.
- The server does not start without a cache directory it can use,
  `--cache-dir` or systemd's `CACHE_DIRECTORY`, and says why.
- While writing an app, `edit_file` takes several replacements, `edits`,
  at most 32: each made in order on what the ones before it left, and
  none made if one does not apply exactly once. A change of layout had
  taken the model one edit a round
  ([the experiment](docs/experiments/round-cap.md)).
- The icon of an AI-generated app may be a symbol such as ✓, ★, or ☾:
  only emoji and the symbols that iOS draws as emoji, such as ☀, ☁,
  ✔, and ⏱ (Unicode's `Emoji` and `Emoji_Component`), are refused,
  where all of U+2600 to U+27BF was, and the refusal names the
  character. The tool's own example had been ⏱, which iOS draws as an
  emoji and is refused now; it is ★.
- A trial of an AI-generated app says, of a tap that changed nothing
  on the screen, which layer took it, how far it reaches, and which
  texts it takes the presses of, or that the tap was outside the
  screen: models had spent trials finding a clear layer over the whole
  screen that took every press
  ([the experiment](docs/experiments/round-cap.md)).
- A trial of an AI-generated app flips a toggle that it taps, and
  moves any other gesture value a tap moves, as a display does: the
  trial had sent the tap to the app alone, so a `Toggle` never flipped
  in a trial, and a model took its toggles out for it.
- An `edit_file` whose text is not in the file says where the two
  part: the line where the longest start of the text that the file
  holds ends, and what each has from there, 120 bytes at most. Models
  had sent a text from memory again and again, with a blank line
  missing.

### Fixed

- A tap on the Terminal no longer selects a cell when the finger moves
  a little: a selection starts once a press has moved more than 10
  pixels. On an iPad one tap brings the on-screen keyboard up again,
  in Chrome and in a web app on the home screen.
- A note in Notes that begins with a code block whose fence is longer
  than three backticks, as the display now writes around a line of
  backticks, no longer shows the fence as its title.
- A tool's `date-time` argument with an offset past `+23:59`, or a leap
  second, passed the check of the `wireos` package's MCP server and
  then read as no time at all, which Calendar and Reminders would have
  kept. Such a time is refused now, and so is any the runtime cannot
  read; a date of the years 0 to 99 is checked as itself.
- Calendar and Reminders counted the days of the years 1 to 99 as those
  of 1901 to 1999, so that the day after 0050-12-31 was 1951-01-01.
- A bundle of an AI-generated app that its build left as a symbolic
  link was followed when the app was tried and kept, to whatever file
  of the machine it named. The build's sandbox runs none of the model's
  code, so nothing could make one, but a bundle must now be a regular
  file.
- A FIFO named as a picture in a session's directory, which only a
  compromised fetcher could make, held a thread of the server for good
  when the picture was asked for. The server no longer waits on it.
- The fetcher took as public an IPv6 address in the rest of `::/8`,
  such as `::2` or `::ffff:0:a00:1`, and one under the NAT64 prefix
  that a network chooses for itself, `64:ff9b:1::/48`, which reaches
  whatever IPv4 address that network routes. Both are refused now.
- Calendar's `update_event` with a new time but no time zone kept the
  times but set the event's zone to UTC, and models called it a second
  time to put the zone back, which the user had to confirm twice. What
  is left out now stays: the zone, the start, and with a new start the
  event's length; a call that would change nothing asks nothing and
  says so.
- On an iPad without a keyboard, the Terminal's cursor line stays above
  the on-screen keyboard: while the keyboard is up for keys, the
  display's drawing area ends above it, and the Terminal has fewer rows
  until it goes away (ViewWire).
- The question an app asks before an agent's change, such as "Add this
  event?", is broken into lines that fit its card, which grows with
  them, instead of cutting a long title at its edge; and the
  conversation, opened while the app asks, is laid out at the top of
  the app with three lines, no longer over the dialog's buttons.

## [0.9.0] - 2026-12-31

DeepSeek V4.1 Flash, the default model now, writes apps again, in up to
80 rounds that carry a cut-off round on and end with the app on the home
screen; Notes keeps the keys typed right after a tap on its toolbar,
which now stays; the Terminal and the OpenRouter API key's field take
the on-screen keyboard on an iPad.

### Changed

- Writing an app takes at most 80 rounds with the model, from 40: an
  app of some size needed more, and the $2 of a prompt still bounds the
  spend ([the experiment](docs/experiments/round-cap.md)).
- A round of writing an app is capped at 32,000 tokens, from 16,000,
  or at what the model's provider takes if less. A round cut off at
  its cap while the model still thought is carried into the next, its
  reasoning kept, and the model told to carry on and not start over,
  as many times as the 40 rounds and the $2 allow; a tool call cut off
  in its arguments is not made, and the model is told so. The agent's
  trace says why each response ended and which provider sent it
  ([the experiment](docs/experiments/cut-off-rounds.md)).
- While writing an app, the model is told it may call several tools
  in one reply, every edit of a fix and then `build_and_try`; 5 rounds
  before the last, that the rounds run out and to build and finish;
  in the last round, with `finish` alone offered, to put the app on
  the home screen as it was last built and tried; and, once, when it answers in words before a `finish` succeeded,
  that the app is not on the home screen. DeepSeek V4.1 Flash had said
  an app was on the home screen without putting it there
  ([the experiment](docs/experiments/round-cap.md)).
- Notes' toolbar shows whenever a note is open, not only while the
  note is edited: on an iPad, dismissing the on-screen keyboard took
  every formatting button away and left only Delete. A tool tapped
  while the note is not edited formats it at its last selection
  without focusing the editor, so that no keyboard comes up for it.
- On a phone held upright, the home screen has four icons to a row, as
  iOS's has, each sized to fit the width: 60 points on a screen 390
  wide, with labels of 12. The launcher app tells a phone held upright
  from its viewport, taller than wide and under 500 logical pixels
  wide; other screens keep icons of 88. The copy of an icon that grows
  into its app starts at the icon's size, whichever it is.
- Calendar's header has two rows on a screen under 480 logical pixels
  wide: the modes, Today, and + above, and the title with ‹ and ›
  below. On a phone held upright, › and + were cut off, and where the
  row overflowed changed from one run to the next.
- On a phone everything is drawn half as large again: ViewWire's web
  display draws at 3 device pixels per logical pixel there, and at 2
  elsewhere, chosen once when the page loads from a coarse pointer that
  cannot hover and a screen under 600 CSS pixels on its shorter side;
  `?scale=2` or `?scale=3` overrides it. `scripts/screenshots.py` draws
  two scenes on an emulated iPhone, 390 by 844 at 3 device pixels per
  CSS pixel: `phone-home` and `phone-reminders`.
- In the Settings app, a list of choices, such as Settings › System ›
  Model, is a rounded group of rows as in iOS's Settings: each choice's
  title at the start, a check at the end of the chosen one, and under
  the title of one that cannot be chosen now why, grayed out.
- The launcher app's home screen has the proportions of iOS's: its
  columns are spread evenly over the screen's width, the icons and the
  edges at least half an icon apart, and rows closer, so that the icons
  are no longer small for the space between them. 700 logical pixels
  wide fit five columns, not four.
- Notes' system menu leaves the text's format, style, and lists to the
  toolbar, and keeps the note's commands and undo and redo: one system
  menu holds what a Mac spreads over the menus of its menu bar, and
  with them it had 20 items.
- `install-world.sh` makes the system user `wireos` again the first
  time, as a distribution's package makes the user of its service, so
  installing takes two steps; an account already there is used.
  `uninstall-world.sh` still leaves it.
- An event the service sends an app before the app listens, as the
  system UI's first, is kept for the app's first handler instead of
  being dropped.
- Reminders and Calendar say the year of a day in another year, in the
  question asked before an agent's change and in Reminders' list, so
  that a reminder for "next year" made a year off is seen.
- The orchestrator's chips are as wide as the display measures their
  text, no longer widened by hand for bold letters.

### Added

- The agent ends a round of writing an app that has reasoned past two
  thirds of its cap with nothing written, and tells the model to write
  the code now: on by default, `WIREOS_AGENT_WRITE_NUDGE=0` turns it
  off ([the experiment](docs/experiments/write-nudge.md)).
- The Terminal can be typed into on an iPad or a phone without a
  physical keyboard: a tap on it brings up the on-screen keyboard, and
  what is typed, dictated, or composed with an IME reaches the shell
  as keys. A tap on the bar puts the keyboard away.
  `scripts/test-onscreen-keyboard.py` checks it in Chromium as an iPad.
- The line under a prompt field says, every second while the agent
  works, the time since the prompt began and the tokens so far, such
  as "42 s · ~12,345 tokens", those of the request that streams
  estimated from its characters until OpenRouter reports them: a model
  that thinks for a minute before its first word no longer looks
  stuck.

- A field under an open AI-generated app, "Change this app…": the model
  changes the app from its files as they are, builds and tries it, and
  the new version takes the old one's place, open; if it fails, the old
  one runs on and the conversation says so. An Undo button beside the
  field goes back a version, of the last 8 kept. A new version keeps the
  user's answer about a host only while it still declares it
  ([design decision 38](docs/design-decisions.md#38-a-field-under-an-ai-generated-app-changes-it-from-its-files-as-they-are-through-the-same-tools)).

- An AI-generated app's sandbox has nothing of the machine's `/usr`
  but its runtime's ELF interpreter and the libraries Bun loads, which
  the interpreter lists on the machine that runs it: no shell, no
  Python, no `curl`, no setuid file. Tests run a bundle there that sees
  only those, and still formats dates in time zones
  ([design decision 37](docs/design-decisions.md#37-an-ai-generated-app-sees-its-runtimes-libraries-and-nothing-else-of-usr)).
- Tests that try to get an AI-generated app out to a network from its
  own sandbox, by the ways it could (`fetch`, WebSockets, TCP and UDP
  with Bun and Node, DNS, IPv6, the host's loopback and Unix sockets,
  raw and netlink sockets, other programs, `bun:ffi`) and assert that
  each fails, and tests that a descriptor an app attaches to a message
  is not kept by the service
  ([security](docs/security.md#what-is-in-place)).
- Tests that no sandbox can gain a privilege: in a program app, the
  agent, the fetcher, a generated app's build, a generated app, and an
  app of a port's image, `no_new_privs` is set, no capability is held,
  and every mount is `nosuid`; the machine's setuid `sudo` and `su` give
  no root; and no file of a port's image, the generator's kit, or an
  installed version is setuid or setgid. `agent/generate/kit.sh`
  refuses to finish a kit with one
  ([security](docs/security.md#no-privilege-in-any-sandbox)).
- More models in Settings › System › Model, at the owner's request and
  before the experiment that is to try them: Claude Sonnet 5.6, GPT-6.2
  Sol, Claude Opus 5.6, Claude Fable 5.2, and GPT-6.3 Astra, beside
  GPT-6 Luna, and DeepSeek V4.1 Flash, the default, which costs less
  than Luna. A public demo on the server's key offers GPT-6 Luna and
  DeepSeek V4.1 Flash alone, shows the others grayed out, "(unavailable in demo
  mode)", and the service refuses them
  ([design decision 36](docs/design-decisions.md#36-the-model-is-a-setting-of-the-system-and-the-file-keeps-only-the-key)).
- "Use My Own OpenRouter API Key" in Settings › System: a plain field,
  which shows what is typed or pasted, as the owner decided on
  2026-12-31, since a key is not remembered at a glance; once given, the
  row says only that the user's key is in use, with Remove. The
  launcher service keeps the key in
  memory for the connection alone, never stored, logged, or said back,
  and gives the agent, which it starts again for it. With it every
  model can be chosen on a demo too
  ([LLM integration](docs/llm-integration.md#the-users-own-key)).
- When writing an AI-generated app fails, the conversation ends with a
  hint at choosing another model in Settings › System; no model is
  chosen for the user.
- The agent asks a model that reasons for its reasoning, a step below
  the model's default effort for a prompt under an app and a step above
  it for an AI-generated app, along the efforts the model takes, and
  gives it back to the model, unchanged, in every
  request after, between a prompt's tool calls and across the prompts
  of a conversation, in each provider's form: OpenAI's encrypted
  reasoning, Anthropic's signed thinking
  ([reasoning](docs/llm-integration.md#reasoning)). It is never shown,
  and the trace has what of it can be read.
- The line under the prompt field, and under the home screen's field
  while an app is generated, says the share of the prompts' tokens that
  the provider read from its cache, "· 72% cached", as OpenRouter
  reports it, in red when it is under 80%; the agent's trace and the
  service's log line of each prompt have the counts.
- A prompt field under an app with tools, Calendar, Reminders, and
  Notes, when a model is set: the user says what to do in that app, in
  words, and a model, through OpenRouter, does it with that app's tools
  and no other's
  ([design decision 34](docs/design-decisions.md#34-a-model-is-reached-by-an-agent-process-of-the-systems-and-acts-only-through-the-launcher-services-tools),
  [LLM integration](docs/llm-integration.md)). The system UI draws it,
  with a conversation area above it, over the app, where the model's
  answer streams and its question is answered in the same field, and a
  line that says what each prompt cost. A sheen moves along the field
  while the model works, and it glows slowly while the model waits for
  a reply. Without an OpenRouter API key it is shown grayed out, with
  nothing to type in, and says "Missing OpenRouter API key" and where
  to give one; a key that OpenRouter refuses says where to give
  another. While the app asks the user, the conversation is closed and
  the line under the field says where, and each step is listed once,
  under its prompt and before the reply, with a count.
- The agent, `out/bin/agent`, a process of the system's in TypeScript,
  in a sandbox with a network: it holds the key, calls OpenRouter's chat
  completions with tool calling, streamed, refuses a model without tool
  calling, keeps one conversation for each app, stops after 8 rounds
  with the model for a prompt, and is the MCP client of the launcher
  service, which scopes each prompt to its app. What it sends is kept
  cacheable ([caching](docs/llm-integration.md#caching)): the system
  prompt is the same for every prompt, with the time in the user's
  message; a conversation is trimmed in one step, from 80 messages to
  40; and for Anthropic's models it marks the system prompt, the end of
  the conversation, and the end of the request before. An error that
  OpenRouter documents is said in words the user can act on, with
  OpenRouter's own: an account out of credits (402), an invalid key,
  moderation, a timeout, too many requests, or a model that is down,
  whether the request is refused or fails mid-answer; too many
  requests (429), or a provider down or busy (502, 503), is tried again
  up to three times, after about 1, 2, and 4 seconds with jitter, or as
  `Retry-After` asks. Its system prompt has the model write offsets in
  a tool's arguments only, and end a finished answer with no question,
  which would leave the field waiting for a reply.
- The model's key, `api_key`, in one TOML file, mode 600:
  `.config/openrouter.toml` in a checkout, which `start-world.sh`
  passes as `WIREOS_MODEL_CONFIG`, and where a demo started with
  `start-world.sh --demo` has no model unless `--with-model` is given.
  Installed, a demo or not, `/opt/wireos/etc/openrouter.toml`, root's
  and mode 600, which `install-world.sh` makes empty and the
  administrator writes, and which upgrades and rollbacks keep; the unit
  loads it with `LoadCredential=`, and starts without a model when it
  is not there. The installation no longer copies the checkout's key,
  and `install-world.sh --with-model` is no longer needed.
- `install-world.sh` copies the generator's kit, `out/generator`, into
  each version, so an installed system writes AI-generated apps; a version is
  about 200 MB larger.
- The model, a setting of the system's, Model under System in the
  Settings app, for the field under an app and the one that writes
  apps alike, DeepSeek V4.1 Flash by default, for now: of an app that
  needs real arithmetic, the moon's phase for the next 7 days, it got 2
  of 3 right and GPT-6 Luna none; among the models listed above
  ([design decision 36](docs/design-decisions.md#36-the-model-is-a-setting-of-the-system-and-the-file-keeps-only-the-key)). The service names it with each prompt, so
  a change takes effect with the next. A `model` or `generator_model`
  line in `openrouter.toml` is ignored, and the log says so.
  `WIREOS_OPENROUTER_MODEL` names another model, for experiments, for
  both fields: it replaces `WIREOS_GENERATOR_MODEL`, which was for
  writing apps alone.
- The Settings app shows a choice of one as its value, with nothing to
  tap.
- `WIREOS_AGENT_TRACE=1`, for development: the agent writes each
  request to the model and its response, and each call of a tool and
  its result, to the log as JSON lines, never the key
  ([LLM integration](docs/llm-integration.md#tracing)).
- Calendar, Reminders, and Notes ask the user, in their own UI, before
  an agent's tool adds, changes, or deletes anything, with Add, Save,
  or Delete, and Cancel, which the model is told the user declined.
- An MCP tool may say that it asks the user, `asksUser` in the
  `wireos` package, `dev.wireos/asksUser` in its `_meta`; the launcher
  service gives its calls 5 minutes, not 30 seconds.
- `SystemChannel.notify` in the `wireos` package, and the system UI's
  `prompt` and its `prompt` event.
- AI-generated apps, from a description: a field at the bottom of the home
  screen, "Create an app for me…", where a model, through the agent, writes
  an app in TypeScript, builds it offline in a sandbox, tries it, and
  puts it on the home screen for the session
  ([design decision 35](docs/design-decisions.md#35-a-model-writes-an-app-from-a-description-which-is-built-offline-and-runs-as-an-untrusted-app-without-a-jit),
  [AI-generated apps](docs/generative-apps.md)). An AI-generated app
  runs as an untrusted app, without a JIT. The system's setting of the
  model, or `WIREOS_OPENROUTER_MODEL` for experiments, names its model.
  Without a key the field is grayed out, as the prompt field is. Old
  files and trials are cut from what is sent in steps, 6 writes and 4
  trials at once, so that most rounds are read from the cache.
- The area `net` of the system channel, and `Net` in the `wireos`
  package: an app with the permission fetches text and pictures
  through the system, from hosts it declared and the user allowed in a
  question the launcher service draws over everything. The fetcher,
  `wireos-fetcher`, fetches over HTTPS from public addresses only, and
  the server serves the pictures on its own origin, for the
  connection.
- The event `apps.changed`, which tells the launcher app that the list
  of apps changed.
- `scripts/test-generated-apps.py`, which writes AI-generated apps through the UI
  with a real model and takes screenshots of them.
- A system menu taller than the screen fades at each edge beyond which
  there are more rows to scroll to, with ViewWire's `scrollFades`; and
  the List demo's rows, at the edges of the list.
- The List demo has a switch under the list between a dark and a light
  look, whose fades are of the light background, to judge how a fade
  looks over a light app; `screenshots.py` draws it as the scene
  `list-light`.

### Fixed

- A text field in a scrolled or clipped view, such as Settings' fields,
  takes a tap: on an iPad a tap on it brought up no on-screen keyboard,
  and a long press offered no Paste, since the browser's control under
  it could not be hit (ViewWire).
- In Notes, what is typed right after a tool of the toolbar goes into
  the note again, and the tool applies where the caret or the selection
  was. The launcher service passes an app's request for the keyboard
  focus on even while it believes the field focused: the display may
  have taken the focus to the tap before the service heard, and the
  request was dropped as no change.
- In Notes, keys typed right after a tap on the toolbar or on New
  Note, before the editor has the focus back a round trip later, are
  no longer lost: the first letter after Bold, and an Enter after a
  heading, which joined the lines, were dropped, as in the demo clip,
  and so was the title's first letter right after New Note. The web
  display holds them and types them, in order, once the editor has the
  focus, after the tool's command (ViewWire).
- DeepSeek V4.1 Flash writes apps again: it made 9 of 9, the day
  length 3 of 3, against none of 3 before. Its reasoning, streamed a
  few characters at a time, was counted piece by piece and thrown away
  past 256 KiB, so every round after a cut-off one started from
  nothing; a round cut off at its cap counted as an empty answer, and
  the agent gave up after two; and a request timed out after 120
  seconds in all, which a long round passes. It now times out only
  after 120 seconds with nothing from OpenRouter.
- On an iPad, text typed with the on-screen keyboard shows as it is
  typed, in the field: when Safari scrolled the page for the keyboard,
  the field's control stayed behind, over Notes' toolbar or out of
  sight, until the keyboard was dismissed.
- An AI-generated app opened right after it was made no longer shows
  an empty conversation above its field, left open from the home
  screen's.

- On an iPhone, the page no longer stays zoomed in, clipped on every
  side, after the home screen's "Create an app for me…" field or any
  other text field had the focus and the keyboard was dismissed: ViewWire's
  web display keeps Safari from zooming in on a field.
- Settings lists the apps with their names at the left of each row,
  as a list reads, and no longer centered.

- A second `finish` in the home screen's field, which replaces the app
  it made, may keep that app's name, which it refused as another app's.
- A system menu taller than the screen, such as Notes', scrolls under
  the app's name in the system UI. Its rows were squeezed to fit the
  panel: Notes' "Strikethrough" was cut off, and its Lists and Edit
  groups could not be reached.

### Removed

- The system's Text Size in Settings › System, which no app followed.
  A zoom level may take its place; a value set for it stays in the
  store, unseen.

## [0.8.2] - 2026-12-30

Labels as wide as the display measures them, so the system menu's
shortcuts are no longer cut on a Mac and read as a Mac's menus do, and
the page titled WireOS.

### Fixed

- The shortcuts of the system menu, such as the Terminal's `⌘=`, `⌘-`,
  and `⌘0`, are no longer cut after the `⌘` on a Mac: labels and
  buttons in every app are as wide as the display measures their text,
  with ViewWire's text size reports, not as an estimate of the number
  of characters, which was too narrow for wide symbols, CJK, and bold
  text in some fonts.

### Changed

- The system menu draws a shortcut as a Mac's menus do: the modifier
  and the key apart, with the keys in a column of their own at the
  right, at the size of the items' labels, and each key as people know
  it, `+` for `=` and `−` for `-`: the Terminal's Larger, Smaller, and
  Default read `⌘ +`, `⌘ −`, and `⌘ 0` on a Mac, and `Ctrl +`,
  `Ctrl −`, and `Ctrl 0` elsewhere.
- CI tests the rich text editor in browsers once a day on main, and in
  a run started by hand, instead of on each push, where it took half an
  hour.
- The page of the display is titled WireOS, and WireOS Demo for a
  public demo, instead of ViewWire's "ViewWire demo": the server serves
  ViewWire's `index.html` with the system's title.

## [0.8.1] - 2026-12-29

The Terminal's theme picked from previews in Settings, the round-trip
time in the debug overlay, the last edit of a note kept when it is
closed at once, and installed versions kept to roll back to.

### Added

- `install-world.sh` keeps each installation as a version of its own
  under `/opt/wireos/versions`, the last 3, with `/opt/wireos/current`
  linked to the one that runs. `--rollback` goes back to the version
  before, `--rollback v0.8.0` to that one, and `--versions` lists them.
  A version installed with `--demo` is named with `-demo`, and each
  keeps its unit, so that rolling back restores its address and mode. An upgrade copies the new version while the old one runs, so
  the service is down only for a restart.
- A choice of a setting's `enum` may carry a preview, `enumPreviews`: a
  small drawing as data, rectangles and lines of text in fractions of a
  frame of 4:3, which the launcher service checks and bounds, and which
  the Settings app shows as a grid of cards, the one chosen ringed,
  knowing nothing of what it is a drawing of
  ([design decision 33](docs/design-decisions.md#33-a-choice-may-carry-a-preview-a-drawing-as-data-that-the-settings-app-draws-knowing-nothing-of-the-app)).
  `wireos` checks and types them as `Preview`.
- The debug overlay at the bottom right of the web display shows the
  round-trip time to the launcher service, the latest and the median of
  the last 5, measured every 2 seconds with a ping that ViewWire's
  protocol now carries, as `RTT: 42 ms (median 40 ms)`.

### Changed

- `install-world.sh` no longer makes the user `wireos`, and refuses to
  install until the administrator has made it with `useradd`, as the
  README shows; `uninstall-world.sh` leaves it. Adding an account to a
  machine is the administrator's decision.
- The Terminal's theme is chosen in the Settings app, among Ghostty's
  default colors and 27 of its themes: Mac Terminal's profiles and the
  dark and light themes most used, each a card with a preview that
  linux-ports draws from the theme's colors, a prompt and a listing in
  its ANSI colors. It was a searchable list of all 1,243 names.
- The Terminal's system menu has the font size alone: its theme items,
  eight themes and steps through all, are gone.
- The Settings app lays itself out in a panel at most 760 logical
  pixels wide, centered, as the Calculator does, so that a slider on a
  wide screen is not too long to drag.

### Fixed

- Notes kept a note without the characters typed last when it was
  closed right after typing: the web display sent the tap on Back
  before the edit, and the edit came after the note's field was gone.
  It now sends a field's edit before a press or a key that follows it.

## [0.8.0] - 2026-12-29

Unified settings: every app's settings, and a port's, in one store that
the launcher service keeps, with a Settings app; Notes, Calendar,
Reminders, and the Terminal have settings.

### Added

- Unified settings: every app's settings are (app, key) → value in one
  store of the user's, which the launcher service keeps in SQLite,
  checks against the declaration each app comes with, and reconciles
  with a declaration that changed, so that nothing the user set is
  lost by an upgrade
  ([design decision 31](docs/design-decisions.md#31-every-apps-settings-are-app-key-value-in-one-store-that-the-system-keeps)).
  The store is in memory, and lasts as long as the connection.
- The area `settings` of the system channel, with the permissions
  `settings`, for an app's own, and `settingsEditor`, for every app's;
  `Settings` and `SettingsEditor` in the TypeScript package `wireos`.
- The Settings app, on the home screen: every app's settings and the
  system's, as toggles, steppers and sliders, choices, a searchable
  list for a choice among many, and fields, with Reset and Restore
  Defaults.
- Notes has settings for its body text size and what a new note starts
  with; Calendar for the first day of the week, 12 or 24 hours, and how
  long a new event lasts; Reminders for whether completed reminders
  are shown. The system declares a text size, which no app follows
  yet.
- The Terminal's font size and theme are the user's settings: the
  launcher service writes them to its Ghostty configuration, bound
  read-only into its sandbox, and its system menu sets them. They
  last as long as the connection, no longer only as long as the
  Terminal.
- A repository's `scripts/build.sh DIR` may put an app's declaration
  in `DIR/settings/PROGRAM.json`, and a port's image may have
  `settings.json` beside its manifest
  ([design decision 10](docs/design-decisions.md#10-every-repository-is-built-and-checked-through-three-scripts)).
- An icon's face may be three glyphs, one large and two small: the
  Settings app's is three gears.

### Fixed

- CI passes again: `systemd-analyze` on GitHub's runner warns of the
  runner's own units, which the test of the unit took for this one's.
  CI checks a feature branch, named as `0.8/settings`, and skips a push
  that changes documents only.

## [0.7.2] - 2026-12-29

Folders and the system menu are frosted glass, and Calendar's + is
glossy; a public demo says that it keeps nothing; Notes' toolbar works
on an iPad, with end-to-end tests of rich text in Chromium and WebKit.

### Added

- A public demo, started with `--demo`, says as it starts that every
  app's data is lost once the page is closed, in a notice the launcher
  service draws over everything until OK is tapped.
- `scripts/test-rich-text.py`, end-to-end tests of the rich text editor
  in Chromium and WebKit: it edits notes in Notes with the pointer,
  touch, the keyboard, and the shortcuts, as on a Mac too, and with a
  slow network, and checks the Markdown that Notes is given and keeps
  ([design decision 32](docs/design-decisions.md#32-rich-text-is-tested-end-to-end-in-chromium-and-webkit)).

### Changed

- An open folder's panel and the system menu are frosted glass: they
  blur what lies behind them, the home screen or the app, with
  ViewWire's new backdrop blur.
- The launcher app's icons are drawn with ViewWire's `Gloss`, the
  glass that was the launcher's own, and look as before. Calendar's
  `+` is blue and under the same glass, the one glossy button on its
  screen.

### Fixed

- `scripts/screenshots.py` finds the icons on the home screen's second
  row: its scenes in the Demo folder had drawn the home screen since
  Notes was added. A new scene, `system-menu`, draws Notes' system
  menu.
- Notes' toolbar on an iPad: after a new note, Body and the other
  commands went to the start of the note instead of the caret's line,
  so that they seemed to do nothing, and "- " typed after them made no
  list; and a second tap on the toolbar did nothing before the first
  command came back. A dashed or checklist item that is indented or
  outdented no longer becomes bulleted or unchecked, and a list made
  of another kind with the toolbar is kept so (ViewWire's changelog has
  the details).

## [0.7.1] - 2026-12-29

Calendar shows a week, and a drag after a long press makes an event;
Calendar, Reminders, and Notes offer their tools to an AI agent
through the launcher service, as MCP.

### Added

- Calendar shows a week, beside its month and its day: Day, Week, and
  Month at its top left choose. A week is a column of hours for each
  day, with its all-day events on top and its timed events where their
  times are; a tap on an hour makes an event on that day then.
  `scripts/screenshots.py` draws it as the scene `calendar-week`.
- In Calendar's day and week, a long press on the hours and a drag
  selects a time in steps of 15 minutes and makes an event then; a
  quick drag scrolls, as before. ViewWire's `ScrollView` can be `held`
  where it is.
- The launcher service is one MCP server for an AI agent, in front of
  the apps with the new permission `tools`, which answer MCP's
  requests on their system channels (design decision 30). It merges
  their tools, each named with its app, such as
  `calendar.create_event`, and starts an app that does not run, hidden,
  for a call. Calendar, Reminders, and Notes have tools: events,
  reminders, and notes and folders to list, search, make, change,
  and delete. Only tests are its client yet. An app's `SystemChannel`
  answers the service's requests with the handler `serve()` gives,
  such as `McpServer.handle` from `wireos/mcp`.

## [0.7.0] - 2026-12-29

Calendar, Reminders, and Notes come with the system and keep running,
as the Terminal now does, while the connection lasts; the system
installs as a hardened systemd service with a full log.

### Added

- Calendar, Reminders, and Notes, first on the home screen, in that
  order. Calendar shows a month and a day of hours, and Reminders a list
  with due dates and alarms, each kept in SQLite in memory; Notes keeps
  a tree of folders of notes in Markdown, edited as rich text with the
  browser's own editor. Each item has a UUID. They keep running when
  they are closed, so that nothing is lost until the launcher service
  ends, since there is no storage for each user yet.
- An app's registry entry can keep it running when it is closed:
  hidden, without keys or pointer events, until the launcher service
  ends, and shown again, the same process with its system menu, when it is
  opened. For apps that keep their data in memory, as a workaround
  until there is storage for each user.
- The launcher service passes the events of a text field, which the
  display edits with its own controls, on to the app whose field it is.
- `wireos/mcp`, an MCP server for apps, of MCP's revision 2026-07-28:
  tools whose arguments are checked against their JSON Schemas, for the
  AI agents that are to reach apps through the system.
- `scripts/install-world.sh` installs the system as a systemd service,
  with `--demo` as the public demo runs,
  into `/opt/wireos`, run as the user `wireos` and confined by a
  hardened unit, `system/wireos.service`: no capabilities, a read-only
  file system, and a filter of system calls, which every app inherits
  beneath its sandbox. `scripts/uninstall-world.sh` removes it and
  leaves nothing behind. The log is the journal, `journalctl -u wireos`.

### Changed

- Calculator and Terminal are in a folder, Utilities, beside the one of
  the demos.

- A folder's icon shows small copies of the icons of its apps, each
  app's tile laid out at full size and scaled down as one, instead of
  tiles of their colors only.

- Notes shows its formatting toolbar only while a note is edited, and
  follows Apple Notes: typing `- `, `* `, or `1. ` at the start of a
  line makes a list, a new checklist item after a checked one starts
  unchecked, and Apple Notes' keyboard shortcuts work, with Cmd on a Mac
  and Ctrl elsewhere.

- Buttons are rounded rectangles, as ViewWire's `Button` now is by
  default; the system UI's scrim keeps square corners.

- Reminders lists a reminder due on a day by when that day starts in
  the user's time zone, not at midnight UTC, which put it after the
  next day's reminders west of UTC.

- The Terminal keeps running when Home closes it, as Calendar,
  Reminders, and Notes do: its shell and what it printed are there when
  it is opened again. `exit` ends it.

- Calendar's icon is blue, Reminders' green, and Notes' a darker amber,
  so that none is a full red, no two share a hue, and white reads on
  each.

- The home screen that is started by default is the launcher app
  again, so that the apps can be opened.
  `WIREOS_HOME=orchestrator` starts the orchestrator, which is
  unchanged.

## [0.6.0] - 2026-12-29

Apps have menus, which the system draws: the Terminal is Ghostty's core,
with a menu for its font size and theme, shortcuts that follow the
platform, the mouse, and the wheel.

### Added

- Shortcuts in an app's menu. An item may have `shortcuts`, keys such
  as `=` and `+`, which pick it when pressed with the modifier of the
  platform's shortcuts: Command on a Mac, Control elsewhere, as the
  display says. The launcher service picks the item, and the key does
  not reach the app. The system UI shows an item's first shortcut, as
  `⌘=` on a Mac and `Ctrl+=` elsewhere.

- An app's menu. An app with the permission `menu` sets its menu as
  data over the system channel, with `menu.set`, and is told the id of
  the item the user picked, with `menu.picked`. The bar shows a menu
  button while the open app has a menu; tapping it opens the menu,
  drawn over the app by the system UI, a new app in TypeScript that the
  launcher service starts with the home app and keeps running. The
  menu has the keys while it is open. The `wireos` package has the
  areas `menu` and `systemUi`
  ([design decision 23](docs/design-decisions.md#23-an-apps-system-menu-is-data-and-the-system-ui-draws-it)).
- The Terminal's menu: Font Size, larger, smaller, or the default, and
  Theme, any of the 1,243 themes that Ghostty ships, from
  iTerm2-Color-Schemes, with eight popular ones listed and Next,
  Previous, Next Letter, and Previous Letter stepping through all.
  Ctrl+=, Ctrl+-, and Ctrl+0 set the font size too. Neither is kept
  when the Terminal closes.
- `fastfetch` and `btop` in the Terminal.
- `lib/wireos-c` in linux-ports: the system channel for a port in C.
- The launcher service passes the buttons other than the primary, the
  modifiers held with a pointer, and wheels on to the apps: a button
  press goes where a press goes, to the app it went down on until the
  last button is up, and the bar answers only the primary button; a
  wheel goes to the app in front, as a key does, over a layer of its
  own that asked for it.
- The mouse and the wheel in the Terminal, as in Ghostty: a program
  that asks for mouse reports gets the buttons, drags, motion, and the
  wheel, with the modifiers; otherwise the primary button selects, by a
  drag, a double click for a word, or a triple for a line, in the
  theme's selection colors, and the wheel scrolls back through the
  scrollback, or sends the cursor keys in the alternate screen. The
  secondary button no longer opens the browser's menu over it. The
  selection cannot be copied yet: the protocol has no clipboard.
  Recorded in `linux-ports/ghostty`'s decisions.md, 8 and 9.

### Changed

- The Terminal is `linux-ports/ghostty`: Ghostty's terminal core,
  libghostty-vt 1.1.0, under a front end of layers of the port's own,
  in place of `linux-ports/st`, which stays in linux-ports as the
  reference port and is no longer registered or built with the system.
  The Terminal now has scrollback in its core, a
  blinking cursor, Ghostty's key encoding with the Kitty keyboard
  protocol, synchronized output, and cells sized from the display's
  monospace metrics, with box drawing and wide characters on the grid,
  and box drawing and Braille drawn to the cell's edges, so that they
  meet across rows.
  Its first build downloads Zig and takes about 6 minutes. The owner
  decided what was proposed for it
  ([docs/ports.md](docs/ports.md#what-was-decided-for-linux-portsghostty-2026-12-28),
  [design decision 24](docs/design-decisions.md#24-the-terminal-is-linux-portsghostty-and-st-stays-unregistered)).
- In the Terminal, Ctrl+[, Ctrl+I, and Ctrl+M send Escape, Tab, and CR,
  as in xterm, until a program asks for the Kitty keyboard protocol,
  and Ghostty's CSI u after: Ctrl+[ is the Escape of an iPad keyboard
  without one.
- GTK apps are no longer a goal: what was read about GTK 4 in
  docs/ports.md is kept as a record.

## [0.5.1] - 2026-12-28

The display says what it has, and apps learn how text is drawn: the
launcher service passes the display's capabilities and text sizes on to
apps, and `scripts/start-world.sh` starts the system.

### Added

- The launcher service writes the display's capabilities to the
  server's log: its features, its pixel ratio, and the metrics of its
  generic font families.
- `scripts/start-world.sh` starts the system that `make-world.sh`
  built, in the delegated cgroup the server needs; `--demo` starts it
  as the public demo runs, with the launcher app as the home screen.
- The launcher service passes the display's capabilities on to every
  app, when it starts and whenever they change, and the size of a text
  that asks for it to the app whose layer it is, and to no other. The
  web display sends both from this release
  ([ViewWire's changelog](https://github.com/wireos-dev/viewwire/blob/main/CHANGELOG.md)):
  apps can place monospaced text on a grid of cells with `cellWidth`,
  and learn the size of text with `reportSize`.

## [0.5.0] - 2026-12-27

Software written elsewhere runs as a port: the Terminal is `st` in a
container image of its own, and apps get keyboard input and resource
limits. The default home screen is the orchestrator, an experiment in
UX.

### Added

- The orchestrator, in `apps/orchestrator`: a home screen of cards,
  each of its own color, as an experiment in UX
  ([design decision 17](docs/design-decisions.md#17-the-home-app-is-replaceable-and-the-orchestrator-is-the-default)).
  One card is maximized; the others are minimized in a column at the
  left, rotated with perspective, and turn toward the user under a
  pointer. Tapping a minimized card makes it and the maximized card
  swap, in an animation that the display plays. The five
  cards (research, calendar, email, travel, notes) show fake data,
  the input field below each takes no input, and the orchestrator
  opens no app.
- `WIREOS_HOME`, in the server's environment, names the home app that
  the launcher service starts: `orchestrator` or `launcher`. Any other
  value is an error at startup.
- Scenes of the orchestrator in `scripts/screenshots.py`, and the clip
  `orchestrator` in `scripts/record.py`.
- The Terminal, on the launcher app's home screen: the port of
  [st](https://st.suckless.org) from the new
  [linux-ports](https://github.com/wireos-dev/linux-ports) repository,
  with a shell in the app's sandbox
  ([design decision 18](docs/design-decisions.md#18-ports-are-a-repository-of-recipes-and-their-sources-are-under-out)).
  It has no selection, clipboard, mouse, or scrollback yet, and should
  not be offered to users who are not trusted
  ([Security](docs/security.md#an-app-from-a-container-image)).
- A second way to start an app: from a container image, exported to
  `out/images/REPOSITORY/NAME`, whose root file system is the app's
  `/` in the sandbox
  ([design decision 19](docs/design-decisions.md#19-a-port-is-built-in-a-container-image-and-run-from-its-root-file-system)).
  The registry says which apps are started so, and
  `WIREOS_IMAGES_DIR` names the directory of the images.
- Keyboard input reaches apps: the launcher service gives keys and the
  keyboard focus to the open app, or to the home app when none is open
  ([design decision 21](docs/design-decisions.md#21-the-launcher-service-gives-keys-and-the-keyboard-focus-to-the-app-in-front)).
- `world.lock` names linux-ports, checked out in `world/linux-ports`.
  `scripts/make-world.sh` builds the ports that the registry names,
  with podman, into `out/images`, and `--without-ports` leaves them
  out. Their sources are in `out/linux-ports`.
- `scripts/make-ports.sh REPOSITORY/NAME...` builds ports by
  themselves, and `--list` shows which are built and up to date. A
  port whose inputs did not change is not built again, by either
  script.
- A scene of the Terminal in `scripts/screenshots.py`, which can now
  type.
- [docs/ports.md](docs/ports.md), what the sources of `st`, GTK 4, and
  Ghostty say about porting them, and why existing software must be
  ported; and the experiment
  [terminal-grid](docs/experiments/terminal-grid.md), which measured
  how a terminal's grid of cells is sent as layers.
- Resource limits for every app: each runs in a cgroup of its own with
  at most 256 MiB of memory and no swap, 128 tasks, and one core of CPU
  time, and gets no core file and at most 1024 open files
  ([design decision 22](docs/design-decisions.md#22-each-app-runs-in-a-cgroup-of-its-own-with-limits)).
  An app that exceeds its memory is killed whole and closed; closing
  an app kills everything left in its cgroup. The server's output says
  what each app used when it stopped.

### Changed

- **The server must be started in a cgroup delegated to it**, as with
  `systemd-run --user --scope -p Delegate=yes out/bin/wireos-server
  ...`; without one, it and the launcher service refuse to start
  unless `WIREOS_LIMITS=none` says to run apps without limits
  ([Building and running](docs/building-and-running.md#resource-limits)).
  `scripts/screenshots.py` and `scripts/record.py` start it so.
- The home screen that is started by default is the orchestrator, not
  the launcher app, so by default no app can be opened.
  `WIREOS_HOME=launcher` starts the launcher app, which is unchanged.
- `wireos-launcher --list-apps` lists both home apps, and
  `scripts/make-world.sh` builds both. Each line now ends with how the
  app is started: `program`, or `image` and the port.
- Every app's sandbox has the host name `wireos`, not the machine's.
- `scripts/make-clean.sh` and `scripts/make-distclean.sh` stop when
  the source of a port under `out/` has work that is not saved.
- Building the system needs podman, unless with `--without-ports`.
- Principle 4 of the [philosophy](docs/philosophy.md) speaks of
  platforms, not languages: native apps in TypeScript, Linux software
  as ports, and Android later; principle 3 states the one exception to
  building from source, the Debian base of a port's image.
- The README says what WireOS is for, a research project on the UX of
  AI integration with the OS, and what inspired it.

## [0.4.0] - 2026-12-27

The launcher is a launcher service and a launcher app that talk over the
system channel, and the launcher app and every app are written in
TypeScript.

### Added

- The system channel, a second connection between an app and the
  launcher service, on the app's file descriptor 3, that carries
  JSON-RPC 2.0
  ([design decision 16](docs/design-decisions.md#16-an-app-asks-the-system-through-a-system-channel)):
  the service starts an app whose registry entry has a
  permission with one, parses and answers its requests by those
  permissions, and has the area `apps`, which lists the apps and opens
  one. The launcher app uses it.
- A TypeScript package, `wireos`, in `ts/`: the app's end of the system
  channel. `scripts/check.sh` checks the TypeScript here too.
- The launcher app, in `apps/launcher`: the home screen as an app in
  TypeScript, which asks the system for the apps and to open one over
  the system channel, and follows what becomes of them. It draws the
  icons, their glass, the folder, and the particles, but not the open
  app, its bar, or the copy of the icon that grows into it, which are
  the launcher service's, and its particles stay behind an open app.
  `scripts/make-world.sh` builds it into `out/bin/launcher`, and
  `wireos-launcher --list-apps` names it.

### Changed

- The web display shows the version of the system, from this
  repository's tag and the commits since it, where it showed ViewWire's:
  `make-world.sh` passes it down as `VIEWWIRE_BUILD_ID`.
- Every app is written in TypeScript, with ViewWire's library in
  TypeScript, and is one executable that holds Bun and the app
  ([design decision 14](docs/design-decisions.md#14-typescript-apps-run-on-bun-each-built-into-one-executable)):
  the calculator, and the demos with cards, controls, and a list. Each
  draws the same pixels as the Rust one, which is removed. The
  calculator rounds an exact tie at the ninth digit away from zero, as
  a pocket calculator does, where the one in Rust rounded to even:
  1 ÷ 512 shows 0.00195313.
- The launcher is two binaries
  ([design decision 15](docs/design-decisions.md#15-the-launcher-is-a-service-and-an-app)).
  `wireos-launcher` is the launcher service, written with layers: it
  starts the launcher app in a sandbox at startup, shows it below
  everything else, and draws only the bar with the Home button, the
  open app's slot, and the copy of the icon that grows into the app.
  The home screen in Rust, written with widgets, is removed. Every
  scene of `scripts/screenshots.py` is drawn with the same pixels as
  before; while an app opens, the particles now burst behind it, not
  over it.
- A launcher app that exits, or whose system channel closes, is
  restarted, and after three restarts in ten seconds a message is shown
  in its place. An app that is open keeps running.
- An icon pressed while its app is still closing starts the app anew, as
  before, and the launcher app is notified with `apps.opened`.
- The scripts that build and check the system download Bun at the
  version `tools.lock` pins, and verify its hash.

### Fixed

- An app, and the launcher service, is started with file descriptors
  0, 1, and 2, with a system channel 3, and no other. One that the
  server or the launcher service itself inherited, for example from a
  service manager, used to leak to every app, also into the sandbox.
  Starting an app now needs Linux 5.11: on an older kernel the server,
  and the launcher service, says so at startup and exits, before it
  listens.

- `apps.open` for the app that is open already succeeds, and is no
  longer rejected. A user who pressed an icon and the service's copy of
  it while the app closed could leave the app open with the home screen
  shown as if nothing ran. The launcher app also keeps an app that it
  was notified was opened when its own request is rejected.

- A launcher app that is restarted while an app is open is notified
  of that app, by `open` in the result of `apps.list`: its home screen
  is hidden behind the app, as it was, with the app's folder open, and
  the app shrinks into its icon. It used to show the home screen under
  the app, with its particles running, and to miss the app's closing.

- The launcher service answers at most 32 requests of an app each
  time it polls, and reads at most 64 of an app's ViewWire messages at
  a time: an app that flooded the service starved every other app and
  input. An app that sends more than 1,000 requests within one second
  is stopped, and `apps.open` is rejected, with error -32001, once 30
  apps were opened within ten seconds.

- The `wireos` package drops an event whose method is a property every
  JavaScript object inherits, such as `constructor`, which used to
  reach an app's handler as an event of the area `apps`. An event
  handler that throws is reported, and no longer closes the channel.

- The launcher service sends an event of an area only to an app that
  has the area's permission. It sent every event of `apps` on the
  launcher app's channel, whatever that entry's permissions were.

- The copy of an icon that the launcher service draws has its glyphs
  and its corners in the size of the rectangle the launcher app sent,
  not of a tile of 88 pixels.
- When the system rejects opening an app from a folder, the folder
  returns in the time the home screen does, 360 ms, not in 320.

## [0.3.0] - 2026-12-26

The first version of WireOS: every app is a process of its own, in a
sandbox.

### Added

- The server and the launcher, which were ViewWire's demo server, in a
  repository of their own. The server starts a launcher process for
  each connection, and the launcher starts each app the user opens as a
  process, speaking the ViewWire protocol over a Unix domain socket.
- The launcher validates what an app sends before the display sees it,
  and stops an app that sends what the display would reject or that
  does not read its messages.
- Each app starts in a sandbox created by bubblewrap: a read-only
  filesystem with its own binary and the system libraries, no other
  process, no network, and an empty environment. Linux now needs
  bubblewrap; `WIREOS_SANDBOX=none` starts apps without a sandbox, for
  development.
- The whole system is built from source by `scripts/make-world.sh`, at
  the commits of ViewWire and of the apps that `world.lock` pins.
  `scripts/bump-world.sh` updates the lock, `scripts/check-world.sh`
  runs the checks of all four repositories, and
  `scripts/status-world.sh` shows the status of each.
- One version for all four repositories, set and tagged by
  `scripts/release-world.sh`.
- The calculator, in `builtin-apps`, and the 3D cards, the controls,
  and the list, in `demo-apps`, each a binary of its own.

[Unreleased]: https://github.com/wireos-dev/wireos/compare/v0.9.2...HEAD
[0.9.2]: https://github.com/wireos-dev/wireos/compare/v0.9.1...v0.9.2
[0.9.1]: https://github.com/wireos-dev/wireos/compare/v0.9.0...v0.9.1
[0.9.0]: https://github.com/wireos-dev/wireos/compare/v0.8.2...v0.9.0
[0.8.2]: https://github.com/wireos-dev/wireos/compare/v0.8.1...v0.8.2
[0.8.1]: https://github.com/wireos-dev/wireos/compare/v0.8.0...v0.8.1
[0.8.0]: https://github.com/wireos-dev/wireos/compare/v0.7.2...v0.8.0
[0.7.2]: https://github.com/wireos-dev/wireos/compare/v0.7.1...v0.7.2
[0.7.1]: https://github.com/wireos-dev/wireos/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/wireos-dev/wireos/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/wireos-dev/wireos/compare/v0.5.1...v0.6.0
[0.5.1]: https://github.com/wireos-dev/wireos/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/wireos-dev/wireos/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/wireos-dev/wireos/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/wireos-dev/wireos/releases/tag/v0.3.0
