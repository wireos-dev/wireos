#!/usr/bin/env python3
"""Takes screenshots of the system in a headless browser and compares them.

Each scene opens the system in a new page, so in a new session, with the
home app the scene is of, the launcher app or the orchestrator, and plays
a few steps: pointer movement, presses, and time passing. The page's clock
(`performance.now` and `requestAnimationFrame`) is replaced by one that
moves only when a step says so, and the browser renders in software, so a
scene draws the same pixels every time.

Comparisons, none of which needs images kept in the repository:

- WebGPU against WebGL 2, which must draw the same pixels, up to rounding.
- A scene that crashes the browser's GPU process against one that does
  not, which must draw the same pixels once the display has set its
  renderer up again.
- With --baseline REV, the same scenes drawn by revision REV of this
  repository, built in a worktree under the output directory with the
  revisions of the apps and of ViewWire that it names, against the working
  tree.
- With --against DIR, the same scenes as drawn earlier into DIR, such as
  the `current` directory of another run.

The system is built with scripts/make-world.sh; with --local, from the
checkouts of ViewWire and the apps under world/ as they are, to see what
changes there do before they are committed.

Screenshots, and an image of each difference, go to out/screenshots/.
The exit status is 1 if a comparison fails.

Requires Python 3.10 or later, Playwright and Pillow, fonts on the
machine, and libfaketime (`sudo apt install libfaketime`) for the scenes
that show the apps' clock, as FIXED_CLOCK says. With uv, which fetches the two packages for the run:

    uv run --with playwright --with pillow playwright install chromium
    uv run --with playwright --with pillow scripts/screenshots.py

See "Development environment" in CLAUDE.md for the system's packages.
"""

import argparse
import asyncio
import contextlib
import datetime
import http.server
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request
from dataclasses import dataclass
from pathlib import Path

from PIL import Image, ImageChops
from playwright.async_api import async_playwright
import browser as browser_flags

ROOT = Path(__file__).resolve().parent.parent

# The page in CSS pixels, at two device pixels per CSS pixel. The display
# draws two device pixels per logical pixel on a screen that is not a
# phone's, so positions in the scenes are both CSS and logical pixels.
VIEWPORT = {"width": 700, "height": 525}
DEVICE_SCALE = 2

# Software rendering for both APIs, so that the pixels do not depend on the
# machine's GPU.
BROWSER_FLAGS = [
    "--enable-unsafe-webgpu",
    "--enable-features=Vulkan",
    "--use-vulkan=swiftshader",
    "--use-webgpu-adapter=swiftshader",
    "--use-angle=swiftshader",
    "--ignore-gpu-blocklist",
]

# Replaces the page's clock with one that moves only when __advance is
# called, running the animation frames due on the way.
MANUAL_CLOCK = """
(() => {
  let now = 0;
  let frames = [];
  performance.now = () => now;
  window.requestAnimationFrame = (callback) => {
    frames.push(callback);
    return frames.length;
  };
  window.__frame = () => {
    const due = frames;
    frames = [];
    for (const callback of due) callback(now);
  };
  window.__advance = (ms, step) => {
    const end = now + ms;
    while (now < end) {
      now = Math.min(end, now + step);
      const due = frames;
      frames = [];
      for (const callback of due) callback(now);
    }
  };
})();
"""

# Counts, in the page, what passes between the display and the server:
# the messages on its WebSockets, either way, and the requests and
# pictures not yet answered. A scene is settled when the count stops
# changing and nothing is in flight; see `settle`.
TRAFFIC = """
(() => {
  const traffic = { messages: 0, inFlight: 0 };
  window.__traffic = () => [traffic.messages, traffic.inFlight];
  const NativeWebSocket = window.WebSocket;
  window.WebSocket = class extends NativeWebSocket {
    constructor(...args) {
      super(...args);
      this.addEventListener("message", () => traffic.messages++);
    }
    send(data) {
      traffic.messages++;
      return super.send(data);
    }
  };
  const track = (promise) => {
    traffic.inFlight++;
    return promise.finally(() => traffic.inFlight--);
  };
  const nativeFetch = window.fetch;
  window.fetch = (...args) => track(nativeFetch(...args));
  const NativeImage = window.Image;
  window.Image = class extends NativeImage {
    set src(value) {
      track(new Promise((done) => {
        this.addEventListener("load", done, { once: true });
        this.addEventListener("error", done, { once: true });
      }));
      super.src = value;
    }
    get src() {
      return super.src;
    }
  };
})();
"""

# The time between two frames, in milliseconds.
FRAME_MS = 16
# How long, in real time, the app has to answer a press or a movement,
# in `record.py`; this script waits for the scene to settle instead.
ROUND_TRIP_S = 0.25
# How long, in real time, the page has to connect, receive its first
# scene, and download its pictures, in `record.py`.
LOAD_S = 3.0
# How long, in real time and in frames, the traffic must stay unchanged
# and nothing be in flight for a scene to count as settled after a step.
# On the L4 of docs/experiments/gpu-in-headless-chromium.md the longest
# pause within the answer to a click was 0.13 s; picked at about four
# times that. The frames count for software drawing, where one frame can
# take seconds and the answer arrives while it is drawn.
SETTLE_QUIET_S = 0.5
SETTLE_QUIET_FRAMES = 3
# The same after loading, when the server starts the home app and the
# system UI: the longest pause measured there was 0.73 s; picked at about
# twice that.
LOAD_QUIET_S = 1.5
# How long, in real time and in frames, a scene may take to settle before
# the shot is taken anyway, with a note; both must pass. The real time is
# picked well over the 6 s that loading took with software drawing on the
# same machine. The frames are for software drawing too, where one frame
# of an app opening took over 10 s and the app's answer came within 3
# frames: picked at ten times that.
SETTLE_TIMEOUT_S = 60.0
SETTLE_TIMEOUT_FRAMES = 30
# How often, in real time, the traffic is looked at while settling: picked
# well under SETTLE_QUIET_S.
SETTLE_POLL_S = 0.02

# Software rendering is slow, and a screenshot waits for a frame.
SCREENSHOT_TIMEOUT_MS = 180_000

# Largest difference in any color component, out of 255, that the two
# renderers may show at a pixel.
RENDERER_TOLERANCE = 2
# Largest difference that is not counted as a change between revisions:
# drawing the same scene twice can differ by 1 at a few pixels.
REVISION_TOLERANCE = 1

# The home screen as the registry arranges it, in
# crates/wireos-launcher/src/registry.rs: the apps on it and the folders,
# in order, and the apps in each folder. An icon is found by its name.
HOME = ["Calendar", "Reminders", "Notes", "Utilities", "Demo", "Settings"]
FOLDERS = {"Utilities": ["Calculator", "Terminal"], "Demo": ["Cards", "Controls", "List"]}
# Where the launcher app puts the middle of the first icon on the home
# screen, in the viewport above, and the middle of the first row of a
# folder's panel; the distance between two icons in a row of the home
# screen, which spreads them to its width, and of a folder's panel, and
# between two rows of the home screen; and how many icons a row of the
# home screen holds in the viewport, as apps/launcher/src/layout.ts says.
HOME_FIRST = (87, 106)
FOLDER_ROW_MIDDLE = (350, 248)
ICON_PITCH = 131.3
FOLDER_ICON_PITCH = 127.6
ROW_PITCH = 142.6
HOME_COLUMNS = 5


