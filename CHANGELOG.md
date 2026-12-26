# Changelog

Notable changes to the system: the server, the launcher, and the apps
that come with it. Changes to the library that apps are written with are
in [ViewWire's changelog](https://github.com/wireos-dev/viewwire/blob/main/CHANGELOG.md).

A version is a version of the whole system, the same in all four
repositories
([design decision 13](docs/design-decisions.md#13-all-repositories-carry-the-version-of-the-system)),
and follows [Semantic Versioning](https://semver.org/). Before 1.0, a
minor version may contain breaking changes. Each version opens with a
one-line summary.

## [Unreleased]

### Added

- The system channel, a second connection between an app and the
  launcher, on the app's descriptor 3, that carries JSON-RPC 2.0
  ([design decision 16](docs/design-decisions.md#16-an-app-asks-the-system-through-a-system-channel)):
  the launcher can start a process with one, parses and answers its
  requests by the permissions of the app's entry in the registry, and
  has the area `apps`, which lists the apps and opens one. Nothing uses
  it yet.
- A TypeScript package, `wireos`, in `ts/`: the app's end of the system
  channel. `scripts/check.sh` checks the TypeScript here too.
- The launcher app, in `apps/launcher`: the home screen as an app in
  TypeScript, which asks the system for the apps and to open one over
  the system channel, and follows what becomes of them. It draws the
  icons, their glass, the folder, and the particles as the launcher
  does, but not the open app, its bar, or the copy of the icon that
  grows into it, which stay with the launcher, and its particles stay
  behind an open app. `scripts/make-world.sh` builds it into
  `out/bin/launcher`, and `wireos-launcher --list-apps` names it;
  nothing starts it yet.

### Changed

- Every app is written in TypeScript, with ViewWire's library in
  TypeScript, and is one executable that holds Bun and the app
  ([design decision 14](docs/design-decisions.md#14-typescript-apps-run-on-bun-each-built-into-one-executable)):
  the calculator, and the demos with cards, controls, and a list. Each
  draws the same pixels as the Rust one, which is removed. Only the
  launcher is still written with the Rust widgets.
- The scripts that build and check the system download Bun at the
  version `tools.lock` names, and verify it by its hash.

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
- Each app starts in a sandbox made by bubblewrap: a read-only file
  system with its own program and the system's libraries, no other
  process, no network, and an empty environment. Linux now needs
  bubblewrap; `WIREOS_SANDBOX=none` starts apps without a sandbox, for
  development.
- The whole system is built from source by `scripts/make-world.sh`, at
  the commits of ViewWire and of the apps that `world.lock` names.
  `scripts/bump-world.sh` moves the lock, `scripts/check-world.sh` runs
  the checks of all four repositories, and `scripts/status-world.sh`
  shows where each stands.
- One version for all four repositories, set and tagged by
  `scripts/release-world.sh`.
- The calculator, in `builtin-apps`, and the 3D cards, the controls,
  and the list, in `demo-apps`, each a program of its own.

[Unreleased]: https://github.com/wireos-dev/wireos/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/wireos-dev/wireos/releases/tag/v0.3.0
