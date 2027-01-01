# Experiment: dragging in AI-generated apps

**Done:** 2027-01-01\
**For:** ViewWire's `Draggable` view
([ViewWire's design decision 40](https://github.com/wireos-dev/viewwire/blob/main/docs/design-decisions.md#40-a-view-is-dragged-in-two-dimensions-by-two-paired-gesture-values)),
the generator's reference and its trial's `drag` action
([How an app is made](../generative-apps.md#how-an-app-is-made)).
The owner's bar: the same description generated three times, and all
three apps really draggable.

## What was wrong

For a demo clip of v0.9.2, DeepSeek V4.1 Flash was asked three times
for "Sticky notes on my desktop: a few colored notes I can drag around
anywhere on the screen, add a new note with a button, and type text
into each note." No app could be dragged: one moved notes with the
arrow keys, one with a tap on a handle and another on the place, and
one made no app after 80 requests. Its reasoning said that ViewWire has
no drag and that the trial only taps. The SDK had dragging only for a
widget of one's own, the reference never mentioned it, and the trial
could tap, type, and wait.

## What was run

The same description, with `scripts/test-generated-apps.py --no-build
--repeat 3`, DeepSeek V4.1 Flash, on the build of the branch
`0.9/drag`. After each app was made, a script drove it in the same
Chromium page: it read where the cards are from the first screen of the
model's last trial, pressed the topmost card where no text, field, or
opaque box covers it, dragged it 150 by 90 CSS pixels with the mouse in
20 steps, and compared the pressed part of the card in screenshots
before, 1.5 s after, and 4.5 s after the release. Traces and
screenshots are in `out/generated-apps/sticky-drag-r*` of the copy it
ran in, not committed.

| Round | Made | Used `Draggable` | Drag actions in its trials | Dragged in Chromium | Cost |
|---|---|---|---|---|---|
| Before (v0.9.2) | 2 of 3 | no | none possible | 0 of 3 | |
| 1 | 3 of 3 | 3 of 3 | 15, 8, 5 | 1 of 3 cleanly; 2 moved part of the way | $0.17 |
| 2 | 1 of 1 | 1 of 1 | 31 | not checked: the check pressed the background | $0.10 |
| 3 | 3 of 3 | 3 of 3 | 6, 5, 4 | 2 of 3; the third not checked | $0.17 |
| 4 | 3 of 3 | 3 of 3 | 8, 5, 8 | **3 of 3** | $0.26 |

In every app checked, the card followed the pointer on the display and
stayed where it was dropped. While the card moved, the display sent the
app 64 to 66 messages, pointer movement and gesture values, and the app
sent 1 to 3, none of them to move the card.

## What was found

- **The model uses it when it sees it.** Every one of the 10 apps used
  `Draggable` from the reference's example, and tried it with `drag`
  actions before `finish`.
- **A text field takes the presses on it.** In round 1 the check
  pressed on a note's text field in two apps. The field is the
  browser's own control, above the layers, so the press never reached
  the scene, and the web display took the pointer as pressed only where
  it left the field and entered the canvas: the note moved by the rest
  of the way, 80% of it and 30%. A user with a finger would not move it
  at all. The reference now says to leave part of a card outside any
  field, such as a header strip, to drag it by, and ViewWire's
  documents say the same; most apps of rounds 3 and 4 drew such a strip
  and said "drag a note by its top strip". That a press entering the
  canvas from a field counts as one is a bug of the web display, in
  ViewWire's TODO.
- **Overlapping cards show the text of fields beneath them.** A text
  field's text is drawn above every layer, so a card dropped over
  another shows the other's text through it. Not new, but dragging
  makes cards overlap often.
- One app of round 3 drew every note black: it kept a color's index in
  a note and passed it to `hex`. It is not about dragging, and the
  trial's description, which said `#000000`, did not stop the model.

Total spend on the model: $0.71.
