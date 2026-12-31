# Accounts and user sessions

> **A draft, for v1.0, pending the owner's decisions.** Nothing here is
> built or decided. It is the design recommended in
> [open questions 16 to 23](open-questions.md#16-how-does-a-user-sign-in),
> written end to end so that the choices can be judged together; each
> section names the question it depends on. Where a question is decided
> otherwise, the section changes with it.

WireOS v0.9 has no users: every WebSocket connection gets a launcher
service of its own, and its apps, settings, and data die with the
connection. v1.0 is to let a person register, sign in, find their apps
running where they left them, from any device, and find their data
again after a restart
([principle 5](philosophy.md#5-a-users-session-outlives-a-connection)).
Google Calendar sync comes later, and the design leaves a place for it.

The same design serves a local run, `scripts/start-world.sh`, and the
installed service, `scripts/install-world.sh`; where they differ, both
are said.

## Terms

- **Account**: a person known to the server, with an ID (a UUID), a
  name to sign in with, and a way to sign in. The first account is the
  **owner**, who invites the others.
- **Sign-in**: a browser's proof that it is an account, a random token
  in a cookie, kept on the server as a hash. An account has one for
  each browser it signed in from.
- **User session**: the launcher service of one account and every
  process it started, apps included. It outlives connections: it is
  **attached** while a display is connected to it and **detached**
  otherwise.
- **Connection**: one WebSocket at `/ws`. What ViewWire calls a session
  is a connection here; "session" alone is not used.

## What changes, process by process

| Process | Today | With accounts |
|---|---|---|
| Server | Starts a launcher service for each connection and kills it when the connection ends | Serves the sign-in pages; keeps `accounts.sqlite`; keeps one user session for each signed-in account, and attaches each connection to its account's; ends a session only when it is told to, or when its limits say so |
| Launcher service | Lives as long as its connection; settings in memory | Lives as long as its user session; is told by the server when a display attaches and detaches; opens its user's directory and nothing else of the state directory; sends a new display a snapshot of its scene |
| Apps | Data in memory, kept while the launcher service runs | The same, and, with the permission `storage`, documents that the service keeps in the user's directory; a port that asks gets a directory of its own as its home |
| The display, ViewWire's web display | Reconnects after 1 s forever, and the app builds its scene again | The same, and the launcher service sends the scene it has; a close that says "taken over" or "signed out" is shown and not reconnected |

Nothing changes in the sandbox of an app, in the system channel's other
areas, or in how the server relays messages.

## Signing in

Depends on [open question 16](open-questions.md#16-how-does-a-user-sign-in).

**Pages.** The server serves a few plain HTML pages, with a form and no
script but WebAuthn's, before any launcher service is started:

| Path | What it does |
|---|---|
| `/signin` | A name and a password, or a passkey where the page is a secure context; on success, sets the cookie and goes to `/` |
| `/setup/TOKEN` | Makes the owner's account. The server prints this link, with a new token each time it starts, while it has no account |
| `/invite/TOKEN` | Makes an account, from an invitation that the owner made |
| `/reset/TOKEN` | Sets a new password, from a link that the administrator made with a command |
| `/signout` | A form: ends this browser's sign-in, or, with "Sign out and close all apps", the user session too |

`/` serves the display's page to a browser that is signed in, and sends
any other to `/signin`. A form `POST` is refused unless its `Origin` is
the server's own, as the WebSocket is today (`origin.rs`).

**Methods.** A password in v1.0, at least `MIN_PASSWORD_CHARS`, hashed
with Argon2id; passkeys next, offered where the page is a secure
context, which is HTTPS or `localhost`. A user can have both. Google is
not a way to sign in: it is an account the user links, from the Settings
app, when Calendar sync comes, in a table of linked identities that Sign
in with Google could use later.

**Accounts are made by invitation.** The owner makes an invitation in
the Settings app, a link valid for `INVITE_LIFETIME`, and sends it as
they like. `--registration open` lets anyone make an account; it is off
by default and refused with `--demo`.

**Getting back in.** No mail is sent. The administrator runs
`wireos-server account reset NAME`, which prints a `/reset/` link valid
for `RESET_LINK_LIFETIME`; on a local run the developer is the
administrator.

**The cookie.** `__Host-wireos-PORT` over HTTPS, with `Secure`,
`HttpOnly`, `SameSite=Lax`, and `Path=/`; `wireos-PORT` over plain
HTTP, without `Secure`. The port is in the name so that two servers on
one machine, such as a checkout on 8080 and its copy on 8082, do not
overwrite each other's: cookies do not tell ports apart. The token is
`SIGN_IN_TOKEN_BYTES` from the kernel's random source; the server keeps
its SHA-256, so that a copy of `accounts.sqlite` signs nobody in. A
sign-in ends after `SIGN_IN_IDLE_LIFETIME` without use, and in any case
after `SIGN_IN_MAX_LIFETIME`.

**Guessing.** After `SIGN_IN_FAILURES_BEFORE_DELAY` failures for one
account, or from one address, each further attempt waits twice as long
as the one before, up to `SIGN_IN_MAX_DELAY`; after
`SIGN_IN_FAILURES_BEFORE_LOCK` in a row, the account's password is
disabled until the administrator resets it. At most
`MAX_CONCURRENT_HASHES` passwords are hashed at once. The address is
the peer's, or, with `--trusted-proxy ADDRESS`, the last address of
`X-Forwarded-For` that the proxy at that address added.

**Plain HTTP beyond loopback** shows the sign-in page with a warning in
words that the password crosses the network readable
([open question 23](open-questions.md#23-what-do-sign-ins-add-to-the-attack-surface)).

### A local run

Depends on [open question 17](open-questions.md#17-does-a-local-run-sign-in).

The same accounts, in the checkout's `.state/`. The first time, the
server prints the `/setup/` link, and the developer makes the owner's
account. After that, `start-world.sh` prints, beside the address, a
link that signs a browser in as the owner, once, within
`LOCAL_SIGN_IN_LINK_LIFETIME`: it asks the server for it with
`wireos-server account link`, which reads the state directory as the
server's own user does.

`WIREOS_AUTH=none` runs with one account, made if it is not there, and
no sign-in, for tests and development, as `WIREOS_SANDBOX=none` and
`WIREOS_LIMITS=none` do. The server refuses it on an address that is
not loopback.

### The public demo

Depends on [open question 22](open-questions.md#22-what-does-the-public-demo-do-with-users).

`--demo` has no sign-in page and no account. A browser is given an
anonymous cookie, a random ID with no row in `accounts.sqlite`, and its
user session is kept for `DEMO_DETACHED_LIFETIME` after its connection
ends, so that a reload keeps the visitor's apps. Nothing of it is
written to the state directory: its settings and storage stay in
memory, as in v0.9. At most `MAX_DEMO_SESSIONS` run, and
`MAX_DEMO_SESSIONS_PER_ADDRESS` for one address; past either, the page
says that the demo is full.

## Where the data is

Depends on [open question 18](open-questions.md#18-where-are-accounts-and-a-users-data-kept).

The server is given a state directory with `--state-dir`, and does not
start without one, unless `WIREOS_AUTH=none` or `--demo` says to keep
nothing:

- **Installed**: `/var/lib/wireos`, which the unit makes with
  `StateDirectory=wireos` and `StateDirectoryMode=0700`, owned by
  `wireos`, writable under `ProtectSystem=strict`. It is the service's
  data, not the installation's: upgrades and rollbacks share it, and
  `uninstall-world.sh` leaves it and says where it is, unless
  `--purge` is given.
- **A local run**: `.state/` at the top of the checkout, which
  `start-world.sh` passes. git ignores it, `scripts/check-tracked.sh`
  refuses it, `make-clean.sh` keeps it, and `make-distclean.sh` asks
  before removing it.

```
STATE/
├── accounts.sqlite           the server's alone: accounts, passwords'
│                             hashes, passkeys, sign-ins' hashes,
│                             invitations, linked identities
└── users/
    └── ACCOUNT-ID/           mode 700; only this account's launcher
        │                     service is given it
        ├── settings.sqlite   decision 31's store, as it is
        ├── secrets.sqlite    the user's own OpenRouter API key, and
        │                     later the Google token, encrypted
        ├── storage/
        │   └── PROGRAM.sqlite    each app's documents
        ├── files/
        │   └── PROGRAM/      the home of a port that asks for one
        └── generated/
            └── APP-ID/       an AI-generated app the user kept: its
                              files and the bundles of its versions
```

The pictures fetched for a connection stay where they are, in a
directory of the server's runtime directory removed when the user
session ends: they can be fetched again.

**Secrets** are encrypted with AES-256-GCM under a key that is not in
the state directory: `/opt/wireos/etc/state.key`, root's, given to the
service with `LoadCredential=` as the model's key is, and
`.config/state.key` in a checkout. A backup of the state directory alone
holds no secret in the clear. It does not protect a secret from the
server or a launcher service that runs, which must use it while the
user is away.

## A user session

Depends on [open question 19](open-questions.md#19-what-is-a-user-session-that-outlives-the-connection).

```
          sign in            connect /ws         connection ends
 browser ─────────► cookie ─────────────► attached ───────────────► detached
                                             ▲                         │
                                             └──── connect /ws ────────┘
                                                   (same account)
     detached or attached ──► ended: sign out and close all apps,
                              the administrator, a limit, a restart
```

**Attaching.** A WebSocket upgrade with a valid sign-in finds its
account's user session, or starts one: a launcher service in the cgroup
`launcher-N`, as today, given its user's directory. A connection
without a valid sign-in is accepted and closed at once with the close
code `CLOSE_SIGN_IN`, so that the page can tell it from a network
failure, which a refused handshake cannot, and go to `/signin`.

**One display at a time.** A second connection of the same account
takes the session over: the first is closed with `CLOSE_TAKEN_OVER`,
and its page says that WireOS was opened on another device, and offers
to take it back, instead of reconnecting by itself. Several displays at
once remain [open question 4](open-questions.md#4-how-do-several-displays-share-one-launcher-process).

**The control channel.** The server starts the launcher service with a
second descriptor, as the service gives an app its system channel, on
which the server sends JSON-RPC notifications:

| Notification | When | The service |
|---|---|---|
| `session.attached` | A display connected | Waits for its viewport and capabilities, which come first on the stream, then sends the snapshot |
| `session.detached` | The connection ended, or went silent | Sends nothing more on the stream until it is attached again; its apps keep running |
| `session.end` with a reason | The session is ended | Closes every app and exits; the server kills the cgroup after `EXIT_TIMEOUT`, as today |

The server sends a WebSocket ping every `WS_PING_INTERVAL` on its own,
without waking the launcher service or any app, and takes a connection
that answers none within `WS_PONG_TIMEOUT` for ended. This is not
ViewWire's measure of round trips, which does not run on an idle
connection.

**The snapshot.** ViewWire's `Session`, which serves the launcher
service on its standard input, keeps a mirror of what it has sent: each
layer, its properties, its children, the keyboard focus, and the
contents of its text fields. Given a new display, it sends one
transaction that makes that scene graph, with each layer's animation in
flight at its end value, and goes on as before. The display draws it as
it draws a first frame. Nothing changes in any app: the service already
holds every app's layers, remapped, in its own scene. The new display's
viewport and capabilities may differ, a phone after an iPad, and the
service lays out again for them, as on a rotation. This is ViewWire's
work, a decision in its repository, and closes "sessions cannot be
resumed" in its
[robustness](https://github.com/wireos-dev/viewwire/blob/main/docs/robustness.md#losing-the-connection).

**Limits.** The cgroup `launcher-N` is the user's: `memory.max` of
`USER_SESSION_MEMORY_MAX`, `memory.high` at `USER_SESSION_MEMORY_HIGH`
so that the kernel reclaims before it kills, and `pids.max` of
`USER_SESSION_TASKS_MAX`; each app keeps its own limits beneath. The
out-of-memory killer then chooses within one user. The server runs at
most `--max-sessions` user sessions, `MAX_USER_SESSIONS` by default;
past it, a new one is refused with a page that says the server is full,
and the attached ones are untouched. An account's detached session has
no time limit: the work of an agent goes on while the user is away.

**A restart ends every user session**, an upgrade's included. The
display says that the system restarted; what an app put in storage is
there when it is opened again. An app's state in memory, such as a
shell's, is lost.

## An app's data

Depends on [open question 20](open-questions.md#20-where-does-an-app-keep-a-users-data).

**The area `storage`** of the system channel, for an app with the
permission `storage`: documents of JSON, each named by a collection and
an ID, in the user's `storage/PROGRAM.sqlite`, which the launcher
service opens and the app never sees.

| Request | Params | Result |
|---|---|---|
| `storage.get` | `collection`, `id` | `value` and `version`, or none |
| `storage.put` | `collection`, `id`, `value`, and `ifVersion` to refuse a write over a change it has not seen | `version` |
| `storage.delete` | `collection`, `id`, `ifVersion` | Whether there was one |
| `storage.list` | `collection`, `after`, `limit` | IDs and versions, a page at a time |

and the event `storage.changed`, with `collection`, `id`, and `version`,
when another writer changed a document, such as a sync. A collection and an ID are as an item's
ID of a system menu is; a document is at most `MAX_DOCUMENT` once
written as JSON, and an app's documents at most `APP_STORAGE_MAX`
together. Calendar, Reminders, and Notes key their objects by UUID
already, and load them from storage when they start, so that
[design decision 27](design-decisions.md#27-an-app-that-keeps-data-in-memory-runs-until-the-launcher-service-ends)'s
workaround is no longer needed for their data.

**An AI-generated app** that the user keeps has the area too, under its
generator's ID, so that its data outlives a new version of it; the
sources of its versions go to `generated/APP-ID/`.

**A port's home.** A port whose registry entry asks for a home gets
`files/PROGRAM/`, bound read-write at its home in its sandbox, in place
of the tmpfs. The kernel's disk quotas take a capability the service
does not have, so the service measures the directory when the app
starts and stops, shows the total in the Settings app, and tells the
user once it is past `APP_FILES_SHARE`. Sharing a home between apps
remains [open question 9](open-questions.md#9-how-do-apps-share-a-users-home-directory).

**Settings** are decision 31's store in `settings.sqlite`, opened
through the `Store` trait made for it; nothing else changes.

**Google Calendar sync**, later: a process of the system's, as the
fetcher is, with a network, holds the user's Google token from
`secrets.sqlite`, and reconciles Google's events with Calendar's
documents, by each event's ID and modified time. Calendar hears a change
by `storage.changed` and asks the user nothing it would not ask of an
agent's change.

**Backups and export.** The state directory is everything. SQLite can
copy a database while it is written, with its online backup; the
command `wireos-server backup DIR` does it for every file, and a
user's own export, from the Settings app, is P3.

## Keeping users apart

Depends on [open question 21](open-questions.md#21-how-are-users-kept-apart-on-one-server).

v1.0 keeps one Linux user, `wireos`, and gives each launcher service
the path of its own user's directory alone. Then, after an experiment
shows that bubblewrap nests under the unit's filters, the server starts
each launcher service in a sandbox of its own: its user's directory
read-write, `/opt/wireos` (or `out/`) read-only, its cgroup, and the
runtime directory of its pictures, so that a service that is
compromised, or an app that escaped into it, reaches one user's data.
`accounts.sqlite` is never in a launcher service's sandbox.

## The installed service and a local run

| | Installed | Local run |
|---|---|---|
| State directory | `/var/lib/wireos`, `StateDirectory=wireos`, `StateDirectoryMode=0700` | `.state/` in the checkout |
| Key of the secrets | `/opt/wireos/etc/state.key`, made by `install-world.sh` the first time, as the model's key file is, and loaded with `LoadCredential=` | `.config/state.key`, made by `start-world.sh` the first time, mode 600 |
| First account | The `/setup/` link, in the journal: `journalctl -u wireos` | The `/setup/` link, in the terminal |
| Signing in again | The sign-in page | The sign-in page, or the link `start-world.sh` prints |
| Without sign-in | Never | `WIREOS_AUTH=none`, on loopback only |
| `--demo` | Anonymous users, nothing written | The same |

`uninstall-world.sh` keeps `/var/lib/wireos`, but removes
`/opt/wireos/etc` with the rest of `/opt/wireos`, `state.key` included,
so that the secrets in a kept state directory can no longer be read;
`--purge` removes the state directory as well. A reverse proxy must pass `Host` unchanged, as today,
and `X-Forwarded-For` for the limits on guessing.

## Constants

Each is to be a named constant, with a comment saying where its number
comes from.

| Constant | Value | Where the number comes from | In |
|---|---|---|---|
| `SIGN_IN_TOKEN_BYTES` | 32 | 256 bits; OWASP's Session Management Cheat Sheet asks for at least 64 bits of entropy. Picked as a common size | `wireos-server` |
| `SIGN_IN_IDLE_LIFETIME` | 30 days | Picked: a month away from a device signs it out | `wireos-server` |
| `SIGN_IN_MAX_LIFETIME` | 400 days | The longest RFC 6265bis lets a browser keep a cookie | `wireos-server` |
| `ARGON2_MEMORY_KIB`, `ARGON2_ITERATIONS`, `ARGON2_PARALLELISM` | 19,456, 2, 1 | OWASP's Password Storage Cheat Sheet's first minimum for Argon2id | `wireos-server` |
| `MAX_CONCURRENT_HASHES` | 4 | Picked: 76 MiB of hashing at most; the time of a hash to be measured | `wireos-server` |
| `MIN_PASSWORD_CHARS` | 15 | NIST SP 800-63B-4, 3.1.1.2, for a password used alone | `wireos-server` |
| `MAX_PASSWORD_CHARS` | 256 | NIST asks to allow at least 64; picked to bound the input of a hash | `wireos-server` |
| `SIGN_IN_FAILURES_BEFORE_DELAY` | 5 | Picked: a few typos pass freely | `wireos-server` |
| `SIGN_IN_MAX_DELAY` | 15 min | Picked | `wireos-server` |
| `SIGN_IN_FAILURES_BEFORE_LOCK` | 100 | NIST SP 800-63B-4, 3.2.2: no more than 100 consecutive failures | `wireos-server` |
| `INVITE_LIFETIME` | 7 days | Picked: long enough to be read | `wireos-server` |
| `RESET_LINK_LIFETIME` | 1 hour | Picked: the administrator hands it over at once | `wireos-server` |
| `LOCAL_SIGN_IN_LINK_LIFETIME` | 10 min | Picked: opened right after `start-world.sh` prints it | `wireos-server` |
| `CLOSE_SIGN_IN`, `CLOSE_TAKEN_OVER` | 4401, 4409 | RFC 6455 keeps close codes 4000 to 4999 for private use; picked after HTTP's 401 and 409 | `wireos-server`, ViewWire's web display |
| `WS_PING_INTERVAL` | 30 s | Picked below nginx's default `proxy_read_timeout` of 60 s, so that a proxy does not close an idle connection | `wireos-server` |
| `WS_PONG_TIMEOUT` | 30 s | Picked: one interval | `wireos-server` |
| `USER_SESSION_MEMORY_MAX` | 1 GiB | Picked: four apps at their limit of 256 MiB; idle sessions measured 24 and 45 MiB. To be measured with Calendar, Reminders, Notes, and the agent | `wireos-launcher`'s `limits.rs` |
| `USER_SESSION_MEMORY_HIGH` | 7/8 of the max | Picked: room to reclaim before the killer | `limits.rs` |
| `USER_SESSION_TASKS_MAX` | 512 | Four apps at their limit of 128 | `limits.rs` |
| `MAX_USER_SESSIONS` | 32 | Picked for a machine of 32 GiB, the owner's: memory is overcommitted, since few sessions are near their limit; a flag changes it | `wireos-server` |
| `DEMO_DETACHED_LIFETIME` | 2 min | Picked: a reload, or a phone that locks for a moment | `wireos-server` |
| `MAX_DEMO_SESSIONS`, `MAX_DEMO_SESSIONS_PER_ADDRESS` | 64, 4 | Picked; to be set from the demo's machine | `wireos-server` |
| `MAX_DOCUMENT` | 48 KiB | Fits a message of the system channel, 64 KiB, with its envelope, as `net.fetch`'s text does | `system_channel/storage.rs` |
| `APP_STORAGE_MAX` | 64 MiB | Picked: Notes' text for years; to be measured | `system_channel/storage.rs` |
| `APP_FILES_SHARE` | 1 GiB | Picked: a shell's history, dotfiles, and some sources | `wireos-launcher` |

## What changes where

- **`viewwire`**: the mirror and a resumable `Session` in
  `viewwire-sdk`; the web display's handling of `CLOSE_SIGN_IN`, which
  reloads the page, and `CLOSE_TAKEN_OVER`, which shows the reason and
  does not reconnect.
- **`wireos-server`**: `accounts/` (the database, hashing, tokens, limits
  on guessing), the pages, the map of user sessions, the control
  channel, the WebSocket pings, `--state-dir`, `--max-sessions`,
  `--registration`, `--trusted-proxy`, and the commands `account` and
  `backup`.
- **`wireos-launcher`**: the control channel, the user's directory, the
  settings store as a file, the area `storage`, a port's home, and
  limits for the cgroup `launcher-N`.
- **`ts/`** and linux-ports' `lib/wireos-c`: clients of `storage`.
- **The apps**: Calendar, Reminders, and Notes keep their data in
  storage; the Settings app gets Account, with sign-out, passkeys, and
  invitations.
- **The scripts and the unit**: `StateDirectory=`, the key of the
  secrets, `--purge`, and `.state/`.
- **Documents**: decisions for each question the owner decides,
  [Security](security.md) and its list of tests, and
  [Building and running WireOS](building-and-running.md).

## Not in v1.0

Several displays of one user at once; processes that survive a restart
of the server; a Linux user or a virtual machine for each account; Sign
in with Google; mail; a user's own export; an MCP endpoint for a coding
agent outside WireOS
([open question 15](open-questions.md#15-how-does-a-coding-agent-outside-wireos-develop-and-test-its-apps)),
which would be the first user of tokens other than a browser's
sign-in, with OAuth, on the same table of accounts.
