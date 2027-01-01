# AI-generated apps

The user types what app they want in the field at the bottom of the home
screen, such as "a pomodoro timer with start/pause", and a model writes
it in TypeScript, builds it, tries it, and puts it on the home screen,
where it opens like any other app. The app is gone when the session
ends. [Design decision 35](design-decisions.md#35-a-model-writes-an-app-from-a-description-which-is-built-offline-and-runs-as-an-untrusted-app-without-a-jit)
records what was decided; this document is the design, and its
[security section](#security) is mostly proposals that are not decided
yet. [LLM integration](llm-integration.md) has the agent and the key,
which this builds on.

## What the user sees

- **The field.** On the home screen, a wide pill near the bottom,
  centered, with margins, as a phone's search bar on its home screen:
  a mark (✦), and "Create an app for me…". It shows whenever the
  generator's kit is built and no app is open; without an OpenRouter
  API key it is grayed out, with nothing to type in, and says "Missing
  OpenRouter API key" and where to give one. The system UI
  draws it, as it draws the prompt field under an app
  ([design decision 34](design-decisions.md#34-a-model-is-reached-by-an-agent-process-of-the-systems-and-acts-only-through-the-launcher-services-tools)),
  with the same rainbow through its placeholder while it waits for a
  prompt, the same sheen and embers while
  the model works, and the same glow while it asks back; the conversation opens above it, with each step ("Write a
  file", "Build and try the app") and the cost.
- **The app.** When the model finishes, an icon with the name, the
  glyph, and the color the model chose appears on the home screen, at
  the next free place, and the launcher app is told the list of apps
  changed (`apps.changed`). A second prompt in the same conversation
  changes the app in place, unless the model starts a new one.
- **The field under the app.** An open AI-generated app has a field
  under it, "Change this app…", where the user asks for a change, such
  as "make the background yellow"; the model changes the app, and the
  new version takes the old one's place, open
  ([below](#changing-an-app)). An Undo button beside it goes back to
  the version before.
- **The question.** The first time an AI-generated app fetches from a host,
  the launcher service asks, over everything, the bar included:
  "‹App› wants to reach api.open-meteo.com — Don't allow / Allow".

## How an app is made

```mermaid
sequenceDiagram
    participant U as System UI (field)
    participant S as Launcher service
    participant A as Agent
    participant M as Model (OpenRouter)
    participant B as Build sandbox
    participant T as Trial
    U->>S: systemUi.prompt "a tip calculator"
    S->>A: agent.prompt {kind: "generate"}
    loop at most 80 rounds, $2
        A->>M: chat completion, with the reference and the tools
        M-->>A: write_file / edit_file / build_and_try / finish
        A->>S: tools/call generator.*
        S->>B: tsc, then bun build (no network)
        S->>T: run the bundle, tap, describe the screen
        S-->>A: errors, or the screen as text
    end
    S->>S: put the app in the registry
    S-->>U: apps.changed, the reply and the cost
```

1. **The agent** gets a prompt of the kind `generate`. It asks the
   model the prompt names: the system's setting of the model, chosen
   in the Settings app, the same as under an app, or
   `WIREOS_OPENROUTER_MODEL` in an experiment. Its system prompt is
   what an app is, how to work, the user's location
   ([below](#location)), and
   [the reference](../agent/src/generate/reference.md): the API of
   ViewWire's widgets and of the `wireos` package, compact, with six
   complete apps. The user's time and time zone are before the
   description, in the user's message. A test type-checks every example in it against the
   libraries, with the settings an app is built with, so it cannot
   drift from them.
2. **The tools** are the launcher service's, under the name
   `generator`: `write_file`, `edit_file` (exact replacements,
   at most 32 in one call, made in order or not at all),
   `read_file`, `delete_file`, `list_files`, `build_and_try`,
   `finish`, and `start_new_app`. The sources are at most 12 files
   under `src/`, 24 KiB each and 128 KiB in all, named in lowercase,
   `.ts` or `.tsx`, with `src/main.ts` the entry.
3. **The build**, for `build_and_try`, writes the sources, read-only,
   into a private directory and runs two steps, each in bubblewrap with
   no network, in a cgroup with an app's limits, for at most 90 s:
   `tsc` (the native TypeScript compiler), then `bun build` into one
   bundle. The model gets the first errors, 12 KiB at most.
4. **The trial** starts the bundle as the app will run, in its sandbox,
   in a scene of its own that nobody sees, at the size of the screen,
   and performs the actions the model asked for: tap a text, tap a
   point, type into a field, drag from a text or a point to another
   point, wait. A drag presses, moves in 12 steps, and releases, so that
   the model can check that what it made draggable is dragged. A tap or
   a drag goes to the scene first, as on
   a display, so that it flips a toggle and moves the other gesture
   values that a display moves by itself, such as those of a
   `Draggable`, and then to the app. It answers the model with what is
   drawn, as text: each box, gradient, picture, and text with its
   frame and color, and each text field, 160 lines at most; and with
   what the app wrote to its standard error. A tap or a drag after
   which the screen is described the same says which layer took it, how far
   along the tap's row and column that layer takes presses, and up to
   3 texts whose presses it takes too, so that a layer drawn over
   others is found at once, or that the tap was outside the screen; an app whose screen changes by itself,
   such as a timer's, is not told. Every fetch fails in a trial.
5. **`finish`** names the app, its glyph, its color, and the hosts it
   fetches from. It is refused unless the last build was tried, and the
   name, glyph, color, and hosts are checked ([below](#what-an-app-may-claim-to-be)).
   The bundle is copied out of the work directory and the app is put in
   the registry, with the permission `net` and nothing else.
   A model that answers in words before a `finish` succeeded is told
   once that the app is not on the home screen, and 5 rounds before
   the last that the rounds run out and to build and finish
   ([where the rounds go](experiments/round-cap.md)).
6. **The cost** of each request, as OpenRouter reports it, is added up;
   past $2 for one prompt the agent stops and says so. What is sent is
   kept cacheable as the [LLM integration](llm-integration.md#caching)
   says. The contents of files written before the last 6 writes, which
   `read_file` gives again, and the screens of trials before the last
   2, are cut from what is sent, in steps: 6 writes at once and 4
   trials at once, so that what was sent before changes only every few
   rounds and is read from the cache in the others, and the same way
   each time. The model's [reasoning](llm-integration.md#reasoning) is
   given back to it in each round after, and dropped with the files and
   trials before the newest cut. A round is capped at 32,000 tokens; one
   cut off at its cap while the model still thought is carried into the
   next, and one that has reasoned past two thirds of its cap with
   nothing written is ended and the model told to write the code now
   ([reasoning](llm-integration.md#reasoning)).

## Changing an app

[Design decision 38](design-decisions.md#38-a-field-under-an-ai-generated-app-changes-it-from-its-files-as-they-are-through-the-same-tools)
records what was decided.

```mermaid
sequenceDiagram
    participant U as System UI (field under the app)
    participant S as Launcher service
    participant A as Agent
    participant M as Model (OpenRouter)
    U->>S: systemUi.prompt "make the background yellow"
    S->>S: the field's files become those of the version that runs
    S->>A: agent.prompt {kind: "change", change: {program, icon, color, hosts}}
    A->>S: generator.list_files, generator.read_file
    A->>M: the generation's system prompt, the app's files, the request
    loop as when an app is made
        M-->>A: edit_file / build_and_try / finish
        A->>S: tools/call generator.*
    end
    S->>S: the new version in the old one's place, the open app started again
    S-->>U: the reply, the cost, canUndo
```

1. **The source is kept by the service.** For each AI-generated app,
   the generator keeps the files and the bundle of its last 8
   versions, the one that runs last, in memory and in its private work
   directory, until the connection ends, as the app is.
2. **A change starts from the version that runs.** Each field has
   files of its own; a prompt in the field under an app resets them to
   those of the version that runs, whatever a change that failed or was
   undone left there. When a version is finished, or undone, the other
   field that works on the app, the home screen's that made it, follows.
3. **The model is given the app as it is.** The prompt is of the kind
   `change`, with the app's name, icon, color, and hosts; the agent
   reads its files with `list_files` and `read_file`, for that prompt,
   and gives them whole in the user's message, before the request and
   its time. The system prompt is a generation's, one line of which
   says what to do with a change: keep the rest, build and try, and
   finish with the same name, icon, color, and hosts unless the change
   needs others. So the system prompt and the reference are read from
   the cache for either field. Each app's changes are a conversation of
   their own in the agent, with the model's reasoning kept across them,
   cut as a generation's is.
4. **The same tools, build, and trial**, at the size the app has above
   its field. `start_new_app` is refused there, and `finish` may keep
   the app's own name, which no other app may take.
5. **The new version takes the old one's place**: the same ID and place
   on the home screen. The open app is stopped and started again in its
   slot, and fades in; a copy kept running while closed is stopped. If
   the model stops without finishing, the old version runs on, and the
   conversation says "‹App› is unchanged", and where another model is
   chosen.
6. **Hosts**: the user's answer about a host stays for the new version
   while it still declares the host; a host it newly declares is asked
   about again, on its first fetch.
7. **Undo**, beside the field while no change is made and there is a
   version before: `systemUi.undo` puts that version back as a change
   would, and the conversation shows "Undo the last change".
8. **One build at a time**, for both fields: a change is refused while
   another app is being written.

**Data across versions.** An AI-generated app keeps its data in its
process's memory and has no way to save: it has no settings, no files,
and no storage API. A new version is a new process, and starts empty.
Keeping data across versions needs a storage API first, such as one JSON
value an app keeps, which the model would be told to keep compatible,
as Honu's change prompt does; it is in the [TODO](../TODO.md).

## The internet

An AI-generated app has no network of its own. The `wireos` package's
`Net` asks the system, over the system channel, `net.fetch` with a URL
and `as`, `"text"` or `"image"`:

```ts
const net = await Net.connect();
const weather = await net.json("https://api.open-meteo.com/v1/forecast?latitude=37.62&longitude=-122.38&current=temperature_2m");
const picture = await net.image("https://gibs.earthdata.nasa.gov/wms/epsg4326/best/wms.cgi?...");
// new Image(picture.path)
```

- **The launcher service decides**: an `https` URL on port 443, of a
  host name (no address), that the app declared in `finish`, and that
  the user allowed for it in this session; at most 4 fetches at once
  and 60 a minute for each app; a host refused stays refused for the
  session. An app that is not in front is never asked about, and is
  refused a host it was not allowed yet.
- **The fetcher**, `wireos-fetcher`, a process of the system's started
  on the first fetch of a session, in bubblewrap with a network as the
  agent is, fetches. It resolves the name itself and refuses it if any
  of its addresses is not public: loopback, RFC 1918, link-local and
  the metadata services at 169.254.169.254, CGNAT, multicast,
  documentation, and the IPv6 forms of each, mapped, NAT64, and 6to4.
  It connects to the addresses it checked, so that a name cannot
  resolve to another address when connected to, and follows at most 5
  redirects itself, each checked as the first URL was. It sends no
  cookie, no credential, and no header of the app's; GET only; 15 s;
  48 KiB of text, which must fit in a message of the system channel.
- **A picture** is at most 8 MiB and 4096 pixels on a side, a PNG, JPEG,
  GIF, or WebP. The fetcher decodes it and writes it again as PNG into
  the session's directory, which the server made for the connection,
  and the app gets a path on the WireOS origin, `/session/TOKEN/N.png`,
  which `Image` and `backgroundImage` show. The server serves only
  such names, of a session that runs, only regular files that start as
  a PNG does, with `nosniff` and `no-store`, and removes the directory
  when the connection ends. The page's CSP is unchanged: pictures still
  come from the origin only, as ViewWire's display requires.

### Location

There is no location yet. The model is told that the user is at San
Francisco International Airport (SFO), 37.62 N, 122.38 W, unless the
user names another place, and not to ask; `USER_LOCATION` in
`agent/src/generate/prompt.ts` is that one constant. Where the real
location comes from is [open question 13](open-questions.md#13-what-of-ai-generated-apps-is-not-decided).

## What it costs, measured

What writing apps cost with each model, and how often it worked, is in
the experiment [the agent's models, and its
cache](experiments/agent-models-and-cache.md): with GPT-6 Luna, the
default, five apps took $0.035 in all, about 6 minutes, and each was
made.

## Security

An AI-generated app is **untrusted code**: written by a model, from a
description that may come from anyone who can type in the field, and
from what the model read, which may include text a web page or an API
wrote to steer it. Everything about it is treated as an attacker's.

> **Decided:** AI-generated apps run **without a JIT**. Everything else in
> this section is a **proposal for discussion, not yet decided**: what
> was built is one option, which the owner may change. The options and
> their trade-offs are laid out for that discussion.

### Decided: no JIT

JavaScriptCore compiles hot JavaScript to machine code at run time,
which needs memory that is writable and then executable: the most
common way a bug in an engine becomes code execution. An AI-generated app's
process is started with `BUN_JSC_useJIT=0` (`--setenv` in its
bubblewrap command), for that process only; the system's own apps keep
the JIT. JavaScriptCore then interprets everything (its LLInt), and
turns off its baseline, DFG, FTL, and regular-expression JITs with it.

- **It takes effect**: Bun's `BUN_JSC_dumpOptions=1` shows
  `useJIT=false (default: true)`; a hot loop takes 436 ms instead of
  202 ms, 2.2 times as long (another loop than the one that measured 7
  times slower under `MemoryDenyWriteExecute`, in
  [security](security.md#the-installed-service)); and after it `/proc/self/maps` has one mapping that is
  writable and executable with the JIT and none without.
- **Tests**: `sandbox::tests::a_generated_app_runs_without_a_jit_with_its_bundle_and_bun_alone`
  checks the command, and
  `a_generated_app_has_no_writable_and_executable_memory` runs the
  kit's Bun in the sandbox through that command and counts the
  mappings (skipped when the kit is not built).
- **The cost** is speed, about half for code that is hot; a UI that
  waits for taps does not notice. A game or a simulation would.
- **Caveat**: Bun says its `BUN_JSC_*` variables are not a stable API.
  A Bun that ignored the variable would turn the JIT back on silently,
  which the test of the mappings is there to catch. `BUN_JSC_useWebAssembly`
  is rejected by this Bun, so WebAssembly is not turned off; it runs in
  the interpreter too.
- **Follow-up: W^X enforced by the kernel.** The variable asks the
  engine not to make executable memory; a seccomp filter could refuse
  it: `mmap` and `mprotect` with `PROT_EXEC` together with
  `PROT_WRITE`, and `PROT_EXEC` on memory that was writable, as
  systemd's `MemoryDenyWriteExecute=` does. bubblewrap takes a compiled
  filter with `--seccomp FD`. It cannot go on the whole unit, whose
  other apps, on Bun, use the JIT. Not done yet: it needs the filter
  built and tested against Bun's own start-up, which maps its code.
  The Terminal's filter
  ([design decision 40](design-decisions.md#40-the-terminal-runs-under-a-seccomp-denylist-after-dockers-default-profile))
  is passed that way already: another profile in
  `crates/wireos-launcher/src/seccomp.rs` would be.

### Threat model (proposal)

| Threat | From | What stands in the way |
|---|---|---|
| The app escapes its sandbox | A bug in Bun, JavaScriptCore, or the kernel, reached by code the model wrote, or by code a prompt told it to write | The same bubblewrap as any app: its own namespaces, no capabilities, nothing of the machine but its runtime's interpreter and libraries, read-only, and so no shell, other program, or setuid file ([design decision 37](design-decisions.md#37-an-ai-generated-app-sees-its-runtimes-libraries-and-nothing-else-of-usr)); no network; a cgroup with an app's limits; no JIT |
| The app reaches the server's network | Fetches of internal addresses | No network in its sandbox; the fetcher refuses every address that is not public, checks redirects, and connects to the addresses it checked |
| The app sends the user's data elsewhere | A prompt-injected app, or a description written to make one | It has no data of the user's: no permission to the apps' tools, settings, files, or other apps; only the hosts it declared, each allowed by the user |
| The app pretends to be the system | A question of its own that looks like the system's, a name like Settings | It draws only in its slot, under the bar; the system's question is drawn by the service over the bar; names of the system and of registered apps are refused ([below](#what-an-app-may-claim-to-be)) |
| Prompt injection of the model | A fetched page, or an API's answer, read by the model while it writes | The model sees only what its trials draw, never a fetch's body, since a trial fetches nothing; what a tool returns is data, as the system prompt says |
| The build reaches the network or the machine | A `postinstall`, a macro, an import of a package | No package is installed (`--no-install`), macros are off (`--no-macros`), the build has no network, sees only the kit read-only and the sources, and writes only its `out` |
| The model is made to spend | A description that loops | 80 rounds and $2 for one prompt, 12 apps a session |
| The key leaks | An app asks for it | Only the agent holds it; an AI-generated app is given nothing, not in its environment (`--clearenv`), its files, or its messages |

### The sandbox (proposal)

What was built: the app's process is the bundle, one file, and the
kit's Bun, one file, each bound read-only, and nothing else of the kit;
the same isolation as a program's (`--unshare-all`, `--cap-drop ALL`,
`--disable-userns`, `--clearenv`, the root read-only, `/proc` and `/dev`
of its own), with nothing of the machine's `/usr` but the interpreter
and the libraries Bun loads, each bound read-only
([design decision 37](design-decisions.md#37-an-ai-generated-app-sees-its-runtimes-libraries-and-nothing-else-of-usr)); the cgroup and rlimits of an app; and a
system channel that answers `net` alone. Open for discussion:

- **Run AI-generated apps as another user**, apart from the system's
  processes, so that an escape does not reach the key or the service
  (the same question as for the key in
  [open question 12](open-questions.md#12-what-of-the-llm-integration-is-not-decided)).
- **Tighter limits** than an app's: less memory and CPU, since nothing a
  AI-generated app does needs much.
- **seccomp**, beyond W^X: a list of the system calls Bun needs.

### The build (proposal)

Built: the native `tsc` and `bun build`, each in bubblewrap with no
network, the kit read-only, the sources read-only, 16 MiB of `/tmp` in
memory, 90 s, an app's cgroup. Open: whether to type-check at all
(which is most of the value to the model, and costs a second), whether
to bundle in the launcher service's process instead of a child, and
whether the reference should be the only documentation the model gets.

### The network (proposal)

Built: [as above](#the-internet). The choices to discuss:

| Option | For | Against |
|---|---|---|
| Hosts declared at `finish` and allowed by the user, each, once a session (built) | The user sees each host; an app cannot reach a host it did not declare, so a page it fetched cannot send it elsewhere | A question per host; a declared host is what the model chose, which the user may not judge |
| No network for AI-generated apps | Nothing leaves | "Satellite imagery near me" and most useful apps cannot be made |
| A list of hosts the system trusts, no question | No question | Who keeps the list; an app could still send what it has to one of them |
| Allowed hosts remembered beyond the session | Fewer questions | There is no "beyond the session" yet: users do not log in |

- **The same machinery for the agent.** The fetcher is the egress
  through which the agent's own traffic could later go, with OpenRouter
  as its one host: that would answer H1 of the security review, the
  agent's sandbox with a network, which reaches the whole internet
  ([security](security.md#what-is-not-protected-yet)), with rules the
  sandbox does not have.
- **Only GET**, no headers or bodies of the app's: no API that needs a
  key, and no POST. A key the user owns could be kept by the system and
  attached by the fetcher, never shown to the app.
- **Rate and size** limits are guesses: 4 at once, 60 a minute, 48 KiB
  of text, 8 MiB of picture.

### What the tests try

`crates/wireos-launcher/src/generated_network_tests.rs` runs
`generated_network_probe.js` as a generated app, through
`Sandbox::generated_command`, on the kit's Bun with the JIT off, and
asserts that each attempt to get out fails: `fetch`, `WebSocket`,
`Bun.connect`, `Bun.udpSocket`, `node:net`, `node:dgram`, and
`node:dns`, to addresses and names, over IPv4 and IPv6; the host's
loopback, an abstract Unix socket, and a Unix socket file that the test
listens on, which the same probe reaches from outside the sandbox; the
sockets of D-Bus, systemd, Docker, and Podman; raw, packet, and netlink
sockets, made through Python, `ip`, and `unshare`, and `curl`, `wget`,
and Bash's `/dev/tcp`, none of which is in the sandbox any more; and `bun:ffi`, which this Bun refuses without the JIT. It
checks too that `/proc/net` shows only loopback, that the network
namespace is not the host's, where the fetcher runs, and that the app
holds no socket but its own. The tests skip themselves where the kit is
not built. What they cannot show: a bug in the kernel, bubblewrap, or
Bun that opens a way out; what an app reaches through `net.fetch`,
whose policy `net/tests.rs` and `service/net_tests.rs` test; and, on a
host with no route out, as much of the internet.

They showed too that an app could start any program of the machine's
`/usr`, Python, Perl, and `curl` among them, in its own sandbox and
with no network. Since
[design decision 37](design-decisions.md#37-an-ai-generated-app-sees-its-runtimes-libraries-and-nothing-else-of-usr)
there is none to start: the attempts through programs find none, and
stay in the probe so that one bound again fails a test there too, as
`generated_files_tests` does directly. A JavaScript engine without a
JIT is the only code it runs, which still leaves the seccomp filter to
do ([the sandbox](#the-sandbox-proposal)).

### Pictures (proposal)

Built: re-encoded as PNG by the fetcher, in its sandbox, so the
decoder of an image format that is attacked is in a process with no
data; served from a directory per connection, under a random token of
128 bits, with `nosniff` and `no-store`, and removed when the
connection ends. Open: a cap on the bytes a session keeps (256
pictures now), and whether the token should be tied to the connection's
cookie once there are logins.

### What an app may claim to be

Built: a name of 1 to 20 characters with no control, format, or
direction-override character, and not "Settings", "System",
"System UI", "Launcher", "Home", "WireOS", or any registered app's,
whatever the case; a glyph of one or two characters, with no emoji and
no symbol that iOS draws as one, such as ☀ or ✔, though ✓ and ★ are
glyphs; a color
dark enough for white text; hosts that are names, not addresses. Open:
a mark on the icon that says the app was generated, which the launcher
app would draw.

### What the model sees (proposal)

The trial's screen as text and the app's standard error, the compiler's
errors, and the files the model wrote. It never sees the body of a
fetch: a trial fetches nothing. Open: whether a trial should fetch, with
the hosts the model declares, so that the model can see the data its
app shows; that would let a web page reach the model, which is a
prompt injection, and the model can write files.

### Cost (proposal)

$2 for one prompt, 80 rounds, 32,000 tokens a completion, 12 apps a
session, all constants. Open: a budget per day, per user, and whether
the user is told the cost before a model that costs more is used.

### Persistence and sharing (proposal)

An app is kept in memory, in the registry the service copies, and its
bundle in a temporary directory, with the files and bundles of its last
8 versions, all until the connection ends; it is not shared with other
users. Open: keeping an app once users log in,
sharing it, and whether a shared app keeps the hosts it was allowed (it
should not: each user decides).

### Demo mode

A public demo started from a checkout has no key unless
`--with-model` asks for one, so its field to generate apps says that
the key is missing, until the user gives their own in Settings ›
System. An installed one has the key its administrator put in
`/opt/wireos/etc/openrouter.toml`, which is to be one with little
money on it, and generates apps with the kit that `install-world.sh`
copies into each version, on GPT-6 Luna or DeepSeek V4.1 Flash, the
two models a demo offers on the server's key. A demo with a model lets
anyone spend the owner's money and run code on the server. It has no
spending cap but the bound of a prompt: the owner decided so on
2026-12-30, and the key is to be one with little money on it.

### Open questions

Listed in [open question 13](open-questions.md#13-what-of-ai-generated-apps-is-not-decided).