def folder_of(name):
    """The folder the app `name` is in, or None for one on the home screen."""
    return next((folder for folder, apps in FOLDERS.items() if name in apps), None)


def icon(name):
    """Where the icon of `name`, an app or a folder, is: on the home screen,
    or in its folder's panel while the folder is open. A row of the panel
    has at most three icons, as the launcher app's FOLDER_COLUMNS says."""
    folder = folder_of(name)
    if folder is None:
        row, column = divmod(HOME.index(name), HOME_COLUMNS)
        return (
            round(HOME_FIRST[0] + column * ICON_PITCH),
            round(HOME_FIRST[1] + row * ROW_PITCH),
        )
    apps = FOLDERS[folder]
    assert len(apps) <= 3, "a folder of one row"
    offset = apps.index(name) - (len(apps) - 1) / 2
    return (round(FOLDER_ROW_MIDDLE[0] + offset * FOLDER_ICON_PITCH), FOLDER_ROW_MIDDLE[1])


CALCULATOR_ICON = icon("Calculator")
FOLDER_ICON = icon("Demo")
CARDS_ICON = icon("Cards")
TERMINAL_ICON = icon("Terminal")
CALCULATOR_KEYS = {"7": (224, 278), "8": (308, 278), "×": (476, 278), "=": (476, 478)}
CARD = (350, 300)
CONTROLS_ICON = icon("Controls")
# The red slider's knob, and the end of its track.
RED_KNOB = (308, 253)
RED_END = (420, 253)
INVERT_TOGGLE = (480, 393)
LIST_ICON = icon("List")
# Over the list's rows, and the switch to its light look, under them.
LIST_ROWS = (350, 300)
LIST_LIGHT_SWITCH = (504, 485)
# Where the orchestrator puts its minimized cards, from the top.
MINIMIZED_CARDS = [(76, 73), (76, 199), (76, 326), (76, 452)]


@dataclass
class Wait:
    """Lets `ms` milliseconds of the page's time pass, drawing one frame at
    the end: animations depend only on the time, so the frames between
    would not change what is drawn, and each takes long in software."""

    ms: int


@dataclass
class At:
    """Lets the page's time pass until it reads `ms` milliseconds since
    the page was loaded, drawing one frame at the end, as Wait does: for
    a moment of an animation that plays in step with the display's
    clock, whatever time the steps before took."""

    ms: int


@dataclass
class Move:
    """Moves the mouse to (x, y)."""

    x: float
    y: float


@dataclass
class CrashGpu:
    """Crashes the browser's GPU process, and waits, without the page's
    time passing, until the display has set its renderer up again and
    downloaded its pictures again."""


@dataclass
class Click:
    """Presses and releases the mouse at (x, y)."""

    x: float
    y: float


@dataclass
class Press:
    """Presses the mouse at (x, y), without releasing it."""

    x: float
    y: float


@dataclass
class Release:
    """Releases the mouse where it is."""


@dataclass
class Wheel:
    """Turns the wheel where the mouse is by (dx, dy) pixels."""

    dx: float
    dy: float


@dataclass
class Resize:
    """Makes the page this many CSS pixels wide and high, as a window
    that is resized."""

    width: int
    height: int


@dataclass
class Idle:
    """Lets `seconds` of real time pass without the page's time passing,
    drawing what arrives: for a process that takes longer to start, or to
    answer, than an app does to answer a press."""

    seconds: float


@dataclass
class Type:
    """Types `text` on the keyboard, a key press and release for each
    character."""

    text: str


@dataclass
class Key:
    """Presses and releases the key that Playwright names `name`, such as
    "Enter"."""

    name: str


def open_app(name):
    """Opens the app `name`, from its folder if it is in one."""
    folder = folder_of(name)
    if folder is None:
        return [Click(*icon(name))]
    return [Click(*icon(folder)), Wait(800), Click(*icon(name))]


# The Week button of the calendar's modes, at the top left of the app.
CALENDAR_WEEK = (106, 78)
# The bar's menu button, at its right end: MENU_BUTTON_WIDTH and
# BAR_HEIGHT in crates/wireos-launcher/src/service.
MENU_BUTTON = (VIEWPORT["width"] - 32, 24)


# The viewports of the scenes that are not drawn in VIEWPORT, and the
# size a scene resizes its window to: as wide,
# so that the home screen and the bar are laid out as there, but too
# short for the system menu. A phone in landscape is about 390 high,
# less its browser's toolbars.
SHORT = {"width": VIEWPORT["width"], "height": 280}
SHORTER = {"width": VIEWPORT["width"], "height": 200}
SCENE_VIEWPORTS = {
    "system-menu-short": SHORT,
    "system-menu-short-scrolled": SHORT,
    "system-menu-short-end": SHORT,
}
# A phone held upright, as Playwright's iPhone 13 is: 390 by 844 CSS
# pixels at three device pixels each, a touch screen and no mouse. The
# web display draws at three device pixels per logical pixel on it, so
# positions in its scenes too are both CSS and logical pixels.
PHONE = {
    "viewport": {"width": 390, "height": 844},
    "screen": {"width": 390, "height": 844},
    "device_scale_factor": 3,
    "is_mobile": True,
    "has_touch": True,
}
# The narrowest phone held upright that the apps are laid out for, 320
# CSS pixels wide, as the first iPhone SE is, but at three device pixels
# each, so that the display, which draws three device pixels per logical
# pixel on any phone, has 320 logical pixels too.
SMALL_PHONE = {
    "viewport": {"width": 320, "height": 568},
    "screen": {"width": 320, "height": 568},
    "device_scale_factor": 3,
    "is_mobile": True,
    "has_touch": True,
}
# The safe area of that iPhone held upright, as a web app added to its
# home screen has it: the status bar and its notch above, 47 points,
# and the home indicator below, 34, as Apple's layout guides give them.
# The web display keeps the scene inside it.
PHONE_SAFE_AREA = {"top": 47, "bottom": 34}
# The page's options of the scenes that are not drawn at DEVICE_SCALE.
SCENE_DEVICES = {
    "phone-home": PHONE,
    "phone-reminders": PHONE,
    "phone-calendar": PHONE,
    "phone-calendar-week": PHONE,
    "phone-prompt-confirm-tall": PHONE,
    "phone-prompt-rainbow": PHONE,
    "phone-notes": PHONE,
    "phone-notes-formats": PHONE,
    "small-phone-notes": SMALL_PHONE,
    "small-phone-notes-formats": SMALL_PHONE,
}
# The safe-area insets that the scenes drawn on a phone have.
SCENE_SAFE_AREAS = {name: PHONE_SAFE_AREA for name in SCENE_DEVICES}
# A desktop's window, where Notes shows its three panes and its whole
# toolbar: 1280 by 800, a common size of a laptop's screen.
SCENE_DEVICES["desktop-notes"] = {"viewport": {"width": 1280, "height": 800}, "device_scale_factor": 2}
# On the phone's home screen, four icons to a row of 60 points, 30 apart
# and from the edges (apps/launcher/src/layout.ts), below the margin of
# 42 and the safe area: the centers of Calendar's and Reminders' icons,
# the first two.
PHONE_ICON_Y = PHONE_SAFE_AREA["top"] + 42 + 30
PHONE_CALENDAR = (60, PHONE_ICON_Y)
PHONE_REMINDERS = (150, PHONE_ICON_Y)
PHONE_NOTES = (240, PHONE_ICON_Y)
# On the narrowest phone, whose home screen has its icons closer
# together: the center of Notes', the third.
SMALL_PHONE_NOTES = (198, PHONE_ICON_Y)
# In Notes on a phone, which shows one pane at a time: New Note at the
# right of the list's header, below the bar of 48, on both phones; and
# Aa in the editor's toolbar, right of the back button.
PHONE_NEW_NOTE = (327, PHONE_SAFE_AREA["top"] + 78)
SMALL_PHONE_NEW_NOTE = (256, PHONE_SAFE_AREA["top"] + 78)
PHONE_FORMATS = (131, PHONE_SAFE_AREA["top"] + 82)

