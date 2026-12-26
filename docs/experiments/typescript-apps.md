# Experiment: apps and widgets in TypeScript

**Done:** 2026-12-26\
**For:** [design decision 11](../design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript),
which decided that widgets and apps are written in TypeScript before
any benchmark, and
[design decision 14](../design-decisions.md#14-typescript-apps-run-on-bun-each-built-into-one-executable),
which this experiment led to.

## Conclusion

- **TypeScript is fast enough**, and decision 11 stands. A message costs
  about 0.2 ms on a screen of 1,000 widgets.
- **Memory is the cost**: megabytes for each process, where a Rust app
  takes less than one.
- **Bun uses less than half of Node's memory** and starts faster.
- **For now, apps run on Bun, each built into a single executable.**
  Bun's ahead-of-time compiler, `--aot`, halves the memory again and
  starts in 15 ms, but Bun calls it experimental. Apps move to it once
  it is mature.

## What was built

A library of about 2,300 lines in TypeScript, in the design of the Rust
widgets: a session over a byte stream, layers gathered into
transactions, `Stack`, `Column`, `Row`, `Label`, and `Button`, one
layout pass, and views with `update` and `view`, reconciled so that
only the diff is sent. Its one runtime dependency is
`@bufbuild/protobuf`, with code generated from ViewWire's `.proto`
file.

Two apps: a counter, and a stress app whose state changes with every
pointer movement. The stress app was also written in Rust with
`viewwire-sdk`.

The library has no animations, gestures, hover, commands, grids, or
scroll views. It was a throwaway prototype for benchmarking, and its
code is not in this repository.

## Conditions

| | |
|---|---|
| Machine | AMD EPYC 7B13, 4 logical CPUs, 7.8 GiB, Debian 13 |
| Node | 26.15.1 |
| Bun | 1.5.0 |
| TypeScript | 7.1.2 |
| `@bufbuild/protobuf` | 2.17.0 |

Each app ran as a process with one Unix domain socket as its standard
input, as the launcher starts apps
([Processes and sandboxes](../multiprocess-sandbox.md#the-stream)). A
driver stood in for the launcher: the real launcher's registry is
compiled in, so it did not start these apps.

## Results

### Memory of an idle process

Megabytes (MiB) for each process after its first transaction, with 100
of them running. PSS counts a page shared by several processes once,
so this is about the marginal cost of one more process.

| Variant | PSS | PSS with an AI provider's SDK loaded |
|---|---|---|
| Node, from source | 36.9 | 47.6 |
| Node, single executable | 17.0 | 24.1 |
| Bun, from source | 10.6 | 19.1 |
| **Bun, single executable** | **7.8** | **13.7** |
| Bun, single executable, `--aot` | 4.0 | 4.6 |
| Rust (the calculator, a debug build) | 0.6 | |

A single process takes more, since it shares nothing: 28.9 MiB for a Bun
single executable, 44.3 MiB for Node's, 1.6 MiB for the Rust app.
Memory was measured outside the sandbox only. The SDK was imported and
never called.

### Time to start

Milliseconds from starting the process to its first transaction, in the
launcher's sandbox; the median of 40 runs.

| Variant | Median | p95 | With the SDK loaded |
|---|---|---|---|
| Node, from source | 147 | 152 | 272 |
| Node, single executable | 55 | 59 | 75 |
| Bun, from source | 56 | 71 | 116 |
| **Bun, single executable** | **37** | **38** | **77** |
| Bun, single executable, `--aot` | 15 | 18 | 17 |
| Rust (the calculator, a debug build) | 7 | 8 | |

The sandbox adds about 5 ms to each.

### Time to handle a message

Milliseconds for one pointer movement: `update`, `view`, reconciliation,
layout, and a transaction of 53 bytes. Measured inside the app over
2,000 messages, excluding the first 200 as warm-up.

| Variant | 1,003 widgets: median | p99 | 50,003 widgets: median |
|---|---|---|---|
| Node, single executable | 0.17 | 0.36 | 11.6 |
| **Bun, single executable** | **0.16** | **0.77** | **13.5** |
| Bun, single executable, `--aot` | 0.19 | 0.62 | 18.6 |
| Rust, release build | 0.28 | 0.35 | 32.4 |

- **This does not show that TypeScript is faster than Rust.** The
  transactions are the same size, but the Rust widgets do more than
  this library does. It shows that TypeScript is not the bottleneck.
- **A JIT compiler needs warm-up.** The first 50 messages take
  two to three times as long, and single ones 2 to 3 ms. With `--aot`,
  and in Rust, they do not.
- **A long list is too slow in either language**: a whole view of
  50,000 widgets is built and diffed for a change of one. Lists need
  virtualization, rows built as they scroll into view, which ViewWire
  plans.

### The socket as standard input

Both runtimes can read and write the socket, each in its own way, so
the library has a small file for each:

| | Node | Bun |
|---|---|---|
| `node:net`, `new Socket({fd: 0})` | Works | Fails, with `ERR_SOCKET_CLOSED` |
| `Bun.connect({fd: 0})` | | Works |

On Bun a write may be partial, and the rest must wait for the socket to
drain. Whether `fd` is a documented option of
`Bun.connect` was not checked.

### One executable, and the sandbox

| Executable of the counter | Size |
|---|---|
| Node, single executable | 154 MB |
| **Bun, `--compile`** | **161 MB** |
| Bun, `--compile --aot` | 79 MB |
| Bun, `--compile --aot --trim` | 56 MB |

- Every executable ran in the launcher's sandbox unmodified: read-only,
  with no `/tmp`, no network, and no environment. None needed a
  writable directory.
- Both toolchains install from a lock file with hashes, with install
  scripts disabled, and rebuild offline. Bun's builds are
  reproducible, byte for byte.
- `npm audit` and `bun audit` check the packages for known
  vulnerabilities.
- The library and its one dependency add 93 KB to a bundle, 28 KB
  compressed.

### Types and TSX

- A message of the wrong type in a view written with function calls
  does not compile.
- **In TSX it compiles**: `<Button onTap={...}>` loses the type of the
  app's messages, unless written `<Button<Msg> ...>`.
- **A `switch` that misses a message compiles**, unless its `default`
  passes the message to a function that takes `never`, or `update`
  returns the new state.

So TSX is a way to write views that loses some type checking, and the
library should make the type-checked way the easy one.

### Tests against the display

ViewWire's `Scene` compiles to WebAssembly (237 KB) and loads in both
runtimes. The tests apply the counter's transactions to it, tap with
its own hit test, and read the text it draws, as the Rust widgets'
tests do.

## Not done

- Starting the apps from the real launcher.
- Memory inside the sandbox.
- The same app in Rust for memory and for startup time; only the
  time for a message compares like with like.
- Calling the AI provider's SDK, which `--aot` warns about
  (`node:worker_threads`).
- Having a language model write an app from the library's documents.
