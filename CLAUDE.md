# WireOS

WireOS runs apps in the cloud, each in a process of its own, and shows
them on the user's device through
[ViewWire](https://github.com/wireos-dev/viewwire). See
[docs/philosophy.md](docs/philosophy.md) for the principles and
[docs/multiprocess-sandbox.md](docs/multiprocess-sandbox.md) for the
processes; read both before making design decisions. Questions that are
raised but not yet decided go in
[docs/open-questions.md](docs/open-questions.md). List every document in
[docs/overview.md](docs/overview.md). Planned work is tracked in
[TODO.md](TODO.md), by section, each item marked `[ ]` or `[x]` and ending
with its priority, `(P1)`, `(P2)`, or `(P3)`.

## Repositories

All are in the `wireos-dev` organization, public, under the MIT license.
Their names carry no `viewwire-` or `wireos-` prefix.

| Repository | Contents |
|---|---|
| `viewwire` | The library: protocol, display, web display, and `viewwire-sdk`, the library apps are written with |
| `wireos` | This one: the server, the launcher, the documents about the whole system, and the main CI. Security features and AI features of the system belong here |
| `builtin-apps` | Apps that come with the system: the calculator |
| `demo-apps` | Apps that show what ViewWire can do: 3D cards, controls, list |

A repository may hold several apps. Only a large app needs one of its own.

## Decisions not recorded elsewhere

- Documents about the launcher, the whole system, or its environment live
  here, and link to ViewWire's documents for detail. Documents about the
  library live in `viewwire`.
- The demo server lives here, not in `viewwire`. The README stays short
  for now: a link to the demo.
- The launcher stands between the display and every app. Do not let a
  display connect to an app directly.
- One process per user for the launcher, one per user and app for apps.
  No process uses more than one thread for now, for safety.
- The registry of apps is compiled into the launcher for now. An entry
  records a repository and a revision.
- The core is Rust. Apps are meant to be written in other languages
  later, Python first. Do not add Node to the system yet.
- CI for the whole system is here. `viewwire` keeps the CI of its own
  library.

## Language

All documentation and all code comments must be written in English. This
applies regardless of the language used in the conversation. It also covers
commit messages, identifiers, and log and error messages.

Use ViewWire's
[terms](https://github.com/wireos-dev/viewwire/blob/main/docs/philosophy.md#terms):
**app** and **display** for the two roles, **server** only for a machine
or a program that runs apps, **screen** for the hardware, and **scene
graph** for the tree of layers. Do not call the display a viewer or a
client, or an app a backend.

## Commits

Keep each commit small, self-contained, and easy to read: most should
change 100 to 300 lines, and only exceptional ones 500 to 1000. Split
changes along sensible lines. New code needs tests.
