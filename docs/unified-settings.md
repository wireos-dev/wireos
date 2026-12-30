# Unified settings

How a user's settings are kept, for every app in one place: the apps
that come with the system, and the ports of Linux software, which have
settings files of their own. Settings are the **user's**, not a
device's or an app's: the same on every device the user connects
from, and in one store that every app's settings are part of, so that
what is set once, such as a zoom level of the system, holds in every
app that follows it. Built in v0.8.0; where what was built differs
from the draft, the draft was changed and says why. The decision is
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
  model that answers the prompt field.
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
titles, which the Settings app shows as a choice, and optionally an
`enumPreviews`, a drawing of each choice ([below](#previews)). At most 64 settings
for an app, a key of at most 64 bytes, a string value of at most 1,024
bytes, and at most 64 values in an `enum`. A string with a newline, a
control character, or a separator of lines or paragraphs is refused,
as a value and as a default. A declaration is strict: a field the
service does not know is refused, so that a typo is not a setting
that silently does nothing.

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
- **A port**: its recipe in `linux-ports` has a `settings.json` of
  the same form, with its **adapter** (below), and the build copies it
  beside the image's `manifest.toml`, as `settings.json` of the
  exported image. The draft put the settings in `port.toml` and the
  manifest as `[[settings]]`; those files are `key = "value"` lines
  that a shell script reads, which cannot hold a list of settings
  without a parser of TOML in the shell, and one form for both kinds
  of app is one validator in the service.

The launcher service reads every declaration when it starts, and
refuses one that is malformed, with a line in the log: the app then
has no settings, and runs. A declaration is read only if it is a
regular file, not a link, of at most 32 KiB; a program's may not have
an adapter or `enumFrom`, which are a port's.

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
follows `fontSize` as it is moved, without being opened again
(`Settings.load`, and `Settings.local` for an app started without a
system channel, as in a test). A port in C has the same in
`lib/wireos-c` of linux-ports.

## How a port is adapted

A port is Linux software, which reads its settings from a file, its
command line, or its environment, and knows nothing of WireOS. Its
recipe says how each setting reaches it, and the launcher service does
that as it starts the port:

`ports/ghostty/settings.json`, which `scripts/make-settings.sh` of the
port writes from Ghostty's theme files, shortened here to two themes
and the elements of one preview:

```json
{
  "app": "linux-ports/ghostty",
  "settings": [
    {
      "key": "fontSize",
      "title": "Font Size",
      "type": "integer",
      "minimum": 8,
      "maximum": 32,
      "default": 15
    },
    {
      "key": "theme",
      "title": "Theme",
      "type": "string",
      "enum": ["", "Dracula"],
      "enumTitles": ["Ghostty's Colors", "Dracula"],
      "enumPreviews": [
        [{"rect":[0,0,1,1],"color":"#282c34"}, {"text":"user$ ls","at":[0.06,0.07],"size":0.13,"font":"monospace","color":"#ffffff"}],
        [{"rect":[0,0,1,1],"color":"#282a36"}, {"text":"user$ ls","at":[0.06,0.07],"size":0.13,"font":"monospace","color":"#f8f8f2"}]
      ],
      "default": ""
    }
  ],
  "adapter": {
    "file": "/home/app/.config/ghostty/config",
    "format": "key-value",
    "names": { "fontSize": "font-size", "theme": "theme" }
  }
}
```

In v0.8.0 the theme was an `enumFrom`, `"enumFrom":
"/usr/share/ghostty/themes"` with `"enumDefaultTitle": "Ghostty's
Colors"`, which makes the choices the names of the files in a
directory of the image, and "" a choice of its own that
`enumDefaultTitle` names; the default of such a setting must be "".
It was hard to choose a theme from 1,244 names, so v0.8.1 offers 27
that the owner chose, each with a preview
([design decision 33](design-decisions.md#33-a-choice-may-carry-a-preview-a-drawing-as-data-that-the-settings-app-draws-knowing-nothing-of-the-app)).
`enumFrom` stays for a later list of all of them, which no app uses
now ([TODO](../TODO.md)).

The file is in the port's home and is written before the program
starts, one `name = value` line for each setting the adapter names:

```
# Written by WireOS from the user's settings, which the Settings app changes.
font-size = 15
theme = "Ghostty's Colors"
```

A number or a boolean is written as JSON writes it, and a string in
double quotes, with `\"` and `\\` for a quote and a backslash.

The formats are few and are the service's, so that a recipe declares,
and never runs code to write its file. `key-value` (`name = value`, as
Ghostty's and many programs' files are) is the one built in v0.8.0;
`ini` (sections from dotted names), `json`, `environment` (variables),
and `arguments` (options on the command line) are to follow, each when
a port needs it ([TODO](../TODO.md)). A value is written escaped for
its format, and a string with a newline or a control character is
refused when it is set, so that no setting can add a line of its own
to a file.

The draft had the adapter say what a change does while the port runs:
restart it, send it a signal, or nothing until it starts again. That
was not built, since the one port with settings needs none of it: the
Terminal has a system channel, and hears `settings.changed` itself. A
port without one gets a change the next time it starts; the rest is in
the [TODO](../TODO.md).

The file is made by the service, outside the sandbox, and bound into
it read-only, as a file of its own at that path: the port reads it as
its own settings file and cannot change it. A port's own UI sets
the unified setting too: the Terminal has a system channel already, for
its system menu, and with the permission `settings` its menu's font
size calls `settings.set`, so a pick there is the user's setting, in
the Settings app and the next time it starts. Its theme is chosen in
the Settings app only.

A choice among many, such as all of Ghostty's 1,244 themes, can be an
`enum` whose values come from a directory of the image, `enumFrom`,
read when the
launcher service starts, with the declarations, and bounded as the
port bounds its own files: regular files only, no hidden name, no link
on the way, names of at most 64 characters that are valid strings, at
most 4,096. The Settings app shows it as a list with a search field,
asked for a page at a time.

## Previews

A choice of an `enum` may carry a preview: `enumPreviews`, as long as
`enum`, gives each value a small drawing, and the Settings app shows
the choices as a grid of cards, as many in a row as its panel holds,
each the drawing with the choice's title under it, the one chosen
ringed in the accent color; a tap picks one. Mac Terminal shows its
profiles so.

A preview is **data**, so that the Settings app draws any app's with
nothing of the app in it: a list of 1 to 16 elements, drawn in order,
in a frame whose aspect ratio is **4:3**. x and widths are fractions
of the frame's width, y, heights, and sizes of its height:

| Element | What it draws |
|---|---|
| `{"rect": [x, y, w, h], "color": "#rrggbb"}` | A rectangle, inside the frame: x + w and y + h at most 1 |
| `{"text": "...", "at": [x, y], "size": s, "font": "monospace", "color": "#rrggbb"}` | A line of text, the top left corner of its box at (x, y), its em size s; `font`, optional, is `monospace`, `sans-serif` (the default), or `serif` |

The launcher service checks a preview as it checks the rest of a
declaration: every coordinate from 0 to 1, colors `#` and six
hexadecimal digits, a text of 1 to 32 bytes with no control
character, a size above 0 and at most 0.5, and no field it does not
know. What a frame leaves out is white; what reaches past it is
clipped. The file of a declaration stays at most 32 KiB, which bounds
the previews too and fits in one message.

What a drawing is of is the app's to say. The Terminal's, which
linux-ports generates from each theme file, is the theme's background
as the frame, `user$ ls` in its foreground, a listing whose words are
in its ANSI colors, and a word selected in its selection colors before
a cursor. A picture that the port renders itself, or a pane of the
app's own, are possible later
([open question 11](open-questions.md#11-what-of-unified-settings-is-not-decided)).

## The Settings app

An app of the system, in `apps/settings`, in TypeScript and made of
views, in a panel at most 760 logical pixels wide, centered on a wider
screen, so that a slider is not too long to drag. It lists the apps that declared settings, the system first, and
shows each one's as controls: a toggle for a boolean; − and + and a
slider for a number; a grid of cards for a choice whose choices have
previews; else a row of buttons for a choice among four or fewer, a
list for one among eight or fewer, and a list with a search field for
one among more or from `enumFrom`; a choice of one as its value, at
the end of its row, with nothing to tap; a field for a string; and
Reset for one the user set. Each app's page ends with **Restore
Defaults**, as the keyboard shortcuts of macOS's System Settings do,
which resets every setting of that app the user set. It has the
permission `settingsEditor`, which no other app has, and with it
`settings.apps`, the apps with settings; `settings.app {app}`, an
app's declaration and values; `settings.choices {app, key, query,
offset}`, a page of the choices of an `enumFrom`;
`settings.setFor {app, key, value}`, `settings.resetFor {app, key}`,
and `settings.resetApp {app}`. The draft had one `settings.apps` with
every declaration and value; it is three, since a message is at most
64 KiB and 4,096 themes do not fit in one
([system channel](system-channel.md#the-area-settings)). It hears
every change as `settings.changed {app, key, value}`, wherever it was
made.

An app's system menu is to have **Settings…**, which the system adds
and which opens the Settings app at that app. It was not built in
v0.8.0: only Notes and the Terminal have a system menu, and the service
has no way yet to open an app at a place in it
([TODO](../TODO.md)).

## The first settings

- **Notes:** the size of the body text, which the user asked for, and
  what a new note starts with.
- **Calendar:** the first day of the week and whether hours are of 12
  or 24, each "as the region says" or one of its own, and how long a new
  event lasts.
- **Reminders:** whether completed reminders are shown. The time of
  day an alarm on a day goes off waits for Reminders to have alarms.
- **The Terminal**, `linux-ports/ghostty`: its font size and theme,
  through its adapter, as the example above; the font size is set from
  its system menu as well, and the theme is one of 27 with previews.
- **System:** the text size apps started with was declared in v0.8.0
  and removed, since no app followed it; a zoom level may take its
  place. A value a user set for it stays in the store, unseen, as for
  any setting removed. Which system settings apps follow is
  [open](open-questions.md#11-what-of-unified-settings-is-not-decided).
- **System, Model:** the model that answers the prompt fields and
  writes AI-generated apps, one of seven of OpenRouter's IDs, GPT-6 Luna
  by default, listed as choices
  ([design decision 36](design-decisions.md#36-the-model-is-a-setting-of-the-system-and-the-file-keeps-only-the-key)).
  On a public demo on the server's key, `settings.app` names all but
  GPT-6 Luna and DeepSeek V4.1 Flash in `unavailable`, with `unavailableNote`, "unavailable in
  demo mode": the Settings app shows them grayed out with the note and
  nothing to tap, and `settings.setFor` refuses them.
- **System, Use My Own OpenRouter API Key:** not a setting, and not in
  the store: the key is given with `settings.setApiKey {apiKey}` and
  taken back with `settings.clearApiKey`, and the launcher service keeps
  it in memory for the connection alone. `settings.app` for the system
  says only `apiKey: {own, server}`, whose key is used. The field shows
  a mark for each character typed, so the key is never in the Settings
  app's view ([LLM integration](llm-integration.md#the-users-own-key)).

## Security

- Settings are untrusted input to the service from two sides: what an
  app sets, and what a declaration says. Both are checked and bounded,
  as the system channel's messages are.
- An app sees only its own settings. Which apps a user has, and how
  each is set, says much about the user; no app but the Settings app
  reads another's.
- A port's adapter is data, not code, and its file is bound read-only:
  a compromised port cannot rewrite its settings to be read by the next
  start, nor reach another app's. The service writes it in a directory
  of its own under the machine's temporary directory, mode 0700, each
  file mode 0400 and made new, and binds it only to a path in the
  port's home, which is checked as the declaration is.
- A preview is data, never code or a picture: the Settings app draws
  only rectangles and lines of text, each checked and bounded by the
  service before the Settings app is given it.
- A declaration that `enumFrom` names a directory of the image is read
  by the service, outside the sandbox, from an image it did not build:
  only names are read, of regular files, with no link followed.
- The user's own OpenRouter API key is never a value of the store, so
  nothing that reads settings, the Settings app included, can read it
  back.
- An agent reaching apps through MCP
  ([design decision 30](design-decisions.md#30-mcp-travels-on-the-system-channel-and-the-launcher-service-merges-the-apps-tools))
  gets no tool for settings yet: what an agent may change for the user
  is part of open question 10.
