# Building and running WireOS

## The directories

| Path | Contents |
|---|---|
| `world/` | The other repositories, each an ordinary git checkout to work in: `world/viewwire`, `world/apps/builtin-apps`, `world/apps/demo-apps`, and `world/linux-ports`. `scripts/make-world.sh` clones the ones that are missing |
| `world.lock` | The pinned commit of each of those repositories, which the system is built from |
| `out/` | All build artifacts: the built system in `out/bin`, `out/web`, `out/settings`, the declarations of the apps' settings, `out/generator`, the generator's kit, and `out/images`, the commits it was built from in `out/built.txt`, and Cargo's output for the repositories in Rust in `out/target` |
| `out/images/linux-ports/` | The container image of each port, exported: `ghostty/rootfs`, the root file system the Terminal runs in, and `ghostty/manifest.toml`; and `base/`, what the ports' images share |
| `out/cache/` | The background photo as downloaded, kept between starts of a server that `scripts/start-world.sh` started; an installation keeps it in `/var/cache/wireos` ([Security](security.md#the-cache-of-the-background-photo)) |
| `out/linux-ports/` | The work directory of the ports: `ghostty/source`, upstream's source as a git repository with the port's patches applied, `ghostty/build`, and `ghostty/install` |

Neither `world/` nor `out/` is part of this repository. `world/` holds
work in progress. `out/` can be removed at any time, with one
exception: a port's patches are made by committing in
`out/linux-ports/NAME/source`, and that work is lost with `out/` until
it is saved into the port ([Ports](#ports)). `scripts/make-clean.sh`
looks first; `rm -rf out` does not.

## Building and running

`scripts/make-world.sh` builds the whole system from source into `out/`:
the server, the launcher service, the fetcher, the two home apps (the
orchestrator and the launcher app), the system UI, the Settings app,
the agent, the generator's kit, every app in the registry, and
ViewWire's web display. It needs Rust with the
`wasm32-unknown-unknown` target and the `wasm-bindgen` CLI that
ViewWire's web display requires; see
[ViewWire's README](https://github.com/wireos-dev/viewwire#readme).
On Linux, running the system and its tests also needs
[bubblewrap](https://github.com/containers/bubblewrap)
(`sudo apt install bubblewrap`), which the launcher service sandboxes
every app with, and Linux 5.11 or newer: on an older kernel the server
prints the reason and exits ([Programs](#programs)). The server needs
a cgroup v2 delegated to it, where it puts each app's resource limits;
on a machine with systemd, the user's systemd manager gives it one, as
below ([Resource limits](#resource-limits)). Building the
ports, which so far is the Terminal, needs
[podman](https://podman.io), rootless (`sudo apt install podman`), and
the network the first time ([Ports](#ports)).

```sh
./scripts/make-world.sh
./scripts/start-world.sh
```

Then open `http://localhost:8080/`. `scripts/start-world.sh` runs the
server in the foreground, on `127.0.0.1:8080` unless `--listen` names
another address, in a cgroup delegated to it as below; `--print` shows
the command it runs. `--demo` starts the system as a public demo runs
it, with the launcher app as the home screen and no model; later it is
also to leave out registration and login.

With `.config/openrouter.toml` in the checkout, the model's key
([.config/README.md](../.config/README.md)), the script passes its path
as `WIREOS_MODEL_CONFIG`, and the prompt field under an app with tools
takes prompts ([LLM integration](llm-integration.md)), and so does the
home screen's field, which writes AI-generated apps
([AI-generated apps](generative-apps.md)); without it both fields are
grayed out and say that the key is missing. `--demo` sets no
key unless `--with-model` is given too, since every visitor would spend
it, and then offers GPT-6 Luna and DeepSeek V4.1 Flash alone; a visitor may give their own key
in Settings › System.

The script first prints the commit each repository is at. What it builds
depends on how it is called:

- **Without an option**, it builds what `world.lock` pins, and so
  requires every checkout under `world/` to be at the pinned commit
  with no uncommitted changes. Otherwise it stops and reports what
  differs. One case it resolves by itself: a checkout that is only
  behind the lock is fast-forwarded.
- **`--local`** builds the checkouts as they are, with their changes. A
  commit with such changes is printed as `1a2b3c4+dirty`.
- **`--force`** resets every checkout to the pinned commit and then
  builds. It lists what differs and asks before it changes anything.
  Uncommitted changes are lost; commits stay on their branch, which the
  checkout leaves (`git switch main` returns to it); untracked files
  stay.
- **`--release VERSION`** builds a release, such as `--release 0.9.0`,
  as it was tagged, whatever `world.lock` names on main since
  ([Deploying a release](#deploying-a-release)). Neither `--local` nor
  `--force` goes with it.
- **`--without-ports`**, with any of the above, builds no port, for a
  machine without podman. The script says which apps will not start:
  the Terminal's icon is on the home screen all the same, grayed out,
  and a tap on it says that its image is not built. Images of an
  earlier build stay in `out/images` and are used.

In every case the server, the launcher, and all apps are compiled with
the ViewWire in `world/viewwire`, whatever revision a repository
depends on, and the script fails if a binary was built with another.

`scripts/status-world.sh` shows the status of every repository, a
line for each: its branch, its commit, how many commits it is ahead or
behind, and whether it is at the commit `world.lock` pins, followed by
the modified and untracked files. With `--fetch` it fetches from
GitHub first. It changes nothing; its exit status is 1 when
`make-world.sh` without an option would stop.

`scripts/check-world.sh` runs the checks of every repository, each
with its `scripts/check.sh`, as the checkouts are and with that same
ViewWire. Run it before pushing a change to ViewWire, to see whether the
change breaks the launcher service, the launcher app, or any app. Of
linux-ports it runs the fast checks only, which need neither podman
nor the network; the tests that build a port's image and start it are
`world/linux-ports/scripts/check.sh --images`, and take minutes. The
tests here that start the Terminal from its image are skipped, with a
note, when `out/images/linux-ports/ghostty` is not built.

Nothing is put in `out/bin` or `out/web` until everything is built, and
then each is replaced as a whole. A failed build leaves the last one
in place, nothing of an earlier build remains, and `out/built.txt`
records what the system there was built from. `out/images` is the
exception: each port's image is built in place and replaced by a
rename when it is done, and an image that is up to date is not touched
([design decision 19](design-decisions.md#19-a-port-is-built-in-a-container-image-and-run-from-its-root-file-system)).
So a build that fails after a port was built leaves the new image
with the old `out/bin`, and an image of a port that the registry no
longer names stays until `out/` is removed. The script can run while
a server started from `out/` is running: new connections get the new
launcher service and apps. Restart the server to get the new server
itself.

To stop a server, send it SIGINT or SIGTERM: Ctrl-C where it runs in
the foreground, or `kill` with its process ID. Its launcher services
exit when their connection to it closes, and each one's launcher app
and apps with it, so nothing is left running.

`scripts/make-clean.sh` removes `out/` and the build artifacts inside
each checkout; the next build is a clean build.
`scripts/make-distclean.sh` removes `world/` as well, and stops if a
checkout there holds something that exists nowhere else: uncommitted
changes, untracked files, stashes, or unpushed commits. Both scripts
also stop if a binary from `out/` is running: a server started there
would keep running, but without the files it serves and the binaries it
starts, so that pages, new connections, and newly opened apps fail
while the port still accepts connections. And both stop if the source
of a port under `out/linux-ports` holds work that is not saved, which
they ask linux-ports for, with its `scripts/port.sh unsaved`. With
`--force` either script lists what it found, asks, and continues.

## Testing the rich text editor

`scripts/test-rich-text.py` tests the rich text editor end to end, in
Chromium and WebKit
([design decision 32](design-decisions.md#32-rich-text-is-tested-end-to-end-in-chromium-and-webkit)):
it opens Notes in each browser, on a server of its own on a free port,
and edits notes as a person does, with the pointer, with touch, with
the keyboard, and with each message of the WebSocket delayed. It checks
the Markdown the display gave the app, the Markdown of the note opened
again, and that what the editor draws is what the Markdown says. With
`--matrix` it also changes every block of the toolbar into every other,
with a style across
([ViewWire's document of the commands](https://github.com/wireos-dev/viewwire/blob/main/docs/rich-text-commands.md)),
which adds two hours or more: run it after a change to what the
commands do. Playwright's browsers are downloaded once; WebKit needs
libraries of the system, which `install-deps` installs with `sudo`:

```sh
uv run --with playwright playwright install chromium webkit
sudo $(which uv) run --with playwright playwright install-deps webkit
uv run --with playwright scripts/test-rich-text.py               # builds the world first
uv run --with playwright scripts/test-rich-text.py --no-build    # with out/ as it is
uv run --with playwright scripts/test-rich-text.py --local --engine webkit -k toolbar
uv run --with playwright scripts/test-rich-text.py --list        # the scenarios
uv run --with playwright scripts/test-rich-text.py --no-build --matrix -k "matrix: title" --variant mouse
```

CI runs it once a day on main, and in a run started by hand with
`gh workflow run ci.yml`, not on each push, since it takes half an hour
there. Run it after a change to rich text fields, in the display or in
Notes, before pushing.

Without `--no-build` it runs `make-world.sh --without-ports`, with
`--local` on the checkouts as they are. `--url` tests a server that
runs already, such as one started from another build. `--variant`
picks the mouse, touch, mac, or slow runs, `-k` scenarios by name, and
`--seed` the delays of the slow run. A failure prints the Markdown it
expected and got, the editor's content, and what the page saw and sent
last, and leaves a screenshot in `out/rich-text/`. A failure that is
known, marked in its scenario for its engine, is listed apart and does
not fail the run.

WebKit runs every scenario in about seven minutes here; Chromium, which
draws in software and is the slower, in about half an hour.

Every script here that starts Chromium has it draw in software, with
SwiftShader, so that its pixels do not depend on the machine's GPU.
With `WIREOS_BROWSER_GPU=1` it draws with the machine's GPU instead,
through Vulkan, which takes the drawing off the CPU on a machine that
has one; `scripts/browser.py` holds both sets of flags. On an NVIDIA
L4 it drew every scene of `scripts/screenshots.py` over four times as
fast, but its two renderers do not yet draw small text alike, so leave
it unset for `scripts/screenshots.py`; on Linux it needs a kernel with
DRM
([the experiment](experiments/gpu-in-headless-chromium.md)).

`scripts/test-onscreen-keyboard.py` tests that the Terminal can be
typed into without a physical keyboard: it taps the Terminal in
Chromium as an iPad with a touch screen, types as an on-screen keyboard
does, with input events and no key events, and checks from a
screenshot that the shell ran what was typed; and that a click with the
mouse leaves the hidden control alone and a tap on the bar takes its
focus away. With a keyboard put in that shrinks the visual viewport, as
Safari's does on iOS, it checks that the canvas ends above it and that
the shell's last line is drawn there. It runs what `make-world.sh` built, which must include
`linux-ports/ghostty`, on a server of its own, or the one at `--url`,
and leaves its screenshots in `out/onscreen-keyboard/`:

```sh
uv run --with playwright --with pillow scripts/test-onscreen-keyboard.py
```

## Ports

A **port** is software written elsewhere, made a ViewWire app by a
recipe in a repository of ports
([design decision 18](design-decisions.md#18-ports-are-a-repository-of-recipes-and-their-sources-are-under-out)).
There is one such repository, linux-ports, with two ports in it:
`ghostty`, the Terminal, which is Ghostty's terminal core,
libghostty-vt, under a front end of layers; and `st`, the first port,
kept as the reference and not registered. Outside its repository a
port is named with it: `linux-ports/ghostty`.

| What | Where |
|---|---|
| The recipe: the upstream commit, the patches, the files, the `Containerfile` | `world/linux-ports/ports/ghostty`, in git |
| Upstream's source, fetched and patched, and the build | `out/linux-ports/ghostty/source`, `build`, and `install` |
| The images podman builds | podman's own storage, in `~/.local/share/containers`, named `localhost/linux-ports/…`. Not under `out/`, and not removed with it: `podman image prune` and `podman rmi` remove them |
| The exported image, which the launcher service starts | `out/images/linux-ports/ghostty`, and `out/images/linux-ports/base` |

Two scripts build ports:

| | `scripts/make-world.sh` | `scripts/make-ports.sh linux-ports/ghostty` |
|---|---|---|
| Builds | The whole system, and the ports that the registry names | The ports it is given, and nothing else |
| From | What `world.lock` pins, or the checkouts as they are with `--local` | The checkouts as they are, always |
| Use it | For a system to run, and before committing | While working on a port: after a change to its recipe or its source, or for a port that the registry does not name yet |

Both leave a port alone whose image is **up to date**: built from the
same recipe, base image, shared library, `.proto` files of ViewWire,
and build scripts, which linux-ports decides and records in the image's
manifest
([its README](https://github.com/wireos-dev/linux-ports#what-is-up-to-date)).
`scripts/make-ports.sh --force linux-ports/ghostty` builds it all the same,
and `scripts/make-ports.sh --list` prints every port and whether its
image is not built, out of date, or up to date. A name without its
repository, `ghostty`, is an error that shows the form.

A new image takes the place of the old one in one step. A Terminal
that is opened afterwards runs the new one, with the server that is
running; one that is open keeps the files it has mapped and may fail
at what it opens next.

The first build of a port downloads Debian's base image, 82 MB, the
packages the port is built with, from `snapshot.debian.org`, and
upstream's repository; later builds use podman's cache and need no
network. On this project's machine, with a fast connection, the first
build of `st`, with nothing fetched and nothing in podman's storage,
takes 37 seconds; a build with the images in podman's cache takes 11
seconds, and a port that is up to date a tenth of a second. `ghostty`
also downloads Zig, 57 MB, and the Zig packages of libghostty-vt, and
compiles libghostty-vt with Zig: about 6 minutes from nothing on 4
cores, of which 5 are the library, and seconds once Zig's cache in
`out/linux-ports/ghostty/build` has it.

Working on a port, in short; the whole of it is in
[linux-ports' README](https://github.com/wireos-dev/linux-ports#readme):

```sh
world/linux-ports/scripts/port.sh status      # where the work directory is, and each port's state
world/linux-ports/scripts/port.sh fetch ghostty    # then: patch ghostty
# edit world/linux-ports/ports/ghostty/files, then patch ghostty again;
# or edit and commit in out/linux-ports/ghostty/source
scripts/make-ports.sh linux-ports/ghostty          # builds the source as it is
world/linux-ports/scripts/port.sh save ghostty     # the commits become the port's patches and files
```

Inside a WireOS tree the scripts of linux-ports use `out/linux-ports`
by themselves, so `port.sh` by hand and the scripts here work on the
same source. `PORTS_WORK_DIR` names another directory.

## Tools

Apps written in TypeScript are built with [Bun](https://bun.sh)
([design decision 14](design-decisions.md#14-typescript-apps-run-on-bun-each-built-into-one-executable)).
`tools.lock` pins its version and the SHA-256 hash of its archive for
each platform. `scripts/make-world.sh` and `scripts/check-world.sh`
download that version into `out/tools`, once, reject an archive whose
hash does not match, and put it first on `PATH` for the scripts they
call. So a repository's own scripts call `bun` and need not know where
it is from. Bun's package cache is `out/tools/cache`.

## What every repository provides

The scripts here do not know how another repository is built or checked:
which language it is in, or which toolchain it needs. They call four
scripts that every repository under `world/` has:

| Script | What it does |
|---|---|
| `scripts/build.sh DIR` | Builds what the repository provides and adds it to `DIR`: an app's binary in `DIR/bin`, under its name in the launcher's registry, and the declaration of its settings, if it has any, in `DIR/settings/NAME.json`; ViewWire's web display in `DIR/web`; a port's image in `DIR/images/REPOSITORY/NAME`, with the declaration of its settings, if any, in `settings.json` there |
| `scripts/check.sh` | Runs all of the repository's checks |
| `scripts/clean.sh` | Removes the build and check artifacts inside the repository |
| `scripts/set-version.sh VERSION` | Sets the version of everything in the repository, without committing ([Releases](#releases)) |

A repository of ports is given more, and all of it is listed in
[design decision 10](design-decisions.md#10-every-repository-is-built-and-checked-through-three-scripts):
the names of the ports to build as arguments after `DIR`, `--force`
and `--list` of `build.sh`, the work directory as `PORTS_WORK_DIR`,
and `scripts/port.sh unsaved` before `out/` is removed. Its `DIR` is
`out/` itself.

When `WIREOS_DIR` is set, it names this repository, whose `ts/` is the
library `wireos` that an app talks to the system with: the system
channel, its system menu, and `wireos/mcp`. A repository of apps in
TypeScript links it into an app as `node_modules/wireos`, as it links
ViewWire's. `make-world.sh` and `check-world.sh` set it; an app that
needs it and finds it unset says so, and a repository whose apps do
not need it ignores it.

When `VIEWWIRE_BUILD_ID` is set, ViewWire's `build.sh` embeds it in the
web display as the version to show; `make-world.sh` sets it to the
version of the system, from this repository's tag and the commits since
it.

When the environment variable `VIEWWIRE_DIR` is set, `build.sh` and
`check.sh` use the ViewWire in that directory, not the one the
repository would resolve by itself. How is up to the repository: the
ones in Rust tell Cargo to override the dependency
(`scripts/viewwire.sh`). This repository's own `scripts/check.sh`
follows the same rule.

This repository has TypeScript packages too: `ts/`, the library an
app talks to the system with, `apps/launcher`, the launcher app,
which uses that library through a symlink as well,
`node_modules/wireos`, `apps/orchestrator`, the orchestrator, and
`apps/system-ui`, the system UI, which uses the library too. They pin no ViewWire, as the apps' repositories
do not, and import its library through a symlink,
`node_modules/viewwire`, that `scripts/typescript.sh` creates. So
`scripts/check.sh` here checks them with the ViewWire in `VIEWWIRE_DIR`,
or else with the one in `world/viewwire`, which must exist, and
downloads Bun as described under [Tools](#tools).

The launcher app, `apps/launcher`, is the home screen as an app in
TypeScript
([design decision 15](design-decisions.md#15-the-launcher-is-a-service-and-an-app)).
`make-world.sh` builds it itself, as an app's `scripts/build.sh` builds
an app, into `out/bin/launcher`, since this repository has no
`scripts/build.sh`. The launcher service starts it at startup. It
needs [the system channel](system-channel.md) as its file descriptor 3,
so it cannot be run by hand as another app can.

The format of an app in `DIR/bin` is only defined for apps that
compile to one file. A port needs more at runtime and comes as an
image. An app in Node with its dependencies would need one of the two
extended
([open question 6](open-questions.md#6-what-does-an-app-that-is-not-one-file-put-in-the-system)).

## Revisions

`world.lock` pins one commit of ViewWire, one of each repository of
apps, and one of linux-ports, whose recipes pin the upstream commit of
each port. It is the only place where a revision of another repository is
pinned:

- The apps' repositories follow ViewWire's main branch and pin nothing.
  When the system is built, every app is compiled with `world/viewwire`.
- This repository's `Cargo.toml` repeats the lock's revision of ViewWire,
  so that `cargo build` and `scripts/check.sh` work here without the
  script; a test fails if the two differ.

After pushing a change to ViewWire or to an app, run
`scripts/bump-world.sh` here. It updates the lock to the latest commit
of each repository's main branch on GitHub, updates `Cargo.toml` and
`Cargo.lock` for ViewWire, runs `scripts/check.sh`, and commits. It
pushes nothing. To update one repository only, or to pin an older
commit, edit `world.lock` by hand.

The usual workflow is therefore: change and test with `--local`; commit
and push in the checkouts under `world/`; run `scripts/bump-world.sh`;
push this repository. `scripts/make-world.sh` without an option then
builds what was pushed.

## Releases

All five repositories carry one version, that of the system
([design decision 13](design-decisions.md#13-all-repositories-carry-the-version-of-the-system)).
The tag `v0.3.0` in this repository is a commit whose `world.lock` pins
the commits tagged `v0.3.0` in the others.

```sh
scripts/release-world.sh 0.3.0
```

Before it, every repository must be on its main branch, with everything
committed and pushed, and a repository with a `CHANGELOG.md`, which
this one and ViewWire have, must have an entry for the version there.
The script then:

1. sets the version in each repository under `world/`, with its
   `scripts/set-version.sh`, and commits that as `Release 0.3.0`;
2. runs `scripts/check-world.sh`, and builds the system;
3. asks for confirmation, unless called with `--yes`, and pushes those
   repositories;
4. runs `scripts/bump-world.sh`, so that the lock pins those commits,
   and stops if it pins any other;
5. sets the version here and commits it;
6. tags all five repositories, and pushes this one and the tags.

A release that stopped half way is rerun with the same version.
Choose the version by [Semantic Versioning](https://semver.org/);
before 1.0, a breaking change for apps bumps the minor version. Never
set a version or create a tag by hand.

## Resource limits

Each app runs in a cgroup of its own, with limits of memory, tasks, and
CPU time ([Security](security.md#resource-limits)). The server makes
those cgroups beneath the cgroup it was started in, which must be
delegated to it. On a machine with systemd, the user's manager makes
one, a transient scope, for as long as the server runs, which
`scripts/start-world.sh` asks for:

```sh
systemd-run --user --scope -p Delegate=yes \
    out/bin/wireos-server --listen 127.0.0.1:8080 --web-dir out/web
```

`systemd-run` becomes the server, with the same process ID, so a
signal to it reaches the server, and the scope is gone when the server
exits. It needs the user's systemd manager, which a login on the
console or over SSH starts, and `XDG_RUNTIME_DIR`, which such a login
sets, `/run/user/UID`; it reaches the manager on
`$XDG_RUNTIME_DIR/systemd/private` and needs no D-Bus session bus. A
server started from a shell with `setsid nohup` keeps both. A server
that must keep running after its user logs out needs lingering
(`loginctl enable-linger`), or a unit of its own: a user service with
`Delegate=yes`, or a system service with `User=` and `Delegate=yes`.
A container needs a cgroup namespace of its own that it may write.

Without a delegated cgroup the server prints why and exits with status
1, before it listens, for example:

```
wireos-server: resource limits cannot be applied: /sys/fs/cgroup/user.slice/user-1000.slice/session-2.scope: no cgroup can be made in it, so it is not delegated to this process: Permission denied (os error 13). Start wireos-server in a cgroup delegated to it, with `systemd-run --user --scope -p Delegate=yes`; see docs/building-and-running.md. Or set WIREOS_LIMITS=none to run apps without limits
```

`WIREOS_LIMITS=none`, in the server's environment, runs apps without
limits instead, and the server says so once, as a warning. It is the
default on systems other than Linux. The rlimits, no core file and at
most 1024 open files, are set either way. `scripts/screenshots.py` and
`scripts/record.py` start the server with `systemd-run` as above,
unless `WIREOS_LIMITS=none` is set.

The tests of the limits run themselves again in such a scope, and are
skipped, with a note, where `systemd-run --user` cannot make one.

The server's output says when each launcher service and each app
started, how the app is sandboxed, and, when it stopped, why, what it
used, and whether it reached a limit:

```
launcher 2105990 started for a display
app Calculator (process 2106025) started in bubblewrap, with limits
app Calculator (process 2106025) stopped: its app was closed; it reached its limit of tasks, peak memory 27684 KiB, peak tasks 128
app Terminal (process 2100053) stopped: it closed its socket; it ran out of memory, peak memory 262144 KiB, peak tasks 6
launcher 2105990 ended: the display went away
```

## Programs

| Program | Started by | Finds what it starts |
|---|---|---|
| `wireos-server` | You | `wireos-launcher` in its own directory, or `--launcher PATH` |
| `wireos-launcher`, the launcher service | The server, once for each connection, in a cgroup of its own | The home app and the apps in its own directory, or in `WIREOS_APPS_DIR`; the image of an app that is a port in `images` beside that directory, `out/images`, or in `WIREOS_IMAGES_DIR` |
| `launcher`, the launcher app, the home app by default | The launcher service, at startup, and again if it exits | |
| `orchestrator` | The same, in place of the launcher app, with `WIREOS_HOME=orchestrator` | |
| An app, such as `calculator` | The launcher service, when the launcher app requests it because the user tapped its icon | |
| `system-ui`, the system UI | The launcher service, at startup, and again if it exits | |
| `settings`, the Settings app | The same as any app | |
| `agent`, which calls the model | The launcher service, when the first prompt is sent, in a sandbox with a network | OpenRouter, or the `base_url` of the key file |
| `wireos-fetcher`, which fetches for AI-generated apps | The launcher service, at a connection's first fetch, in a sandbox with a network | The hosts the service allowed |
| The build of an AI-generated app: `tsc`, then `bun build`, of the kit | The launcher service, for the model's `build_and_try`, in a sandbox with no network | The kit in `generator` beside the directory of apps, `out/generator`, or in `WIREOS_GENERATOR_DIR` |
| An AI-generated app, its bundle on the kit's Bun | The launcher service, for the model's trial, and when the user taps its icon | |
| The Terminal, `/usr/bin/ghostty-vw` of the image `out/images/linux-ports/ghostty` | The same | The shell that the image's passwd entry names, `/bin/bash`, in the same sandbox |

The server prints what the launcher services and the apps write to their
standard error, such as why an app was stopped. If the screen says that
the home screen cannot be started, the reason is there.

On Linux the launcher service starts each app in a sandbox, with `bwrap`
([Processes and sandboxes](multiprocess-sandbox.md#the-sandbox)). If an
app does not open, check the server's output. The Terminal, an app
from a container image, is grayed out on the home screen when it cannot
start, and a tap on it says why: its image is not built or is
incomplete (`scripts/make-ports.sh linux-ports/ghostty` builds it; the
log names the file that is missing), or the server runs with
`WIREOS_SANDBOX=none`, and it needs bubblewrap.

- `bwrap was not found`: install bubblewrap.
- `bwrap: setting up uid map: Permission denied`, or the like: the
  kernel does not let this user create user namespaces. Ubuntu 24.04
  and later forbid it unless
  `sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0` is
  set, and so does a container without that privilege.

The server does not start on a kernel older than Linux 5.11, which is
needed to start a process without file descriptors it must not inherit
([Security](security.md#what-is-in-place)). It prints one message and
exits with status 1, before it listens:

```
wireos-server: this kernel cannot start a program with only its own descriptors: its close_range does not know CLOSE_RANGE_CLOEXEC. Linux 5.11 or newer is needed; this is Linux 5.10.0-8-amd64.
```

Before Linux 5.9 it says instead that the kernel has no `close_range`
system call. The launcher service, started by something other than the
server, does the same check and exits with the same message under its
own name.

`WIREOS_SANDBOX=none`, in the server's environment, starts apps without
a sandbox. It is the default on other systems, such as macOS, and is for
development only: the apps then run with the server's privileges. The
Terminal does not start that way.

`WIREOS_HOME`, in the server's environment too, names the home app that
each launcher service starts
([design decision 17](design-decisions.md#17-the-home-app-is-replaceable-and-the-orchestrator-is-the-default)):

| `WIREOS_HOME` | The home screen |
|---|---|
| `launcher`, or not set | The launcher app: the grid of icons, which opens the apps |
| `orchestrator` | The orchestrator: cards of fake data. It opens no app |

```sh
WIREOS_HOME=orchestrator ./scripts/start-world.sh
```

The server passes its environment to the launcher services it starts,
and a launcher service reads the variable once, at startup. With any
other value the service prints `WIREOS_HOME must be launcher or
orchestrator` and exits, so no connection is served. The apps do not
receive the variable: the environment in a sandbox is empty.
`scripts/screenshots.py` and `scripts/record.py` set it themselves, for
each scene and each clip.

`WIREOS_MODEL_CONFIG` names the key file, which a launcher service
reads at startup. It says in its log where the key came from, or why
there is none, `no OpenRouter API key` and why: not set, missing, not
TOML, or readable by others than its owner. Which model is asked is the
system's setting, in the Settings app.

| Variable | For |
|---|---|
| `WIREOS_OPENROUTER_MODEL` | Experiments: one of OpenRouter's model IDs, asked in place of the setting, for the field under an app and for writing apps alike |
| `WIREOS_AGENT_TRACE=1` | Development: the agent writes each request to the model, its answer, and each call of a tool and its result to the log ([LLM integration](llm-integration.md#tracing)). The log then holds the user's prompts and the apps' data; `start-world.sh --demo` refuses it |
| `WIREOS_AGENT_WRITE_NUDGE=0` | Turns off the nudge to write, which is on by default: a round of writing an app that has reasoned past two thirds of its cap, with nothing written, is ended there and the model told to write the code now ([the experiment](experiments/write-nudge.md)). For comparing without it |

## Testing with a real model

Two scripts drive the system in Chromium against a real model, with the
key of `.config/openrouter.toml` and the model of the setting, or of
`WIREOS_OPENROUTER_MODEL`. Each costs money, so neither is part of
`check.sh` or CI:

| Script | What it does | Output |
|---|---|---|
| `scripts/test-agent-cujs.py` | Runs the [agent's CUJs](agent-cujs.md) in Calendar, Reminders, and Notes with the agent's trace on, and checks what the model called and replied | `out/agent-cujs/` |
| `scripts/test-generated-apps.py` | Types descriptions in the home screen's field, waits for each AI-generated app, opens it, and takes screenshots, for a person to judge | `out/generated-apps/`, under the model's name |

```sh
uv run --with playwright --with pillow scripts/test-agent-cujs.py --no-build -k R1
uv run --with playwright scripts/test-generated-apps.py --no-build
```

What was measured with them is in [the experiments](experiments/).

## Installing

`scripts/install-world.sh` installs the system that `make-world.sh`
built into `out/` as a service of the machine, which systemd starts at
boot and runs as the user `wireos`
([design decision 29](design-decisions.md#29-an-installation-is-files-under-optwireos-and-commands-that-register-them)).
It needs a Linux with systemd, cgroup v2, bubblewrap, and unprivileged
user namespaces, as the server does in development. The first time,
it makes the user `wireos` with `useradd`, a system user with no home
and no login shell, as a distribution's package makes the user of its
service; an administrator who keeps accounts in a directory service or
under configuration management makes it first, and the script uses it.
`uninstall-world.sh` leaves the user, as a package does: files it owns
may outlive the installation, and `sudo userdel wireos` removes it.

```sh
./scripts/make-world.sh
sudo ./scripts/install-world.sh                          # on 127.0.0.1:8080
sudo ./scripts/install-world.sh --listen 127.0.0.1:8090  # on another address
sudo ./scripts/install-world.sh --demo                   # as demo.wireos.dev runs
./scripts/install-world.sh --print                       # the commands only
```

It writes files under `/opt/wireos` only, and registers the rest with
the system's own commands:

| What | How |
|---|---|
| `/opt/wireos/versions/TIME-VERSION/bin`, `web`, `settings`, `images`, `generator` | Copied from `out/`, one directory for each installation, named for when it was installed and the version `make-world.sh` built, with `-demo` after it for one installed with `--demo`, owned by root and read-only to the service, with no set-user-ID or set-group-ID bit |
| `/opt/wireos/versions/TIME-VERSION/wireos.service` | The unit as that version was installed, with its address and mode, which going back to it puts back |
| `/opt/wireos/current` | A link to the version that runs, which the unit names |
| `/opt/wireos/etc/openrouter.toml` | The model's key, which the administrator writes ([below](#the-models-key)); made empty the first time and never written again, outside the versions, so that upgrades and rollbacks keep it; owned by root, mode 600, in a directory of mode 700, which the service cannot read: the unit loads it with `LoadCredential=` ([LLM integration](llm-integration.md#where-the-settings-are)) |
| `/opt/wireos/system/wireos.service` | The unit, [`system/wireos.service`](../system/wireos.service), with the address of `--listen`, and with `--demo` the lines that make the launcher app the home screen |
| The service | `systemctl link` on the unit, then `systemctl enable --now` |
| `/var/cache/wireos` | Not written by the installation: the unit's `CacheDirectory=`, which systemd makes when the service starts, owned by `wireos`, mode 700. The server keeps the background photo there as downloaded, so that a restart need not download it again. It is the service's data, as the journal is: `uninstall-world.sh` leaves it, and says so, and `sudo rm -rf /var/cache/wireos` removes it |

Run again, it upgrades: it copies the new version beside the others
while the service runs, moves the link `current` to it in one rename,
restarts the service, and removes the oldest versions beyond the last
3. `sudo ./scripts/install-world.sh --rollback` moves the link to the
version installed before the current one and restarts the service, as
after an upgrade that went wrong; run again, it goes back one more.
`--rollback VERSION` goes to the version kept that `VERSION` names,
the whole name of its directory or the version at its end, such as
`v0.8.0`, or `v0.8.0-demo` for one installed with `--demo`, and
`./scripts/install-world.sh --versions` lists them, each with its
address and the current one marked. Going back to a version puts back
its unit too, with the address and the mode it was installed with. A
system installed before versions were kept, with its files at the top
of `/opt/wireos`, is moved to this layout by the next upgrade. Each
version takes about 2.4 GB, most of it the apps' executables in `bin`,
of which the images of the ports are 100 MB and the generator's kit
200 MB, so 3 kept take about 7 GB. `sudo ./scripts/uninstall-world.sh`
undoes each command, `systemctl disable --now` and
`rm -rf /opt/wireos`, and leaves nothing behind but what the service
wrote, to the journal and to `/var/cache/wireos`, and the user `wireos`, which is the
administrator's: `sudo userdel wireos` removes it. A reverse proxy in front of the server is for the
administrator to configure ([Serving it over HTTPS](#serving-it-over-https)).

The service, with `systemctl`:

| Command | What it does |
|---|---|
| `sudo systemctl stop wireos` | Stops the server, every launcher service, and every app: all are in its cgroup |
| `sudo systemctl start wireos` | Starts it |
| `sudo systemctl restart wireos` | Both; every open session ends |
| `systemctl status wireos` | Whether it runs, and its cgroup: `server`, and a `launcher-N` for each session with an `app-N` for each app |
| `sudo systemctl disable --now wireos` | Stops it and keeps it from starting at boot. This removes the link of `systemctl link` too |
| `sudo systemctl enable --now /opt/wireos/system/wireos.service` | Starts it, and at boot again. After a `disable`, the unit is enabled by its path, since its name is no longer linked |

The unit confines the server, and with it every launcher service and
every app, beneath their sandboxes: no capabilities, a user namespace
of its own, a read-only file system but for its cache, a private `/dev` and `/tmp`, and a filter of system calls. Each
directive in it says why it is there, and those left out say what they
would break ([Security](security.md#the-installed-service)).

### Deploying a release

A server that runs a release, such as a public demo, builds it from a
clone of its own, never from a checkout that is worked in:

```sh
git clone https://github.com/wireos-dev/wireos ~/Code/wireos-demo
cd ~/Code/wireos-demo
./scripts/make-world.sh --release 0.9.0
sudo ./scripts/install-world.sh --demo
```

`--release 0.9.0` runs `scripts/checkout-release.sh 0.9.0`, which
fetches the tags, checks that every tag `v0.9.0` is the commit that the
`world.lock` of this repository's `v0.9.0` names, and detaches this
checkout and every one under `world/` at those commits, cloning the
ones that are missing. It changes nothing if a tag is missing or differs
from the lock, and refuses a checkout with uncommitted changes, or at
commits that no branch or tag holds, rather than drop them. Then that
release's own `make-world.sh` builds it, so the build is the one that
was released, and the web display and `install-world.sh` name it
`v0.9.0`. `--without-ports` is passed on.

A release older than the option does not know `--release` itself, so a
checkout detached at one goes back to main to build the next:

```sh
git checkout main && git pull
./scripts/make-world.sh --release 0.9.1
sudo ./scripts/install-world.sh --demo
```

### The model's key

The prompt field under an app with tools, and the home screen's field
that generates an app, need a model, which the system reaches through
OpenRouter with a key ([LLM integration](llm-integration.md)). An
installation, a demo's too, reads the key from
`/opt/wireos/etc/openrouter.toml`, which the administrator writes:

```sh
sudoedit /opt/wireos/etc/openrouter.toml     # api_key = "sk-or-v1-..."
sudo systemctl restart wireos
```

```toml
api_key = "sk-or-v1-..."
```

The first installation makes the file, empty, owned by root and mode
600, in `/opt/wireos/etc`, of mode 700; `sudoedit` keeps both. On a
machine where it is not there, make it so first:
`sudo install -m 600 /dev/null /opt/wireos/etc/openrouter.toml`. The
installation never writes it again and never copies the checkout's
`.config/openrouter.toml`: the key is chosen for the machine, such as
one with little money on it for a public demo, which every visitor can
spend. Which model is asked is chosen in the Settings app
([design decision 36](design-decisions.md#36-the-model-is-a-setting-of-the-system-and-the-file-keeps-only-the-key)).

The service reads the file when it starts, so a new key needs a
restart. Empty or not there, the service runs without a key: the
prompt fields and the field to generate apps are shown grayed out and
say "Missing OpenRouter API key", until a user gives their own in
Settings › System, and its log says `no OpenRouter API key` and why.

### Logs

The server, each launcher service, and each app write to standard
error, which is the journal. Root, and the groups `adm` and
`systemd-journal`, read it:

```sh
journalctl -u wireos        # everything, oldest first
journalctl -u wireos -f     # as it is written
journalctl -u wireos -b     # since the machine booted
```

The server says where it listens, when the background photo is ready,
and whether it came from the cache or was downloaded, such as
`Prepared /images/fuji.jpg from the cache,
/var/cache/wireos/sha256-4d98…`, a cached file it discarded and why,
and when each launcher service starts and ends, and why, such as
`launcher 74100 ended: the display went away`, with how many displays
are connected then, such as `2 connections open`. A launcher service says
what its display can do, and each app that it starts, with how it is
sandboxed, and stops, with why and its peak memory and tasks, such as
`app Calculator (process 74142) started in bubblewrap, with limits` and
`app Calculator (process 74142) stopped: its app was closed; peak
memory 14872 KiB, peak tasks 8`. What bubblewrap and an app print, such as an error that
keeps it from starting, comes with the process ID of its writer.
Everything is logged at the `info` priority, so `-p err` does not
select the errors of apps.

## Serving it over HTTPS

The server speaks plain HTTP and WebSocket. To serve it on the
internet, put a reverse proxy in front of it that terminates TLS. The
proxy listens on ports 80 and 443 and forwards everything, the WebSocket
at `/ws` included, to the server on a local port. Nothing in WireOS
changes: on a page served over HTTPS, the web display connects with `wss:`
to the same host, and fetches images from it.

This also gives the page a secure context, so it gets WebGPU (see
[ViewWire's troubleshooting](https://github.com/wireos-dev/viewwire/blob/main/docs/troubleshooting.md#not-webgpu-insecure-context)),
and it means the server needs no privileged port.

With [Caddy](https://caddyserver.com/), which obtains and renews the
certificate from Let's Encrypt by itself, on Debian or Ubuntu:

1. Point a DNS name, such as `demo.example.com`, at the server, and allow
   TCP ports 80 and 443 through its firewall. Port 80 is needed for the
   certificate authority's challenge and to redirect to HTTPS.
2. Install Caddy: `sudo apt install caddy`. It runs as a systemd service.
3. Replace `/etc/caddy/Caddyfile` with:

   ```
   {
       # The admin API on a Unix socket that only the user caddy can
       # reach, not on 127.0.0.1:2019, which every process of the
       # machine can.
       admin unix//var/lib/caddy/admin.sock
   }

   demo.example.com {
       encode zstd gzip {
           # Caddy's default types, plus WebAssembly.
           match {
               header Content-Type text/*
               header Content-Type application/javascript*
               header Content-Type application/json*
               header Content-Type application/xml*
               header Content-Type image/svg+xml*
               header Content-Type application/wasm*
           }
       }
       reverse_proxy 127.0.0.1:8080
   }
   ```

   `encode` compresses responses, which makes the display's download
   about a quarter of its size. Caddy compresses only text by default,
   and not WebAssembly, the largest file, hence the list of types.
   `reverse_proxy` forwards the `Host` header unchanged, which the
   server needs: it rejects a WebSocket whose `Origin` does not match
   `Host`.

   `admin` moves Caddy's admin API off its default, `localhost:2019`,
   which takes the whole configuration from any process of the machine
   with no authentication: one that reaches the loopback, such as the
   agent, whose sandbox shares the network
   ([Security](security.md#what-is-not-protected-yet)), could replace
   the proxy in front of every user. On the socket, in the user caddy's
   home directory of mode 700, only that user and root reach it, and
   `systemctl reload caddy` uses it. On a Caddy that already runs with
   the default, load the new file once through the old address, since
   the socket does not exist yet:
   `sudo -u caddy caddy reload --config /etc/caddy/Caddyfile --address 127.0.0.1:2019`.
   Then `ss -ltn | grep 2019` shows nothing, and
   `curl http://127.0.0.1:2019/config/` fails.

4. Run the server on that local port only, so that it is reachable
   through the proxy alone. Installed as a service
   ([Installing](#installing)), it listens there already. From `out/`
   instead:

   ```sh
   setsid nohup ./scripts/start-world.sh --demo >> out/server.log 2>&1 &
   ```

   `--demo` makes the launcher app the home screen, so that visitors
   can open the apps.

5. Restart Caddy: `sudo systemctl restart caddy`, this once, since
   `reload` already looks for the admin socket, which the running Caddy
   has not made yet; `reload` works after. Its log
   (`journalctl -u caddy`) says `certificate obtained successfully` once
   the certificate is in place, and `https://demo.example.com/` then
   opens the launcher.

Domains under some top-level domains, such as `.dev` and `.app`, are on
the browsers' HSTS preload list: browsers open them only over HTTPS, so
`http://` addresses do not work in a browser even before the certificate
is obtained.

Without a proxy, the server can listen on port 80 itself, but only as
root or with the capability to bind privileged ports, which on Linux is
granted with `sudo setcap cap_net_bind_service=+ep <binary>` and lost
whenever the binary is rebuilt.
