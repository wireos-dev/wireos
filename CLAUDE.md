# WireOS

WireOS runs apps in the cloud, each in a process of its own, and shows
them on the user's device through
[ViewWire](https://github.com/wireos-dev/viewwire). The launcher is two
programs
([design decision 15](docs/design-decisions.md#15-the-launcher-is-a-service-and-an-app)):
the **launcher service**, in Rust, which is trusted, starts every app in
a sandbox, and draws the bar; and the **launcher app**, in TypeScript,
which is the home screen and asks the service to open an app over the
**system channel** ([docs/system-channel.md](docs/system-channel.md)).
The launcher app is the home screen that is started by default
([design decision 26](docs/design-decisions.md#26-the-launcher-app-is-the-default-home-app-again));
`WIREOS_HOME=orchestrator` selects another home app, the
**orchestrator**, an experiment in UX that shows cards of fake data
and opens no app
([design decision 17](docs/design-decisions.md#17-the-home-app-is-replaceable-and-the-orchestrator-is-the-default)).
Use those terms, and **request**, **event**, and **permission** for what
the system channel carries and what lets an app use it. The menu that an
app sets as data and the system UI draws from the bar's menu button is
the **system menu**, never a bare "menu", which could be any menu an app
draws itself. See
[docs/philosophy.md](docs/philosophy.md) for the principles and
[docs/multiprocess-sandbox.md](docs/multiprocess-sandbox.md) for the
processes, and [docs/security.md](docs/security.md) for what is
protected; read them before making design decisions. Every security
test is listed, one line each, under
[What the tests check](docs/security.md#what-the-tests-check): list a
new one there. Decisions already
made are recorded in [docs/design-decisions.md](docs/design-decisions.md);
add new ones there. Questions that are raised but not yet decided go in
[docs/open-questions.md](docs/open-questions.md). What was measured for a
decision goes in [docs/experiments/](docs/experiments), one document for
each experiment. List every document in
[docs/overview.md](docs/overview.md). Planned work is tracked in
[TODO.md](TODO.md), by section, each item marked `[ ]` or `[x]` and ending
with its priority, `(P1)`, `(P2)`, `(P3)`, or `(P4)` for what is
kept in mind but not planned.

## Repositories

All are in the `wireos-dev` organization, public, under the MIT license.
Their names carry no `viewwire-` or `wireos-` prefix.

| Repository | Contents |
|---|---|
| `viewwire` | The library: protocol, display, web display, and `viewwire-sdk`, the library apps are written with |
| `wireos` | This one: the server, the launcher service, the launcher app, the documents about the whole system, and the main CI. Security features and AI features of the system belong here |
| `builtin-apps` | Apps that come with the system: Calendar, Reminders, Notes, and the Calculator |
| `demo-apps` | Apps that show what ViewWire can do: 3D cards, controls, list |
| `linux-ports` | Ports of existing Linux software, after the ports of FreeBSD: for each, the upstream commit and the patches that make it a ViewWire app. Checked out at `world/linux-ports`, and named in `world.lock`. Its port `ports/ghostty`, Ghostty's terminal core under a front end of layers, is the Terminal; `ports/st`, the first port, is kept as the reference and is not registered. `node-ports` and `android-ports` may follow: a repository whose name ends in `-ports` is a repository of ports |
| `wireos-dev.github.io` | The home page, www.wireos.dev, served by GitHub Pages. Not part of the system: `world.lock` does not name it, and it has no version or tag |
| `media` | Clips and pictures that the documents link to, kept apart from the code so that a clone stays small. Not part of the system: `world.lock` does not name it, and it has no version or tag |

A repository may hold several apps. Only a large app needs one of its own.

A **port** is named with its repository wherever it is named outside
that repository: `linux-ports/st`, never a bare `st`. The registry, the
arguments of `scripts/make-ports.sh`, the messages, and the documents
use that form, and the directories follow it: `out/linux-ports/st` and
`out/images/linux-ports/st`. Inside linux-ports, `scripts/port.sh`
takes the plain name.

## Layout

| Path | Contents |
|---|---|
| `crates/wireos-server` | The server: serves ViewWire's web display and, for each WebSocket connection at `/ws`, starts a launcher service and passes messages between the two; serves the display's page titled WireOS, or WireOS Demo with `WIREOS_DEMO=1`; downloads, checks against a pinned SHA-256, keeps on disk (`disk_cache.rs`), scales, and serves the home screen's background photo; makes a directory for each connection and serves the pictures fetched for its apps from it, at `/session/TOKEN/N.png` |
| `crates/wireos-fetcher` | The fetcher, the program `wireos-fetcher`: a process of the system's that the launcher service starts in a sandbox with a network, and that fetches for apps with the permission `net` over HTTPS from public addresses only, and writes pictures again as PNG ([AI-generated apps](docs/generative-apps.md#the-internet)) |
| `crates/wireos-launcher` | The launcher service, the program `wireos-launcher`: a ViewWire app written with layers only, never with widgets. `settings/` keeps the user's settings: the declarations, the store in SQLite, how a value is reconciled with a changed declaration, and what a port's adapter writes; `registry.rs` is the registry of apps and their permissions, and says of each whether it is a program, the image of a port, or an AI-generated app of the session (`Kind::Generated`); `image.rs` reads the manifest of an image; `service/` its screen: the home app's slot, the open app's slot, the system UI's slot (`resident.rs` keeps the two that are never closed running), the copy of the icon that grows into it, the bar with the Home button and the menu button, the prompt field under an app (`prompt.rs`), the home screen's field that writes apps (`generate.rs`), and the demo's notice; `agent/` starts the agent and passes it the prompts; `generator/` keeps the files of an AI-generated app, builds them in a sandbox with no network, and tries the app on a screen nobody sees; `net/` answers the area `net` and starts the fetcher; `system_channel/` answers what an app asks, `menu.rs` validates an app's menu and `system_ui.rs` answers the system UI; `process.rs` and `sandbox.rs` start each app as a child process in a sandbox, a program on the machine's `/usr`, an AI-generated app with its runtime's libraries alone, which `runtime_files.rs` resolves, or a port on its image's root file system, and validate what it sends |
| `ts/` | The TypeScript package `wireos`: what an app uses to talk to the system, a client of [the system channel](docs/system-channel.md) |
| `apps/launcher` | The launcher app, in TypeScript: the home screen as an app made of views, which asks the system for the apps and to open one over the system channel. `make-world.sh` builds it into `out/bin/launcher`, and the launcher service starts it in a sandbox, first, and never closes it, unless `WIREOS_HOME` selects another home app. Its arithmetic for places is in 32-bit floats; see `src/layout.ts` |
| `apps/orchestrator` | The orchestrator, in TypeScript: the home screen that `WIREOS_HOME=orchestrator` starts, a demo of a UI design with fake data. One card is maximized and the others are minimized in a column, rotated in perspective; tapping one swaps the two. It has no permission and no system channel, and opens no app. `src/layout.ts` is its geometry, `src/cards.ts` the fake data, `src/face.ts` what a card shows, `src/card.ts` the card's widget. `make-world.sh` builds it into `out/bin/orchestrator` |
| `apps/system-ui` | The system UI, in TypeScript, made of widgets: draws the menu of the app in front, which the app set as data over the system channel, when the bar's menu button is tapped ([design decision 23](docs/design-decisions.md#23-an-apps-system-menu-is-data-and-the-system-ui-draws-it)); the prompt field under an app with tools, with its conversation area ([design decision 34](docs/design-decisions.md#34-a-model-is-reached-by-an-agent-process-of-the-systems-and-acts-only-through-the-launcher-services-tools)); and the home screen's field, "Create an app for me…", that writes AI-generated apps. The launcher service starts it in a slot above the apps and below the bar, which lets presses through where it draws nothing, and never closes it. It never talks to an app. `make-world.sh` builds it into `out/bin/system-ui` |
| `apps/settings` | The Settings app, in TypeScript, made of views: every app's settings and the system's, which it alone reads and sets, with the permission `settingsEditor` ([design decision 31](docs/design-decisions.md#31-every-apps-settings-are-app-key-value-in-one-store-that-the-system-keeps)). `src/values.ts` is what its controls make of a value. It is in the registry, and `make-world.sh` builds it into `out/bin/settings` |
| `agent/` | The agent, in TypeScript: no app, and it draws nothing. It holds the model's key, which comes on its standard input, asks the model through OpenRouter for the prompts typed under an app, and calls that app's tools through the launcher service, which starts it in a sandbox with a network ([design decision 34](docs/design-decisions.md#34-a-model-is-reached-by-an-agent-process-of-the-systems-and-acts-only-through-the-launcher-services-tools)); it also writes AI-generated apps with the service's `generator` tools ([design decision 35](docs/design-decisions.md#35-a-model-writes-an-app-from-a-description-which-is-built-offline-and-runs-as-an-untrusted-app-without-a-jit)), from the system prompt and the reference in `src/generate/`. `make-world.sh` builds it into `out/bin/agent` |
| `agent/generate/` | `kit.sh`, which builds the generator's kit into `out/generator`: the pinned Bun, the native TypeScript compiler, and the sources of `viewwire` and `wireos`, which an AI-generated app is type-checked and bundled with, offline, and runs on |
| `world.lock` | The revision of ViewWire, of each repository of apps, and of linux-ports that the system is built from |
| `tools.lock` | The version of Bun that apps in TypeScript are built with, and the hashes of its archives; `scripts/tools.sh` downloads it into `out/tools` and puts it on `PATH` for the scripts here |
| `.config/` | Private settings of a checkout, such as `openrouter.toml`, the OpenRouter API key, at mode 600 (the model is a setting of the system's, chosen in the Settings app); git tracks only its README, `.gitignore`, and `*.example` templates, and `scripts/check-tracked.sh` refuses anything else there. Never read a key file's contents into a conversation, a log, or a commit |
| `world/` | Not part of this repository: the checkouts of `viewwire`, `builtin-apps`, `demo-apps` (under `world/apps`), and `linux-ports`, to work in |
| `out/` | Not part of this repository: everything generated, Cargo's output (`out/target`) included |
| `out/bin`, `out/web`, `out/settings`, `out/generator` | What `make-world.sh` builds and stages: the programs, the web display, the declaration of each app's settings, and the generator's kit |
| `out/images/linux-ports/` | The exported container image of each port, `ghostty/rootfs` and `ghostty/manifest.toml`, which the launcher service starts the Terminal from, and `base/`, what the images share. Built in place, one image at a time, not staged with `out/bin` |
| `out/linux-ports/` | The work directory of the ports: `ghostty/source` is upstream's source with the port's patches as commits, where a port is worked on. The one thing under `out/` that can hold work: `make-clean.sh` asks linux-ports whether any is unsaved |
| `scripts/make-world.sh` | Builds the server, the launcher service, the fetcher, the orchestrator, the launcher app, the system UI, the Settings app, the agent, the generator's kit, every app in the registry, the ports the registry names, and the web display into `out/`. `--without-ports` leaves the ports out; `--release VERSION` builds that release as it was tagged, after `scripts/checkout-release.sh VERSION` puts every checkout at it |
| `scripts/make-ports.sh` | Builds the ports it is given, as `linux-ports/st`, and nothing else, from the checkouts as they are; `--list` shows each port and whether its image is up to date. For working on a port; `make-world.sh` is for a system to run |
| `scripts/start-world.sh` | Starts the server that `make-world.sh` built, in a cgroup delegated to it; `--demo` starts it as the public demo runs, with the launcher app as the home screen |
| `scripts/install-world.sh`, `scripts/uninstall-world.sh` | Install what `make-world.sh` built as the systemd service `wireos`, into `/opt/wireos`, run as the user `wireos`; keep the last 3 versions installed, and go back one with `--rollback`; uninstall it, leaving nothing behind ([design decision 29](docs/design-decisions.md#29-an-installation-is-files-under-optwireos-and-commands-that-register-them)). `--print` lists the commands |
| `system/wireos.service` | The hardened unit that `install-world.sh` installs: each directive says why it is there, and each left out what it breaks. Every app inherits it beneath its sandbox |
| `scripts/bump-world.sh` | Moves `world.lock` forward to the newest commits on GitHub, checks, and commits |
| `scripts/status-world.sh` | Shows the branch, the commit, and the changed files of every repository, and whether each is at what `world.lock` names |
| `scripts/check-world.sh` | Runs the checks of every repository, with the ViewWire in `world/viewwire`. Of linux-ports only the fast ones: its image tests are `world/linux-ports/scripts/check.sh --images` |
| `scripts/release-world.sh` | Gives every repository one version and its tag, on the commits the lock names |
| `scripts/set-version.sh` | Sets this repository's version; every repository has one, and `release-world.sh` calls them |
| `scripts/make-clean.sh`, `scripts/make-distclean.sh` | Remove `out/`; remove `out/` and `world/`. Both stop if a program from `out/` runs or a port's source has unsaved work |
| `scripts/world.sh`, `scripts/tools.sh` | Sourced by the other scripts: the functions for the repositories under `world/` and `world.lock`; and Bun at the version `tools.lock` names, on `PATH` |
| `scripts/test-scripts.sh`, `scripts/test-install-world.sh` | Tests of the scripts that build nothing, which `scripts/check.sh` runs; the second runs `install-world.sh` for real in a user namespace, on a fake `out/` |
| `scripts/typescript.sh` | Links the TypeScript packages here to ViewWire's library in `VIEWWIRE_DIR`, or else in `world/viewwire`, and checks them; `scripts/check.sh` calls it |
| `scripts/viewwire.sh` | Makes this repository's scripts use the ViewWire in `VIEWWIRE_DIR`; the apps' repositories have the same file |
| `scripts/screenshots.py` | Draws scenes of the whole system in headless Chrome with both renderers and compares them |
| `scripts/record.py` | Records a clip of the whole system in headless Chrome, frame by frame, into `out/recordings/` |
| `scripts/test-agent-cujs.py` | Runs the [agent's CUJs](docs/agent-cujs.md) in Chromium against a real model, with the key of `.config/openrouter.toml`, with the agent's trace, and checks what the model called and replied. It costs money, so it is not part of `check.sh` or CI |
| `scripts/test-generated-apps.py` | Writes AI-generated apps through the home screen's field in Chromium, with a real model, and takes screenshots of each for a person to judge. It costs money, so it is not part of `check.sh` or CI |
| `scripts/test-rich-text.py` | Tests the rich text editor end to end: edits notes in Notes in Chromium and WebKit, with the pointer, touch, the keyboard, and a slow network, and checks the Markdown the app is given and keeps |
| `scripts/test-onscreen-keyboard.py` | Tests that the Terminal can be typed into without a physical keyboard: taps it in Chromium as an iPad, types as an on-screen keyboard does, and checks that the shell ran it, that its last line stays above a keyboard that shrinks the visual viewport, and that the row of keys the Terminal shows above it, Ctrl and the arrows, works |

## Build and run

```sh
./scripts/make-world.sh            # or --local, to build the checkouts under world/ as they are
./scripts/start-world.sh           # or --demo, as demo.wireos.dev runs
```

The server must run in a cgroup delegated to it, where it limits each
app ([design decision 22](docs/design-decisions.md#22-each-app-runs-in-a-cgroup-of-its-own-with-limits));
`start-world.sh` starts it in one that `systemd-run` gives it. Without
it the server refuses to start unless `WIREOS_LIMITS=none`.

See [docs/building-and-running.md](docs/building-and-running.md).
`./scripts/check.sh` runs rustfmt, clippy with warnings as errors, the
tests, and `cargo-deny`, and for the TypeScript here the formatter, the
linter, the compiler, the tests, and the audit; it must pass before
committing.
`./scripts/check-world.sh` runs it and the checks of the
repositories under `world/`, all with the ViewWire in `world/viewwire`:
run it before pushing a change to ViewWire. CI builds the world without
the ports and runs `check-world.sh`; it then builds the ports in a step
that is allowed to fail, since podman on the runner is not verified,
and says so in the run's summary.

While working on a port, build it with
`./scripts/make-ports.sh linux-ports/ghostty`, which takes seconds and
builds nothing else; `make-world.sh` builds it too, with the system. A
port whose image is up to date is skipped by both. The tests that
start the Terminal from its image skip themselves, with a note, when
`out/images/linux-ports/ghostty` is not built, so build it before relying
on `check.sh` for a change to the sandbox or to keys.

The scripts here call each repository's `scripts/build.sh DIR`,
`scripts/check.sh`, `scripts/clean.sh`, and `scripts/set-version.sh
VERSION`, and know nothing else about
how it is built
([design decision 10](docs/design-decisions.md#10-every-repository-is-built-and-checked-through-three-scripts)).
Keep it so: nothing about Cargo or another build tool of an app belongs
in `make-world.sh`, and nothing about podman or a port's recipe either.
What is passed down to a repository of ports, the names of the ports
to build and its work directory, is listed in that decision: add to
the list there before adding to the scripts. Run `./scripts/screenshots.py` after a change
to what is drawn; it is slow, and its output in `out/screenshots/` is
never committed. Run `scripts/test-rich-text.py` after a change to rich
text fields, in the display or in Notes.

`world.lock` names the revision of ViewWire, of each repository of
apps, and of linux-ports that the system is built from; no other
repository pins anything, but a port's recipe pins its upstream commit
([design decision 8](docs/design-decisions.md#8-one-file-names-the-revision-of-every-other-repository)).
After a change in one of those repositories, push it and run
`./scripts/bump-world.sh` here, which moves the lock to the newest commits,
checks, and commits. `Cargo.toml` must pin the revision of ViewWire that
the lock names, which the script sees to and a test verifies.

## Versions and releases

All five repositories carry one version, that of the system, and the
same tag in each
([design decision 13](docs/design-decisions.md#13-all-repositories-carry-the-version-of-the-system)).
Moving the lock is not a release. To release, when asked to:

1. Choose the version by [Semantic Versioning](https://semver.org/);
   before 1.0, a change that breaks apps raises the second number.
2. Here and in `world/viewwire`, give what `CHANGELOG.md` has under
   `Unreleased` the heading `## [VERSION] - DATE` and a one-line
   summary, add its link at the end of the file, commit, and push. The
   apps' repositories have no changelog: what changes in them is
   recorded here.
3. See with `./scripts/status-world.sh --fetch` that every repository is
   on main, committed, and pushed.
4. Run `./scripts/release-world.sh VERSION`. It sets the version in
   every repository, checks and builds them all, asks, pushes, moves
   the lock itself, so `bump-world.sh` need not be run first, and tags
   all five. If it stops half way, run it again.

Record notable changes to the system, and to the apps, under
`Unreleased` in [CHANGELOG.md](CHANGELOG.md) as they are made.

### Where work is done

- **This checkout is for the next patch release.** `~/Code/wireos`, with
  its `world/`, holds small fixes, and several agents may work in it at
  once. Each commits only the files it changed, pulls with
  `git pull --rebase --autostash` before it pushes, and is committed,
  pushed, and locked with `bump-world.sh` as soon as it is done, so that
  the tree is clean and can be released at any time. A change whose
  scope grows past a small fix is moved to a feature branch, and the
  owner is told so first.
- **A feature for the next minor release is worked on in a copy of the
  whole tree**, `world/` and `out/` included: `cp -a ~/Code/wireos
  ~/Code/wireos-0.8`. Every checkout in it is a clone of its own, so its
  branches, builds, and commits do not touch this one. A server started
  there listens on another port, such as `--listen 127.0.0.1:8081`.
- **Its branches are named for the release and the feature**, the same
  in every repository it changes: `0.8/settings`. Not `v0.8.0-…`, which
  a tag could be mistaken for. They may be pushed, for a backup and for
  CI, and are deleted with `git push origin --delete` once merged. A
  feature branch that was rebased onto `main` may be pushed with
  `git push --force-with-lease origin BRANCH`; `main` never is.
- **To merge**, each repository is rebased onto its `main` and pushed in
  the order they depend on each other: `viewwire`, then `wireos`'s own
  code, such as its `ts/` package, then the apps' repositories and
  `linux-ports`, and last `bump-world.sh` in `wireos`. History is never
  rewritten on `main`: a merged branch is a fast-forward of it.
- **Day to day, build with `make-world.sh --local`.** Without `--local`
  it builds what `world.lock` names, which is how a release is checked:
  after `bump-world.sh`, every repository on `main` and clean.

Never change a version in a `Cargo.toml` or make or move a tag by hand,
in any of the repositories, and never push tags with `--tags`.

The history of the launcher service and the server before 2026-12-25
was taken from the `viewwire` repository, where they were its demo
server.

## Development environment

What a machine needs beyond the build, on Debian or Ubuntu. None of it
is part of the system.

```sh
sudo apt install bubblewrap chromium fonts-noto-core fonts-noto-color-emoji podman
```

- **bubblewrap** is what the launcher service starts apps in; the tests
  need it.
- **The user's systemd manager**, with `XDG_RUNTIME_DIR` set, which a
  login gives, makes the delegated scope that the server runs in, with
  `systemd-run --user`. The tests of the resource limits run in such a
  scope and skip themselves without it. Nothing needs to be installed
  or enabled for it.
- **podman** builds the container image of each port of Linux software,
  rootless and without a daemon. It is not used to run apps.
- **Chromium and fonts** are for headless drawing. A server has no fonts
  of its own, and without them text is drawn as boxes.
- **Python tools run with [uv](https://docs.astral.sh/uv/)**, which
  fetches what a script needs for that run. Do not make a virtual
  environment, and do not use `pip`.

Screenshots of the whole system, with Playwright's own Chromium, which
is downloaded once:

```sh
uv run --with playwright --with pillow playwright install chromium
uv run --with playwright --with pillow scripts/screenshots.py            # every scene
uv run --with playwright --with pillow scripts/screenshots.py --scene home --scene calculator
```

The end-to-end tests of rich text, with Playwright's own Chromium and
WebKit; WebKit needs libraries that `install-deps` installs, as root:

```sh
uv run --with playwright playwright install chromium webkit
sudo $(which uv) run --with playwright playwright install-deps webkit
uv run --with playwright scripts/test-rich-text.py --no-build
```

The agent's critical user journeys, against the real model, which
costs about $0.01 a journey; traces and screenshots go to
`out/agent-cujs/`:

```sh
uv run --with playwright --with pillow scripts/test-agent-cujs.py --no-build            # every journey
uv run --with playwright --with pillow scripts/test-agent-cujs.py --no-build -k R1 -k C8
```

A clip of the system, as an animated WebP and an MP4, in
`out/recordings/`. It needs libfaketime (`sudo apt install libfaketime`),
which slows the clock of the server and the apps to the speed at which a
browser without a GPU draws; a clip of 14 seconds takes 35 minutes:

```sh
uv run --with playwright --with pillow --with imageio-ffmpeg scripts/record.py --clip tour
```

A clip that a document shows goes in the `media` repository, named for
what it shows and the release it was recorded from, such as
`tour-small-v0_4_0.webp`, and the document links to
`https://raw.githubusercontent.com/wireos-dev/media/main/NAME`. GitHub
shows an animated WebP in a README as a picture; it shows an MP4 only
when the file was uploaded through its web editor. Never commit a clip
or a picture to this repository, and never replace a file in `media`
that a document links to: a new recording gets a new name.

A Mermaid diagram, such as the one in the README, drawn to a picture to
look at before pushing. It needs Node, which for now is the one under
`out/tools/node`, where the experiments with TypeScript put it; removing
`out/` removes it:

```sh
PATH=$PWD/out/tools/node/bin:$PATH PUPPETEER_EXECUTABLE_PATH=/usr/bin/chromium \
    npx -y @mermaid-js/mermaid-cli -i diagram.mmd -o out/diagrams/diagram.png -s 2 -b white
```

Look at the picture after changing a diagram: Mermaid lays boxes out by
itself, and where they land cannot be told from the source.

## Direction under discussion

Not decided, and abstract so far. It goes into
[docs/philosophy.md](docs/philosophy.md) once it is concrete; until
then it is kept here so that work on this project starts from it. Do
not write it into the philosophy or the README yet.

**Why WireOS suits this.** WireOS uses UI streaming to make experiments
on an AI OS cheap. Several UX directions can be tried with little work,
and 3D, opacity, and the other techniques of the layers can help make
information easier to understand.

**The assumption.** Things run for a long time: a research project, a
calendar, email monitoring, operating external websites. They work with
external memory: docs, email, travel plans, notes, and so on. Only a
server in the cloud can run for long, schedule work, and keep thinking:
a PC is shut down, and a phone or a tablet has its battery to save. This
is a strong reason to run apps in the cloud. Agent projects of today
mostly need no GUI, so the critical user journeys (CUJs) that do need
one have to be found first.

**What today's operating systems do.** They are split into separate
data domains: email is in Gmail, the calendar and the reminders each
have their own service, docs are files, notes are in a notes app. Users
have been trained to operate a computer by three fixed paths: open an
app, open a document in the file manager, or open a website. An AI
agent is now a fourth. To contact family, one opens a messaging app or
FaceTime.

**That is not the only way to organize information.** It is the set of
paradigms people are used to, which grew over sixty or seventy years:
from the mainframe, to Unix and its uniform file interface, to GUI
systems. If WireOS builds the same thing again there is no reason to
build WireOS, because it will never replace iOS or Android. WireOS
should look for a new interface between people and computers.

**The first step is UX, not agents.** Replace the home screen's grid of
icons with cards, each of its own color. One card is shown at a time,
maximized. The other cards are minimized at the left, drawn with a
perspective transform, as in macOS's Stage Manager; the user switches
among the cards at the left, not among apps in a dock. The design goes
back to Sun Microsystems' Project Looking Glass.

- The launcher app stays as it is (done). It is the default home
  screen again, so that the apps can be opened
  ([design decision 26](docs/design-decisions.md#26-the-launcher-app-is-the-default-home-app-again)).
- A new app, the **orchestrator**, is a home screen. For now it
  cannot open any app: it is a demo of the UI design only (done:
  `apps/orchestrator`, started with `WIREOS_HOME=orchestrator`).
- Integrating agents is the step after that.

## Decisions not recorded elsewhere

- Documents about the launcher, the whole system, or its environment live
  here, and link to ViewWire's documents for detail. Documents about the
  library live in `viewwire`.
- The demo server lives here, not in `viewwire`. The README stays short
  for now: a link to the demo.
- CI for the whole system is here. `viewwire` keeps the CI of its own
  library.
- A system installation writes files only under `/opt/wireos`. What
  must be registered elsewhere is registered with the system's own
  command-line tools, never by writing a file there: the service with
  `systemctl link` and `systemctl enable` on the unit file under
  `/opt/wireos`, lingering or other settings with their own commands.
  The script makes the system user `wireos` the first time, as a
  package makes the user of its service, and uses one already there;
  the uninstallation leaves it, as packages do. So
  an uninstallation is those commands undone and `/opt/wireos` removed,
  and nothing is left behind but that user. What systemd makes at run time for the
  service, such as a `StateDirectory=` under `/var/lib`, is the
  service's data, not the installation's. A reverse proxy such as Caddy
  is configured by the machine's administrator, not by the installation.

## Failures are said, not hidden

When something cannot work, say so where the user looks, and never
take it away silently: a user may try a feature once, and a missing
control reads as no such feature. A prompt field without an OpenRouter
API key stays, grayed out, and says that the key is missing; a failed
step says what failed and what to do. The log says it too, but the log
is for the administrator, not instead of the screen.

## Language

All documentation and all code comments must be written in English. This
applies regardless of the language used in the conversation. It also covers
commit messages, identifiers, and log and error messages.

A version of the system is written with a leading "v" in prose: v0.9.0,
v1.0. Not in tags, file names, the changelog's headings, a package's
version, or a command.

The one exception is the README's translations, in
`docs/translations/zh-TW` (Traditional Chinese, Taiwan) and
`docs/translations/zh-CN` (Simplified Chinese, mainland China). The
English `README.md` is the source of truth: carry a change to it to both
translations in the same commit or the next.

Write in the vocabulary engineers already use. Where a standard term
exists, use it, and not a paraphrase in everyday words: "verified boot",
"read-only rootfs", "reboot", "IPC", "authentication", "upgrade",
"rebase", "end-of-life", not "verifies what it boots", "runs again
after a restart", "messages between processes", "logins", "moves
forward", "is no longer made". A paraphrase makes the reader translate
it back into the term, and reads as written by a machine. Everyday words
are for what has no term.

In Markdown, write as code, in backquotes, the name of a command or a
package that the reader types: `git`, `bubblewrap`, `podman`, `rustup`,
`systemd`, `apt`. The name of a product, a language, an operating
system, or a concept is plain: Rust, TypeScript, Linux, macOS, Ghostty,
Caddy, Homebrew, Xcode, cgroup. The text of a link stays plain:
[Bubblewrap](https://github.com/containers/bubblewrap).

Use ViewWire's
[terms](https://github.com/wireos-dev/viewwire/blob/main/docs/philosophy.md#terms):
**app** and **display** for the two roles, **server** only for a machine
or a program that runs apps, **screen** for the hardware, and **scene
graph** for the tree of layers. Do not call the display a viewer or a
client, or an app a backend.

## Magic numbers

A number in code or a test that is not plainly derived from others, a
size, a limit, a timeout, a threshold, is a named constant, and its
comment says where the number comes from: a standard, a platform's
documentation or behavior, a measurement (link the experiment), or the
design it was chosen for. Where it was only picked, say so and what it
was picked for. A test that pins such a number as a literal says why,
or points to the constant that does. An example is
`LEAST_UNZOOMED_FONT` in ViewWire's `crates/viewwire-web/src/fields.rs`:
16 CSS pixels, under which iOS Safari zooms in on a text field.

## Commits

Keep each commit small, self-contained, and easy to read: most should
change 100 to 300 lines, and only exceptional ones 500 to 1000. Split
changes along sensible lines. New code needs tests.

Never commit what a tool generates, such as `node_modules`, Cargo's
`target`, or `out/`, nor a file over 512 KiB: a mistaken commit stays in
the history for good, since history is never rewritten with a force
push. Look at `git status` before committing, and list a new generated
directory in `.gitignore`. `scripts/check-tracked.sh`, which
`scripts/check.sh` runs first, refuses such files in git's index.
