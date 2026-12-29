# Unified settings

How a user's settings are kept, for every app in one place: the apps
that come with the system, and the ports of Linux software, which have
settings files of their own. Settings are the **user's**, not a
device's or an app's: the same on every device the user connects
from, and in one store that every app's settings are part of, so that
what is set once, such as the text size of the system, holds in every
app that follows it. A draft for 0.8.0; the decision is
[design decision 31](design-decisions.md#31-every-apps-settings-are-app-key-value-in-one-store-that-the-system-keeps),
and what is not decided is in
[open question 11](open-questions.md#11-what-of-unified-settings-is-not-decided).

## Where it comes from

The idea is old. SunView's defaults database, in SunOS 3.0 (1986),
kept every program's options in one file of the user's, `~/.defaults`,
which one tool, `defaultsedit`, showed and changed for all of them.
NeXTSTEP (1989) made it a store of (application, key) → value, the
defaults database that its `defaults` command reads and writes, and
that macOS keeps as `NSUserDefaults`. Linux has no such thing: each
program has a file of its own, in a format of its own, under
`~/.config` or elsewhere, and a settings app of a desktop reaches only
the programs written for that desktop.

WireOS can do what neither could: it starts every app, ports included,
so it can hand each one its settings in the form it reads, whatever
that is.

## The model

A setting is **(app, key) → value**:

- **App** is the app's ID in the registry, such as `notes` or
  `linux-ports/ghostty`. `system` is the system's own, such as the
  text size every app starts with.
- **Key** is a name of the app's, of letters, digits, `.`, `_`, and
  `-`, at most 64 bytes, such as `fontSize` or `theme`.
- **Value** is JSON: a boolean, a number, or a string. No objects and
  no arrays, so that every setting is one control in the Settings app,
  and a port's adapter can write it into any format.

Every setting is **declared** by its app before it can be set: its
type, its bounds, its default, and what the Settings app calls it. A
value is checked against the declaration when it is set, by the
system, so an app reads only values it declared, and a value it does
not know never reaches it. A setting the user has not set has its
default, and the store keeps only what the user set.

```json
{
  "app": "notes",
  "settings": [
    {
      "key": "fontSize",
      "title": "Text Size",
      "description": "The size of a note's body text.",
      "type": "integer",
      "minimum": 12,
      "maximum": 28,
      "default": 16
    },
    {
      "key": "newNoteStartsWith",
      "title": "New Notes Start With",
      "type": "string",
      "enum": ["title", "heading", "body"],
      "enumTitles": ["Title", "Heading", "Body"],
      "default": "title"
    }
  ]
}
```

The types are those of `wireos/mcp`'s schemas
([design decision 28](design-decisions.md#28-apps-are-mcp-servers-and-an-agent-reaches-them-through-a-system-service)),
fewer: `boolean`; `integer` and `number`, with `minimum`, `maximum`,
and `step`; and `string`, with `maxLength`, or an `enum` with its
titles, which the Settings app shows as a choice. At most 64 settings
for an app, and a string value of at most 1,024 bytes.

## Where a declaration comes from

A declaration is a file that comes with the app, not a message from it,
so that the Settings app shows the settings of an app that does not
run, and so that a port, which does not speak the system channel,
declares them as well:

- **An app of a repository of apps**, such as Notes: its repository's
  `scripts/build.sh DIR` puts `DIR/settings/PROGRAM.json` beside
  `DIR/bin/PROGRAM`. That adds one thing to what the scripts here know
  of a repository
  ([design decision 10](design-decisions.md#10-every-repository-is-built-and-checked-through-three-scripts)).
- **A port**: its recipe in `linux-ports` declares its settings and
  its **adapter** (below) in its `port.toml`, and the build copies
  them into the image's `manifest.toml`, which the launcher service
  reads already ([image.rs](../crates/wireos-launcher/src/image.rs)).

The launcher service reads every declaration when it starts, and
refuses one that is malformed, with a line in the log: the app then
has no settings, and runs.

## Where the values are kept

The store is the user's, on the server, where the apps run: a device
holds none of it, so a user who connects from an iPad and then from a
Mac finds the same settings, as they find the same apps. Syncing with
other servers and other tools, such as over WebDAV, is
[open](open-questions.md#11-what-of-unified-settings-is-not-decided).

The launcher service keeps the store, in SQLite, one table of rows
(app, key, value, when it was set). Until users can log in, the store
is in memory and lasts as long as the connection, as the apps' own data
does today
([design decision 27](design-decisions.md#27-an-app-that-keeps-data-in-memory-runs-until-the-launcher-service-ends)):
the server has no user to keep a file for, and on a public demo a file
of the server's would be every visitor's at once. Once there are users,
it is a file of each user's, which is a matter of where it is opened,
not of its form.

SQLite rather than a JSON file: a change is one row written in a
transaction, not the whole file again, and a crash mid-write leaves the
last good state. It is the form the apps keep their data in already.

## When a declaration changes

An app's declaration changes from one version to the next, and the
store keeps what the user set under the old one. Each value is
reconciled with the declaration as it is read, and nothing is lost by
reading:

| What changed | What the app gets |
|---|---|
| A setting was added | Its default |
| A setting was removed | Nothing; the user's value stays in the store, unseen, and is the user's again if a later version declares the key once more |
| A number's bounds or step changed | The user's value, clamped into the new bounds and moved to the nearest step: a text size of 30 is 28 when the maximum becomes 28, not the default |
| A string's longest length shrank, or an enum lost the value | The default |
| A setting's type changed | The default |
| The default changed | The new default, for a user who had not set it; the user's value, for one who had |

A value the declaration no longer admits is kept as it was in the
store, so that going back to an earlier version restores it. Setting a
value replaces it; resetting removes it.

## How a native app uses it

Over the system channel, with the permission `settings`, an app reads
and changes its own settings and no other app's:

| Message | What it does |
|---|---|
| `settings.get` | The app's settings: every key it declared, with the user's value or the default |
| `settings.set {key, value}` | Sets one, after checking it against the declaration; an app that offers a setting in its own UI sets it so |
| event `settings.changed {key, value}` | A setting of the app's changed, in the Settings app or by `settings.set` of the app's own |

`wireos`, the TypeScript package, gives an app its settings as an
object it reads and is told of changes to, so that Notes' body text
follows `fontSize` as it is moved, without being opened again.

## How a port is adapted

A port is Linux software, which reads its settings from a file, its
command line, or its environment, and knows nothing of WireOS. Its
recipe says how each setting reaches it, and the launcher service does
that as it starts the port:

```toml
[[settings]]
key = "fontSize"
title = "Font Size"
type = "integer"
minimum = 8
maximum = 32
default = 13

[[settings]]
key = "theme"
title = "Theme"
type = "string"
# The choices are the names of the files in this directory of the
# image, read as the port starts, at most 4,096; "" is Ghostty's own
# colors, which are no file.
enumFrom = "/usr/share/ghostty/themes"
enumDefaultTitle = "Ghostty's Colors"
default = ""

[adapter]
# A file in the port's sandbox, written before the program starts.
file = "/home/app/.config/ghostty/config"
format = "key-value"          # one "name = value" line for each setting
names = { fontSize = "font-size", theme = "theme" }
# What a change does while the port runs: "restart" it, send it a
# "signal", or "none", for the next time it starts.
on-change = { signal = "SIGUSR2" }
```

The formats are few and are the service's, so that a recipe declares,
and never runs code to write its file: `key-value` (`name = value`,
as Ghostty's and many programs' files are), `ini` (sections from
dotted names), `json`, `environment` (variables), and `arguments`
(options on the command line). A value is written escaped for its
format, and a string with a newline or a control character is refused
when it is set, so that no setting can add a line of its own to a file.

The file is made by the service, outside the sandbox, and bound into
it read-only, as a file of its own at that path: the port reads it as
its own settings file and cannot change it. A port's own UI sets
the unified setting too: the Terminal has a system channel already, for
its system menu, and with the permission `settings` its menu's font
size and theme call `settings.set`, so a pick there is the user's
setting, in the Settings app and the next time it starts.

A choice among many, such as Ghostty's 1,244 themes, is an `enum` whose
values come from a directory of the image, `enumFrom`, read when the
port starts and bounded as the port bounds its own files; the Settings
app shows it as a list with a search field.

## The Settings app

An app of the system, in `apps/settings`, in TypeScript and made of
widgets. It lists the apps that declared settings, and shows each
one's as controls: a toggle for a boolean, a stepper or a slider for a
number, a choice for an enum, a field for a string, and Reset for one
the user set. Each app's page ends with **Restore Defaults**, as the keyboard
shortcuts of macOS's System Settings do, which resets every setting of
that app the user set. It has the permission `settingsEditor`, which no other
app has: `settings.apps`, every declaration and value,
`settings.setFor {app, key, value}`, `settings.resetFor {app, key}`,
and `settings.resetApp {app}`.

An app's system menu may have **Settings…**, which the system adds and
which opens the Settings app at that app.

## The first settings

- **Notes:** the size of the body text, which the user asked for, and
  what a new note starts with.
- **Calendar:** the first day of the week and whether hours are of 12
  or 24, each "as the region says" or one of its own, and how long a new
  event lasts.
- **Reminders:** whether completed reminders are shown, and the time
  of day an alarm on a day goes off.
- **The Terminal**, `linux-ports/ghostty`: its font size and theme,
  through its adapter, as the example above, and set from its system
  menu as well.
- **System:** the text size apps start with.

## Security

- Settings are untrusted input to the service from two sides: what an
  app sets, and what a declaration says. Both are checked and bounded,
  as the system channel's messages are.
- An app sees only its own settings. Which apps a user has, and how
  each is set, says much about the user; no app but the Settings app
  reads another's.
- A port's adapter is data, not code, and its file is bound read-only:
  a compromised port cannot rewrite its settings to be read by the next
  start, nor reach another app's.
- An agent reaching apps through MCP
  ([design decision 30](design-decisions.md#30-mcp-travels-on-the-system-channel-and-the-launcher-service-merges-the-apps-tools))
  gets no tool for settings yet: what an agent may change for the user
  is part of open question 10.
