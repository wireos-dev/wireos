# Building and running WireOS

## The directories

| Path | Contents |
|---|---|
| `world/` | The other repositories, each an ordinary git checkout to work in: `world/viewwire`, `world/apps/builtin-apps`, `world/apps/demo-apps`. `scripts/make-world.sh` clones the ones that are missing |
| `world.lock` | The pinned commit of each of those repositories, which the system is built from |
| `out/` | All build artifacts: the built system in `out/bin` and `out/web`, the commits it was built from in `out/built.txt`, and Cargo's output for all four repositories in `out/target` |

Neither `world/` nor `out/` is part of this repository. `out/` can be
removed at any time; `world/` holds work in progress.

## Building and running

`scripts/make-world.sh` builds the whole system from source into `out/`:
the server, the launcher service, the two home apps (the orchestrator
and the launcher app), every app in the registry, and ViewWire's web
display. It needs Rust with the
`wasm32-unknown-unknown` target and the `wasm-bindgen` CLI that
ViewWire's web display requires; see
[ViewWire's README](https://github.com/wireos-dev/viewwire#readme).
On Linux, running the system and its tests also needs
[bubblewrap](https://github.com/containers/bubblewrap)
(`sudo apt install bubblewrap`), which the launcher service sandboxes
every app with, and Linux 5.11 or newer: on an older kernel the server
prints the reason and exits ([Programs](#programs)).

```sh
./scripts/make-world.sh
out/bin/wireos-server --listen 127.0.0.1:8080 --web-dir out/web
```

Then open `http://localhost:8080/`.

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

In every case the server, the launcher, and all apps are compiled with
the ViewWire in `world/viewwire`, whatever revision a repository
depends on, and the script fails if a binary was built with another.

`scripts/status-world.sh` shows the status of all four repositories, a
line for each: its branch, its commit, how many commits it is ahead or
behind, and whether it is at the commit `world.lock` pins, followed by
the modified and untracked files. With `--fetch` it fetches from
GitHub first. It changes nothing; its exit status is 1 when
`make-world.sh` without an option would stop.

`scripts/check-world.sh` runs the checks of all four repositories, each
with its `scripts/check.sh`, as the checkouts are and with that same
ViewWire. Run it before pushing a change to ViewWire, to see whether the
change breaks the launcher service, the launcher app, or any app.

Nothing is put in `out/bin` or `out/web` until everything is built, and
then each is replaced as a whole. A failed build leaves the last one
in place, nothing of an earlier build remains, and `out/built.txt`
records what the system there was built from. The script can run while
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
while the port still accepts connections. With `--force` either script
lists what it found, asks, and continues.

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
| `scripts/build.sh DIR` | Builds what the repository provides and adds it to `DIR`: an app's binary in `DIR/bin`, under its name in the launcher's registry; ViewWire's web display in `DIR/web` |
| `scripts/check.sh` | Runs all of the repository's checks |
| `scripts/clean.sh` | Removes the build and check artifacts inside the repository |
| `scripts/set-version.sh VERSION` | Sets the version of everything in the repository, without committing ([Releases](#releases)) |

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
`node_modules/wireos`, and `apps/orchestrator`, the orchestrator. They pin no ViewWire, as the apps' repositories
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
compile to one file. An app that needs more at runtime, such as one in
Node with its dependencies, will need this extended
([open question 6](open-questions.md#6-what-does-an-app-that-is-not-one-file-put-in-the-system)).

## Revisions

`world.lock` pins one commit of ViewWire and one of each repository of
apps. It is the only place where a revision of another repository is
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

All four repositories carry one version, that of the system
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
6. tags all four repositories, and pushes this one and the tags.

A release that stopped half way is rerun with the same version.
Choose the version by [Semantic Versioning](https://semver.org/);
before 1.0, a breaking change for apps bumps the minor version. Never
set a version or create a tag by hand.

## Programs

| Program | Started by | Finds what it starts |
|---|---|---|
| `wireos-server` | You | `wireos-launcher` in its own directory, or `--launcher PATH` |
| `wireos-launcher`, the launcher service | The server, once for each connection | The home app and the apps in its own directory, or in `WIREOS_APPS_DIR` |
| `orchestrator`, the home app by default | The launcher service, at startup, and again if it exits | |
| `launcher`, the launcher app | The same, in place of the orchestrator, with `WIREOS_HOME=launcher` | |
| An app, such as `calculator` | The launcher service, when the launcher app requests it because the user tapped its icon | |

The server prints what the launcher services and the apps write to their
standard error, such as why an app was stopped. If the screen says that
the home screen cannot be started, the reason is there.

On Linux the launcher service starts each app in a sandbox, with `bwrap`
([Processes and sandboxes](multiprocess-sandbox.md#the-sandbox)). If an
app does not open, check the server's output:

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
development only: the apps then run with the server's privileges.

`WIREOS_HOME`, in the server's environment too, names the home app that
each launcher service starts
([design decision 17](design-decisions.md#17-the-home-app-is-replaceable-and-the-orchestrator-is-the-default)):

| `WIREOS_HOME` | The home screen |
|---|---|
| `orchestrator`, or not set | The orchestrator: cards of fake data. It opens no app |
| `launcher` | The launcher app: the grid of icons, which opens the calculator and the demo apps |

```sh
WIREOS_HOME=launcher out/bin/wireos-server --listen 127.0.0.1:8080 --web-dir out/web
```

The server passes its environment to the launcher services it starts,
and a launcher service reads the variable once, at startup. With any
other value the service prints `WIREOS_HOME must be orchestrator or
launcher` and exits, so no connection is served. The apps do not
receive the variable: the environment in a sandbox is empty.
`scripts/screenshots.py` and `scripts/record.py` set it themselves, for
each scene and each clip.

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

4. Run the server on that local port only, so that it is reachable
   through the proxy alone:

   ```sh
   out/bin/wireos-server --listen 127.0.0.1:8080 --web-dir out/web
   ```

5. Reload Caddy: `sudo systemctl reload caddy`. Its log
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
