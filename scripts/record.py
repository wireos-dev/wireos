#!/usr/bin/env python3
"""Records a clip of the system in a headless browser, frame by frame.

A browser without a GPU draws a frame or two a second, far too few to
record as it runs. So nothing here runs at its real speed. The page's
clock is the one scripts/screenshots.py puts in, which moves only when
told: it is moved by one frame of the clip, the page is photographed, and
that takes as long as it takes. The server, the launcher, and the apps
keep time too, for what they do later: an app is removed some time after
Home is pressed. They are started under libfaketime with a clock that
runs slower by as much as the frames take longer, so both sides agree on
how much time has passed.

The Terminal is a port, which the launcher service starts only in its
sandbox, and the sandbox keeps libfaketime out: in a clip that opens it,
the apps run in the sandbox at the real speed, and only the server and
the launcher service are slowed. What a program in the Terminal does by
its own clock, such as btop's refresh every 2 seconds, then happens some
150 times faster in the clip than it would.

The pointer does not show in a photograph of a page, so it is drawn onto
each frame afterwards.

A clip may start from steps that are played but not photographed
(Offstage), such as the events a calendar is given first. A clip in
WITH_MODEL asks the real model of the system's setting, with the key of
.config/openrouter.toml, or of the file WIREOS_MODEL_CONFIG names, and
costs money: the server runs with
the agent's trace on and its log in out/recordings/NAME/server.log, from
which the recorder knows when the model has called a tool that the app
asks about, and when it is done. What the model does is not known in
advance, so a Prompt step lets the clip run until it is done, and taps
the confirm button of each question the app asks. The agent runs under
libfaketime like the apps: the model's seconds over the network are a
few frames of the clip, and the agent's timeouts are longer in real
time by as much as its clock is slowed.

A Generate step asks for an app in the home screen's field, or for a
change in the field under an AI-generated app, and its wait, minutes in
real time, is cut: frames are not photographed while the model writes
the app, the clock of the server and the launcher service runs at the
real speed meanwhile, and a second of a card that says how long it
took, "3 minutes later", in a translucent overlay on the last frame,
stands in its place. The clock
is changed through libfaketime's FAKETIME_TIMESTAMP_FILE, which the
slowed processes read again every second, with FAKETIME_XRESET, so that
it neither jumps forward nor back when its speed changes. An app the
model wrote runs only in the sandbox, so a clip with one is in
SANDBOXED.

A clip in PHASES is made of phases, each starting and ending on the home
screen but for the generated app's two, and --only plays some of them,
to try them without the rest:

    uv run --with playwright --with pillow scripts/record.py --clip ai-tour --only calendar --dry-run

A clip with a TapText, such as demo, finds its text by OCR, with
RapidOCR: add --with rapidocr-onnxruntime.

--dry-run plays a clip at about the real speed, without libfaketime,
and photographs a frame a second into out/recordings/NAME/dry-run/, to
see that the steps land where they should before the hour a clip takes.
Its pictures are not a clip: the page's clock and the apps' do not
agree.

A clip goes to out/recordings/NAME/: the frames, NAME.webp, a NAME-small
.webp at half the size, and NAME.mp4, which ffmpeg from imageio-ffmpeg
writes. Nothing of it belongs in this repository.

Requires what scripts/screenshots.py requires, a system built into out/
(scripts/make-world.sh), and libfaketime (`sudo apt install libfaketime`,
or --faketime with the path of libfaketime.so.1). With uv:

    uv run --with playwright --with pillow --with imageio-ffmpeg scripts/record.py --clip tour
"""

import argparse
import asyncio
import contextlib
import datetime
import importlib
import io
import math
import os
import re
import subprocess
import sys
import time
from dataclasses import dataclass
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont
from playwright.async_api import async_playwright
import browser as browser_flags

sys.path.insert(0, str(Path(__file__).resolve().parent))
import screenshots as shots  # noqa: E402

# The agent's journeys, for reading the agent's trace in the server's log
# and finding a question's confirm button.
cujs = importlib.import_module("test-agent-cujs")

ROOT = shots.ROOT
FAKETIME = Path("/usr/lib/x86_64-linux-gnu/faketime/libfaketime.so.1")

# The Home button in the bar, and somewhere that is neither an icon nor
# the open folder.
HOME_BUTTON = (56, 24)
# The menu button at the bar's right end, and items of the Terminal's system
# menu, which the system UI draws below it: the system menu closes
# when an item is picked.
MENU_BUTTON = (680, 24)
LARGER = (500, 125)
DRACULA = (500, 277)
SOLARIZED_LIGHT = (500, 373)
TOKYO_NIGHT = (500, 469)
NOWHERE = (610, 330)
# The conversation area above the prompt field: how far above the
# bottom of the screen its own bottom is, and where its ✕ is, at the
# right, below its top.
CONVERSATION_BOTTOM = 80
CLOSE_X = 666
CLOSE_BELOW_TOP = 26
# The calendar's Day and Month buttons, beside its Week button, and the
# New Note button of Notes, at the top right of the app.
CALENDAR_DAY = (41, 78)
CALENDAR_MONTH = (181, 78)
NOTES_NEW = (636, 78)
START = (430, 340)
# The calendar's button to the next day, and in its day, scrolled to
# start a little before 9:00, the middle of the hour from 9:00 on.
CALENDAR_NEXT = (619, 78)
CALENDAR_SCROLL = 850


def calendar_hour(hour):
    return (400, 171 + (hour - 9) * 48)


