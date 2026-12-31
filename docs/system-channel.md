# The system channel

How an app makes requests to the system, such as the launcher app
requesting that an app be opened. The rationale is in
[design decision 16](design-decisions.md#16-an-app-asks-the-system-through-a-system-channel).

An app's process has up to two connections, both to the launcher
service, which started it:

| Connection | Carries | Who has it |
|---|---|---|
| The ViewWire stream, its standard input | What the app draws, and input | Every app |
| The **system channel**, its file descriptor 3 | Requests to the system, and events from it | An app whose registry entry has a permission |

What an app with a system channel writes to its standard output goes
to its standard error: the service passes the channel in place of
standard output, and a shell duplicates it to file descriptor 3 as it
execs the binary. The shell is started with file descriptors 0, 1, and
2 alone, so the app has those and descriptor 3, and an app without a
system channel has the three
([Security](security.md#what-is-in-place)).

Two processes of the system's that are not apps speak the same framing
with the service on their standard input: the agent, whose messages are
in [LLM integration](llm-integration.md#the-agents-channel), and the
fetcher, which the area [`net`](#the-area-net) passes its fetches to.

Nothing here is ViewWire's: the library that apps are written with
knows nothing of the system channel.

## Messages

The system channel carries [JSON-RPC 2.0](https://www.jsonrpc.org/specification)
messages, which the Model Context Protocol is also built on, so
that the channel can grow into it
([principle 2](philosophy.md#2-app-sandboxing-and-isolation)).
An app's own requests are not MCP, but the area
[`tools`](#the-area-tools) is.

- Each message is one JSON object in UTF-8, framed by a length prefix
  in bytes, a 32-bit little-endian integer, as on
  [the ViewWire stream](multiprocess-sandbox.md#the-stream). A message
  is at most 64 KiB.
- An app sends **requests**, each with an `id` that is an integer:
  written without a fraction or an exponent, with an absolute value of
  at most 2^53 - 1, so that every JSON implementation keeps it exact.
  Parameters are passed by name, as an object, or omitted.
- The service answers each request with one **response**, with the same
  `id` and either a `result` or an `error`. The response to a message
  whose `id` could not be parsed has the `id` `null`.
- The service sends **events**, which are notifications: messages with a
  `method` and no `id`. An app sends no notifications, and no batches.

```json
{"jsonrpc": "2.0", "id": 1, "method": "apps.open", "params": {"id": "calculator", "icon": {"x": 62, "y": 62, "width": 88, "height": 88}}}
{"jsonrpc": "2.0", "id": 1, "result": {}}
{"jsonrpc": "2.0", "method": "apps.closing", "params": {"id": "calculator"}}
```

A method's name is an area and an action, such as `apps.open`.

## Permissions

An app's registry entry lists its **permissions**, each the name
of an area, such as `apps`. An app may call the methods of the areas it
has, and receives the events of those areas and no others: the service
sends an event only on a channel whose app has the area's permission.
An app without permissions has no system channel at all: its file
descriptor 3 is closed.

Everything an app sends is untrusted input, as on the ViewWire stream.
The service validates, for every request, that the app has the
permission and that every parameter is of the right type and within its
range.

| Failure | What the service does |
|---|---|
| Not JSON, or not a request | Answers with error -32700 or -32600 |
| A method that does not exist, or that the app has no permission for | Answers with error -32601. The two are indistinguishable, so an app cannot probe for what exists |
| Parameters of the wrong type or out of range | Answers with error -32602 |
| A request the service rejects for another reason | Answers with an error from -32000 down, named with the method |
| A message that is too long, or an app that does not read its channel | Stops the app, as on the ViewWire stream |
| More than 1,000 requests within one second | Stops the app |

The service polls for requests where it polls for the apps' ViewWire
messages, every few milliseconds, and answers each immediately: at most
32 per poll, so that an app that floods it with requests does not
starve the other apps and input. The rest stay queued until the next
poll. Requests are rate-limited in consecutive one-second windows, and
an app that sends more than 1,000 in one is stopped. An app that closes
its system channel is stopped too. The launcher app, when it is stopped
or exits, is
[restarted](multiprocess-sandbox.md#what-the-launcher-service-does-with-an-app).

## The area `apps`

For the launcher app, the home screen: it shows the apps of the
registry, and requests that one be opened. No other app has this
permission.

| Method | Parameters | Result |
|---|---|---|
| `apps.list` | None | `apps`: the apps a user can open, in the registry's order. And `open`, if an app is open or closing: its `id`, and `closing`, whether it is shrinking back into its icon |
| `apps.open` | `id`, and `icon`: the position of the app's icon on the screen | Nothing. Error -32000 if another app is open, or if the app is `unavailable`, with why as the message, which the service then shows the user itself. Error -32001 once 30 apps were opened by request within ten seconds, until the ten seconds have passed. If this app is open already, the request is a no-op, with no event, except that `icon` updates the position of its icon. An app that is still closing does not block it: it is removed immediately, with its `apps.closed` |
| `apps.setIcon` | `id`, and `icon` | Nothing. Updates the position of the icon, as after the screen was resized, for the app that is open or closing: an app that is closing shrinks to there, and one that is open will. Error -32000 for another app |

An app in the list has an `id`, the name of its binary; a `name` to
display; a `color`, such as `"#ff9f0a"`; a `face`, one, three, or four
short strings for its icon: one large; one large and two small, at the
right; or four in two rows of two; if it is kept in a folder, the `folder`'s
name; and, if it cannot be started here, `unavailable`: why, in a
sentence for the administrator that says what to do, such as "Terminal's
image is not built: run scripts/make-ports.sh linux-ports/ghostty." An
app from a container image is unavailable when its image is not built or
is incomplete, or when the server runs without a sandbox. The launcher
app draws such an app's icon grayed out. `apps.open` of it is refused
with error -32000 and the sentence as its message, and when the home
app asked, the service shows why: a notice of its own, "Terminal cannot
open" over the sentence, above everything, the bar and the system UI
included, until the user taps OK. The home app is only told, and may
ask for the list again. An app that lacks the field can be opened; one
written before the field was added still works, since it ignores it. An
`icon` is a rectangle, `x`, `y`, `width`, and `height`, in the
coordinates of the launcher app's own viewport, which is the whole
screen. Each is a number: `x` and `y` from -100,000 to 100,000, and
`width` and `height` from 1 to 100,000.

| Event | Parameters | When |
|---|---|---|
| `apps.opened` | `id` | An app has started to grow out of its icon: after the response to `apps.open`, or when the user pressed the icon of an app that was still closing, which starts the app anew |
| `apps.closing` | `id` | The app has started to shrink back into its icon: the user pressed Home, or the app exited by itself |
| `apps.closed` | `id` | The app is gone |
| `apps.changed` | `id`: the app that is new or was replaced | The list of apps changed: an AI-generated app was added for the session, or changed in place. The launcher app asks for `apps.list` again |

The service draws the app, the bar above it with the Home button, and
the copy of the icon that grows with the app, from the rectangle it was
given: the copy's glyphs and corners have the size of the rectangle's
shorter side. The launcher app draws only its own slot, which is below all of
them ([design decision 15](design-decisions.md#15-the-launcher-is-a-service-and-an-app)).

The service sends its responses and events in the order things happen,
so an app that follows the events stays in sync with the service. A
request and an event can race: the user can open a closing app again by
pressing the copy of its icon, which is the service's, while the
launcher app requests the same app. The request then succeeds, not
fails, since the app is open; and an app whose `apps.open` is rejected
after it received `apps.opened` for that app treats the app as open.

Events are sent once, as things happen, and never replayed. A launcher
app that is restarted while an app is open learns of that app from
`open` in the list, and then reports the position of the app's icon,
with `apps.setIcon`. An event that it receives before it has the list
is not lost: it applies such events after it has applied `open`. Those
sent before the list lead to what the list says, and those sent after
it are newer.

## The area `menu`

For an app that has a system menu, which the system draws: the app describes
it as data, and when the user picks an item, the service says which.
The rationale is in
[design decision 23](design-decisions.md#23-an-apps-system-menu-is-data-and-the-system-ui-draws-it).
Of the apps of the registry, the Terminal and Notes have this permission.

| Method | Parameters | Result |
|---|---|---|
| `menu.set` | `items`: the whole system menu, in place of the one the app had. An empty list takes it away | Nothing. Error -32602, with what is wrong, if the system menu breaks a rule below; the system menu the app had then stays |

An entry of `items` is an **item** or a **group**:

- An item has an `id`, a `label`, and, optionally, `checked` and
  `enabled`, booleans, which are `false` and `true` when they are left
  out, and `shortcuts`, a list of keys, empty when it is left out.
- A group has a `label`, which is drawn as a heading over its items;
  `radio`, a boolean, `false` when it is left out, which says that its
  items are choices of one, drawn with a dot, of which at most one is
  checked; and `items`, a list of items. A group holds no group.
- An id is 1 to 64 ASCII letters, digits, `.`, `_`, and `-`, and no two
  items have the same one. A label is 1 to 64 characters, with no
  control character and no bidirectional formatting character, such as
  U+202E, so that it cannot reorder what is drawn after it.
- A system menu has at most 64 items, those in groups included, and at most 16
  groups. A field that is not one of these is an error.
- A shortcut is a key of one character, as the W3C `key` value of a
  key that produces one, such as `=`, `+`, or `0`, and not a space or a
  control character. An item has at most four, and no key is in two
  items, or twice in one.

```json
{"jsonrpc": "2.0", "id": 4, "method": "menu.set", "params": {"items": [
  {"label": "Font Size: 15", "items": [
    {"id": "font.larger", "label": "Larger", "shortcuts": ["=", "+"]},
    {"id": "font.default", "label": "Default", "enabled": false, "shortcuts": ["0"]}]},
  {"label": "Theme", "radio": true, "items": [
    {"id": "theme.ghostty", "label": "Ghostty", "checked": true},
    {"id": "theme.dracula", "label": "Dracula"}]}]}}
```

| Event | Parameters | When |
|---|---|---|
| `menu.picked` | `id` | The user picked the item: one of the system menu the app set last, and enabled, in the system menu or with its shortcut |

A shortcut is pressed with the modifier of the platform's shortcuts,
which the display names: Command on a Mac, iPhone, and iPad, Control
elsewhere
([design decision 25](design-decisions.md#25-a-shortcut-is-a-key-of-a-system-menu-item-and-the-display-names-its-modifier)).
While the open app is in front with its system menu closed, a key on its
focused layer with that modifier, without Alt and without the other of
Control and Meta, and with one of an item's keys, with or without
Shift, picks the item if it is enabled. Neither its down nor its up
reaches the app, even when the item is not enabled. Control on a Mac
and Command elsewhere are not the modifier, and their keys are the
app's.

The service keeps the system menu of the open app only, shows the bar's menu
button while it has one, and forgets it when the app closes or exits.
An app opened again has no system menu until it sets one. The app changes its
system menu by setting it again, as after a pick that changed what is
checked; the system menu that is open on the screen is then drawn again.

## The area `systemUi`

For the system UI alone, which draws the system menu of the app in front,
the prompt field under an app with tools
([LLM integration](llm-integration.md)), and, with no app open, the home
screen's field that writes AI-generated apps
([AI-generated apps](generative-apps.md)). It is told the system menu, and says
which item was picked; it is told the prompt field's conversation, and sends
what the user typed; it never talks to the app or to the agent, and the service
decides when its slot is seen.

| Method | Parameters | Result |
|---|---|---|
| `systemUi.pick` | `id`: the item the user picked | Nothing. The system menu closes, and the app is sent `menu.picked`. Error -32000 if no system menu is open; error -32001 if the open system menu has no such item, or it is disabled |
| `systemUi.dismiss` | None | Nothing. The system menu closes, if it is open |
| `systemUi.prompt` | `text`: what the user typed, 1 to 2,000 characters, not only spaces | Nothing, once the prompt is on its way to the agent for the app of the field, or, from the home screen's field, to the agent as a prompt that writes an app, or, from the field under an AI-generated app, as one that changes it. Error -32602 for another text; error -32000 if no prompt field is shown, there is no OpenRouter API key, the app's last prompt is not done, or, for the home screen's field or one under an AI-generated app, another app is being written |
| `systemUi.undo` | None | Nothing. The version of the open AI-generated app before the one that runs takes its place, if the field under it says `canUndo`; else nothing changes. Error -32602 for parameters |

| Event | Parameters | When |
|---|---|---|
| `systemUi.menuOpened` | `app`: the `name` and the `color` of the app whose system menu it is, from the registry, not from the app; `items`, as in `menu.set`, with every field written out; `anchor`, the menu button's rectangle in the system UI's viewport, which begins below the bar, so its `y` is negative; and `shortcutModifier`, `"meta"` or `"control"`, what the shortcuts are pressed with on the display's platform | The user tapped the menu button. The slot is shown with it |
| `systemUi.menuChanged` | `items`, `anchor`, and `shortcutModifier` | The app set its system menu again while it was open, the screen was resized, or the display said another modifier: one event for each pass of the service, however many changes there were |
| `systemUi.menuClosed` | None | The system menu closed: the app closed or took its system menu away, the user tapped the menu button again or Home, or the system UI asked. The slot is hidden with it |
| `systemUi.promptChanged` | `prompt`: `null` when no field is shown; or the field's `app`, its `name` and `color`; `model`, the model's ID; `height`, the strip's height at the bottom of the viewport, which the app's slot leaves free; `state`, `"idle"`, `"working"`, or `"asking"`, when the model waits for a reply; `exchanges`, the app's conversation, oldest first, each with its `prompt`, `reply`, what it is `doing`, if anything, how far the agent is while it works, `working`, with the `tokens` so far, whether they are `approximate`, and the `seconds` since it began, the tools it has `done`, whether it `failed`, and a `hint` of the system's, if any, such as that another model may do better; `usage`, the last prompt's `model` name, `tokens`, `cost` in dollars, `promptTokens` and `cachedTokens`, those of the prompt tokens read from the provider's cache, and `requests`, or `null`; `total`, the `cost` and `requests` of the connection; `keyMissing`, true when there is no OpenRouter API key, when `model` is "" and the field is shown grayed out and takes no prompt; `appAsks`, true while a call of one of the app's tools that asks the user first waits for the answer, when the conversation is closed so as not to cover the app's dialog, and left out otherwise; `place`, `"home"` for the home screen's field, whose `app` is "New app", `"change"` for the field under an AI-generated app, which changes it, and left out for the field under an app with tools; and `canUndo`, with `"change"`, whether there is a version before the one that runs and no change is being made | An app with tools or an AI-generated app came to the front or went, the home screen came to the front with the generator's kit built, its conversation changed, or the app began or stopped asking its user, at most once for each pass of the service. The slot is shown while a field is or a system menu is open |

While the system menu is open the system UI has the keys: the service asks the
display for the focus that the system UI asks for, and gives the app in
front the focus again when the system menu closes. A request that the system
UI sent before a system menu opened is answered before the system menu is sent, so
that a late `systemUi.dismiss` cannot close the system menu that opens next.
A system UI that is started again was told nothing, and the system menu that
was open is closed.

## The area `tools`

An app with the permission `tools` is an MCP server, of MCP's revision
2026-07-28
([design decision 30](design-decisions.md#30-mcp-travels-on-the-system-channel-and-the-launcher-service-merges-the-apps-tools)).
The app calls no method of the area: **the service sends the requests**,
`tools/list`, `tools/call`, and `server/discover`, with `id`s of its own, and the app answers
each with one response, as the service answers the app's. Every request
carries MCP's `_meta`, with the protocol version and the client's
capabilities. `wireos/mcp`'s `McpServer` answers them, and the app's
`SystemChannel` passes it what comes.

```json
{"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "create_event", "arguments": {"title": "Lunch"}, "_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {}}}}
{"jsonrpc": "2.0", "id": 1, "result": {"resultType": "complete", "content": [{"type": "text", "text": "{...}"}], "isError": false}}
```

A response that answers no request the service made, or that is not a
response, stops the app. An app that does not answer within 30 seconds
is answered for, with an error to the agent, and its answer, if it
comes later, is dropped. A tool that asks the user before it changes
anything says so in its declaration, with `"_meta":
{"dev.wireos/asksUser": true}` (`wireos/mcp`'s `asksUser`), and a call
of it is given 5 minutes: the app shows the user what it is to do and
answers when the user has chosen
([design decision 34](design-decisions.md#34-a-model-is-reached-by-an-agent-process-of-the-systems-and-acts-only-through-the-launcher-services-tools)).

The service is one MCP server for the agent, which reaches the apps
only through it: it lists every app's tools under the app's program and
a dot, such as `calendar.create_event`, and passes a call to the app
the name begins with, starting it hidden if it is not running.

**An app says how to use its tools** in MCP's `instructions`, which it
returns from `server/discover`, a request the service sends it as it
sends `tools/list`; `wireos/mcp`'s `McpServer` returns the
`instructions` of its `ServerInfo`, at most 2048 characters
(`MAX_INSTRUCTIONS`). They are what a user of the tools needs beyond
each tool's description, such as Calendar's: look the day up for an
event at the same time before adding one. The service passes the
instructions of a prompt's app on to the agent, which gives them to
the model as the app's, under the system's rules
([design decision 41](design-decisions.md#41-an-app-tells-the-agent-how-to-use-its-tools-in-mcps-instructions-which-the-model-is-given-as-the-apps)).

```json
{"jsonrpc": "2.0", "id": 2, "method": "server/discover", "params": {"_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {}}}}
{"jsonrpc": "2.0", "id": 2, "result": {"resultType": "complete", "supportedVersions": ["2026-07-28"], "capabilities": {"tools": {}}, "instructions": "The user's calendar. …", "ttlMs": 3600000, "cacheScope": "public"}}
```

## The area `settings`

An app with the permission `settings` reads and sets its own settings,
which it declared in a file that comes with it
([Unified settings](unified-settings.md),
[design decision 31](design-decisions.md#31-every-apps-settings-are-app-key-value-in-one-store-that-the-system-keeps)).
It names only a key: the service knows the app by the entry it started
it from, and no app reaches another's settings. `wireos`'s `Settings`
gives an app its settings as an object it reads and is told of changes
to.

| Message | What it does |
|---|---|
| `settings.get` | Answers `{"values": {KEY: VALUE, ...}}`: every key the app declared, with the value the user set, reconciled with the declaration, or the default |
| `settings.set {key, value}` | Sets one, which the declaration must admit as it is, or is refused with -32602 and why |
| event `settings.changed {key, value}` | What the app reads for `key` changed, by `settings.set` or in the Settings app |

The Settings app, with the permission `settingsEditor`, which no other
app has, reads and sets every app's. Its area is `settings` too, and no
app has both permissions. `wireos`'s `SettingsEditor` uses it.

| Message | What it does |
|---|---|
| `settings.apps` | The apps that declared settings, each `{app, name, color}`, the system first |
| `settings.app {app}` | That app's settings: each declaration, with its `value` and `isSet`, whether the user set it. A choice among many, an `enumFrom`, has `choiceCount` and no list; a choice whose values have previews has `enumPreviews`, as the declaration has them. A choice with values that cannot be chosen now, as the models a public demo does not offer on the server's key, names them in `unavailable`, with why in `unavailableNote`. The system's page also has `apiKey: {own, server}`: whether the user gave their own OpenRouter API key, and whether the server has one; never a key |
| `settings.choices {app, key, query?, offset?}` | At most 100 of the choices of a setting, those with `query` in them whatever the case, from the `offset`th, and the `total` that match |
| `settings.setFor {app, key, value}`, `settings.resetFor {app, key}`, `settings.resetApp {app}` | Sets one, resets one, or restores the defaults of every key the app declares. A value named `unavailable` is refused, error -32000 |
| `settings.setApiKey {apiKey}`, `settings.clearApiKey` | Gives the user's own OpenRouter API key, 1 to 512 printable ASCII characters, which the service keeps in memory for the connection, never stores and never says back, or takes it back. Error -32602 for what is not a key, never quoting it |
| event `settings.changed {app, key, value}` | Any app's setting changed |

The Settings app's area is split into `apps`, `app`, and `choices`,
where [Unified settings](unified-settings.md) first had one
`settings.apps` with every declaration and value: a message is at most
64 KiB, and Ghostty's 1,244 themes alone come near half of it. A result
that would still be longer, which only a declaration at its bounds
could make, is answered with an error, not sent.

## The area `net`

For an app with the permission `net`, which has no network of its own:
for now, an AI-generated app, which has this permission alone
([design decision 35](design-decisions.md#35-a-model-writes-an-app-from-a-description-which-is-built-offline-and-runs-as-an-untrusted-app-without-a-jit)).
The service decides what may be fetched and the fetcher,
`wireos-fetcher`, fetches it; [AI-generated apps](generative-apps.md#the-internet)
has what each checks. `wireos`'s `Net` uses it.

| Method | Parameters | Result |
|---|---|---|
| `net.fetch` | `url`, an `https` URL on port 443 of a host name, with no user name or password, spaces, or control characters, at most 2,048 characters; `as`, `"text"` or `"image"` | For text: `status`, `text`, at most 48 KiB, and `type`, the content type. For a picture: `path`, where the server serves it again as PNG, `/session/TOKEN/N.png`, and `width` and `height` |

Every refusal is error -32000, with why: a URL that breaks the rules
above, a host the app did not declare, one the user did not allow, or
was not asked about because the app is not in front, more than 4
fetches at once or 60 a minute, a picture where the server serves
none, and what the fetcher refused or could not fetch. The first fetch
of a host that the app declared, while it is in front, is answered
only after the user chose, in a question the service draws over
everything; a host refused stays refused for the session.

## Later

Planned and not implemented: per-user storage, and an assistant that
reaches every app's tools, not the open app's alone. The area `net`
answers what step 4 of [the sandbox](security.md#the-sandbox-step-by-step)
planned as access to the hosts an app's entry lists, for the apps
written by a model; the agent is the client of the area `tools`.
