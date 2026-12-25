# TODO

Planned work, grouped by area. `[x]` marks a done item, `[ ]` an open one.
Priorities: `(P1)` next, `(P2)` later, `(P3)` only if time allows.

## Processes

- [x] Move the launcher and the demo server here from the ViewWire
  repository, with their history. (P1)
- [x] Run each app as a child process of the launcher, speaking the
  ViewWire protocol over a Unix domain socket
  ([Processes and sandboxes](docs/multiprocess-sandbox.md)). (P1)
- [x] Run one launcher process per user, started by the server. (P1)
- [x] Validate what an app sends before it reaches the display. (P1)
- [ ] Limit each app's share of the display's layers, and what a user
  and an app may cost in processes, memory, and messages. (P1)
- [ ] Wake the launcher when an app's message arrives, instead of
  looking for messages every 8 ms
  ([open question 5](docs/open-questions.md#5-how-does-a-process-wait-for-its-children-and-its-display)). (P2)
- [ ] Let an app run by hand, outside the launcher, for development. (P2)
- [ ] Measure how long an app takes to open and to close, and watch it
  over time; show a placeholder if opening is slow. (P2)
- [ ] A server daemon of its own, apart from the launcher, that users'
  displays connect to. (P2)
- [ ] Let one user connect several displays to the same launcher process,
  once users can log in. (P2)

## Apps

- [ ] Run OpenClaw as an app in a container. (P1)
- [ ] Apps in TypeScript, on ViewWire's widgets written again in
  TypeScript; only the core of WireOS stays in Rust
  ([design decision 11](docs/design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript)).
  The experiments under [TypeScript apps](#typescript-apps) come
  first. (P1)
- [ ] Add and remove apps while the system runs, instead of a registry
  compiled into the launcher. (P2)
- [x] Build every app from source at a locked revision of its
  repository. (P2)
- [ ] Let apps talk to each other with MCP. (P2)

## Launcher

- [ ] Grow an app out of its rounded icon with clipping, instead of over
  a copy of the icon. (P2)
- [ ] Decide what the home screen is written in once the Rust widgets go
  ([open question 8](docs/open-questions.md#8-what-is-the-launchers-home-screen-written-in)). (P2)

## TypeScript apps

Experiments to do before
[design decision 11](docs/design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript)
is acted on. Each is done on Node and on Bun
([open question 7](docs/open-questions.md#7-which-javascript-runtime-do-apps-run-on)),
and compared with the same app in Rust.

- [ ] A first app: the session, `Stack`, `Label`, `Button`, and a
  counter in TypeScript, started by the launcher as it is. Shows whether
  the runtime can read and write the socket it is given as standard
  input. (P1)
- [ ] Memory of that app's process when idle, for 1, 10, and 100 of
  them, counting shared pages once (PSS), and after an AI provider's
  SDK is loaded. (P1)
- [ ] Time from starting the process to its first transaction, as
  source, and built into one file. (P1)
- [ ] Time to handle one message, with `update`, `view`, reconciling,
  and layout, on a screen of about 1,000 widgets and on a long list,
  while a pointer is dragged. (P1)
- [ ] Generate the protocol's types from the `.proto` files, and count
  the packages and the bytes that it adds. (P1)
- [ ] Test the TypeScript widgets against the display's scene, with
  `viewwire-display` compiled to WebAssembly. (P1)
- [ ] Build the app into one program in `bin` from `scripts/build.sh`,
  from a lock file with hashes, without install scripts and without the
  network; add an audit of the packages to `scripts/check.sh`. (P1)
- [ ] Write the calculator's views in TSX with a JSX factory of the
  library's own, and see whether a missing case of a message fails to
  compile. Have a language model write a small app against the library
  from its documents alone. (P2)

## Isolation

- [ ] Log in users. (P1)
- [x] Step 1: start each app in namespaces of its own, with bubblewrap:
  no files but its own program and the system's libraries, no other
  process, no network
  ([design decision 12](docs/design-decisions.md#12-each-apps-process-starts-in-a-sandbox-made-by-bubblewrap)). (P1)
- [ ] Step 2: limit the memory, the processes, and the processor time
  of each app and each user, with cgroups
  ([Security](docs/security.md#the-sandbox-step-by-step)). (P1)
- [ ] Step 3: run each app from an image of its own, built from
  source. (P2)
- [ ] Step 4: let an app reach the hosts its entry in the registry
  names, and no others, and give it storage for each user. (P2)
- [ ] Step 5: filter the system calls an app may make, with seccomp. (P2)
- [ ] Decide which Linux user each process runs as
  ([open question 2](docs/open-questions.md#2-which-linux-user-does-each-process-run-as)). (P2)

## Quality

- [x] CI: build the whole system and test the launcher and the apps. (P1)
- [ ] CI: compare screenshots of the whole system
  (`scripts/screenshots.py`). This repository holds the main CI;
  ViewWire keeps only the checks of its own library. (P1)