# In a desktop's window: Notes' icon on the home screen, and New Note at
# the right of the header of Notes' list, its middle pane.
DESKTOP_NOTES = (366, 105)
DESKTOP_NEW_NOTE = (419, 78)


def phone_note(notes, new_note):
    """Opens Notes at `notes` on a phone's home screen and writes a note
    with New Note at `new_note`."""
    return [
        Wait(500),
        Click(*notes),
        Wait(1500),
        Click(*new_note),
        Wait(800),
        Type("Packing list"),
        Key("Enter"),
        Type("Passport and tickets"),
        Idle(0.5),
        Wait(800),
    ]


# Calendar's Week button on a phone, the second of its modes, in the
# first row of its header below the bar of 48.
PHONE_CALENDAR_WEEK = (107, PHONE_SAFE_AREA["top"] + 48 + 30)

# Over the system menu's entries, in its panel at the right below the
# bar, and how far to scroll them to show both of their edges fading.
SHORT_MENU_ENTRIES = (VIEWPORT["width"] - 130, 150)
SHORT_MENU_SCROLL = 50
# Off the system menu, so that no row is drawn as hovered.
AWAY = (100, 200)


# In the Settings app: Notes and the Terminal in its list of apps.
SETTINGS_NOTES = (110, 224)
SETTINGS_TERMINAL = (110, 261)
# Over the settings of the app selected, at the right.
SETTINGS_PANE = (460, 300)


def key(label):
    return Click(*CALCULATOR_KEYS[label])


