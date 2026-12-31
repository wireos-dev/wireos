# Files and Mail (a draft, for v1.1)

**Status:** a draft for the owner to review, written 2026-12-31 on the
branch `1.1/apps`. Nothing here is implemented or decided. It depends
on v1.0's accounts and user sessions, drafted on the branch
`1.0/accounts` in `docs/accounts-and-sessions.md` and in its open
questions 16 to 23, which are not decided either; the questions here
are numbered from 24 so as not to collide with them.

The owner asked on 2026-12-31 for four apps for v1.1: Files, Clock and
Timer, Weather, and Mail. Clock and Weather need nothing new of the
system and are built on the same branch. Files and Mail need what v1.0
adds, storage of each user's that outlives a connection, and Mail
needs more: a secret of the user's, a network beyond `https` GET, and
an agent that reads text written by strangers.

## What each needs of v1.0

| Needs | Files | Mail |
|---|---|---|
| Storage of the user's that outlives a connection ([v1.0 question 18](https://github.com/wireos-dev/wireos/blob/1.0/accounts/docs/open-questions.md#18-where-are-accounts-and-a-users-data-kept), [20](https://github.com/wireos-dev/wireos/blob/1.0/accounts/docs/open-questions.md#20-where-does-an-app-keep-a-users-data)) | The files themselves | A cache of messages, and drafts |
| A user session that outlives the connection ([v1.0 question 19](https://github.com/wireos-dev/wireos/blob/1.0/accounts/docs/open-questions.md#19-what-is-a-user-session-that-outlives-the-connection)) | No | To be told of new mail, and for an agent that watches it |
| A secret of the user's, encrypted at rest ([v1.0 question 23](https://github.com/wireos-dev/wireos/blob/1.0/accounts/docs/open-questions.md#23-what-do-sign-ins-add-to-the-attack-surface)) | No | The account's password or OAuth token |
| A network beyond the fetcher | No | IMAP and SMTP, or an API over HTTPS with a credential |
| ViewWire: files between the device and the server | Upload and download | Attachments |

Neither is worth building before v1.0's storage: data that is lost on
a reload is no file system and no mailbox, and the user would learn to
keep nothing in either.

## Files

### What a file is here

Today nothing of a user's is a file. Notes keeps its notes as Markdown
in memory; the Terminal's home is a tmpfs of 32 MiB, emptied with the
session; an AI-generated app has memory only; pictures fetched for an
app are PNGs under the server's runtime directory. v1.0's draft gives
each app documents in a store of the service's (`storage/PROGRAM.sqlite`)
and a port a home of its own (`files/PROGRAM/`), and leaves a home
shared between apps to
[open question 9](open-questions.md#9-how-do-apps-share-a-users-home-directory).

Files is that shared home, seen by the user: a directory of the user's,
`users/ID/home/` in v1.0's layout, which the user fills by uploading
from the device, by saving from an app, or from the Terminal, and in
which folders, names, and moves are the user's.

### Options

[Open question 24](open-questions.md#24-what-is-the-users-file-system-and-how-does-files-reach-it)
has the choices and their costs. In short:

- **Who touches the files.** Files with the directory bound read-write
  into its sandbox, as a port's home is; or the service answering an
  area `files` of the system channel, so that Files, like every other
  app, never holds the directory. The second lets the service count
  bytes, refuse a path that leaves the home, and give another app one
  file the user picked, as a document picker does on iOS, without that
  app seeing the rest.
- **How bytes cross the system channel**, whose message is 64 KiB at
  most. A file of megabytes goes as a file descriptor passed over the
  socket (`SCM_RIGHTS`), which the system channel already is, or in
  chunks of a message each.
- **Between the device and the server.** ViewWire's display has no way
  to send the server a file, or to save one on the device. The web
  display can: `<input type="file">` and a download from an
  `https` URL of the server, as `/session/TOKEN/N.png` is served today.
  This is ViewWire's work, in its protocol, and a decision there.

### Recommendation

- **The area `files`**, which the service answers over the user's
  `home/`: `files.list`, `files.stat`, `files.read` and `files.write`
  with a file descriptor, `files.move`, `files.delete`,
  `files.mkdir`, and the event `files.changed`. Files has the
  permission `filesManager`, the whole home, as the Settings app has
  every setting; an app with `files` gets only what the user picked in
  a picker that the system UI draws (`files.pick`, `files.save`), as a
  handle that lasts the session.
- **The Terminal sees the same home**, bound at its home in place of
  the tmpfs, once the user allows it for the Terminal, which runs a
  shell and is the one app that can reach everything there anyway.
- **Upload and download in ViewWire**: a display event that carries a
  file the user chose, streamed to the server outside the scene's
  messages, and a command that offers the device a file to save.
- **A quota** measured, not enforced, as v1.0's draft does for a port's
  home: the kernel's disk quotas need a capability the service does not
  have.
- **Tools for the agent**: list, search by name, read text files, and
  move or rename with the user's say. Never delete without asking, and
  never more than one folder's worth in one question.

Before v1.0 a Files app could be shown on the session's tmpfs, saying
on its screen that nothing is kept; that is a demo, not the app, and
is not recommended.

## Mail

### What the user expects

A mailbox of an account they already have, Gmail, iCloud, Fastmail, or
their company's: read, search, reply, write, attach, and be told of new
mail. And from the "direction under discussion" in CLAUDE.md, an agent
that watches the mailbox while the user is away, which is the case
that makes a server in the cloud worth it.

### Options

[Open question 25](open-questions.md#25-how-does-mail-reach-a-users-mailbox-and-what-may-an-agent-do-with-it)
has the choices. In short:

- **The protocol.** IMAP (port 993) and SMTP submission (465 or 587)
  reach every provider; JMAP is HTTPS but few providers offer it;
  Gmail's API and Microsoft Graph are HTTPS with OAuth only. Google
  turned off IMAP and SMTP with a password, "less secure apps", for
  every Google account on 2025-03-14, leaving OAuth and app passwords
  ([Google](https://knowledge.workspace.google.com/admin/sync/transition-from-less-secure-apps-to-oauth)).
- **Who holds the credential.** Not the Mail app: it parses HTML mail
  from strangers, the most attacked input there is. A process of the
  system's, as the fetcher and the agent are, started in its own
  sandbox with a network to the provider's hosts alone, holds the
  user's secret and speaks the protocol; the app asks it, over an area
  `mail` of the system channel, for folders, headers, a message, and to
  send.
- **Gmail with OAuth** fits v1.0's sign-in with Google, which the
  owner wants for Google Calendar's sync. But Gmail's scopes are
  restricted: an app that keeps or passes Gmail data through a server
  needs a security assessment by an assessor Google names, every 12
  months, unless its users are a few people its developer knows, or
  one Workspace organization
  ([Google](https://developers.google.com/identity/protocols/oauth2/production-readiness/restricted-scope-verification)).
  Each installation of WireOS would register its own OAuth client, as
  its owner's own app.
- **The agent and mail.** A message is text that a stranger chose. An
  agent that reads it with tools that send mail, fetch URLs, or change
  other apps can be told by that text to do so: prompt injection. The
  system must assume that every message is hostile.

### Recommendation

- **A mail process of the system's, `wireos-mail`**, in Rust, started
  for a user who has an account, in bubblewrap with a network as the
  fetcher is, allowed to reach only the hosts of the user's accounts,
  public addresses only. It holds the credential from the user's
  `secrets.sqlite` and never gives it to an app or the agent. IMAP and
  SMTP first, with an app password, which reaches iCloud, Fastmail,
  Gmail with 2-Step Verification, and most others; OAuth for Google
  with v1.0's Google sign-in, for an installation whose owner registers
  a client.
- **The Mail app draws; it does not fetch.** HTML mail is turned into
  ViewWire's widgets by the mail process or the app with no network,
  never shown as a page, so a message cannot load a tracking pixel or
  a script. Remote pictures are shown only when the user asks, through
  the fetcher.
- **Its storage** is v1.0's area `storage`, for the headers and bodies
  read, so that a mailbox opens at once; IMAP IDLE, which tells of new
  mail, runs in the mail process for as long as the user session runs.
- **The agent's tools**: list, search, and read messages, and write a
  draft, freely; sending always asks the user, showing every recipient
  and the whole body, and is refused while the conversation holds text
  from a message unless the user typed the request. A message's text is
  given to the model marked as untrusted, and in that conversation the
  agent has no tool that reaches the internet or another app's data.
- **Notifications** while the user is away wait for a way to reach
  the user's device, which WireOS has none of yet: Web Push from the
  display's page is the candidate.

## Steps

In [TODO.md](../TODO.md), under v1.1:

1. Decide questions 24 and 25 (owner).
2. After v1.0's storage: ViewWire's upload and download; the area
   `files`; Files; the picker in the system UI.
3. After v1.0's secrets and sessions: `wireos-mail` with IMAP and
   SMTP; the area `mail`; the Mail app; its tools; OAuth for Google.
