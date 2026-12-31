# WireOS Open Questions

This document lists design questions that have been raised but not decided.
When a question is settled, record the outcome in the design document it
belongs to and remove the question from this file.

Each question is numbered and dated with the day it was raised.

## 1. Where is the security boundary around an embedded app?

**Raised:** 2026-12-25

The launcher embeds each app in one of its own layers and forwards the
app's scene graph to the display
([Processes and sandboxes](multiprocess-sandbox.md)). The app is a
separate process, but the launcher and the display must still be
protected from what it sends:

- An invalid transaction from an app must not make the display reject the
  launcher's own changes that travel with it.
- The display's limits, such as 50,000 layers, are for the whole scene
  graph. What quota of each does one app get, and what happens when it
  exceeds it?
- An app can draw anything in its slot, and so spoof the home screen or
  another app. The bar above an open app is a part of the
  screen that no app can draw on
  ([design decision 15](design-decisions.md#15-the-launcher-is-a-service-and-an-app));
  nothing on it yet identifies the app below it in a way an app could
  not spoof in its own slot.
- An app's image paths are fetched by the display from the server's
  origin, with the user's cookies. Which paths may an app name?
- An app can send messages as fast as it likes. Who enforces a size
  limit and a rate limit?

## 2. Which Linux user does each process run as?

**Raised:** 2026-12-25

Today the server, every launcher, and every app run as the same Linux
user, so the kernel does not isolate them: any of them can read the
others' files and memory. Separate users per WireOS user, per app, or
both would let the kernel do it. Containers (question 3) may make part of
this unnecessary.

## 3. How are apps put in containers?

**Raised:** 2026-12-25

The long-term preference is a container per app, each from an image of
its own, so that every app brings the libraries it needs and no two apps
conflict over the version of a shared one. The costs are known and accepted
in principle: disk space, which is plentiful, and memory, since apps in
different images cannot share the pages of a library that both load.
Runtimes such as Node make this more pronounced.

Not decided: which container runtime; whether the launcher starts the
containers or a separate daemon does; how the Unix domain socket to the
launcher gets into the container; and what an image is built from, given
the goal of building everything from source.

Apps are isolated without images already: each starts in its own
namespaces, created by bubblewrap, and sees the host's `/usr`
([design decision 12](design-decisions.md#12-each-apps-process-starts-in-a-sandbox-made-by-bubblewrap)).
An image would replace that `/usr`. Bubblewrap can start a program with
any directory as its rootfs, so an image may need no other runtime, only
something that builds it and unpacks it. The steps after this one are in
[Security](security.md#the-sandbox-step-by-step).

That is how a port runs since 2026-12-27: podman builds its image, the
image is exported to a directory, and bubblewrap starts the app with
that directory as its rootfs
([design decision 19](design-decisions.md#19-a-port-is-built-in-a-container-image-and-run-from-its-root-file-system)).
No runtime and no daemon are needed, and the socket is inherited as
before. Still open: the same for the apps written for WireOS, and an
image built from source and not from Debian's packages.

## 4. How do several displays share one launcher process?

**Raised:** 2026-12-25

A user who connects from a second device should reach the same launcher
process and see the same apps, on both devices at once. The displays may
differ in size and pixel density, and a layout fits only one size. One
answer is what tmux does: the active display decides the layout, and the
others show it as well as they can. This needs authentication first, so
that the server knows two connections are the same user.

## 5. How does a process wait for its children and its display?

**Raised:** 2026-12-25

A launcher waits for messages from its display and from each of its apps
at once. Today ViewWire's `RemoteApp` polls for an app's messages every
8 ms, with a timer, so what an app draws appears up to 8 ms late, and an
idle launcher still wakes 125 times a second.

A socket that becomes readable should wake the process instead. Two
approaches are allowed by
[design decision 3](design-decisions.md#3-one-process-per-user-and-one-per-user-and-app):
asynchronous I/O on one thread, or a thread per socket doing blocking
I/O. Either needs a way to notify a ViewWire app of an external event,
which the SDK does not have yet.

## 6. What does an app that is not one file put in the system?

**Raised:** 2026-12-25

An app's `scripts/build.sh` puts one binary in `bin`, and the launcher
starts that file
([design decision 10](design-decisions.md#10-every-repository-is-built-and-checked-through-three-scripts)).
That fits an app compiled to one file. An app in Node needs its packages
at runtime, and one in Python its modules and an interpreter of the
right version. Options: a directory for each app with an entry point in
it; a small wrapper in `bin` that starts the real one from elsewhere;
or no files at all but a container image, which
[open question 3](#3-how-are-apps-put-in-containers) is about. To be
decided with the first app that needs it, not before.

An app in TypeScript is built into one executable
([design decision 14](design-decisions.md#14-typescript-apps-run-on-bun-each-built-into-one-executable)),
so it needs none of this. The question stays for apps that cannot be.

A port is the first that cannot: it puts a container image in
`out/images`, and its registry entry says so
([design decision 19](design-decisions.md#19-a-port-is-built-in-a-container-image-and-run-from-its-root-file-system)).
Whether an app in Node or Python should come the same way is not
decided.

## 7. How does an app show a web browser?

**Raised:** 2026-12-26

A browser in WireOS would be an app that runs a headless Chromium on
the server and shows what it renders. Three things stand in the way.

- **Pixels.** An app describes layers; a web page is pixels that the
  browser renders. The protocol gives a layer an image only by a URL
  that the display fetches. An app that renders its own pixels needs a
  way to stream them, frame after frame, to one layer: what VNC and RDP
  do for a whole screen, here for one rectangle. How frames are encoded,
  and whether the display or the app decides the frame rate, is not
  designed. Text input does not exist in the protocol yet either.
- **The sandbox.** Chromium creates a sandbox of its own for its
  processes, with user namespaces, which
  [an app's sandbox](security.md#the-sandbox-step-by-step) forbids. It
  needs the network, which is step 4 there. It needs hundreds of
  megabytes for each user.
- **What it is.** Chromium is not Chrome: it has no Widevine, so
  DRM-protected video does not play, and no account to sync with.

Where the page runs decides what the system can know of it:

| Where the page runs | What shows it | Can the server read the page? |
|---|---|---|
| On the server, in a headless Chromium | The app sends pixels to a layer | Yes. The page is on the server, and the app reads its DOM and text from the browser itself, not from the pixels |
| On the device, in an `iframe` of the web display | The user's browser | No. The same-origin policy keeps a page from reading a cross-origin frame: not its DOM, not its pixels, not the URL it navigated to. Many sites refuse to be framed, and a framed site often cannot stay logged in, its cookies being third-party cookies |
| On the device, in a web view of a native display | The native display | Yes: the program that owns a web view can inject scripts into the page and take screenshots of it. There is no native display yet, and the web view is a native view over the scene graph, not a layer in it |

On the device, the page is fetched with the user's IP address and
cookies, and what the display reads from it and sends to the server
may hold what the user typed there. An app that may request that needs
a permission the user can see.

A page that only changes when the user acts need not be a video: an
image of the changed region, when it changes, is enough. Video that
plays smoothly in the page is what needs a video codec.

| Alternative | Why not |
|---|---|
| A proxy that serves other sites from the system's own origin, so that a frame can be read | The system as a man in the middle of every site: logins, cookies, and the sites' own protections break |
| Capturing the tab in the browser, with the user's consent | A video again, and a prompt to the user each time |
| Translating a page's DOM into layers | Reimplementing a browser |

Two uses are wanted, and they do not need the same thing:

| | Automation | A page the user works in, with AI beside it |
|---|---|---|
| Example | An agent, such as OpenClaw, that operates sites for the user | The Zotero website, with an assistant that reads what the user reads and helps |
| Who operates the page | The app | The user |
| Where the page runs | On the server, in a headless Chromium | On the device, in a web view of a native display |
| What the user sees | An occasional screenshot of what the agent is doing | The page itself, rendered by the device, as fast as any page |
| What it needs | A way to show an image an app made, and the network in the sandbox | A native display, a web view over the scene graph, and a permission to read the page |
| Display | The web display as it is | Native only |

Streaming a page from the server to a user who scrolls and types in it
is the one way that would serve both, and the one to avoid: it needs a
video codec to feel right, and still would not feel like the page.

Automation likely comes first: it works with the web display, and
needs no stream, only screenshots. The page a user works in waits for a
native display.

## 8. Does WireOS need ports, and ports of Android apps?

**Raised:** 2026-12-26\
**Decided in part:** 2026-12-27. WireOS has ports of Linux software:
the [linux-ports](https://github.com/wireos-dev/linux-ports)
repository, whose first port, `st`, is the Terminal
([design decision 18](design-decisions.md#18-ports-are-a-repository-of-recipes-and-their-sources-are-under-out)).
A port is named with its repository, `linux-ports/st`, so that ports
of another kind can be another repository. Ports of Android apps are
still open, and what follows is about them.

Everything in WireOS is built from source
([principle 3](philosophy.md#3-everything-is-built-from-source)), and
today everything is four repositories that were written for it. BSD has
a second half to that tradition: the ports, a tree of small recipes,
each of which fetches software written elsewhere, patches it for the
system, and builds it. Whether WireOS needs one depends on whether
software written elsewhere can be an app at all.

The software worth bringing over is Android's: millions of apps, already
written for a touch screen. An Android app cannot reasonably be
translated to JavaScript and run in a browser. It is bytecode for
Android's runtime, it calls a framework of millions of lines and system
services behind it, and it often carries libraries compiled for ARM.
No port of all that to WebAssembly is in use that we know of. On a
server it is ordinary: Android already runs in containers and virtual
machines in the cloud. This is one more reason for apps to run in the
cloud and not in the display.

(Flutter is not an example of the difficulty. Dart is compiled ahead of
time, to JavaScript or to WebAssembly, and Flutter has run in browsers
since 2021. The cost there is a large download and rendering everything
itself on a canvas.)

What is not known:

- **What an Android app would send.** It draws pixels through Android's
  own views and compositor, not ViewWire's layers. Sending its pixels is
  the video that ViewWire exists to avoid, and the same question as
  [the browser](#7-how-does-an-app-show-a-web-browser). Translating
  Android's tree of views and render nodes into layers would keep text
  sharp and animations on the display, and is a large piece of work
  whose limits are unknown: custom drawing, video, and games are pixels
  whatever is done.
- **How much of Android must run.** One runtime and framework for each
  app is hundreds of megabytes; one for each user, shared by that
  user's apps, weakens the isolation between them.
- **Source or binary.** Most Android apps are published as binaries.
  A port of an open-source app can be built from source; the others
  cannot, and would be the first thing in WireOS that is not.
- **Which language an app written for WireOS in Kotlin or Java would
  use ViewWire from**, if that is wanted apart from porting: a second
  widget library, which
  [design decision 11](design-decisions.md#11-widgets-and-everything-above-them-are-written-in-typescript)
  decided against for now.

## 9. How do apps share a user's home directory?

**Raised:** 2026-12-28

Today every app's home is its own: the Terminal's `/home/app` is a
tmpfs of 32 MiB in its sandbox, empty when it opens and gone when it
closes, and the server writes nothing to disk. A user will want files
that outlive an app and that several apps work on: a file edited in a
GUI vim and compiled in the Terminal. Where is that home, and which
apps see it?

What is likely: one directory for each user on the server, such as
`/var/lib/wireos/users/ID/home` made by systemd's `StateDirectory=`,
bound into the sandbox of each app that may use it, once users can log
in. The server runs as the user `wireos`, which has no home of its own.

What is not known:

- **Which apps get it.** A permission in the registry, as the system
  channel's areas are, or every port of Linux software, which expects
  a home, and no native app unless it asks.
- **What sharing does to isolation.** Two apps that share a home share
  what is in it: one that is compromised can write `.bashrc` or
  `.vimrc`, and code runs in the other. Sharing is a hole in the
  boundary between apps that the user opens on purpose, and the system
  has to show it as one.
- **Which UID owns the files.** Inside every sandbox the app runs as
  UID 1000, which is the user `wireos` outside; files of all users
  would be owned by one UID on the host, so the boundary between users
  is the directory each sandbox is given, not a UID.
- **Quotas and backup.** A disk quota for each user, which cgroups do
  not give, and what is backed up.
- **Where an app's settings go.** The Terminal's system menu sets its font
  size and theme, which are lost when it closes
  ([design decision 23](design-decisions.md#23-an-apps-system-menu-is-data-and-the-system-ui-draws-it)).
  They could be a file in the home, which a shared home would let
  other apps change, or storage of the app's own that the system
  keeps apart. Answered for settings by
  [design decision 31](design-decisions.md#31-every-apps-settings-are-app-key-value-in-one-store-that-the-system-keeps):
  a store the system keeps, written into the port's sandbox read-only.

## 10. How does an AI agent reach the apps?

**Raised:** 2026-12-29. **Answered:** 2026-12-30, for v0.9.0.

How the messages travel, which apps are reached, and that the service
merges every app's tools into one server:
[design decision 30](design-decisions.md#30-mcp-travels-on-the-system-channel-and-the-launcher-service-merges-the-apps-tools).
Where the agent runs, a process of its own in a sandbox with a network,
and what the user approves, a change in the app's own UI:
[design decision 34](design-decisions.md#34-a-model-is-reached-by-an-agent-process-of-the-systems-and-acts-only-through-the-launcher-services-tools),
which is built. The number is kept so that links to it hold; what of
the agent is still open is in
[question 12](#12-what-of-the-llm-integration-is-not-decided).

## 11. What of unified settings is not decided?

**Raised:** 2026-12-29

[Design decision 31](design-decisions.md#31-every-apps-settings-are-app-key-value-in-one-store-that-the-system-keeps)
decides the model and the store; [Unified settings](unified-settings.md) has
the design. Not decided:

- **System settings that apps follow.** Which settings of `system`
  every app reads, such as the text size or the accent color, and
  whether an app's own setting overrides one. 0.8.0 declares the text
  size, which the Settings app shows and sets, and no app follows it.
- **Settings and agents.** Whether an AI agent may read or change a
  user's settings, through which tools, and with what approval
  ([open question 10](#10-how-does-an-ai-agent-reach-the-apps)).
- **Syncing and export.** The owner's aim, in the long run, is WebDAV.
  Where its server is, is not known: the WireOS server itself, which
  holds the store already and is the user's, serving it over WebDAV to
  other devices and tools; or a WebDAV server the user has, such as
  Nextcloud's, that the store syncs to.
- **An app's own pane in the Settings app.** For settings that a
  control and a preview as data cannot show, the Settings app could
  embed a pane that the app itself draws. Set aside for 0.8.1
  ([design decision 33](design-decisions.md#33-a-choice-may-carry-a-preview-a-drawing-as-data-that-the-settings-app-draws-knowing-nothing-of-the-app)):
  the app would have to be started to show its settings, a port's UI
  is in C, the system has no mechanism to compose one app's views into
  another's, the panes would not look alike, and a pane could imitate
  the system's own UI. A possible later mechanism.
- **Previews that are pictures.** Once the display can show a picture
  that an app made, a port could render a choice's preview itself,
  such as the Terminal drawing a theme with its own renderer, in place
  of a drawing as data.
- **Several values for one key**, such as per device: a setting that
  is right on an iPad and wrong on a phone. Kept open: the owner
  expects few such settings, at most a text size, which could be
  settings of their own for each form factor rather than one key with
  several values.

## 12. What of the LLM integration is not decided?

**Raised:** 2026-12-29

[Design decision 34](design-decisions.md#34-a-model-is-reached-by-an-agent-process-of-the-systems-and-acts-only-through-the-launcher-services-tools)
decides the first version and where the key is; [LLM integration](llm-integration.md)
has the design. Not decided:

- **An assistant that reaches every app**: an app of its own, or the
  orchestrator's cards; how a request finds its apps; and its bounds on
  rate, tokens, and spending, with a limit per day.
- **Approval that is not tiresome**: "Allow for this conversation" for
  a tool, and an app that is called while hidden, which cannot ask.
- **Keeping the key from an escaped app**: apps run as the same user as
  the service, so one that escaped its sandbox could read the
  credentials directory, or the memory of the service's processes where
  ptrace is not restricted. Apps could run as another user, and the key
  could be read once and kept only in memory.
- **Network rules for the agent**: reaching OpenRouter and nothing
  else, which needs rules for the network that the sandbox does not
  have yet.
- **A conversation that outlasts the connection**, once users log in.
- **Agents that run on their own**, on a schedule, and how the user
  sees and stops one.
- **More than one provider**: a local model, or a provider's own API.
- ~~**Which models are offered, and on what evidence**~~: answered by
  the owner on 2026-12-30. The dearer models, GPT-6.2 Sol, Claude Sonnet
  5.6, Claude Opus 5.6, Claude Fable 5.2, and GPT-6.3 Astra, added at
  the owner's request before any experiment, stay offered; the
  experiment that measures them is still to be made, for the record
  ([design decision 36](design-decisions.md#36-the-model-is-a-setting-of-the-system-and-the-file-keeps-only-the-key)).
- **The user's own key beyond the connection**: answered in part by
  the owner on 2026-12-30. Once users log in, it is stored for the
  user, encrypted at rest; until then it is kept in the launcher
  service's memory and gone with the page
  ([LLM integration](llm-integration.md#the-users-own-key)). Not decided:
  how it is encrypted and where its key is kept, and whether ViewWire's
  text field gets a secret kind so that the display does not keep it as
  typed text.
- ~~**What a demo spends**~~: answered by the owner on 2026-12-30. A
  demo on the server's key has no spending cap: it pays for GPT-6 Luna
  and DeepSeek V4.1 Flash, the two cheapest, for every visitor, bounded
  only per prompt, and its administrator gives it a key with little
  money on it.
- **Telling that the model asks**: v0.9.0 takes a reply that ends in a
  question mark as a question; a tool the model calls to ask, or a
  structured answer, would not depend on punctuation.
- **Wrapping text by the display's own measure**: the system UI wraps
  the conversation by estimated widths; the display's `report_size`
  would tell it where a line really ends.

## 13. What of AI-generated apps is not decided?

**Raised:** 2026-12-30

[Design decision 35](design-decisions.md#35-a-model-writes-an-app-from-a-description-which-is-built-offline-and-runs-as-an-untrusted-app-without-a-jit)
decides that apps are generated, offline, and run without a JIT;
[AI-generated apps](generative-apps.md#security) lays out the proposals.
Not decided:

- **The security proposals**, each of them: the threat model, the
  sandbox (another user, tighter limits, seccomp), the build, the
  network and its grants, the pictures, what the model sees, cost,
  persistence, sharing, and the demo.
- **W^X enforced by the kernel**, with a seccomp filter, on top of the
  JIT being off.
- **The user's location**: the model is told SFO. The display could
  ask the browser, with the user's consent, or the user could set it.
- **Whether a trial may fetch**, so that the model sees the data its
  app shows, at the price of letting a web page reach the model.
- **Keeping and sharing an app** once users log in, and whether a
  shared app keeps the hosts it was allowed.
- **Changing an app the user did not make with this conversation**,
  such as a built-in one: a model that rewrites any app.
- **A mark on an AI-generated app's icon**, so that it is not mistaken for
  one of the system's.


## 14. How do agents that need a shell, such as OpenClaw, run?

Raised by the owner on 2026-12-30. Not before v1.x. OpenClaw and Hermes
Agent are command-line programs, in Node and in Python, that run a shell
and `git` and reach a model's API. The Terminal is kept, though it is
the weakest point of security, to experiment with them. The Terminal's
image has no Node, no Python, and no `git`, its home directory is empty
each time it starts, and its sandbox has no network.

The direction proposed, not decided:

- **The Terminal stays small.** Adding Node, Python, and `git` to its
  image would give them to everyone who opens a shell, and widen what
  the weakest app reaches.
- **An image for each agent, with the Terminal's front end.** The
  Terminal's front end, `linux-ports/ghostty`, is given which image to
  run and which command, in place of its own image and a shell. An agent
  is then an image in `linux-ports`, such as `linux-ports/openclaw`, the
  shared base with Node and a pinned OpenClaw, and its manifest names
  the command; the registry lists it as an app of its own, with its own
  sandbox, seccomp profile, and permissions.
- **Not `node-ports` yet.** A port is upstream software changed to be a
  ViewWire app; an agent in a terminal is not changed, and the build of
  images is in `linux-ports`. A repository `node-ports` is for when
  several Node programs are made ViewWire apps.

- **The Terminal's seccomp filter, as it is.** An agent's image is
  a port, and gets the filter of the ports
  ([design decision 40](design-decisions.md#40-the-terminal-runs-under-a-seccomp-denylist-after-dockers-default-profile))
  with no change: Python's threads and processes, Bun with its JIT and
  workers, and `git` were tried under it, and Node's libuv falls back
  from `io_uring` to threads. Not the filter but the sandbox stops
  Python 3.14's default pool of processes, whose fork server's
  resource tracker exits at once in it, as seen on CI's Ubuntu 26.04;
  a pool that forks works. Why is not known yet. What it refuses, an agent does not need,
  but for a browser it drives: Chromium's own sandbox needs
  namespaces, which `--disable-userns` refused already, so Chromium
  runs with `--no-sandbox`, inside the agent's. A profile of its own
  is a value of `Profile` in `crates/wireos-launcher/src/seccomp.rs`,
  if an agent needs one.

What is open:

- **The network.** An agent must reach its model at least. Open to all
  hosts; to the hosts it names, as an AI-generated app is; or through a
  proxy of the system's, as the fetcher is, which the agent's code may
  not support.
- **Its home directory.** An agent keeps memory and a workspace across
  sessions: where it is kept, how large it may grow, and whether it is
  each user's, which needs users to sign in.
- **The model's key.** Whether the agent is given the key, or reaches
  the model through the system, as the system's agent process does.

## 15. How does a coding agent outside WireOS develop and test its apps?

Raised by the owner on 2026-12-31, for developing apps. A coding agent
such as Claude Code, running where its own tools are, on a developer's
machine or in a cloud session, connects to WireOS over MCP and develops
an app there: writes it, has it built, opens it, operates it, and checks
what it draws.

Today the same is done by Claude Code on the Linux server that runs
WireOS, through Playwright: `scripts/screenshots.py`,
`scripts/test-rich-text.py`, and the other end-to-end tests tap pixels
in headless Chromium, which draws in software with the CPU, and need a
checkout and a shell on the server. What MCP would add:

- **The scene graph in place of pixels.** ViewWire's scene graph says
  what is drawn: a layer with the text "Save" at a place, a text field,
  its contents. An agent reads that, and taps a layer, not a point;
  a screenshot is asked for when the look itself is checked.
- **No browser in the loop.** The display's pixels are drawn only for a
  screenshot, and a step does not wait for Chromium's software
  rendering, which is what fills the CPU today.
- **No checkout or shell on the server.** A developer without access to
  the machine develops against a WireOS, as an AI-generated app is
  built: in a sandbox with no network, run as an untrusted app.
- **Not inside WireOS.** An agent in the Terminal, or a WireOS app
  showing Claude Code's headless output, was considered and set aside:
  there an agent has none of the GUI test tools it develops with.

The tools the generator already has (write a file, build, try the app on
a screen nobody sees, take a screenshot) are half of it.

What is open:

- **The endpoint and its authentication.** An MCP endpoint over HTTPS,
  with OAuth, for a user's session: it needs users to sign in and
  sessions that outlive the WebSocket connection, v1.0's work.
- **Which apps it may reach.** Only the apps it built, or any app of
  the session's, with what permission, and how the user grants it.
- **The tools.** Read an app's scene graph, or a part of it; press,
  type, and scroll at a layer; take a screenshot; wait until the scene
  is still; read the app's log.
- **Whether the end-to-end tests here move to it**, in place of
  Playwright.

## 16. How does a user sign in?

**Raised:** 2026-12-31, for v1.0. The recommended design, end to end,
is the draft [Accounts and user sessions](accounts-and-sessions.md).

Users are to register and sign in, so that a user's apps, data, and
settings are found again from any device. Which methods are offered
decides what the server must be served over, and what the
administrator must configure.

| Method | What it needs | For | Against |
|---|---|---|---|
| Password | Nothing but the server | Works everywhere, over plain HTTP too, and with every password manager | Phished, reused, and guessed; the server must hash it with Argon2id and limit attempts |
| Passkey (WebAuthn) | A secure context: HTTPS, or `localhost` ([MDN](https://developer.mozilla.org/en-US/docs/Web/API/Web_Authentication_API)); a domain as the relying party's ID | Not phishable, nothing secret on the server, synced across a user's devices by their platform | Not over plain HTTP to an address on a LAN, which is how a local run is reached from an iPad today; a lost passkey needs another way back in |
| OAuth or OpenID Connect, such as Sign in with Google | A client ID and secret that the administrator registers with the provider, and an HTTPS redirect URI | No password on the server; Google Calendar sync needs a Google authorization anyway | Every account depends on a company; an administrator's work before anyone can sign in; a server without the internet cannot sign anyone in |
| A link by email (magic link) | An SMTP server, configured by the administrator | No password | Mail to send and to deliver; the session is as safe as the mailbox |

Sign-in and Google Calendar sync are different grants: one says who the
user is, the other lets the system read and write a calendar. Google
gives a project whose consent screen is in "Testing" a refresh token
that expires in 7 days, unless it asks only for identity scopes
([Google](https://developers.google.com/identity/protocols/oauth2)),
and limits it to 100 test users; an unverified app in production
reaches 100 new users in all
([Google](https://support.google.com/cloud/answer/15549945)). The
7-day limit thus falls on calendar sync, not on signing in. That the
calendar scopes are among Google's "sensitive" ones is our
understanding, to be checked on the consent screen.

What is open:

- **Which methods v1.0 offers.**
- **How an account is made.** Open registration, an invitation that an
  account already there makes, or the administrator alone.
- **How a user gets back in** after losing a password or a passkey:
  the administrator's command, a recovery code shown once, or mail.
- **Whether a password alone is enough**, or a second factor is needed
  for a server on the internet.
- **Where the sign-in page is drawn**: a plain HTML page that the
  server serves, before any launcher service starts; or a ViewWire app,
  as the rest of the system is.

**Recommendation.**

- **A password first, and passkeys next**, both in v1.0. A password
  works on every server WireOS runs on, a local one reached over plain
  HTTP included; a passkey is offered where the page is a secure
  context, and is then the better of the two. A password is at least
  15 characters, as NIST asks of one used alone
  ([SP 800-63B-4, 3.1.1.2](https://pages.nist.gov/800-63-4/sp800-63b.html)),
  and is hashed with Argon2id at OWASP's parameters
  ([Password Storage Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html)).
- **Google as a linked account, not a way to sign in, for now.** The
  user connects Google from the Settings app when Calendar sync comes,
  and the administrator's Google project is verified for the calendar
  scope then, not for signing in. Sign in with Google can be added later
  as another method on the same table of linked identities.
- **No mail.** A server need not send any. A user who is locked out is
  let back in by the administrator, with a command that makes a link
  to set a new password, as an invitation is made.
- **By invitation.** The first account is made with a link that the
  server prints when it has no account; it is the owner's, and the
  owner invites the others. Open registration is a flag of the server,
  off by default.
- **The sign-in page is plain HTML**, served by the server: password
  managers and passkeys fill a form of the page's own, with
  `autocomplete`, and no launcher service is started for someone who
  has not signed in.

## 17. Does a local run sign in?

**Raised:** 2026-12-31, for v1.0.

`scripts/start-world.sh` runs the system for one person, the developer,
on `127.0.0.1:8080`, and is also reached from an iPad on the same
network with `--listen 0.0.0.0:8080`. The Mac app planned for v1.0 or
v1.1 runs the server for one person too
([Running WireOS on the user's device](server-on-device.md)). Signing
in there costs a step each time and buys little, but no sign-in at all
is not safe either:

- **Loopback is not one person.** Every user and every process of the
  machine can connect to `127.0.0.1`. The origin check keeps other
  sites' pages out, not other programs.
- **Cookies do not tell ports apart.** A cookie of `localhost:8080` is
  sent to `localhost:8082` too: the port is the one part of an origin
  that cookies ignore
  ([RFC 6265bis](https://httpwg.org/http-extensions/draft-ietf-httpbis-rfc6265bis.html)).
  Two checkouts that serve on two ports of one machine, as `~/Code/wireos`
  and a copy for the next minor release do, see each other's cookies,
  and so does any other local server.
- **Plain HTTP on a LAN carries a password in the clear**, and is no
  secure context, so a passkey cannot be used there at all.

| Option | For | Against |
|---|---|---|
| No sign-in: one implicit account | Nothing to type | Anyone who reaches the port is the user, with the user's data and key |
| The same sign-in as the installed service | One code path, tested once | A password to make for a machine of one's own |
| A link with a token that the server prints, as Jupyter's server prints a URL with `?token=` | Nothing to remember; the link sets the cookie once, and the browser stays signed in | The link is in the terminal's scrollback and the log; on an iPad it has to be typed or sent across |

**Recommendation.** The same accounts as the installed service, so that
a local run tests what is deployed, made easy for one person:

- With no account yet, the server prints a link that makes the first,
  as an installed one does ([question 16](#16-how-does-a-user-sign-in)).
  The developer makes the owner's account once, and the browser stays
  signed in for the lifetime of the sign-in.
- `start-world.sh` prints, beside the address, a link that signs in as
  the owner for a short time, once, for a browser on the same machine.
- `WIREOS_AUTH=none` runs with one implicit account and no sign-in, for
  tests and development, as `WIREOS_SANDBOX=none` and
  `WIREOS_LIMITS=none` do; the server refuses it on an address that is
  not loopback.
- The cookie's name carries the port, so that two servers on one
  machine do not sign each other out; that they still see each other's
  cookies is said in [Security](security.md).

## 18. Where are accounts and a user's data kept?

**Raised:** 2026-12-31, for v1.0.

Today the server writes nothing to disk, but the pictures fetched for
a connection, under its private `/tmp`, and the installed service's
file system is read-only
([design decision 29](design-decisions.md#29-an-installation-is-files-under-optwireos-and-commands-that-register-them)).
Accounts, sign-ins, each user's settings, and each app's data need a
place that outlives a restart, an upgrade, and a rollback.

**The installed service.** systemd's `StateDirectory=wireos` makes
`/var/lib/wireos`, owned by `User=`, writable even under
`ProtectSystem=strict`, and not removed when the unit stops
([systemd.exec](https://www.freedesktop.org/software/systemd/man/latest/systemd.exec.html));
its mode is 0755 unless `StateDirectoryMode=` says otherwise. CLAUDE.md
already counts such a directory as the service's data, not the
installation's.

**A local run.** Not `out/`, which `make-clean.sh` removes with what it
built. The choices:

| Where | For | Against |
|---|---|---|
| `$XDG_STATE_HOME/wireos`, by default `~/.local/state/wireos`, the XDG Base Directory place for state that outlives a restart | Where a program of one's own keeps state; outlives the checkout | Every checkout on the machine shares it: the copy for a minor release would migrate the patch release's databases under it |
| `.state/` at the top of the checkout, ignored by git, as `.config/` is | Each checkout has its own accounts and data, and a copy with `cp -a` carries them; `make-clean.sh` keeps it and `make-distclean.sh` asks | Removed with the checkout |
| A directory the developer names, `--state-dir` | Any | One more thing to say each time |

**The form.**

| Form | For | Against |
|---|---|---|
| One SQLite file for the server's accounts and sign-ins, and a directory for each user with its own files | A user's data is one directory, to back up, export, move, bind into a sandbox, or remove; a launcher service can be given its user's directory and nothing else ([question 21](#21-how-are-users-kept-apart-on-one-server)) | A query across users opens many files, which nothing needs |
| One SQLite file for everything | One file to back up, one schema | Every launcher service would open the file that holds every user's data; one lock for all writes |
| PostgreSQL | Many servers in front of one database | A daemon to run, configure, and back up, for a server that is one machine |

**Recommendation.** `StateDirectory=wireos` with `StateDirectoryMode=0700`
for the service; `.state/` in the checkout for a local run, passed to
the server as `--state-dir`, which the server requires. In it,
`accounts.sqlite`, the server's alone, and `users/ID/` for each
account, mode 700, which only that user's launcher service opens. The
uninstallation leaves `/var/lib/wireos`, as a package leaves its data
unless purged, and says where it is; `uninstall-world.sh --purge`
removes it too. The layout is in
[Accounts and user sessions](accounts-and-sessions.md#where-the-data-is).

## 19. What is a user session that outlives the connection?

**Raised:** 2026-12-31, for v1.0
([principle 5](philosophy.md#5-a-users-session-outlives-a-connection)).

Today the server starts a launcher service for each WebSocket and kills
it, with its cgroup and every app in it, when the WebSocket closes. A
reload, a phone that locks, or a train through a tunnel loses every
app's state. A **user session** is to be the launcher service and its
apps of one signed-in user, which the server keeps when the connection
ends and which the next connection of that user is attached to.

Three things are not designed:

- **What a new display is sent.** A display starts each connection from
  an empty scene graph, and an app builds its scene from scratch
  ([ViewWire's robustness](https://github.com/wireos-dev/viewwire/blob/main/docs/robustness.md#losing-the-connection)).
  The launcher service's apps cannot build theirs again: they never
  learn that the display changed, and nothing tells an app to start
  over. ViewWire's `SceneProxy` keeps the tree's structure but not the
  layers' properties.
- **Who knows that the display is gone.** The server is the launcher
  service's display. If it stops reading, the service's writes block,
  and ViewWire's `serve` gives up after 30 s.
- **How long, how many, and how large.** Each user session holds
  memory for as long as it runs. Two idle sessions on the owner's
  server, with the launcher app and the system UI, held 24 and 45 MiB
  (`memory.current` of their `launcher-N`, read on 2026-12-31). An app
  may take up to 256 MiB, and the machine has no swap.

| What a new display gets | For | Against |
|---|---|---|
| A snapshot: the launcher service's own session in ViewWire keeps a mirror of every layer and property it has sent, and sends a new display one transaction that makes it | Nothing changes in any app; general to ViewWire, where a resumed session is listed as not done | The mirror's memory, about the size of the display's scene graph; a ViewWire change |
| A mirror in the server's relay | The launcher service is unchanged | The server decodes what it only relays today, and Protocol Buffers decoding is where the security review found memory blown up ~600 times |
| Each app is told to start over, with a new message | No mirror | Every app, ports in C included, must rebuild without losing its state; the home app's animations restart |

| How long a detached user session runs | For | Against |
|---|---|---|
| No limit, until the user signs out of it, the administrator ends it, or the server restarts | What "things run for a long time" needs: an agent that works while the user is away | Memory held by users who never come back |
| A time, such as a day | Memory comes back | An agent's work stops at an arbitrary hour |
| No limit while the machine has memory; the session idle longest is ended first under pressure | Uses what there is | Which session ends depends on others; harder to explain |

**Recommendation.**

- **A snapshot from the launcher service.** ViewWire's `Session` gets a
  mirror of the scene it sent, and a way to be given a new display:
  it sends the snapshot, then carries on. A layer's animation in flight
  is sent at its end value. The new display's viewport and capabilities
  arrive first, as on any connection, and the launcher service lays out
  again for them, as on a rotation.
- **The server tells the service**: a control descriptor between the
  server and its launcher service, as the system channel is between the
  service and an app, carries `detached` and `attached`. While detached
  the service sends nothing, so nothing blocks; its apps keep running.
- **One display at a time** in v1.0. A second connection of the same
  user takes the session over, and the first display says that it was
  opened elsewhere, as `tmux attach -d` does. Several displays at once
  stay [question 4](#4-how-do-several-displays-share-one-launcher-process).
- **No time limit** for an account's detached session, and a limit of
  memory for each user's whole session, with the cgroup `launcher-N`
  that the server already makes: `memory.max`, and `memory.high` below
  it, so that the kernel reclaims before it kills. The server takes at
  most a number of user sessions, a flag with a default; past it, a new
  sign-in is told the server is full.
- **A restart ends every user session**, an upgrade's included, and the
  display says so; apps keep what matters in storage
  ([question 20](#20-where-does-an-app-keep-a-users-data)). Keeping
  processes across a restart, in a daemon apart from the web server
  ([TODO](../TODO.md), "A server daemon of its own"), is not for v1.0.

## 20. Where does an app keep a user's data?

**Raised:** 2026-12-31, for v1.0. [Question 9](#9-how-do-apps-share-a-users-home-directory)
asks how apps share a home directory; this asks what each app gets of
its own.

Calendar, Reminders, and Notes keep their data in memory, kept alive by
running until the launcher service ends
([design decision 27](design-decisions.md#27-an-app-that-keeps-data-in-memory-runs-until-the-launcher-service-ends)),
which the owner decided as a workaround. The Terminal's home is a tmpfs
of 32 MiB. An AI-generated app has only memory
([design decision 38](design-decisions.md#38-a-field-under-an-ai-generated-app-changes-it-from-its-files-as-they-are-through-the-same-tools)).
Settings are a store in SQLite, in memory, behind a trait made so that
it can become a file of each user's
([design decision 31](design-decisions.md#31-every-apps-settings-are-app-key-value-in-one-store-that-the-system-keeps)).

| Form | For | Against |
|---|---|---|
| A store that the service keeps, over the system channel: documents of JSON, each `(collection, id)`, in a SQLite file of the user's for each app, with the permission `storage` | The service counts every byte, so a quota is exact; it can be listed, exported, backed up, and synced by the system; an app that is not trusted gets storage without a writable file system; the native apps already key their objects by UUID ([decision 28](design-decisions.md#28-apps-are-mcp-servers-and-an-agent-reaches-them-through-a-system-service)) | A new area of the channel, and a document is at most what one message carries, 64 KiB; no SQL for the app |
| A writable directory for each app, bound into its sandbox | What a program expects, a port above all: a home, dotfiles, an SQLite file of its own | A quota on a directory needs the kernel's quotas, which take a capability the service does not have, so it would be measured, not enforced; the system cannot read the data |
| Both: the store for the native and AI-generated apps, a directory for a port that declares one | Each kind gets what it can use | Two mechanisms |

What is open beyond the form: the quota of each app and each user, how
a user's data is exported and deleted, how it is backed up while the
server runs, and what happens to an app's data when the app is
removed from the registry or an AI-generated app is deleted.

**Recommendation.** Both. The area `storage` for the native apps and for
AI-generated apps, which then keep their data across a new version;
a directory under the user's for a port whose registry entry asks for
one, bound at its home, measured and shown; past its share the user is
told, and an enforced limit waits for the kernel's quotas. Settings move to the
user's directory unchanged. Google Calendar sync then fits as a
process of the system's, as the fetcher is, that holds the user's
Google token and reconciles Calendar's documents with Google's events;
Calendar hears a change as from any writer. The design is in
[Accounts and user sessions](accounts-and-sessions.md#an-apps-data).

## 21. How are users kept apart on one server?

**Raised:** 2026-12-31, for v1.0. Narrows
[question 2](#2-which-linux-user-does-each-process-run-as) to users.

Each user has a launcher service of their own, so no process holds two
users' state
([design decision 3](design-decisions.md#3-one-process-per-user-and-one-per-user-and-app)).
But every launcher service runs as the Linux user `wireos`, unsandboxed:
one that is compromised, through the JSON it parses from apps or the
messages it validates, could read every user's directory under the
state directory, and an app that escaped its sandbox lands there.

| Option | For | Against |
|---|---|---|
| One Linux user, and each launcher service opens only its user's directory | Nothing new | The boundary is the service's code, not the kernel |
| One Linux user, and each launcher service in a sandbox of its own: bubblewrap with its user's directory, `/opt/wireos` read-only, and its cgroup | The kernel keeps a compromised service to one user's data; needs no root, as decision 29 requires | Bubblewrap inside bubblewrap, for each app, must be shown to work under the unit's filters; the service's own binds, such as the generator's kit and the runtime's libraries, must all be listed |
| A Linux user for each account | The kernel's oldest boundary; file ownership shows whose a file is | Making users and switching to them needs root or a setuid helper, against the unit's `NoNewPrivileges` and empty capability set; an account made on the web becomes an entry in `/etc/passwd` |
| A virtual machine or container for each user | The strongest boundary, for many tenants | Memory and start time for each user; a different deployment |

**Recommendation.** A sandbox around each launcher service, after an
experiment shows that nested bubblewrap works in the installed unit;
until then, the first row, with the account's directory the only one a
service is given by path. A Linux user or a VM for each user waits for
a server with many tenants.

## 22. What does the public demo do with users?

**Raised:** 2026-12-31, for v1.0.

demo.wireos.dev lets anyone in, keeps nothing, and says so in a notice
as the launcher service starts (`WIREOS_DEMO=1`).
`start-world.sh --demo` and `install-world.sh --demo` already say that
a demo is to leave out registration and login. With user sessions that
outlive a connection, a demo visitor's reload could keep their apps,
and an attacker's thousand connections could keep a thousand sessions.

| Option | For | Against |
|---|---|---|
| As today: each connection a new anonymous session, ended with it | Nothing held | A reload loses everything |
| An anonymous cookie, and the session kept a short time after the connection ends | A reload, or a phone that locks, keeps the visitor's apps | Memory held for that time; a limit for each address and in all is needed |
| Registration on the demo | A visitor can come back | Data of strangers on the owner's server, to protect and to delete |

**Recommendation.** An anonymous cookie with a random ID and no account,
a detached session kept for two minutes, nothing written to the state
directory, and limits on how many sessions run in all and for each
address. The demo has no sign-in page.

## 23. What do sign-ins add to the attack surface?

**Raised:** 2026-12-31, for v1.0.

Today the WebSocket at `/ws` is refused only from another origin
(`origin::tests`), and anyone else gets a launcher service. With
accounts:

- **The cookie is the user.** It is `HttpOnly`, `SameSite=Lax`, and,
  over HTTPS, `Secure` with the `__Host-` prefix, which requires `Path=/`
  and no `Domain`
  ([RFC 6265bis](https://httpwg.org/http-extensions/draft-ietf-httpbis-rfc6265bis.html)).
  Over plain HTTP it cannot be `Secure`. Its token is random, kept on
  the server as a hash, made anew at each sign-in, and its lifetime is
  capped at 400 days, the limit RFC 6265bis lets a browser keep.
- **Cross-site requests.** The WebSocket keeps its origin check, which
  is what stops another site from opening a session with the user's
  cookie. Every form `POST` checks `Origin` the same way; nothing
  changes on a `GET`.
- **Guessing.** Attempts are limited for each account and each address;
  NIST asks that consecutive failures be limited to at most 100
  ([SP 800-63B-4, 3.2.2](https://pages.nist.gov/800-63-4/sp800-63b.html)).
  Argon2id at OWASP's minimum takes 19 MiB for each hash, so the
  number of hashes at once is bounded too, or a flood of sign-ins is a
  flood of memory. Behind a proxy the address is the proxy's unless the
  server is told to trust `X-Forwarded-For` from it.
- **Plain HTTP.** A password over plain HTTP on a network is readable
  by anyone on it.
- **The user's own OpenRouter API key**, to be stored for the user,
  encrypted at rest, as the owner decided on 2026-12-30: with what
  key, and where that key is.
- **Being framed.** The sign-in page and the display's page are sent
  with `Content-Security-Policy: frame-ancestors 'none'`.

What is open:

- **Plain HTTP beyond loopback**: refuse to show the sign-in page, warn
  on it, or allow it.
- **The key that encrypts users' secrets**: a file of the state
  directory, which a backup of it carries; a credential beside the
  model's key, under `/opt/wireos/etc`, outside the state directory; or
  a key derived from the user's password, which a passkey does not
  have and which the server lacks while the user is away, when an
  agent may need the secret.
- **Signing out**: whether it ends the user session too, or only the
  browser's sign-in.

**Recommendation.** Warn on the sign-in page, in words, when it is
served over plain HTTP to an address that is not loopback, and allow
it: a LAN at home is how a local run is used, and the failure is said,
not hidden. Encrypt users' secrets with a key that systemd gives as a
credential, `/opt/wireos/etc/state.key`, and `.config/state.key` in a
checkout, so that a copy of the state directory alone reveals no
secret. Signing out ends the browser's sign-in; "Sign out and close
all apps" ends the session too.

## 26. Can an assistant outside WireOS, such as Grok's app, use its apps over MCP?

Raised by the owner on 2026-12-31: if all of WireOS were reached over
MCP, could the Grok app on an Android phone operate it? (Numbers 16 to
25 are taken by the drafts on the branches `1.0/accounts` and
`1.1/apps`.)

Question 15 is a coding agent that develops apps; this one is a user's
own assistant that uses them, in place of the prompt field under an
app. It is the reverse of
[decision 34](design-decisions.md#34-a-model-is-reached-by-an-agent-process-of-the-systems-and-acts-only-through-the-launcher-services-tools):
the model is not the system's, and the user talks to it outside WireOS.

What is there already: an app declares its tools over the system
channel, and the agent calls them only through the launcher service.
An MCP endpoint would answer `tools/list` and `tools/call` with the
same tools, the built-in apps' and an AI-generated app's alike, so an
app a user has just had written is one the assistant can use.

What third-party guides say of Grok, not checked against xAI's own
documentation or on a phone: it takes a custom remote MCP server over
Streamable HTTP at a public HTTPS address, on paid plans, added at
grok.com; whether the Android app can add one, or only use one added
on the web, they disagree.

What is open:

- **A session with no display.** An app lives only while a display is
  connected; a call from the assistant comes when none is. It needs
  sessions that outlive the WebSocket connection, and apps that run
  with no display, v1.0's work.
- **Authentication.** MCP's authorization is OAuth 2.1, and a connector
  asks for it: it needs users to sign in, v1.0's work too, and a token
  scoped to one user's session.
- **Confirmation.** A tool that writes asks the user on the app's
  screen today, "Add this reminder?", and there is no screen. MCP's
  elicitation would ask in the assistant, if the assistant supports it;
  or the user grants a tool in advance, in the permission store that
  the plan for permissions proposes; or a write is refused while no
  display is connected.
- **Privacy and injection.** The user's calendar, reminders, and notes
  go to the assistant's provider, and the model's context is not the
  system's: what it was told by a web page or an email reaches the
  tools. [Security](security.md) must say what is protected, and the
  user must see which assistant may call which app.
- **What WireOS is then.** With every action over MCP and nothing
  drawn, WireOS is one more MCP server, and UI streaming, its reason to
  exist, is unused. A mixed design keeps it: the assistant acts over
  MCP, and a result carries a link that opens the app on a display,
  where the user sees and changes what was done.

A first experiment, once v1.0's sign-in and sessions are there: an
endpoint at `/mcp` that offers Reminders' tools only, refuses a write
while no display is connected, and is tried from Grok on the web and
on Android.
