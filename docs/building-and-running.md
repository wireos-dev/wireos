# Building and running WireOS

## The directories

| Path | Contents |
|---|---|
| `world/` | The other repositories, each an ordinary git checkout to work in: `world/viewwire`, `world/apps/builtin-apps`, `world/apps/demo-apps`. `scripts/make-world.sh` clones the ones that are missing |
| `world.lock` | The commit of each of those repositories that the system is built from |
| `out/` | Everything generated: the built system in `out/bin` and `out/web`, what it was built from in `out/built.txt`, and Cargo's output for all four repositories in `out/target` |

Neither `world/` nor `out/` is part of this repository. `out/` can be
removed at any time; `world/` holds work.

## Building and running

`scripts/make-world.sh` builds the whole system from source into `out/`:
the server, the launcher service, the launcher app, every app in the
registry, and ViewWire's web display. It needs Rust with the `wasm32-unknown-unknown`
target and the `wasm-bindgen` CLI that ViewWire's web display asks for;
see [ViewWire's README](https://github.com/wireos-dev/viewwire#readme).
On Linux, running the system and its tests also needs
[bubblewrap](https://github.com/containers/bubblewrap)
(`sudo apt install bubblewrap`), which the launcher service starts every
app in, and Linux 5.11 or newer: on an older kernel
the server prints why and exits
([Programs](#programs)).

```sh
./scripts/make-world.sh
out/bin/wireos-server --listen 127.0.0.1:8080 --web-dir out/web
```

Then open `http://localhost:8080/`.

The script first prints the commit each repository is at. What it builds
depends on how it is called:

- **Without an option**, it builds what `world.lock` names, and so
  requires every checkout under `world/` to be at the lock's commit with
  no changes that are not committed. Otherwise it stops and says what
  differs. One case it settles by itself: a checkout that is only behind
  the lock is fast-forwarded.
- **`--local`** builds the checkouts as they are, with their changes. A
  commit with such changes is printed as `1a2b3c4+dirty`.
- **`--force`** puts every checkout at the lock's commit and then builds.
  It lists what differs and asks before it changes anything. Changes
  that are not committed are lost; commits stay on their branch, which
  the checkout leaves (`git switch main` returns to it); files git does
  not track stay.

In every case the server, the launcher, and all apps are compiled with
the ViewWire in `world/viewwire`, whatever revision a repository asks
for, and the script fails if a program was built with another.

`scripts/status-world.sh` shows where all four repositories stand, a
line for each: its branch, its commit, how many commits are still to
push or behind, and whether it is at what `world.lock` names, followed
by the files that are changed or not tracked. With `--fetch` it asks
GitHub first. It changes nothing; its exit status is 1 when
`make-world.sh` without an option would stop.

`scripts/check-world.sh` runs the checks of all four repositories, each
with its `scripts/check.sh`, as the checkouts are and with that same
ViewWire. Run it before pushing a change to ViewWire, to see what the
change does to the launcher service, the launcher app, and every app.

Nothing is put in `out/bin` or `out/web` until everything is built, and
then both are replaced as wholes. A build that fails leaves the last one
in place, nothing of an earlier build stays, and `out/built.txt` says
what the system there was built from. The script can run while a server
started from `out/` is running: connections made afterwards get the new
launcher service and apps. Restart the server to get the new server
itself.

To stop a server, send it the usual signal: Ctrl-C where it runs in the
foreground, or `kill` with its process ID. Its launcher services end
when their connection to it closes, and each one's launcher app and apps
with it, so nothing is left running.

`scripts/make-clean.sh` removes `out/` and what each checkout generated
in itself; the next build starts from nothing. `scripts/make-distclean.sh` removes `world/` as well, and stops
if a checkout there holds something that is nowhere else: changes that
are not committed, files git does not track, stashes, or commits that
are not pushed. Both scripts also stop if a program from `out/` is
running: a server started there would go on running, but without the
files it serves and the programs it starts, so that pages, new
connections, and newly opened apps fail while the port still answers.
With `--force` either script lists what it found, asks, and goes on.

## Tools

Apps written in TypeScript are built with [Bun](https://bun.sh)
([design decision 14](design-decisions.md#14-typescript-apps-run-on-bun-each-built-into-one-executable)).
`tools.lock` names its version and the SHA-256 of its archive for each
kind of machine. `scripts/make-world.sh` and `scripts/check-world.sh`
download that version into `out/tools`, once, refuse an archive with
another hash, and put it first on `PATH` for the scripts they call. So a
repository's own scripts call `bun` and need not know where it is from.
The packages Bun installs are kept in `out/tools/cache`.

## What every repository provides

The scripts here do not know how another repository is built or checked:
which language it is in, or which tools it needs. They call four
scripts that every repository under `world/` has:

| Script | What it does |
|---|---|
| `scripts/build.sh DIR` | Builds what the repository provides and adds it to `DIR`: an app's program in `DIR/bin`, under the name the launcher's registry has for it; ViewWire's web display in `DIR/web` |
| `scripts/check.sh` | Runs all of the repository's checks |
| `scripts/clean.sh` | Removes what building and checking generated inside the repository |
| `scripts/set-version.sh VERSION` | Sets the version of everything in the repository, without committing ([Releases](#releases)) |

When `VIEWWIRE_BUILD_ID` is set, ViewWire's `build.sh` gives the web
display that version to show; `make-world.sh` sets it to the version of
the system, from this repository's tag and the commits since it.

When the environment variable `VIEWWIRE_DIR` is set, `build.sh` and
`check.sh` use the ViewWire in that directory, not the one the
repository would get for itself. How is the repository's business: the
ones in Rust tell Cargo to replace the dependency
(`scripts/viewwire.sh`). This repository's own `scripts/check.sh`
follows the same rule.

This repository has packages in TypeScript too: `ts/`, the library an
app talks to the system with, and `apps/launcher`, the launcher app,
which uses that library through a link as well, `node_modules/wireos`.
They pin no ViewWire, as the apps' repositories do not, and reach its
library through a link, `node_modules/viewwire`, that
`scripts/typescript.sh` makes. So
`scripts/check.sh` here checks them with the ViewWire in `VIEWWIRE_DIR`,
or else with the one in `world/viewwire`, which has to be there, and
downloads Bun as the [tools](#tools) say.

The launcher app, `apps/launcher`, is the home screen as an app in
TypeScript
([design decision 15](design-decisions.md#15-the-launcher-is-a-service-and-an-app)).
`make-world.sh` builds it itself, as an app's `scripts/build.sh` builds
an app, into `out/bin/launcher`, since this repository has no
`scripts/build.sh`. The launcher service starts it, as it starts. It
needs [the system channel](system-channel.md) as its descriptor 3, so it
cannot be run by hand as another app can.

What a program in `DIR/bin` is has only been settled for apps that
compile to one file. An app that needs more at run time, such as one in
Node with its packages, will need this extended
([open question 6](open-questions.md#6-what-does-an-app-that-is-not-one-file-put-in-the-system)).

## Revisions

`world.lock` names one commit of ViewWire and one of each repository of
apps. It is the only place where a revision of another repository is
chosen:

- The apps' repositories follow ViewWire's main branch and pin nothing.
  When the system is built, every app is compiled with `world/viewwire`.
- This repository's `Cargo.toml` repeats the lock's revision of ViewWire,
  so that `cargo build` and `scripts/check.sh` work here without the
  script; a test fails if the two differ.

After pushing a change to ViewWire or to an app, run
`scripts/bump-world.sh` here. It moves the lock to the newest commit of
each repository's main branch on GitHub, updates `Cargo.toml` and
`Cargo.lock` for ViewWire, runs `scripts/check.sh`, and commits. It
pushes nothing. To move one repository only, or to an older commit, edit
`world.lock` by hand.

The usual round is therefore: change and try with `--local`; commit and
push in the checkouts under `world/`; run `scripts/bump-world.sh`; push
this repository. `scripts/make-world.sh` without an option then builds
what was pushed.

## Releases

All four repositories carry one version, that of the system
([design decision 13](design-decisions.md#13-all-repositories-carry-the-version-of-the-system)).
The tag `v0.3.0` in this repository is a commit whose `world.lock` names
the commits tagged `v0.3.0` in the others.

```sh
scripts/release-world.sh 0.3.0
```

Before it, every repository must be on its main branch, with everything
committed and pushed, and a repository with a `CHANGELOG.md`, which
this one and ViewWire have, must describe the version there. The script
then:

1. sets the version in each repository under `world/`, with its
   `scripts/set-version.sh`, and commits that as `Release 0.3.0`;
2. runs `scripts/check-world.sh`, and builds the system;
3. asks, unless called with `--yes`, and pushes those repositories;
4. runs `scripts/bump-world.sh`, so that the lock names those commits,
   and stops if it names any other;
5. sets the version here and commits it;
6. tags all four repositories, and pushes this one and the tags.

A release that stopped half way is run again with the same version.
Choose the version as [Semantic Versioning](https://semver.org/) says;
before 1.0, a change that breaks apps raises the second number. Never
set a version or make a tag by hand.

## Programs

| Program | Started by | Finds what it starts |
|---|---|---|
| `wireos-server` | You | `wireos-launcher` in its own directory, or `--launcher PATH` |
| `wireos-launcher`, the launcher service | The server, once for each connection | The launcher app and the apps in its own directory, or in `WIREOS_APPS_DIR` |
| `launcher`, the launcher app | The launcher service, as it starts, and again if it ends | |
| An app, such as `calculator` | The launcher service, when the launcher app asks for it because the user tapped its icon | |

The server prints what the launcher services and the apps write to their
standard error, such as why an app was stopped. If the screen says that
the home screen cannot be started, the reason is there.

On Linux the launcher service starts each app in a sandbox, with `bwrap`
([Processes and sandboxes](multiprocess-sandbox.md#the-sandbox)). If an
app does not open, look at what the server printed:

- `bwrap was not found`: install bubblewrap.
- `bwrap: setting up uid map: Permission denied`, or the like: the
  kernel does not let this user make user namespaces. Ubuntu 24.04 and
  later forbid it unless
  `sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0` is
  set, and so does a container that was not given the right.

The server does not start on a kernel older than Linux 5.11, which is
needed to start a program without the descriptors it must not get
([Security](security.md#what-is-in-place)). It prints one message and
exits with status 1, before it listens:

```
wireos-server: this kernel cannot start a program with only its own descriptors: its close_range does not know CLOSE_RANGE_CLOEXEC. Linux 5.11 or newer is needed; this is Linux 5.10.0-8-amd64.
```

Before Linux 5.9 it says instead that the kernel has no `close_range`
system call. The launcher service, started by something other than the
server, checks the same and exits with the same message under its own
name.

`WIREOS_SANDBOX=none`, in the server's environment, starts apps without
a sandbox. It is the default on other systems, such as macOS, and is for
development only: the apps can then reach everything the server can.

## Serving it over HTTPS

The server speaks plain HTTP and WebSocket. To serve it on the
internet, put a reverse proxy in front of it that terminates TLS. The
proxy listens on ports 80 and 443 and forwards everything, the WebSocket
at `/ws` included, to the server on a local port. Nothing in WireOS
changes: on a page served over HTTPS, the web display connects with `wss:`
to the same host, and downloads images from it.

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
   `reverse_proxy` passes the `Host` header on unchanged, which the
   server needs: it refuses a WebSocket whose page's origin is not the
   host it was sent to.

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
