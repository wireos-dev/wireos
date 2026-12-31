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