# The prompt field under an app with tools, at the bottom of the
# screen: apps/system-ui/src/prompt.ts.
PROMPT_FIELD = (VIEWPORT["width"] / 2, VIEWPORT["height"] - 26)
# Calendar's Add, in the question it asks before an agent's change.
CALENDAR_ADD = (434, 300)
# The home screen's field that writes an app, and where the app it
# writes first goes: the place after the last item of HOME.
HOME_FIELD = (VIEWPORT["width"] / 2, 469)
FIRST_GENERATED = (
    round(HOME_FIRST[0] + len(HOME) % HOME_COLUMNS * ICON_PITCH),
    round(HOME_FIRST[1] + len(HOME) // HOME_COLUMNS * ROW_PITCH),
)
# How long, in real time, the fake model's app takes to be written,
# built with tsc and bun build, tried, and put on the home screen.
GENERATE_S = 25.0
# How long the fake model thinks before it writes a stopwatch, in
# seconds: longer than a scene takes to draw after the prompt, so that
# it is drawn while the agent works.
THINKING_S = 60.0


# The demo's notice's OK, in the middle of its panel, which is centered:
# PANEL_HEIGHT, MARGIN, and BUTTON_HEIGHT in
# crates/wireos-launcher/src/service/notice.rs.
DEMO_OK = (VIEWPORT["width"] / 2, (VIEWPORT["height"] + 168) / 2 - 16 - 20)


def prompt(text, field=PROMPT_FIELD):
    """Types `text` in the prompt field at `field` and sends it, and gives
    the fake model time to answer."""
    return [Click(*field), Idle(0.3), Type(text), Key("Enter"), Idle(2.0)]


# The prompt field and the line above it, in its strip, on that phone:
# FIELD_HEIGHT and MARGIN in apps/system-ui/src/prompt.ts, above the
# safe area's bottom.
PHONE_BOTTOM = PHONE["viewport"]["height"] - PHONE_SAFE_AREA["bottom"]
PHONE_PROMPT_FIELD = (PHONE["viewport"]["width"] / 2, PHONE_BOTTOM - 26)
PHONE_PROMPT_LINE = (PHONE["viewport"]["width"] / 2, PHONE_BOTTOM - 52)
# The line above the prompt field, where a tap opens the conversation.
PROMPT_LINE = (VIEWPORT["width"] / 2, VIEWPORT["height"] - 52)
# An event whose title takes several lines in Calendar's question, after
# an exchange in which the model asked which day, so that both the
# question and the conversation are tall.
LONG_EVENT = (
    "Lunch with Amy and the whole design team at the new Italian place by the river,"
    " to plan the launch of the next quarter"
)


def confirm_tall(field, line):
    """Calendar asks before a long event is added, and the user opens the
    conversation while it asks."""
    return [
        *prompt("Lunch with Amy", field),
        Wait(700),
        *prompt(f"{LONG_EVENT} on Friday at noon", field),
        Wait(600),
        Click(*line),
        Idle(1.0),
        Wait(1000),
    ]


# The moment halfway through the rainbow's slide through the prompt
# field's placeholder in the second period of every band of light, after
# the first, which the opening of an app hides: ViewWire's
# SHINE_PERIOD_MS, 30 s, then FIELD_SHINE_DELAY_MS, 800 ms, and half of
# FIELD_SHINE_SWEEP_MS, 1200 ms, in apps/system-ui/src/prompt.ts.
RAINBOW_MS = 30_000 + 800 + 1200 // 2
# The moment halfway through the band of light across Calendar's glossy
# "+" button in that period: CREATE_SHINE_DELAY_MS, 800 ms, in
# builtin-apps' calendar, and half of ViewWire's SHINE_SWEEP_MS, 350 ms.
GLOSS_GLINT_MS = 30_000 + 800 + 350 // 2

SCENES = {
    "home": [Wait(1000)],
    # On a phone, with a model set, so that the prompt field is shown
    # under an app with tools.
    "phone-home": [Wait(1000)],
    "phone-reminders": [Wait(500), Click(*PHONE_REMINDERS), Wait(1500)],
    # Calendar's header on a phone waits in real time for the sizes of
    # its buttons' texts, which the display measures, and then for the
    # colors of the mode chosen.
    "phone-calendar": [Wait(500), Click(*PHONE_CALENDAR), Wait(1500), Idle(1.0), Wait(1000)],
    "phone-calendar-week": [
        Wait(500),
        Click(*PHONE_CALENDAR),
        Wait(1500),
        Click(*PHONE_CALENDAR_WEEK),
        Wait(1000),
        Idle(1.0),
        Wait(1000),
    ],
    "hover": [Wait(500), Move(*icon("Calendar")), Wait(1000)],
    "calendar": [Wait(500), *open_app("Calendar"), Wait(1500)],
    # The band of light across Calendar's glossy "+" button.
    "calendar-glint": [Wait(500), *open_app("Calendar"), Wait(1500), At(GLOSS_GLINT_MS)],
    "calendar-week": [
        Wait(500),
        *open_app("Calendar"),
        Wait(1500),
        Click(*CALENDAR_WEEK),
        Wait(1000),
    ],
    # The system menu, frosted glass over Notes.
    "system-menu": [
        Wait(500),
        *open_app("Notes"),
        Wait(1500),
        Click(*MENU_BUTTON),
        Wait(800),
    ],
    # Notes' system menu on a screen too short for it, as a phone's in
    # landscape is: its entries scroll, and fade at the bottom edge,
    # beyond which there is more; scrolled partway, at both edges; and
    # scrolled to its end, at the top edge only.
    "system-menu-short": [Wait(500), *open_app("Notes"), Wait(1500), Click(*MENU_BUTTON), Wait(800)],
    "system-menu-short-scrolled": [
        Wait(500),
        *open_app("Notes"),
        Wait(1500),
        Click(*MENU_BUTTON),
        Wait(800),
        Move(*SHORT_MENU_ENTRIES),
        Wheel(0, SHORT_MENU_SCROLL),
        Move(*AWAY),
        Idle(0.5),
        Wait(800),
    ],
    "system-menu-short-end": [
        Wait(500),
        *open_app("Notes"),
        Wait(1500),
        Click(*MENU_BUTTON),
        Wait(800),
        Move(*SHORT_MENU_ENTRIES),
        Wheel(0, 1000),
        Move(*AWAY),
        Idle(0.5),
        Wait(800),
    ],
    # The Terminal's system menu at full size, its font size, with the
    # Terminal dark behind it.
    "system-menu-terminal": [
        Wait(500),
        *open_app("Terminal"),
        Idle(1.5),
        Wait(1500),
        Click(*MENU_BUTTON),
        Wait(800),
    ],
    # The Terminal's, dark behind it, in a window made shorter still
    # once the Terminal is open, scrolled partway.
    "system-menu-terminal-short": [
        Wait(500),
        *open_app("Terminal"),
        Idle(1.5),
        Wait(1500),
        Resize(SHORTER["width"], SHORTER["height"]),
        Idle(0.5),
        Wait(500),
        Click(*MENU_BUTTON),
        Wait(800),
        Move(*SHORT_MENU_ENTRIES),
        Wheel(0, 20),
        Move(*AWAY),
        Idle(0.5),
        Wait(800),
    ],
    "reminders": [Wait(500), *open_app("Reminders"), Wait(1500)],
    "notes": [Wait(500), *open_app("Notes"), Wait(1500)],
    # Notes in a desktop's window, with its three panes and its whole
    # toolbar.
    "desktop-notes": [
        Wait(500),
        Click(*DESKTOP_NOTES),
        Wait(1500),
        Click(*DESKTOP_NEW_NOTE),
        Wait(800),
        Type("Packing list"),
        Key("Enter"),
        Type("Passport and tickets"),
        Idle(0.5),
        Wait(800),
    ],
    # Notes on a phone: a note's editor with the toolbar that fits it,
    # and with the panel of formats that its Aa opens, also on the
    # narrowest phone.
    "phone-notes": phone_note(PHONE_NOTES, PHONE_NEW_NOTE),
    "phone-notes-formats": [
        *phone_note(PHONE_NOTES, PHONE_NEW_NOTE),
        Click(*PHONE_FORMATS),
        Wait(800),
    ],
    "small-phone-notes": phone_note(SMALL_PHONE_NOTES, SMALL_PHONE_NEW_NOTE),
    "small-phone-notes-formats": [
        *phone_note(SMALL_PHONE_NOTES, SMALL_PHONE_NEW_NOTE),
        Click(*PHONE_FORMATS),
        Wait(800),
    ],
    # The Settings app as it opens, at the system's own settings, with
    # the models to choose, on a server with no key.
    "settings-system": [Wait(500), *open_app("Settings"), Idle(1.5), Wait(1500)],
    # The Settings app at Notes, and the Terminal's themes, a grid of
    # cards, each with the preview the port drew.
    "settings": [
        Wait(500),
        *open_app("Settings"),
        Idle(1.5),
        Wait(1500),
        Click(*SETTINGS_NOTES),
        Idle(1.0),
        Wait(500),
    ],
    "settings-themes": [
        Wait(500),
        *open_app("Settings"),
        Idle(1.5),
        Wait(1500),
        Click(*SETTINGS_TERMINAL),
        Idle(1.0),
        Wait(1000),
    ],
    "calculator": [
        Wait(500),
        *open_app("Calculator"),
        Wait(1500),
        key("7"),
        key("×"),
        key("8"),
        key("="),
        Wait(500),
    ],
    "folder": [Wait(500), Click(*icon("Demo")), Wait(800)],
    "cards": [Wait(500), *open_app("Cards"), Wait(1500), Click(*CARD), Wait(1500)],
    "slider": [
        Wait(500),
        *open_app("Controls"),
        Wait(1500),
        Press(*RED_KNOB),
        Move((RED_KNOB[0] + RED_END[0]) / 2, RED_KNOB[1]),
        Move(*RED_END),
        Release(),
        Wait(500),
    ],
    "toggle": [Wait(500), *open_app("Controls"), Wait(1500), Click(*INVERT_TOGGLE), Wait(500)],
    # The rows scrolled, and clipped to the list's rounded corners; they
    # fade at both edges, beyond which there are more, once the app has
    # heard where the list is.
    "list": [
        Wait(500),
        *open_app("List"),
        Wait(1500),
        Move(*LIST_ROWS),
        Wheel(0, 250),
        Idle(0.5),
        Wait(500),
    ],
    # The same in the List's light look: the fades are of its light
    # background.
    "list-light": [
        Wait(500),
        *open_app("List"),
        Wait(1500),
        Click(*LIST_LIGHT_SWITCH),
        Wait(500),
        Move(*LIST_ROWS),
        Wheel(0, 250),
        Idle(0.5),
        Wait(500),
    ],
    # The Terminal, the port of Ghostty's core, started from its
    # container image: a shell's prompt, a command typed on the
    # keyboard, and what the command printed. Nothing in it depends on
    # the machine, and the cursor's blinking is on the page's clock,
    # which the scenes move by hand.
    "terminal": [
        Wait(500),
        *open_app("Terminal"),
        Idle(1.5),
        Wait(1500),
        Type("echo hello from wireos"),
        Key("Enter"),
        Idle(1.0),
        Wait(500),
    ],
    # The prompt field under Calendar, with a model set: the fake one of
    # FakeModel, which answers at once and costs nothing.
    "prompt": [Wait(500), *open_app("Calendar"), Wait(1500)],
    # The model asks which day: the conversation over the app, and the
    # field glowing for a reply.
    "prompt-asking": [
        Wait(500),
        *open_app("Calendar"),
        Wait(1500),
        *prompt("Lunch with Amy"),
        Wait(700),
    ],
    # The model makes the event, and Calendar asks first; the field's
    # sheen moves while the call waits.
    "prompt-confirm": [
        Wait(500),
        *open_app("Calendar"),
        Wait(1500),
        *prompt("Lunch with Amy on Friday at noon"),
        Wait(600),
    ],
    # A question whose title takes several lines, under a conversation
    # of two exchanges that the user opened while Calendar asks: neither
    # covers the other's buttons.
    "prompt-confirm-tall": [
        Wait(500),
        *open_app("Calendar"),
        Wait(1500),
        *confirm_tall(PROMPT_FIELD, PROMPT_LINE),
    ],
    "phone-prompt-confirm-tall": [
        Wait(500),
        Click(*PHONE_CALENDAR),
        Wait(1500),
        Idle(1.0),
        Wait(1000),
        *confirm_tall(PHONE_PROMPT_FIELD, PHONE_PROMPT_LINE),
    ],
    # The user agreed: the event is in the calendar, and the line says
    # what was done and what it cost.
    "prompt-done": [
        Wait(500),
        *open_app("Calendar"),
        Wait(1500),
        *prompt("Lunch with Amy on Friday at noon"),
        Wait(600),
        Click(*CALENDAR_ADD),
        Idle(2.0),
        Wait(1000),
    ],
    # An AI-generated app, which the fake model writes, built and tried
    # for real, with the field under it that changes it.
    "prompt-change": [
        Wait(500),
        Click(*HOME_FIELD),
        Idle(0.3),
        Type("a counter"),
        Key("Enter"),
        Idle(GENERATE_S),
        Wait(1000),
        Click(*FIRST_GENERATED),
        Idle(1.5),
        Wait(1500),
    ],
    # The home screen's field while the fake model writes an app, before
    # it is built: embers rise out of the pill, over the conversation.
    "prompt-generating": [
        Wait(500),
        Click(*HOME_FIELD),
        Idle(0.3),
        Type("a stopwatch"),
        Key("Enter"),
        Idle(0.5),
        Wait(2500),
    ],
    # The fake model made its background yellow: the new version in the
    # old one's place, the conversation, and Undo beside the field.
    "prompt-change-done": [
        Wait(500),
        Click(*HOME_FIELD),
        Idle(0.3),
        Type("a counter"),
        Key("Enter"),
        Idle(GENERATE_S),
        Wait(1000),
        Click(*FIRST_GENERATED),
        Idle(1.5),
        Wait(1500),
        Click(*PROMPT_FIELD),
        Idle(0.3),
        Type("make the background yellow"),
        Key("Enter"),
        Idle(GENERATE_S),
        Wait(1500),
    ],
    # The home screen's field, with a model set, as the rainbow slides
    # through its placeholder, a little after the band crossed the icons:
    # every band sweeps in step with the display's clock, which starts
    # with the page, FIELD_SHINE_DELAY_MS past it, and half of
    # FIELD_SHINE_SWEEP_MS, in apps/system-ui/src/prompt.ts.
    "prompt-glint": [At(800 + 1200 // 2)],
    # The field under Calendar, halfway through the rainbow, on a laptop
    # and on a phone.
    "prompt-rainbow": [Wait(500), *open_app("Calendar"), Wait(1500), At(RAINBOW_MS)],
    "phone-prompt-rainbow": [
        Wait(500),
        Click(*PHONE_CALENDAR),
        Wait(1500),
        Idle(1.0),
        Wait(1000),
        At(RAINBOW_MS),
    ],
    # Calendar on a server with no OpenRouter API key: the prompt field
    # is there, grayed out, and says that the key is missing.
    "key-missing": [Wait(500), *open_app("Calendar"), Wait(1500)],
    # Settings at the system's page on a public demo on the server's
    # key: only GPT-6 Luna can be chosen, the other models are grayed
    # out, and the user may give their own key.
    "demo-settings": [
        Wait(500),
        Click(*DEMO_OK),
        Wait(500),
        *open_app("Settings"),
        Idle(1.5),
        Wait(1500),
    ],
    # The same page scrolled to its end: the field for the user's own
    # OpenRouter API key.
    "demo-settings-key": [
        Wait(500),
        Click(*DEMO_OK),
        Wait(500),
        *open_app("Settings"),
        Idle(1.5),
        Wait(1500),
        Move(*SETTINGS_PANE),
        Wheel(0, 600),
        Idle(0.5),
        Wait(500),
    ],
    # Must draw what "home" draws.
    "gpu-crash": [Wait(500), CrashGpu(), Wait(500)],
    # The orchestrator: one card maximized and four minimized.
    "orchestrator": [Wait(1000)],
    # A minimized card turned toward the user by the pointer over it.
    "orchestrator-hover": [Wait(500), Move(*MINIMIZED_CARDS[1]), Wait(1000)],
    # The Terminal, whose image is not built, grayed out in its folder,
    # and the notice that a tap on it shows: why, and what to do.
    "unbuilt-terminal": [Wait(500), Click(*icon("Utilities")), Wait(800)],
    "unbuilt-terminal-notice": [Wait(500), *open_app("Terminal"), Wait(800)],
    # A minimized card and the maximized one after they swapped.
    # There is no scene of the two on their way: a rounded fill and a
    # text that are scaled down are not drawn alike by the two renderers.
    "orchestrator-swap": [Wait(500), Click(*MINIMIZED_CARDS[1]), Wait(1500)],
}

# The home app whose scenes these are, which the launcher service starts
# when WIREOS_HOME names it. Every other scene is the launcher app's.
ORCHESTRATOR = "orchestrator"
HOME_APPS = {name: ORCHESTRATOR for name in SCENES if name.startswith(ORCHESTRATOR)}
LAUNCHER = "launcher"
# The scenes drawn with a model set, the fake one; the others have none.
# Those of a public demo, WIREOS_DEMO=1, are drawn with it too.
DEMO = {name for name in SCENES if name.startswith("demo-")}
WITH_MODEL = {name for name in SCENES if name.startswith(("prompt", "phone-"))} | DEMO
# The scenes drawn with no image of a port built: the server is given an
# empty directory of images, and out/images is left as it is.
UNBUILT = {name for name in SCENES if name.startswith("unbuilt-")}


# The app the fake model writes, in the colors of its background and its
# text: a count, and a button that adds one.
COUNTER_APP = """import { type App, Button, Column, Label, Stack, type View, element, hex, serveOnStdin } from "viewwire";

class Counter implements App<"add"> {
  private count = 0;

  update(): void {
    this.count += 1;
  }

  view(): View<"add"> {
    return element<"add">(new Stack(), {
      style: { backgroundColor: hex(BACKGROUND) },
      children: element<"add">(new Column({ gap: 16 }), {
        children: [
          new Label(String(this.count), { font: { size: 72, weight: 700 }, color: hex(TEXT) }),
          new Button("Add one", { background: hex(0x5b4bdb), pressedBackground: hex(0x3f31b0), text: hex(0xffffff) }, { onTap: "add" }),
        ],
      }),
    });
  }
}

await serveOnStdin(new Counter());
"""


class FakeModel(http.server.BaseHTTPRequestHandler):
    """A fake OpenRouter on loopback, for the scenes with a model, so
    that they need no key and no network and cost nothing: it lists one
    model, and answers a completion by what it was asked. A prompt that
    names a day makes the event the next Friday at noon; one that does
    not is asked which day; a tool's result is answered with what was
    done. Asked to write an app, it writes COUNTER_APP, builds and tries
    it, and finishes; asked to change it, it writes it with a yellow
    background; asked for a stopwatch, it thinks for THINKING_S before
    it answers, so that a scene sees the agent at work."""

    # The models it lists: the default of the system's setting of the
    # model, which the scenes ask, and the other that a demo offers.
    MODELS = {
        "deepseek/deepseek-v4.1-flash": "DeepSeek: DeepSeek V4.1 Flash",
        "openai/gpt-6-luna": "OpenAI: GPT-6 Luna",
    }

    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.path.endswith("/models"):
            listed = [{"id": id, "name": name, "supported_parameters": ["tools"]} for id, name in self.MODELS.items()]
            self.reply("application/json", json.dumps({"data": listed}))
        else:
            self.send_error(404)

    def do_POST(self):
        length = int(self.headers.get("Content-Length", "0"))
        asked = json.loads(self.rfile.read(length) or b"{}")
        messages = asked.get("messages") or [{}]
        last = messages[-1]
        if "You write apps for WireOS" in json.dumps(messages[0]):
            delta = self.generation(messages)
        elif last.get("role") == "tool":
            delta = {"content": "Added Lunch with Amy on Friday at 12:00."}
        elif "friday" in str(last.get("content", "")).lower():
            # Noon in the page's time zone, which is the machine's.
            today = datetime.datetime.now().astimezone()
            friday = (today + datetime.timedelta(days=(4 - today.weekday()) % 7 or 7)).replace(hour=12, minute=0, second=0, microsecond=0)
            # The event's title is what the prompt says before the day,
            # after the local time that the agent puts first, in brackets.
            said = re.sub(r"^\[[^\]]*\] ", "", str(last.get("content", "")))
            title = said.split(" on Friday")[0]
            arguments = {"title": title, "start": friday.isoformat(), "end": (friday + datetime.timedelta(hours=1)).isoformat()}
            call = {"index": 0, "id": "call_1", "type": "function", "function": {"name": "create_event", "arguments": json.dumps(arguments)}}
            delta = {"tool_calls": [call]}
        else:
            delta = {"content": "Which day would you like to have lunch with Amy, and at what time?"}
        chunks = [
            {"choices": [{"delta": delta}]},
            {"choices": [{"delta": {}, "finish_reason": "stop"}], "usage": {"total_tokens": 1240, "cost": 0.0041}},
        ]
        body = "".join(f"data: {json.dumps(chunk)}\n\n" for chunk in chunks) + "data: [DONE]\n\n"
        self.reply("text/event-stream", body)

    @staticmethod
    def generation(messages):
        """What the fake model does next while it writes an app."""
        last = messages[-1]
        asked = [str(m.get("content", "")) for m in messages if m.get("role") == "user"]
        yellow = "yellow" in asked[-1]

        def call(name, arguments):
            return {"tool_calls": [{"index": 0, "id": f"call_{len(messages)}", "type": "function",
                                    "function": {"name": name, "arguments": json.dumps(arguments)}}]}

        if last.get("role") != "tool" and "stopwatch" in asked[-1]:
            time.sleep(THINKING_S)
        if last.get("role") != "tool":
            colors = ("0xf5d547", "0x1b1d22") if yellow else ("0x14161c", "0xffffff")
            source = COUNTER_APP.replace("BACKGROUND", colors[0]).replace("TEXT", colors[1])
            return call("write_file", {"path": "src/main.ts", "content": source})
        result = str(last.get("content", ""))
        if result.startswith("wrote "):
            return call("build_and_try", {"actions": []})
        if "The app started and ran" in result:
            return call("finish", {"name": "Counter", "icon": "+", "color": "#3a3f9e"})
        if result.startswith("Error"):
            return {"content": "I could not make it work."}
        return {"content": "The background is yellow now." if yellow else "Counter is on the home screen."}

    def reply(self, kind, body):
        data = body.encode()
        self.send_response(200)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


@contextlib.contextmanager
def fake_model():
    """The environment that sets the fake model: a file of settings,
    mode 600, that names it as its base_url."""
    httpd = http.server.ThreadingHTTPServer(("127.0.0.1", 0), FakeModel)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()
    with tempfile.TemporaryDirectory() as directory:
        config = Path(directory) / "openrouter.toml"
        url = f"http://127.0.0.1:{httpd.server_address[1]}/api/v1"
        config.write_text(f'api_key = "sk-or-v1-fake"\nbase_url = "{url}"\n')
        config.chmod(0o600)
        try:
            yield {"WIREOS_MODEL_CONFIG": str(config)}
        finally:
            httpd.shutdown()

# Scenes that show the apps' clock, such as the week of today or the
# time a note was written, and the
# time it is set to there, in TIME_ZONE, by libfaketime: a Wednesday in
# the middle of a month, in working hours. Each process's clock starts
# at that time when the process starts, and runs from there, so an app
# that a scene opens is a few seconds past it. libfaketime is preloaded
# into the server, which passes it to the launcher service and the apps:
# these scenes start the apps without a sandbox, which would keep it out.
FIXED_CLOCK = {
    name: "2026-12-16 10:20:00"
    for name in (
        "calendar-week",
        "phone-calendar",
        "phone-calendar-week",
        "phone-prompt-rainbow",
        "desktop-notes",
    )
}
TIME_ZONE = "Asia/Taipei"
FAKETIME = Path("/usr/lib/x86_64-linux-gnu/faketime/libfaketime.so.1")
# Scenes that must draw the same pixels as another scene.
SAME_AS = {"gpu-crash": "home"}
# A rectangle of a scene, in CSS pixels as (left, top, right, bottom),
# that the renderers are not compared in: the line under the home
# screen's pill while the agent works says the seconds since the prompt
# by the real clock, which runs on while each renderer draws.
UNCOMPARED = {"prompt-generating": (0, HOME_FIELD[1] + 24, VIEWPORT["width"], VIEWPORT["height"])}
# How long, in real time, the display may take to set its renderer up again.
RECOVERY_TIMEOUT_S = 60
# How long, in real time, the display has to download its pictures again.
PICTURES_S = 2.0


def main():
    parser = argparse.ArgumentParser(
        description=__doc__.split("\n\n")[0],
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    parser.add_argument(
        "--out", type=Path, default=ROOT / "out" / "screenshots", help="output directory"
    )
    parser.add_argument("--baseline", metavar="REV", help="also draw revision REV and compare")
    parser.add_argument(
        "--against", metavar="DIR", type=Path, help="also compare with the screenshots in DIR"
    )
    parser.add_argument(
        "--local",
        action="store_true",
        help="build ViewWire and the apps from the checkouts under world/ as they are",
    )
    parser.add_argument(
        "--scene", action="append", choices=SCENES, help="draw only this scene (repeatable)"
    )
    parser.add_argument(
        "--no-build", action="store_true", help="use the working tree's existing build"
    )
    args = parser.parse_args()
    scenes = {name: SCENES[name] for name in args.scene or SCENES}

    failures = []
    current = args.out / "current"
    if not args.no_build:
        build(ROOT, args.local)
    shoot(ROOT, current, scenes)
    failures += compare_renderers(current, scenes)
    failures += compare_same_scenes(current, scenes)

    if args.baseline:
        source = args.out / "baseline-src"
        checkout(args.baseline, source)
        build(source, local=False)
        baseline = args.out / "baseline"
        shoot(source, baseline, scenes)
        failures += compare_revisions(baseline, current, scenes)
    if args.against:
        failures += compare_revisions(args.against, current, scenes)

    print()
    if failures:
        print(f"{len(failures)} comparison(s) failed:")
        for failure in failures:
            print(f"  {failure}")
        sys.exit(1)
    print(f"All comparisons passed. Screenshots are in {args.out}.")


def build(tree, local):
    print(f"==> building {tree}")
    command = ["./scripts/make-world.sh"] + (["--local"] if local else [])
    subprocess.run(command, cwd=tree, check=True)


def checkout(rev, source):
    """Checks `rev` out in a worktree at `source`, reusing it if it exists."""
    print(f"==> checking out {rev} in {source}")
    # Resolved here, since a name such as HEAD means something else inside
    # the worktree.
    rev = subprocess.run(
        ["git", "rev-parse", "--verify", f"{rev}^{{commit}}"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    ).stdout.strip()
    if (source / ".git").exists():
        subprocess.run(["git", "checkout", "--quiet", "--detach", rev], cwd=source, check=True)
    else:
        source.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(
            ["git", "worktree", "add", "--quiet", "--detach", str(source), rev],
            cwd=ROOT,
            check=True,
        )


def shoot(tree, out, scenes):
    """Draws `scenes` with the world built in `tree`, into `out`: those of
    each home app with a server whose launcher services start that one."""
    if out.exists():
        shutil.rmtree(out)
    for home in (LAUNCHER, ORCHESTRATOR):
        for model, demo, unbuilt in ((False, False, False), (False, False, True), (True, False, False), (True, True, False)):
            of_home = {
                name: steps
                for name, steps in scenes.items()
                if HOME_APPS.get(name, LAUNCHER) == home
                and (name in WITH_MODEL) == model
                and (name in DEMO) == demo
                and (name in UNBUILT) == unbuilt
            }
            # Those with a fixed clock, each on a server of its own.
            groups = [({k: v for k, v in of_home.items() if k not in FIXED_CLOCK}, None)]
            groups += [({k: v}, FIXED_CLOCK[k]) for k, v in of_home.items() if k in FIXED_CLOCK]
            for group, clock in groups:
                if not group:
                    continue
                with (
                    fake_model() if model else contextlib.nullcontext({"WIREOS_MODEL_CONFIG": ""}) as environment,
                    tempfile.TemporaryDirectory() as no_images,
                ):
                    if demo:
                        environment = {**environment, "WIREOS_DEMO": "1"}
                    if unbuilt:
                        environment = {**environment, "WIREOS_IMAGES_DIR": no_images}
                    with server(tree, home, environment, clock) as url:
                        asyncio.run(shoot_all(url, out, group, clock))


@contextlib.contextmanager
def server(tree, home=LAUNCHER, extra=None, clock=None):
    """The system built in `tree`, with `home` as its home app, and
    `extra` in its environment, and its clock set to `clock` in
    TIME_ZONE if given. The server passes its environment to the
    launcher services it starts."""
    port = free_port()
    # Revisions before world.lock chose the checkouts built into world/.
    built = tree / "out" if (tree / "out" / "bin").exists() else tree / "world"
    environment = {**os.environ, "WIREOS_HOME": home, **(extra or {})}
    # libfaketime is preloaded by `env`, after systemd-run, whose own
    # clock it would set too.
    fixed = []
    if clock is not None:
        if not FAKETIME.exists():
            raise SystemExit(f"{FAKETIME} is not there, which the scenes of {sorted(FIXED_CLOCK)} need: install libfaketime")
        fixed = ["env", f"LD_PRELOAD={FAKETIME}", f"FAKETIME=@{clock}", f"TZ={TIME_ZONE}"]
        environment["WIREOS_SANDBOX"] = "none"
    command = [
        *fixed,
        str(built / "bin" / "wireos-server"),
        "--listen",
        f"127.0.0.1:{port}",
        "--web-dir",
        str(built / "web"),
        "--cache-dir",
        str(ROOT / "out" / "cache"),
    ]
    process = subprocess.Popen(delegated(command), env=environment, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    url = f"http://127.0.0.1:{port}"
    try:
        wait_until_served(url + "/")
        # The launcher's background photo is downloaded when the server
        # starts; it is served once it is ready.
        wait_until_served(url + "/images/fuji.jpg", timeout_s=120)
        yield url
    finally:
        process.terminate()
        process.wait()


def delegated(command):
    """`command`, run in a transient scope of the user's systemd manager
    with its cgroup delegated, where the server puts each app in a cgroup
    with its limits; or as it is, where WIREOS_LIMITS=none says to run the
    apps without limits. systemd-run becomes the command, which keeps its
    process ID."""
    if os.environ.get("WIREOS_LIMITS") == "none":
        return command
    return ["systemd-run", "--user", "--scope", "--quiet", "--collect", "-p", "Delegate=yes", *command]


def free_port():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def wait_until_served(url, timeout_s=30):
    deadline = time.monotonic() + timeout_s
    while True:
        try:
            with urllib.request.urlopen(url) as response:
                if response.status == 200:
                    return
        except OSError:
            pass
        if time.monotonic() > deadline:
            raise SystemExit(f"{url} was not served within {timeout_s} s")
        time.sleep(0.2)


async def shoot_all(url, out, scenes, clock=None):
    """Draws `scenes` with both renderers; in TIME_ZONE, as the apps'
    clock is, if it is set to `clock`, and else in the machine's."""
    async with async_playwright() as playwright:
        browser = await playwright.chromium.launch(args=browser_flags.chromium_flags(BROWSER_FLAGS))
        try:
            for renderer in ("webgpu", "webgl"):
                for name, steps in scenes.items():
                    path = out / renderer / f"{name}.png"
                    print(f"==> {path}")
                    zone = TIME_ZONE if clock is not None else None
                    device = SCENE_DEVICES.get(name) or {
                        "viewport": SCENE_VIEWPORTS.get(name, VIEWPORT),
                        "device_scale_factor": DEVICE_SCALE,
                    }
                    await shoot_scene(
                        browser,
                        f"{url}/?renderer={renderer}",
                        steps,
                        path,
                        zone,
                        device,
                        SCENE_SAFE_AREAS.get(name),
                    )
        finally:
            await browser.close()


async def shoot_scene(browser, url, steps, path, time_zone=None, device=None, safe_area=None):
    """Draws `steps` on a page with `device`'s options for Playwright's
    `new_page`, or else in VIEWPORT at DEVICE_SCALE, and with the
    safe-area insets `safe_area`, in CSS pixels, if it is given."""
    device = device or {"viewport": VIEWPORT, "device_scale_factor": DEVICE_SCALE}
    page = await browser.new_page(**device, timezone_id=time_zone)
    if safe_area:
        cdp = await page.context.new_cdp_session(page)
        await cdp.send("Emulation.setSafeAreaInsetsOverride", {"insets": safe_area})
    errors = []
    log = []
    # Warnings are expected while the GPU is lost.
    gpu_lost = False

    def on_console(message):
        log.append(message.text)
        if message.type in ("error", "warning") and not gpu_lost:
            errors.append(message.text)

    page.on("console", on_console)
    try:
        await page.add_init_script(MANUAL_CLOCK + TRAFFIC)
        await page.goto(url)
        # The page's Content Security Policy forbids inline styles, but not
        # setting one through the DOM.
        await page.evaluate("document.getElementById('viewwire-debug').style.display = 'none'")
        await settle(page, f"{path.name}: loading", LOAD_QUIET_S)
        for step in steps:
            if isinstance(step, Wait):
                await advance(page, step.ms, step=step.ms)
            elif isinstance(step, At):
                now = await page.evaluate("performance.now()")
                left = max(step.ms - now, 0)
                await advance(page, left, step=max(left, 1))
            elif isinstance(step, Move):
                await page.mouse.move(step.x, step.y)
                # Movement is reported with the next frame.
                await advance(page, FRAME_MS)
                await settle(page, f"{path.name}: {step}")
            elif isinstance(step, Click):
                await page.mouse.click(step.x, step.y)
                await settle(page, f"{path.name}: {step}")
                await advance(page, FRAME_MS)
            elif isinstance(step, Press):
                await page.mouse.move(step.x, step.y)
                await page.mouse.down()
                await settle(page, f"{path.name}: {step}")
                await advance(page, FRAME_MS)
            elif isinstance(step, Release):
                await page.mouse.up()
                await settle(page, f"{path.name}: {step}")
                await advance(page, FRAME_MS)
            elif isinstance(step, Wheel):
                await page.mouse.wheel(step.dx, step.dy)
                await settle(page, f"{path.name}: {step}")
                await advance(page, FRAME_MS)
            elif isinstance(step, Idle):
                await run_frames(page, step.seconds)
            elif isinstance(step, Resize):
                await page.set_viewport_size({"width": step.width, "height": step.height})
                await settle(page, f"{path.name}: {step}")
                await advance(page, FRAME_MS)
            elif isinstance(step, Type):
                await page.keyboard.type(step.text)
                await settle(page, f"{path.name}: {step}")
                await advance(page, FRAME_MS)
            elif isinstance(step, Key):
                await page.keyboard.press(step.name)
                await settle(page, f"{path.name}: {step}")
                await advance(page, FRAME_MS)
            elif isinstance(step, CrashGpu):
                gpu_lost = True
                await crash_gpu(browser, page, log)
                gpu_lost = False
        # Draws whatever arrived after the last step.
        await advance(page, FRAME_MS)
        path.parent.mkdir(parents=True, exist_ok=True)
        await page.screenshot(path=path, timeout=SCREENSHOT_TIMEOUT_MS)
    finally:
        await page.close()
    if errors:
        raise SystemExit(f"{path}: the page reported: {errors}")


async def crash_gpu(browser, page, log):
    session = await browser.new_browser_cdp_session()
    try:
        await session.send("Browser.crashGpuProcess")
    finally:
        await session.detach()
    # The display notices the loss and sets its renderer up again in its
    # animation frames, which run here without the page's time passing.
    deadline = time.monotonic() + RECOVERY_TIMEOUT_S
    while not any("the renderer was set up again" in line for line in log):
        if time.monotonic() > deadline:
            raise SystemExit("the display did not set its renderer up again")
        await page.evaluate("__frame()")
        await asyncio.sleep(0.1)
    await run_frames(page, PICTURES_S)


async def run_frames(page, seconds):
    """Runs the page's animation frames for `seconds` of real time, without
    the page's time passing, so that the display can connect and download
    pictures, which it starts from its frames."""
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        await page.evaluate("__frame()")
        await asyncio.sleep(0.1)


async def settle(page, what, quiet_s=SETTLE_QUIET_S):
    """Runs the page's animation frames, without the page's time passing,
    until the scene has settled: no message has passed between the display
    and the server, and no request or picture has been in flight, for
    `quiet_s` of real time and SETTLE_QUIET_FRAMES frames. A fixed wait
    raced the apps: a shot could catch an app before it opened, or laid
    out before the display reported its text sizes. If it has not settled
    within SETTLE_TIMEOUT_S and SETTLE_TIMEOUT_FRAMES, says so on standard
    error, naming `what`, and goes on."""
    start = time.monotonic()
    last = None
    since, frames, drawn = start, 0, 0
    while True:
        await page.evaluate("__frame()")
        drawn += 1
        traffic = await page.evaluate("__traffic()")
        now = time.monotonic()
        if traffic != last or traffic[1] > 0:
            last, since, frames = traffic, now, 0
        else:
            frames += 1
            if now - since >= quiet_s and frames >= SETTLE_QUIET_FRAMES:
                return
        if now - start > SETTLE_TIMEOUT_S and drawn >= SETTLE_TIMEOUT_FRAMES:
            print(f"{what}: not settled after {now - start:.0f} s and {drawn} frames; shot anyway", file=sys.stderr)
            return
        await asyncio.sleep(SETTLE_POLL_S)


async def advance(page, ms, step=FRAME_MS):
    """Moves the page's clock on by `ms` milliseconds, drawing a frame
    every `step`."""
    await page.evaluate(f"__advance({ms}, {step})")


def compare_renderers(shots, scenes):
    failures = []
    for name in scenes:
        webgpu = shots / "webgpu" / f"{name}.png"
        webgl = shots / "webgl" / f"{name}.png"
        largest, count = difference(webgpu, webgl, shots / "diff" / f"{name}.png", UNCOMPARED.get(name))
        verdict = "ok" if largest <= RENDERER_TOLERANCE else "FAILED"
        print(f"{name}: WebGPU and WebGL 2 differ by up to {largest} at {count} pixels: {verdict}")
        if verdict != "ok":
            failures.append(f"{name}: the renderers differ by up to {largest}")
    return failures


def compare_same_scenes(shots, scenes):
    """Compares each scene of SAME_AS with the scene it must match."""
    failures = []
    for renderer in ("webgpu", "webgl"):
        for name, other in SAME_AS.items():
            if name not in scenes or other not in scenes:
                continue
            largest, count = difference(
                shots / renderer / f"{other}.png",
                shots / renderer / f"{name}.png",
                shots / "same-diff" / renderer / f"{name}.png",
            )
            verdict = "ok" if largest <= REVISION_TOLERANCE else "FAILED"
            print(
                f"{name} ({renderer}): differs from {other} at {count} pixels, "
                f"by up to {largest}: {verdict}"
            )
            if verdict != "ok":
                failures.append(f"{name} ({renderer}): differs from {other} by up to {largest}")
    return failures


def compare_revisions(baseline, current, scenes):
    failures = []
    for renderer in ("webgpu", "webgl"):
        for name in scenes:
            if not (baseline / renderer / f"{name}.png").exists():
                print(f"{name} ({renderer}): not drawn before, so not compared")
                continue
            largest, count = difference(
                baseline / renderer / f"{name}.png",
                current / renderer / f"{name}.png",
                current.parent / "baseline-diff" / renderer / f"{name}.png",
            )
            verdict = "ok" if largest <= REVISION_TOLERANCE else "CHANGED"
            print(f"{name} ({renderer}): changed at {count} pixels, by up to {largest}: {verdict}")
            if verdict != "ok":
                failures.append(f"{name} ({renderer}): {count} pixels changed by up to {largest}")
    return failures


def difference(a, b, diff_path, uncompared=None):
    """The largest difference of a color component between images `a` and
    `b`, and the number of pixels that differ, but in the rectangle
    `uncompared`, if any, in CSS pixels. If any do, writes an image of
    where to `diff_path`."""
    first = Image.open(a).convert("RGB")
    second = Image.open(b).convert("RGB")
    if first.size != second.size:
        raise SystemExit(f"{a} and {b} differ in size")
    if uncompared is not None:
        box = tuple(DEVICE_SCALE * value for value in uncompared)
        first.paste((0, 0, 0), box)
        second.paste((0, 0, 0), box)
    diff = ImageChops.difference(first, second)
    largest = max(high for _, high in diff.getextrema())
    if largest == 0:
        return 0, 0
    mask = diff.convert("L").point(lambda value: 255 if value else 0)
    count = mask.histogram()[255]
    # The second image, dimmed, with the differing pixels in red.
    marked = Image.blend(second, Image.new("RGB", second.size), 0.7)
    marked.paste((255, 0, 0), mask=mask)
    diff_path.parent.mkdir(parents=True, exist_ok=True)
    marked.save(diff_path)
    return largest, count


if __name__ == "__main__":
    os.chdir(ROOT)
    main()