# The New Reminder field at the top of Reminders.
NEW_REMINDER = (350, 128)
# The toolbar of a note in Notes, and the box of the first item of the
# checklist in the note of the "notes" clip.
NOTES_HEADING = (214, 75)
NOTES_BOLD = (34, 113)
NOTES_CHECKLIST = (355, 113)
NOTES_FIRST_BOX = (24, 297)
# The home screen's field, "Create an app for me…", and the icon of the
# first app generated, after the items of the registry.
HOME_FIELD = (350, 469)
GENERATED_ICON = (
    round(shots.HOME_FIRST[0] + len(shots.HOME) % shots.HOME_COLUMNS * shots.ICON_PITCH),
    round(shots.HOME_FIRST[1] + len(shots.HOME) // shots.HOME_COLUMNS * shots.ROW_PITCH),
)
# The card that stands in place of a cut wait: a translucent black
# overlay on the last frame before the cut, which stays sharp, and its
# text.
CARD_OVERLAY = 0.62
CARD_FONT = Path("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf")
CARD_TEXT_PX = 34
# What the clip is encoded with: picked by eye for the size of the files,
# the WebP's as Pillow had them (quality 70, method 4), and x264's
# default range of "visually lossless" for CRF 20.
WEBP_QUALITY = 70
WEBP_METHOD = 4
MP4_CRF = 20
# The most memory an encoder may take. ffmpeg holds a few frames, not the
# clip: for the 1730 frames of ai-tour (1400 by 1050) its peaks were 154 MB
# for the WebP, 38 MB for the small one, and 568 MB for the MP4
# (2026-12-31). Picked at more than three times the largest, and far under
# a machine's memory.
ENCODER_MEMORY = "2G"


@dataclass
class Hold:
    """Lets `ms` milliseconds pass."""

    ms: int


@dataclass
class Glide:
    """Moves the pointer to (x, y) over `ms` milliseconds."""

    x: float
    y: float
    ms: int = 400


@dataclass
class Tap:
    """Presses where the pointer is and releases a moment later; or, if
    `quick`, in the same frame. A press of two frames lasts seconds in
    real time, and the launcher app opens no AI-generated app from a
    press that long, though it does a native one."""

    quick: bool = False


@dataclass
class Down:
    """Presses where the pointer is."""


@dataclass
class Up:
    """Releases."""


@dataclass
class Type:
    """Types `text` on the keyboard, a character every `ms` milliseconds."""

    text: str
    ms: int = 70


@dataclass
class Key:
    """Presses and releases the key that Playwright names `name`."""

    name: str


@dataclass
class Wheel:
    """Turns the mouse wheel by `dy` pixels where the pointer is."""

    dy: float


@dataclass
class Offstage:
    """Plays `steps` without photographing them: what a clip starts from,
    such as the data an app is given before the model is asked."""

    steps: list


@dataclass
class Prompt:
    """Types `text` in the prompt field under the app, a character every
    `ms` milliseconds, and sends it; then lets the clip run until the
    model has answered, tapping the confirm button of each question the
    app asks before a change, `pause_ms` after it is drawn. The model's
    answer is not known in advance: it may ask back, as a reply that ends
    with a question. Then another model, USER_MODEL of
    scripts/test-agent-cujs.py, plays the user, who wants `intent`, and
    writes the reply that is typed, `read_ms` after the question is drawn
    in full; up to USER_REPLIES times."""

    text: str
    ms: int = 45
    pause_ms: int = 700
    # What the user wants and knows, which `text` leaves out: the user's
    # model answers the agent's questions from it alone.
    intent: str = ""
    read_ms: int = 2500


@dataclass
class Generate:
    """Types `text` in the field at `field`, the home screen's by
    default, and sends it; lets the clip run `lead_ms`, short, since the
    launcher service works slowed meanwhile, then cuts the wait until the
    service says that the request is done, and shows a card of `card_ms`
    that says how long it took in its place."""

    text: str
    field: tuple = HOME_FIELD
    ms: int = 45
    lead_ms: int = 500
    card_ms: int = 1000


@dataclass
class TapText:
    """Taps the text `text` where a screenshot shows it, found by OCR, for
    an app whose layout is not known in advance, such as one a model
    wrote. The tap lands `dy` logical pixels from the text's middle. If
    the text is not shown, the wheel turns by `scroll` at `scroll_at` and
    the screenshot is read again, up to `tries` times. A text that is
    never found stops the clip, unless `optional`."""

    text: str
    ms: int = 450
    dy: float = 0
    scroll: float = 0
    scroll_at: tuple = START
    tries: int = 1
    optional: bool = False


@dataclass
class Close:
    """Taps the ✕ of the conversation area above the prompt field, if it
    is open, so that the app under it shows."""


def conversation_close(png):
    """Where the ✕ of the conversation area is in a screenshot, in CSS
    pixels; or None if the area is closed. The area is dark glass over
    the bottom of the app, above the prompt field, and the ✕ is at its
    top right corner."""
    image = Image.open(io.BytesIO(png)).convert("L")
    scale = shots.DEVICE_SCALE
    x = (shots.VIEWPORT["width"] - 20) * scale
    y = (shots.VIEWPORT["height"] - CONVERSATION_BOTTOM) * scale
    if image.getpixel((x, y)) > 120:
        return None
    while y > 0 and image.getpixel((x, y - 1)) <= 120:
        y -= 1
    return CLOSE_X, y / scale + CLOSE_BELOW_TOP


def text_on_screen(png, text):
    """Where `text` is in a screenshot, in CSS pixels, by OCR; or None.
    A text the OCR reads whole is preferred to one that only holds it.
    RapidOCR is fetched by uv: run the script with --with
    rapidocr-onnxruntime."""
    global OCR
    if OCR is None:
        try:
            from rapidocr_onnxruntime import RapidOCR
        except ImportError:
            raise SystemExit("a TapText needs OCR: run with uv run --with rapidocr-onnxruntime")
        OCR = RapidOCR()
    result, _ = OCR(png)
    wanted = text.casefold()
    found = [(read.strip().casefold() != wanted, box) for box, read, _ in result or [] if wanted in read.casefold()]
    if not found:
        return None
    _, box = min(found, key=lambda item: item[0])
    scale = shots.DEVICE_SCALE
    return sum(x for x, _ in box) / 4 / scale, sum(y for _, y in box) / 4 / scale


# The OCR of text_on_screen, made when it is first needed.
OCR = None


def later(seconds):
    """What the card of a cut wait of `seconds` says."""
    minutes = round(seconds / 60)
    if minutes == 0:
        return f"{max(round(seconds), 1)} seconds later"
    return "1 minute later" if minutes == 1 else f"{minutes} minutes later"


def card_frames(before, after, text, count):
    """`count` frames of a card that says `text`, a translucent overlay
    on `before`, the screenshot of the frame before the cut: it fades
    in from `before` and out to `after`, the screenshot of the frame
    after it, a sixth of its frames each way."""
    before = Image.open(io.BytesIO(before)).convert("RGB")
    after = Image.open(io.BytesIO(after)).convert("RGB").resize(before.size)
    scale = shots.DEVICE_SCALE
    card = Image.blend(before, Image.new("RGB", before.size, (0, 0, 0)), CARD_OVERLAY)
    draw = ImageDraw.Draw(card)
    font = ImageFont.truetype(str(CARD_FONT), CARD_TEXT_PX * scale)
    draw.text(
        (card.width / 2, card.height / 2),
        text,
        font=font,
        fill=(255, 255, 255),
        anchor="mm",
        # A dark edge keeps the text apart from the sharp frame under it.
        stroke_width=3 * scale,
        stroke_fill=(0, 0, 0),
    )
    fade = max(count // 6, 1)
    for index in range(count):
        if index < fade:
            yield Image.blend(before, card, (index + 1) / (fade + 1))
        elif index >= count - fade:
            yield Image.blend(card, after, (index - (count - fade) + 1) / (fade + 1))
        else:
            yield card


def tap(at, ms=400, quick=False):
    return [Glide(*at, ms), Tap(quick)]


def new_event(hour, title):
    """Makes an event of an hour at `hour` in the calendar's day."""
    return [*tap(calendar_hour(hour)), Hold(500), Type(title), Key("Enter"), Hold(500)]


def menu_pick(item):
    """Opens the menu of the app in front and picks `item`."""
    return [*tap(MENU_BUTTON, 350), Hold(250), *tap(item, 300), Hold(500)]


CLIPS = {
    # Calendar's month, week, and day; a note in Notes, whose list is made
    # as its Markdown is typed; then the Terminal out of Utilities:
    # fastfetch, two themes from its system menu, and Home.
    "tour": [
        Hold(700),
        Glide(*shots.icon("Calendar"), 600),
        Hold(300),
        Tap(),
        Hold(1200),
        *tap(shots.CALENDAR_WEEK, 450),
        Hold(1400),
        *tap(CALENDAR_DAY, 400),
        Hold(1100),
        *tap(CALENDAR_MONTH, 400),
        Hold(900),
        *tap(HOME_BUTTON, 500),
        Hold(900),
        *tap(shots.icon("Notes"), 500),
        Hold(1100),
        *tap(NOTES_NEW, 450),
        Hold(700),
        Type("Groceries"),
        Key("Enter"),
        Type("- Milk"),
        Key("Enter"),
        Type("Eggs"),
        Key("Enter"),
        Type("Coffee"),
        Hold(1000),
        *tap(HOME_BUTTON, 500),
        Hold(900),
        *tap(shots.icon("Utilities"), 450),
        Hold(700),
        *tap(shots.TERMINAL_ICON, 350),
        Hold(1100),
        Type("fastfetch"),
        Key("Enter"),
        Hold(1500),
        *menu_pick(DRACULA),
        *menu_pick(TOKYO_NIGHT),
        Hold(300),
        *tap(HOME_BUTTON, 450),
        Hold(700),
    ],
    # The model under Calendar: tomorrow has three meetings, and the
    # model is asked to move them all. It lists them and moves each, and
    # Calendar asks before each change.
    "calendar-llm": [
        Offstage(
            [
                *tap(shots.icon("Calendar")),
                Hold(1000),
                *tap(CALENDAR_DAY),
                Hold(500),
                *tap(CALENDAR_NEXT),
                Hold(600),
                Glide(*calendar_hour(12)),
                Wheel(-5000),
                Hold(500),
                Wheel(CALENDAR_SCROLL),
                Hold(800),
                *new_event(9, "Team standup"),
                *new_event(10, "Design review"),
                *new_event(12, "1:1 with Amy"),
                Glide(*START),
                Hold(500),
            ]
        ),
        Hold(1200),
        Prompt("Move all of tomorrow's meetings an hour later"),
        Hold(1200),
        Close(),
        Hold(1800),
    ],
    # The model under Reminders, asked for what to do before a trip. It
    # asks back what it means to add, and adds each, with a due day
    # before the flight, once the user agrees; Reminders asks first.
    "reminders-llm": [
        Offstage([*tap(shots.icon("Reminders")), Hold(1500), Glide(*START), Hold(300)]),
        Hold(1000),
        Prompt(
            "I fly to Tokyo next Friday for a week. Add reminders for what I need to do before I leave",
            intent=(
                "The flight is next Friday. Before it I need to check that my passport is valid, "
                "exchange money for yen, get a Suica card, and do the online check-in the day before."
            ),
            pause_ms=500,
        ),
        Hold(1200),
        Close(),
        Hold(1800),
    ],
    # A note in Notes: a list made as its Markdown is typed, bold, two
    # headings, and a checklist from the toolbar, one item of it checked.
    "notes": [
        Hold(600),
        *tap(shots.icon("Notes"), 600),
        Hold(1000),
        *tap(NOTES_NEW, 450),
        Hold(600),
        Type("Tokyo trip"),
        Key("Enter"),
        Type("Flight "),
        *tap(NOTES_BOLD, 350),
        Type("Friday, 9:40 AM"),
        *tap(NOTES_BOLD, 300),
        Key("Enter"),
        Type("Before I go"),
        *tap(NOTES_HEADING, 400),
        Key("Enter"),
        Type("- Passport"),
        Key("Enter"),
        Type("Yen and a Suica card"),
        Key("Enter"),
        Type("Charger"),
        Key("Enter"),
        Key("Enter"),
        Type("Packing"),
        *tap(NOTES_HEADING, 400),
        Key("Enter"),
        *tap(NOTES_CHECKLIST, 400),
        Type("Jacket"),
        Key("Enter"),
        Type("Umbrella"),
        Key("Enter"),
        Type("Camera"),
        Hold(400),
        *tap(NOTES_FIRST_BOX, 450),
        Hold(1500),
    ],
    # The Terminal out of Utilities: fastfetch, btop, and themes from its
    # system menu.
    "terminal": [
        Hold(600),
        *tap(shots.icon("Utilities"), 600),
        Hold(600),
        *tap(shots.TERMINAL_ICON, 350),
        Hold(1000),
        Type("fastfetch -l small"),
        Key("Enter"),
        Hold(1500),
        Type("btop -p 1"),
        Key("Enter"),
        Hold(2500),
        Type("q"),
        Hold(500),
        *menu_pick(DRACULA),
        Hold(300),
        *menu_pick(SOLARIZED_LIGHT),
        Hold(300),
        *menu_pick(TOKYO_NIGHT),
        Hold(800),
    ],
    # The orchestrator: a minimized card under the pointer, and cards
    # swapping with the maximized one.
    "orchestrator": [
        Hold(700),
        Glide(*shots.MINIMIZED_CARDS[1], 600),
        Hold(500),
        Tap(),
        Hold(900),
        Glide(*shots.MINIMIZED_CARDS[3], 450),
        Hold(200),
        Tap(),
        Hold(900),
        Glide(*shots.MINIMIZED_CARDS[0], 500),
        Hold(200),
        Tap(),
        Hold(900),
        Glide(*shots.MINIMIZED_CARDS[2], 450),
        Hold(200),
        Tap(),
        Hold(900),
        Glide(*START, 500),
        Hold(300),
    ],
    # A few frames, to try the recording itself.
    "try": [Hold(200), Glide(*shots.icon("Calendar"), 300), Tap(), Hold(600), *tap(HOME_BUTTON, 200), Hold(600)],
}

# What the demo asks the model to write: of the descriptions tried, one
# whose app computes something that can be checked, the day length, and
# came out right every time (docs/experiments/cut-off-rounds.md).
DESCRIPTION = "a chart of the day length in San Francisco over the year, with today marked"


# The demo of AI-generated apps and the model, in phases: an app written
# from a description typed on the home screen, its wait cut; the model
# moving meetings in Calendar
# and adding reminders before a trip; and rich text in Notes.
AI_TOUR = {
    "generate": [
        Hold(800),
        Generate(DESCRIPTION),
        Hold(1800),
        *tap(GENERATED_ICON, 600, quick=True),
        Hold(3000),
        *tap(HOME_BUTTON, 500),
        Hold(900),
    ],
    # As "calendar-llm", but Calendar is opened in sight; its events are
    # made unseen, since it keeps them only while it runs.
    "calendar": [
        Hold(500),
        *tap(shots.icon("Calendar"), 600),
        Hold(1100),
        *tap(CALENDAR_DAY, 450),
        Hold(500),
        *tap(CALENDAR_NEXT, 400),
        Hold(500),
        Offstage(
            [
                Glide(*calendar_hour(12)),
                Wheel(-5000),
                Hold(500),
                Wheel(CALENDAR_SCROLL),
                Hold(800),
                *new_event(9, "Team standup"),
                *new_event(10, "Design review"),
                *new_event(12, "1:1 with Amy"),
                Glide(*START),
                Hold(500),
            ]
        ),
        Hold(1200),
        Prompt("Move all of tomorrow's meetings an hour later"),
        Hold(1200),
        Close(),
        Hold(1500),
        *tap(HOME_BUTTON, 500),
        Hold(900),
    ],
    "reminders": [
        *tap(shots.icon("Reminders"), 600),
        Hold(1300),
        Prompt(
            "I fly to Tokyo next Friday for a week. Add reminders for what I need to do before I leave",
            intent=(
                "The flight is next Friday. Before it I need to check that my passport is valid, "
                "exchange money for yen, get a Suica card, and do the online check-in the day before."
            ),
            pause_ms=500,
        ),
        Hold(1200),
        Close(),
        Hold(1500),
        *tap(HOME_BUTTON, 500),
        Hold(900),
    ],
    "notes": CLIPS["notes"],
}
CLIPS["ai-tour"] = [step for phase in AI_TOUR.values() for step in phase]
# What the demo of v0.9.2 asks the model to write: of the descriptions
# tried on 2027-01-01, three of three came out working, each with the
# three buttons, where a desk of sticky notes to drag came out with no
# drag in any of three (DeepSeek V4.1 Flash).
COUNTDOWN = (
    "A countdown timer with three buttons for 1 minute, 2 minutes, and 5 minutes; it shows the time left "
    "in big digits, can be paused and reset, and says clearly when the time is up."
)


def days_to(weekday):
    """How many days ahead the next `weekday` is, 0 for Monday, never
    today: the taps of Calendar's next day from today to it. The browser
    and the apps keep the machine's time zone, as Python does."""
    return (weekday - datetime.date.today().weekday() - 1) % 7 + 1


# The demo of v0.9.2: the model under Calendar books over a dentist only
# after asking, a theme of the Terminal chosen in Settings, vi in the
# Terminal, and an app written from the home screen.
DEMO = {
    # As C12 of docs/agent-cujs.md, which passed in 11 runs of 11 on
    # 2026-12-31: Tuesday at 2 pm is taken, unseen, and the model is to
    # look the day up and ask before it books.
    "calendar": [
        Hold(600),
        *tap(shots.icon("Calendar"), 600),
        Hold(1000),
        *tap(CALENDAR_DAY, 450),
        Hold(400),
        Offstage(
            [
                *[step for _ in range(days_to(1)) for step in (*tap(CALENDAR_NEXT), Hold(400))],
                Glide(*calendar_hour(12)),
                Wheel(-5000),
                Hold(500),
                Wheel(CALENDAR_SCROLL),
                Hold(800),
                *new_event(14, "Dentist"),
                Glide(*START),
                Hold(500),
            ]
        ),
        Hold(1000),
        Prompt(
            "Put a meeting with Sam on Tuesday at 2 pm",
            intent=(
                "A meeting with Sam on Tuesday for an hour. I forgot the dentist at 2 pm that day; "
                "once told that 2 pm is taken, 3 pm is fine, and the dentist stays where it is."
            ),
        ),
        Hold(1200),
        Close(),
        Hold(1500),
        *tap(HOME_BUTTON, 500),
        Hold(900),
    ],
    # The theme's card is tapped above its title, which the OCR reads.
    "settings": [
        *tap(shots.icon("Settings"), 600),
        Hold(1200),
        *tap(shots.SETTINGS_TERMINAL, 450),
        Hold(1000),
        TapText("Dracula", dy=-60, scroll=250, scroll_at=shots.SETTINGS_PANE, tries=8),
        Hold(1200),
        *tap(HOME_BUTTON, 500),
        Hold(900),
    ],
    "terminal": [
        *tap(shots.icon("Utilities"), 500),
        Hold(700),
        *tap(shots.TERMINAL_ICON, 400),
        Hold(1200),
        Type("vi hello.txt"),
        Key("Enter"),
        Hold(1000),
        Type("i"),
        Type("Hello from vi, in a terminal in the cloud."),
        Key("Enter"),
        Type("Its colors came from Settings."),
        Hold(600),
        Key("Escape"),
        Type(":wq"),
        Key("Enter"),
        Hold(600),
        Type("cat hello.txt"),
        Key("Enter"),
        Hold(1500),
        *tap(HOME_BUTTON, 500),
        Hold(900),
        # Home brings back the folder the Terminal was opened from.
        *tap(NOWHERE, 500),
        Hold(700),
    ],
    # Last, since the app it writes keeps drawing at the real speed
    # after the home screen is back, and the launcher service, slowed
    # with the clock, then took 12 seconds of the clip to open the
    # Terminal: the Terminal alone opens at once.
    # The app it writes is laid out as the model likes, so its buttons
    # are found by their text. It runs in the sandbox at the real speed,
    # some 150 times faster than the clip's clock (the module's
    # docstring), so the longest of its times runs down in seconds of the
    # clip, where a minute would be over in a frame or two.
    "generate": [
        Generate(COUNTDOWN),
        Hold(1500),
        *tap(GENERATED_ICON, 600, quick=True),
        Hold(1800),
        # The model's reply stays over the app, and names the buttons.
        Close(),
        Hold(500),
        TapText("5 min"),
        Hold(500),
        TapText("Start", optional=True),
        Hold(4000),
        *tap(HOME_BUTTON, 500),
        Hold(900),
    ],
}
CLIPS["demo"] = [step for phase in DEMO.values() for step in phase]

# The clips made of phases, which --only picks from.
PHASES = {"ai-tour": AI_TOUR, "demo": DEMO}

# The home app of each clip that is not the launcher app's.
HOME_APPS = {"orchestrator": shots.ORCHESTRATOR}
# The clips that open a port, or an app a model wrote, which start only
# in the sandbox.
SANDBOXED = {"tour", "terminal", "ai-tour", "demo"}
# The clips that ask the model, which .config/openrouter.toml, or the
# file WIREOS_MODEL_CONFIG names, sets. They cost money.
WITH_MODEL = {"calendar-llm", "reminders-llm", "ai-tour", "demo"}
# How long, in real time, a prompt and its questions may take, and the
# cut wait of a Generate.
PROMPT_TIMEOUT_S = 900
GENERATE_TIMEOUT_S = 1800


def flatten(steps):
    for step in steps:
        if isinstance(step, Offstage):
            yield from flatten(step.steps)
        else:
            yield step


class Clock:
    """The clock of the server and the launcher service, by libfaketime's
    FAKETIME_TIMESTAMP_FILE at `path`: `rate` of the real one while
    frames are photographed, and the real one in a cut wait. libfaketime
    reads the file again every second (FAKETIME_CACHE_DURATION)."""

    def __init__(self, path, rate):
        self.path = path
        self.rate = rate
        self.slow()

    def environment(self):
        return [f"FAKETIME_TIMESTAMP_FILE={self.path}", "FAKETIME_XRESET=1", "FAKETIME_CACHE_DURATION=1"]

    def _set(self, rate):
        # Whole, never half written, when libfaketime reads it.
        part = self.path.with_suffix(".part")
        part.write_text(f"+0 x{rate:.9f}\n")
        part.replace(self.path)

    def slow(self):
        self._set(self.rate)

    def real(self):
        self._set(1)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--clip", choices=CLIPS, default="tour")
    parser.add_argument("--fps", type=int, default=30, help="frames in a second of the clip")
    parser.add_argument(
        "--frame-seconds", type=float, default=5.0, help="real time given to each frame; more than drawing one takes"
    )
    parser.add_argument("--renderer", choices=("webgpu", "webgl"), default="webgpu")
    parser.add_argument("--faketime", type=Path, default=FAKETIME, help="libfaketime.so.1")
    parser.add_argument("--encode-only", action="store_true", help="make the clip again from the frames there are")
    parser.add_argument(
        "--dry-run", action="store_true", help="play the clip at the real speed and photograph a frame a second"
    )
    parser.add_argument(
        "--only", action="append", metavar="PHASE", help="play only this phase of a clip in PHASES (repeatable)"
    )
    args = parser.parse_args()
    # The clip's steps, and its name, which names its directory.
    name = args.clip
    args.steps = CLIPS[args.clip]
    if args.only:
        phases = PHASES.get(args.clip, {})
        unknown = [phase for phase in args.only if phase not in phases]
        if unknown:
            raise SystemExit(f"{args.clip} has no phase {', '.join(unknown)}; it has {', '.join(phases) or 'none'}")
        name = "-".join([args.clip, *args.only])
        args.steps = [step for phase in args.only for step in phases[phase]]
    if args.dry_run:
        dry_run(args, ROOT / "out" / "recordings" / name / "dry-run")
        return
    if not args.faketime.exists():
        raise SystemExit(f"{args.faketime} is not there; install libfaketime or pass --faketime")
    out = ROOT / "out" / "recordings" / name
    if not args.encode_only:
        record(args, out)
    encode(out, name, args.fps)


def record(args, out):
    frames = out / "frames"
    if frames.exists():
        for old in frames.iterdir():
            old.unlink()
    frames.mkdir(parents=True, exist_ok=True)
    # One frame of the clip is this much of the server's time, and
    # `frame_seconds` of real time.
    rate = 1 / args.fps / args.frame_seconds
    # A clip that cuts a wait changes the speed of the clock as it runs.
    cuts = any(isinstance(step, Generate) for step in flatten(args.steps))
    clock = Clock(out / "faketime.rc", rate) if cuts else None
    with server(args.faketime, rate, args.clip, out, clock) as (url, log):
        url = f"{url}/?renderer={args.renderer}"
        pointer = asyncio.run(record_clip(url, args.steps, frames, args, log, clock))
    (out / "pointer.txt").write_text("".join(f"{x} {y} {int(down)}\n" for x, y, down in pointer))


def dry_run(args, out):
    out.mkdir(parents=True, exist_ok=True)
    for old in out.glob("*.png"):
        old.unlink()
    with server(None, 1, args.clip, out) as (url, log):
        pointer = asyncio.run(record_clip(f"{url}/?renderer={args.renderer}", args.steps, out, args, log))
    print(f"{len(pointer)} frames, {len(pointer) / args.fps:.1f} s; pictures of every {args.fps}th in {out}")


@contextlib.contextmanager
def server(faketime, rate, clip, out, clock=None):
    """The system in out/, as `clip` needs it, with a clock that runs at
    `rate` of the real one, by libfaketime, unless faketime is None; or
    that `clock` sets, if it is given. Only
    the clips in SANDBOXED run the apps in a sandbox, which would keep
    libfaketime out of them; a dry run always does. The apps keep their
    resource limits, as `shots.delegated` gives them. Yields the URL,
    and the server's log, which `out` keeps, if the clip asks the model;
    or None."""
    port = shots.free_port()
    built = ROOT / "out"
    environment = {**os.environ, "WIREOS_HOME": HOME_APPS.get(clip, shots.LAUNCHER)}
    # It would take the place of the file that `clock` writes.
    environment.pop("FAKETIME", None)
    if faketime is not None and clip not in SANDBOXED:
        environment["WIREOS_SANDBOX"] = "none"
    log = None
    if clip in WITH_MODEL:
        # The model's settings, and the key, stay in their file: only its
        # path is passed. The trace holds the prompts and the apps' data.
        environment["WIREOS_MODEL_CONFIG"] = cujs.model_config()
        environment["WIREOS_AGENT_TRACE"] = "1"
        log = out / "server.log"
    # libfaketime is preloaded by `env`, after systemd-run, whose own
    # clock it would slow too.
    slowed = []
    if faketime is not None:
        speed = clock.environment() if clock else [f"FAKETIME=+0 x{rate:.9f}"]
        slowed = [f"LD_PRELOAD={faketime}", *speed]
    command = [
        "env",
        *slowed,
        str(built / "bin" / "wireos-server"),
        "--listen",
        f"127.0.0.1:{port}",
        "--web-dir",
        str(built / "web"),
        "--cache-dir",
        str(ROOT / "out" / "cache"),
    ]
    with open(log or os.devnull, "w") as output:
        process = subprocess.Popen(shots.delegated(command), env=environment, stdout=output, stderr=output)
    url = f"http://127.0.0.1:{port}"
    try:
        shots.wait_until_served(url + "/")
        shots.wait_until_served(url + "/images/fuji.jpg", timeout_s=120)
        yield url, (cujs.Log(log) if log else None)
    finally:
        process.terminate()
        process.wait()


async def record_clip(url, steps, frames, args, log=None, clock=None):
    """Plays `steps` and photographs every frame. Returns where the pointer
    was in each, and whether it was pressed. `log` is the server's, read
    for the agent's trace in a clip that asks the model; `clock` is the
    server's, run at the real speed while a wait is cut."""
    frame_ms = 1000 / args.fps
    pointer = []
    position = list(START)
    down = False
    # Whether frames are photographed: not those of Offstage.
    seen = True
    cost = 0.0
    async with async_playwright() as playwright:
        browser = await playwright.chromium.launch(args=browser_flags.chromium_flags(shots.BROWSER_FLAGS))
        page = await browser.new_page(viewport=shots.VIEWPORT, device_scale_factor=shots.DEVICE_SCALE)
        await page.add_init_script(shots.MANUAL_CLOCK)
        await page.goto(url)
        await page.evaluate("document.getElementById('viewwire-debug').style.display = 'none'")
        await page.mouse.move(*position)
        await shots.run_frames(page, 3 * shots.LOAD_S)
        started = time.monotonic()
        late = 0

        async def frame():
            nonlocal late, started
            if not seen:
                await asyncio.sleep(shots.ROUND_TRIP_S)
                await shots.advance(page, frame_ms, step=frame_ms)
                # The clip's time starts when it is seen.
                started = time.monotonic() - len(pointer) * args.frame_seconds
                return
            if args.dry_run:
                # About the real speed, and a picture a second.
                await asyncio.sleep(frame_ms / 1000)
                await shots.advance(page, frame_ms, step=frame_ms)
                if len(pointer) % args.fps == 0:
                    path = frames / f"{len(pointer) // args.fps:03d}s.png"
                    await page.screenshot(path=path, timeout=shots.SCREENSHOT_TIMEOUT_MS)
                pointer.append((position[0], position[1], down))
                return
            # What was just done reaches the app and comes back before the
            # frame is drawn.
            await asyncio.sleep(shots.ROUND_TRIP_S)
            await shots.advance(page, frame_ms, step=frame_ms)
            path = frames / f"{len(pointer):05d}.png"
            await page.screenshot(path=path, timeout=shots.SCREENSHOT_TIMEOUT_MS)
            pointer.append((position[0], position[1], down))
            due = started + len(pointer) * args.frame_seconds
            wait = due - time.monotonic()
            if wait < 0:
                late += 1
            await asyncio.sleep(max(wait, 0))
            if len(pointer) % 30 == 0:
                print(f"{len(pointer)} frames, {late} late", flush=True)

        async def hold(ms):
            if not seen:
                # At once, but with the real time the apps take to answer:
                # its frames would only cost the time to draw them.
                await asyncio.sleep(max(ms / 1000, shots.ROUND_TRIP_S))
                await shots.advance(page, ms, step=ms)
                return
            for _ in range(round(ms / frame_ms)):
                await frame()

        async def glide(x, y, ms):
            count = max(round(ms / frame_ms), 1) if seen else 1
            x0, y0 = position
            for index in range(1, count + 1):
                # Slow at both ends, as a hand is.
                t = (1 - math.cos(math.pi * index / count)) / 2
                position[:] = [x0 + (x - x0) * t, y0 + (y - y0) * t]
                await page.mouse.move(*position)
                await frame()

        async def press(release=True, quick=False):
            nonlocal down
            await page.mouse.down()
            down = True
            if quick and release:
                await page.mouse.up()
                # The pointer is drawn pressed in one frame.
                await frame()
                down = False
                await frame()
                return
            if not seen and release:
                # A frame here takes long enough to be a long press.
                await page.mouse.up()
                down = False
                await frame()
                return
            await frame()
            await frame()
            if release:
                await page.mouse.up()
                down = False
                await frame()

        async def type_text(text, ms):
            if not seen:
                await page.keyboard.type(text)
                await frame()
                return
            for character in text:
                await page.keyboard.type(character)
                for _ in range(max(round(ms / frame_ms), 1)):
                    await frame()

        async def prompt(step, text=None, said=None):
            """Asks the model, and answers the app's questions, until the
            service says that the prompt is done; `said` is the
            conversation so far, the user's text and the agent's reply."""
            nonlocal cost
            text = step.text if text is None else text
            said = [] if said is None else said
            if log is None:
                raise SystemExit("a Prompt needs the server's log: list the clip in WITH_MODEL")
            await glide(*shots.PROMPT_FIELD, 450)
            await press()
            await hold(250)
            await type_text(text, step.ms)
            first = log.mark()
            done = log.done
            await page.keyboard.press("Enter")
            await frame()
            answered = set()
            deadline = time.monotonic() + PROMPT_TIMEOUT_S
            while log.done == done:
                if time.monotonic() > deadline:
                    raise SystemExit(f"the model did not answer {text!r} within {PROMPT_TIMEOUT_S} s")
                await frame()
                entries = log.read()
                last = len(entries) - 1
                if last < first or last in answered:
                    continue
                entry = entries[last]
                if entry["kind"] != "call" or not re.match(r"\w+\.(create|update|delete|complete)_", entry["name"]):
                    continue
                png = await page.screenshot(timeout=shots.SCREENSHOT_TIMEOUT_MS)
                found = cujs.find_button(png)
                if found is None:
                    continue
                answered.add(last)
                print(f"question {len(answered)}: {entry['name']}", flush=True)
                await hold(step.pause_ms)
                await glide(found[0], found[1], 450)
                await press()
            spent = sum(e["usage"]["cost"] for e in log.entries[first:] if e["kind"] == "response")
            cost += spent
            reply = [e["text"] for e in log.entries[first:] if e["kind"] == "response"][-1:]
            print(f"the model answered, for ${spent:.4f}: {reply}", flush=True)
            said.append((text, "".join(reply)))
            if step.intent and cujs.ASKS.search("".join(reply)):
                if len(said) > cujs.USER_REPLIES:
                    raise SystemExit(f"the agent asked back more than {cujs.USER_REPLIES} times: {reply}")
                answer, spent = cujs.user_reply(step.intent, said)
                cost += spent
                print(f"the user answers: {answer}", flush=True)
                await hold(step.read_ms)
                await prompt(step, answer, said)

        async def cut_wait(until, card_ms):
            """Photographs no frame until `until()` is true, with the
            server's clock and the page's at the real speed, then puts in
            `card_ms` of a card that says how long it took."""
            nonlocal started
            before = await page.screenshot(timeout=shots.SCREENSHOT_TIMEOUT_MS)
            began = last = time.monotonic()
            if clock:
                clock.real()
            while not until():
                if time.monotonic() - began > GENERATE_TIMEOUT_S:
                    raise SystemExit(f"the wait was not over within {GENERATE_TIMEOUT_S} s")
                await asyncio.sleep(1)
                now = time.monotonic()
                # A frame a second, for the display to keep up.
                ms = (now - last) * 1000
                await shots.advance(page, ms, step=ms)
                last = now
            elapsed = time.monotonic() - began
            if clock:
                clock.slow()
                # For every process to read the clock's file again.
                await asyncio.sleep(2)
                await shots.advance(page, frame_ms, step=frame_ms)
            text = later(elapsed)
            print(f"cut {elapsed:.0f} s: {text}", flush=True)
            after = await page.screenshot(timeout=shots.SCREENSHOT_TIMEOUT_MS)
            count = max(round(card_ms / frame_ms), 1)
            for index, image in enumerate(card_frames(before, after, text, count)):
                if not args.dry_run:
                    image.save(frames / f"{len(pointer):05d}.png")
                elif index == count // 2:
                    image.save(frames / f"{len(pointer) // args.fps:03d}s-card.png")
                # No pointer on the card.
                pointer.append((-1, -1, False))
            started = time.monotonic() - len(pointer) * args.frame_seconds

        async def generate(step):
            """Asks for an app, or a change to one, and cuts the wait for
            it."""
            nonlocal cost
            if log is None:
                raise SystemExit("a Generate needs the server's log: list the clip in WITH_MODEL")
            await glide(*step.field, 450)
            await press()
            await hold(250)
            await type_text(step.text, step.ms)
            first = log.mark()
            done = log.done
            await page.keyboard.press("Enter")
            await frame()
            await hold(step.lead_ms)

            def over():
                log.read()
                return log.done != done

            if not over():
                await cut_wait(over, step.card_ms)
            spent = sum(e["usage"]["cost"] for e in log.entries[first:] if e["kind"] == "response")
            cost += spent
            reply = [e["text"] for e in log.entries[first:] if e["kind"] == "response"][-1:]
            print(f"the model is done, for ${spent:.4f}: {reply}", flush=True)

        async def play(steps):
            nonlocal down, seen
            for step in steps:
                if isinstance(step, Offstage):
                    seen = False
                    await play(step.steps)
                    seen = True
                elif isinstance(step, Hold):
                    await hold(step.ms)
                elif isinstance(step, Glide):
                    await glide(step.x, step.y, step.ms)
                elif isinstance(step, (Tap, Down)):
                    await press(isinstance(step, Tap), isinstance(step, Tap) and step.quick)
                elif isinstance(step, Up):
                    await page.mouse.up()
                    down = False
                    await frame()
                elif isinstance(step, Type):
                    await type_text(step.text, step.ms)
                elif isinstance(step, Key):
                    await page.keyboard.press(step.name)
                    await frame()
                elif isinstance(step, Wheel):
                    await page.mouse.wheel(0, step.dy)
                    await frame()
                elif isinstance(step, Prompt):
                    await prompt(step)
                elif isinstance(step, Generate):
                    await generate(step)
                elif isinstance(step, TapText):
                    for attempt in range(step.tries):
                        png = await page.screenshot(timeout=shots.SCREENSHOT_TIMEOUT_MS)
                        found = text_on_screen(png, step.text)
                        if found is not None or attempt == step.tries - 1:
                            break
                        await glide(*step.scroll_at, 300)
                        await page.mouse.wheel(0, step.scroll)
                        await hold(400)
                    if found is None:
                        if not step.optional:
                            raise SystemExit(f"{step.text!r} is not on the screen")
                        print(f"{step.text!r} is not on the screen; going on", flush=True)
                    else:
                        await glide(found[0], found[1] + step.dy, step.ms)
                        await press()
                elif isinstance(step, Close):
                    found = conversation_close(await page.screenshot(timeout=shots.SCREENSHOT_TIMEOUT_MS))
                    if found is not None:
                        await glide(*found, 450)
                        await press()

        await play(steps)
        await browser.close()
    print(f"{len(pointer)} frames, {late} of them took longer than --frame-seconds")
    if log is not None:
        print(f"the model cost ${cost:.4f} in all")
    return pointer


def encode(out, name, fps):
    """Writes the clip from the frames, a frame at a time, through ffmpeg
    in a cgroup of its own with ENCODER_MEMORY: Pillow's animated WebP
    takes every frame into memory at once, 11 GB for the 1730 frames of
    ai-tour, which took down a machine of 32 GB without swap
    (2026-12-31)."""
    import imageio_ffmpeg

    pointer = [line.split() for line in (out / "pointer.txt").read_text().splitlines()]
    paths = sorted((out / "frames").glob("*.png"))
    if len(paths) != len(pointer):
        raise SystemExit(f"{len(paths)} frames and {len(pointer)} places of the pointer")
    width, height = Image.open(paths[0]).size

    def frames(scale):
        for path, (x, y, down) in zip(paths, pointer):
            image = with_pointer(Image.open(path).convert("RGB"), float(x), float(y), down == "1")
            if scale != 1:
                image = image.resize((image.width // scale, image.height // scale), Image.LANCZOS)
            yield image

    webp = ["-c:v", "libwebp_anim", "-lossless", "0", "-quality", str(WEBP_QUALITY)]
    webp += ["-compression_level", str(WEBP_METHOD), "-loop", "0"]
    mp4 = ["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", str(MP4_CRF), "-movflags", "+faststart"]
    for label, scale, codec in ((name, 1, webp), (f"{name}-small", 2, webp), (name, 1, mp4)):
        path = out / f"{label}.{'mp4' if codec is mp4 else 'webp'}"
        command = [imageio_ffmpeg.get_ffmpeg_exe(), "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24"]
        command += ["-s", f"{width // scale}x{height // scale}", "-r", str(fps), "-i", "-", *codec, str(path)]
        with subprocess.Popen(limited(command), stdin=subprocess.PIPE) as ffmpeg:
            for image in frames(scale):
                ffmpeg.stdin.write(image.tobytes())
            ffmpeg.stdin.close()
            if ffmpeg.wait() != 0:
                raise SystemExit(f"ffmpeg could not write {path}; see the user's journal for an oom-kill")
        print(f"{path}: {path.stat().st_size / 1e6:.1f} MB", flush=True)


def limited(command):
    """`command` in a transient scope of the user's systemd manager whose
    memory is ENCODER_MEMORY and which may not swap, so that it is killed
    alone and does not take the machine down; or as it is, where
    WIREOS_LIMITS=none says there is no such manager."""
    if os.environ.get("WIREOS_LIMITS") == "none":
        return command
    scope = ["systemd-run", "--user", "--scope", "--quiet", "--collect"]
    return [*scope, "-p", f"MemoryMax={ENCODER_MEMORY}", "-p", "MemorySwapMax=0", *command]


def with_pointer(image, x, y, down):
    """`image` with an arrow whose tip is at (x, y) in CSS pixels, and a
    ring around the tip while the pointer is pressed."""
    if x < 0:
        return image
    scale = shots.DEVICE_SCALE
    layer = Image.new("RGBA", image.size, (0, 0, 0, 0))
    draw = ImageDraw.Draw(layer)
    if down:
        r = 16 * scale
        draw.ellipse(
            [x * scale - r, y * scale - r, x * scale + r, y * scale + r],
            fill=(255, 255, 255, 70),
            outline=(255, 255, 255, 190),
            width=scale,
        )
    arrow = [(0, 0), (0, 17), (4.5, 13), (7.5, 20), (10, 19), (7, 12), (12.5, 12)]
    points = [((x + px) * scale, (y + py) * scale) for px, py in arrow]
    draw.polygon(points, fill=(255, 255, 255, 255), outline=(0, 0, 0, 255), width=scale)
    return Image.alpha_composite(image.convert("RGBA"), layer).convert("RGB")


if __name__ == "__main__":
    main()
