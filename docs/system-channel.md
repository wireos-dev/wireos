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

Nothing here is ViewWire's: the library that apps are written with
knows nothing of the system channel.

## Messages

The system channel carries [JSON-RPC 2.0](https://www.jsonrpc.org/specification)
messages, which the Model Context Protocol is also built on, so
that the channel can grow into it
([principle 2](philosophy.md#2-app-sandboxing-and-isolation)).
It is not MCP yet: there is no handshake and no list of tools.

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
| `apps.open` | `id`, and `icon`: the position of the app's icon on the screen | Nothing. Error -32000 if another app is open. Error -32001 once 30 apps were opened by request within ten seconds, until the ten seconds have passed. If this app is open already, the request is a no-op, with no event, except that `icon` updates the position of its icon. An app that is still closing does not block it: it is removed immediately, with its `apps.closed` |
| `apps.setIcon` | `id`, and `icon` | Nothing. Updates the position of the icon, as after the screen was resized, for the app that is open or closing: an app that is closing shrinks to there, and one that is open will. Error -32000 for another app |

An app in the list has an `id`, the name of its binary; a `name` to
display; a `color`, such as `"#ff9f0a"`; a `face`, one or four short
strings for its icon; and, if it is kept in a folder, the `folder`'s
name. An `icon` is a rectangle, `x`, `y`, `width`, and `height`, in the
coordinates of the launcher app's own viewport, which is the whole
screen. Each is a number: `x` and `y` from -100,000 to 100,000, and
`width` and `height` from 1 to 100,000.

| Event | Parameters | When |
|---|---|---|
| `apps.opened` | `id` | An app has started to grow out of its icon: after the response to `apps.open`, or when the user pressed the icon of an app that was still closing, which starts the app anew |
| `apps.closing` | `id` | The app has started to shrink back into its icon: the user pressed Home, or the app exited by itself |
| `apps.closed` | `id` | The app is gone |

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

## Later

Areas that are planned, none of them implemented: per-user storage and
access to the hosts an app's entry lists
([the sandbox, step 4](security.md#the-sandbox-step-by-step)), and
calling another app, which is where MCP comes in.
