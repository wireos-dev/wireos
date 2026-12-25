# WireOS Design Decisions

This document records decisions that have been made, with their rationale.
Questions not decided yet are in [open-questions.md](open-questions.md).

Each decision is numbered and dated with the day it was made.

## 1. Four repositories, and a repository may hold several apps

**Decided:** 2026-12-25

- `viewwire` is the library: the protocol, the display, the web display,
  and `viewwire-sdk`, which apps are written with.
- `wireos` is the system: the server, the launcher, the documents about
  the whole system, and the main CI. Security and AI features of the
  system go here.
- `builtin-apps` holds the apps that come with the system, first the
  calculator. `demo-apps` holds the apps that show what ViewWire can do:
  3D cards, controls, and list.
- All are public, under the MIT license, in the `wireos-dev` organization,
  so their names need no prefix.

**Rationale.** A library and a system change for different reasons and
have different readers. A repository per app would be many small
repositories today; only a large app, developed by its own people, needs
one.

## 2. The launcher stands between the display and every app

**Decided:** 2026-12-25

A display connects to the system, never to an app. Each app sends its
scene graph to the launcher, which places it in its own.

**Rationale.** Only something that sees every app's UI can check it and
put several apps on one screen. AI applications are expected to merge the
UIs of several apps into one, which a display connected to each app
separately could not do without application logic on the device. It also
keeps authentication in one place.

## 3. One process per user, and one per user and app

**Decided:** 2026-12-25

- A launcher process serves one user. It is a child of the server.
- An app process serves one user. It is a child of that user's launcher,
  so two users running the same app run two processes with different
  parents.
- No process serves several users with threads. Threads share memory, so
  a bug while serving one user could expose another.
- Threads within one user's process, for example to do blocking network
  or IPC I/O, are allowed; so is an event loop on one thread. Which to use
  is not decided
  ([open question 5](open-questions.md#5-how-does-a-process-wait-for-its-children-and-its-display)).
- Without login, each connection counts as a different user.

Details are in [Processes and sandboxes](multiprocess-sandbox.md).

## 4. Processes speak the ViewWire protocol over a socket pair

**Decided:** 2026-12-25

A parent is the display of its children: the server of a launcher, a
launcher of its apps. Messages travel over a Unix domain socket with a
length before each. The parent makes a connected pair and starts the child
with one end as its standard input.

**Rationale and alternatives** are in
[Processes and sandboxes](multiprocess-sandbox.md#the-stream).

## 5. The registry of apps is compiled into the launcher

**Decided:** 2026-12-25

For now the launcher's list of apps is part of its code. An entry
records the app's repository, since the long-term goal is to build the
whole system from source. The revision to build was part of the entry at
first and is now in `world.lock`
([decision 8](#8-one-file-names-the-revision-of-every-other-repository)).
Adding and removing apps while the system runs is planned (P2).

## 6. Apps in other languages, Python first

**Decided:** 2026-12-25

Only the core of WireOS is to stay in Rust. New apps should mostly be
written in languages with the libraries AI applications use. Python is the
likely first one, because Node is not wanted in the system yet; TypeScript
on Node is the likely long-term choice, for its tools, including the
OpenClaw family. Running OpenClaw as an app in a container is a P1 goal.

## 7. Containers are the preferred isolation

**Decided:** 2026-12-25

Every process runs as the same Linux user today. The long-term preference
is a container per app, each from an image of its own, which also keeps
apps from fighting over versions of shared libraries. It costs disk
space, which is plentiful, and memory, since apps in different images
cannot share a library's pages; runtimes such as Node make that worse.
This is an accepted trade-off. How to do it is
[open question 3](open-questions.md#3-how-are-apps-put-in-containers).

## 8. One file names the revision of every other repository

**Decided:** 2026-12-25

The four repositories depend on each other as a graph, not a tree: the
apps and WireOS use ViewWire, and WireOS uses the apps. At first each
edge was pinned where it starts: ViewWire's revision in three
`Cargo.toml` files and the apps' revisions in the launcher's registry.
Moving to a newer ViewWire then took a commit and a push in three
repositories, in order.

Now `world.lock` in this repository names one commit of ViewWire and one
of each repository of apps, and nothing else chooses a revision. The
apps' repositories follow ViewWire's main branch; when the system is
built, every app is compiled with the lock's ViewWire. Moving forward is
one commit here, made by `scripts/bump-world.sh`
([Building and running WireOS](building-and-running.md#revisions)).

- **Not git submodules.** They can say that WireOS contains the other
  three, but not that the apps depend on ViewWire, so the apps would
  still pin it themselves and the two could disagree. They also do not
  fit apps that will come as container images.
- **Not one repository**, which would need no pins at all and is the
  simplest while one person develops everything and the protocol still
  changes. The reasons for separate repositories
  ([decision 1](#1-four-repositories-and-a-repository-may-hold-several-apps))
  still hold.
- **Not always the newest commits**, without a lock: what a running
  system was built from could not be told, and a push to another
  repository could break this one's CI with no commit here to point at.

**Consequence:** the apps that come with the system cannot each use a
different ViewWire. While the protocol may still change incompatibly
they have to agree anyway. An app that is not built from this lock, such
as one in a container image, brings its own SDK and has to agree with
the launcher on the protocol only.

## 9. The other repositories are checked out inside this one, once

**Decided:** 2026-12-25

Building from `world.lock` first used clones that the build script kept
for itself, next to the checkouts that changes are made in, with an
option to build from those instead. Two copies of each repository, and
the question of which one a build had used, were more than the task
needs.

Now there is one checkout of each repository, under `world/`, and it is
both: the place to work in and what is built. The build script requires
it to be what the lock names, or is told to build it as it is
(`--local`), or to make it what the lock names (`--force`, which asks
first). Everything generated, Cargo's output for all four repositories
included, is in `out/`, so that removing `out/` loses nothing and
`world/` holds nothing that can be regenerated
([Building and running WireOS](building-and-running.md)).

- The script never changes a checkout unasked, except to fast-forward
  one that is clean and only behind the lock.
- `world/` and `out/` are not part of this repository. Cargo is told
  that `world/` is not part of this workspace, since it would otherwise
  take ViewWire's crates there for members of it.

## 10. Every repository is built and checked through three scripts

**Decided:** 2026-12-25

The script that builds the system used to build each app with Cargo
itself: it named the package, replaced ViewWire through Cargo's
configuration, restored `Cargo.lock`, and took the program from Cargo's
output directory. None of that holds for an app in another language,
and apps in other languages are planned
([decision 6](#6-apps-in-other-languages-python-first)).

Now every repository has `scripts/build.sh DIR`, `scripts/check.sh`, and
`scripts/clean.sh`, and the scripts here call only those
([Building and running WireOS](building-and-running.md#what-every-repository-provides)).
The one thing passed down is `VIEWWIRE_DIR`, the ViewWire to build and
check with; what a repository does with it is its own business.

- **Cost:** the few lines that make Cargo use `VIEWWIRE_DIR` are
  repeated in each repository in Rust, as `scripts/viewwire.sh`.
- **Not decided:** what an app that is not one file puts in the system
  ([open question 6](open-questions.md#6-what-does-an-app-that-is-not-one-file-put-in-the-system)).
