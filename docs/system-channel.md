# The system channel

How an app asks the system for something, such as the launcher app
asking for an app to be opened. The reasons are in
[design decision 16](design-decisions.md#16-an-app-asks-the-system-through-a-system-channel).

An app's process has up to two connections, both to the launcher
service, which started it:

| Connection | Carries | Who has it |
|---|---|---|
| The ViewWire stream, its standard input | What the app draws, and input | Every app |
| The **system channel**, its descriptor 3 | Requests to the system, and events from it | An app whose entry in the registry has a permission |

What an app with a system channel writes to its standard output goes
where its standard error does: the service hands the channel over in
place of standard output, and a shell moves it to descriptor 3 as it
starts the program. The shell is started with the descriptors 0, 1, and
2 alone, so the app has those and descriptor 3, and an app without a
system channel has the three
([Security](security.md#what-is-in-place)).

Nothing here is ViewWire's: the library that apps are written with
knows nothing of the system channel.

## Messages

The system channel carries [JSON-RPC 2.0](https://www.jsonrpc.org/specification)
messages, which is also what the Model Context Protocol is made of, so
that the channel can grow into it
([principle 4](philosophy.md#4-apps-talk-to-each-other-through-explicit-protocols)).
It is not MCP yet: there is no handshake and no list of tools.

- Each message is one JSON object in UTF-8, preceded by its length in
  bytes as a 32-bit little-endian integer, as on
  [the ViewWire stream](multiprocess-sandbox.md#the-stream). A message
  is at most 64 KiB.
- An app sends **requests**, each with an `id` that is a whole number:
  written without a fraction or an exponent, and at most 2^53 - 1 from
  zero, so that every JSON implementation keeps it exact. Parameters are
  given by name, as an object, or left out.
- The service answers each request with one **response**, with the same
  `id` and either a `result` or an `error`. The response to a message
  whose `id` could not be read has the `id` `null`.
- The service sends **events**, which are notifications: messages with a
  `method` and no `id`. An app sends no notifications, and no batches.

```json
{"jsonrpc": "2.0", "id": 1, "method": "apps.open", "params": {"id": "calculator", "icon": {"x": 62, "y": 62, "width": 88, "height": 88}}}
{"jsonrpc": "2.0", "id": 1, "result": {}}
{"jsonrpc": "2.0", "method": "apps.closing", "params": {"id": "calculator"}}
```

A method's name is an area and an action, such as `apps.open`.

## Permissions

An app's entry in the registry lists its **permissions**, each the name
of an area, such as `apps`. An app may call the methods of the areas it
has, and gets the events of those areas and no others: the service
sends an event only on a channel whose app has the area's permission.
An app without permissions has
no system channel at all: its descriptor 3 is closed.

Everything an app sends is untrusted, as on the ViewWire stream. The
service checks, for every request, that the app has the permission and
that every parameter is of the right type and within its range.

| Failure | What the service does |
|---|---|
| Not JSON, or not a request | Answers with error -32700 or -32600 |
| A method that does not exist, or that the app has no permission for | Answers with error -32601. The two are not told apart, so an app cannot learn what exists |
| Parameters of the wrong type or out of range | Answers with error -32602 |
| A request the service refuses for another reason | Answers with an error from -32000 down, named with the method |
| A message that is too long, or an app that does not read its channel | Stops the app, as on the ViewWire stream |
| More than 1,000 requests within one second | Stops the app |

The service looks for requests where it looks for the apps' ViewWire
messages, every few milliseconds, and answers each at once: at most 32
each time it looks, so that an app that keeps asking does not keep the
service from the other apps and from input. The rest wait until it
looks again. Requests are counted in windows of one second, one after
the other, and an app that sends more than 1,000 in one is stopped. An
app that closes its system channel is stopped too. The launcher app, when it is
stopped or ends, is
[started again](multiprocess-sandbox.md#what-the-launcher-service-does-with-an-app).

## The area `apps`

For the launcher app, the home screen: it shows the apps of the
registry, and asks for one to be opened. No other app has this
permission.

| Method | Parameters | Result |
|---|---|---|
| `apps.list` | None | `apps`: the apps a user can open, in the registry's order. And `open`, if an app is open or closing: its `id`, and `closing`, whether it is shrinking back into its icon |
| `apps.open` | `id`, and `icon`: where the app's icon is on the screen | Nothing. Error -32000 if another app is open. Error -32001 once 30 apps were opened by request within ten seconds, until the ten seconds have passed. If this app is open already, it stays as it is, with no event, and `icon` is where its icon is now. An app that is still closing is not in the way: it is gone at once, with its `apps.closed` |
| `apps.setIcon` | `id`, and `icon` | Nothing. Says where the icon is now, as after the screen changed size, for the app that is open or closing: an app that is closing shrinks to there, and one that is open will. Error -32000 for another app |

An app in the list has an `id`, the name of its program; a `name` to
show; a `color`, such as `"#ff9f0a"`; a `face`, one or four short texts
for its icon; and, if it is kept in a folder, the `folder`'s name. An
`icon` is a rectangle, `x`, `y`, `width`, and `height`, in the
coordinates of the launcher app's own viewport, which is the whole
screen. Each is a number: `x` and `y` at most 100,000 from zero, and
`width` and `height` from 1 to 100,000.

| Event | Parameters | When |
|---|---|---|
| `apps.opened` | `id` | An app has started to grow out of its icon: after the response to `apps.open`, or when the user pressed the icon of an app that was still closing, which starts the app anew |
| `apps.closing` | `id` | The app has started to shrink back into its icon: the user pressed Home, or the app ended by itself |
| `apps.closed` | `id` | The app is gone |

The service draws the app, the bar above it with the Home button, and
the copy of the icon that grows with the app, from the rectangle it was
given: the copy's glyphs and corners have the size of the rectangle's
shorter side. The launcher app draws only its own slot, which is below all of
them ([design decision 15](design-decisions.md#15-the-launcher-is-a-service-and-an-app)).

The service sends its responses and events in the order things happen,
so an app that follows the events is where the service is. A request and
an event can cross: the user can open a closing app again by pressing the
copy of its icon, which is the service's, while the launcher app asks for
the same app. The request is then answered as done, not refused, since
the app is open; and an app that is refused `apps.open` after it heard
`apps.opened` for that app takes the app for open.

Events are sent as things happen, and not again. A launcher app that
is started again while an app is open learns of that app from `open` in
the list, and then says where the app's icon is, with `apps.setIcon`. An
event that it hears before it has the list is not lost: it follows such
events after it has taken up `open`. Those sent before the list lead to
what the list says, and those sent after it are newer.

## Later

Areas that are planned, none of them built: storage for each user and
reaching the hosts an app's entry names
([the sandbox, step 4](security.md#the-sandbox-step-by-step)), and
calling another app, which is where MCP comes in.
