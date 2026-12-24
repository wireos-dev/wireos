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
- [ ] Apps in languages other than Rust. Python is the likely first one;
  TypeScript on Node is the likely long-term choice, for its tools and its
  fit with AI applications, but Node is not wanted in the system yet. New
  apps should mostly be written in such languages, and only the core of
  WireOS in Rust. This needs ViewWire's app library in those languages
  first. (P1)
- [ ] Add and remove apps while the system runs, instead of a registry
  compiled into the launcher. (P2)
- [x] Build every app from source at the revision its registry entry
  names. (P2)
- [ ] Let apps talk to each other with MCP. (P2)

## Isolation

- [ ] Log in users. (P1)
- [ ] Run each app in a container, from an image of its own. (P2)
- [ ] Decide which Linux user each process runs as
  ([open question 2](docs/open-questions.md#2-which-linux-user-does-each-process-run-as)). (P2)

## Quality

- [x] CI: build the whole system and test the launcher and the apps. (P1)
- [ ] CI: compare screenshots of the whole system
  (`scripts/screenshots.py`). This repository holds the main CI;
  ViewWire keeps only the checks of its own library. (P1)
