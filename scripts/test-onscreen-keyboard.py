#!/usr/bin/env python3
"""Tests that the Terminal can be typed into without a physical keyboard.

On an iPad or a phone, a tap on the Terminal gives the web display's
hidden control the browser's focus, which brings up the on-screen
keyboard, and what is typed into the control reaches the Terminal as
keys. This test taps the Terminal in Chromium as an iPad Pro 11 with a
touch screen, types into the control as an on-screen keyboard does,
with input events and no key events, and checks that the shell ran
what was typed: a command that paints a block of red cells, which a
screenshot shows. It also checks that a click with the mouse leaves the
control alone, and that a tap on the bar takes its focus away.

Chromium shows no on-screen keyboard, so the test puts one in, as
Safari on iOS does: it covers the bottom of the screen and shrinks the
visual viewport, which the page replaces before it loads, and leaves
the layout viewport as it was. It then checks that the canvas ends
above it, and that the line the shell writes last, a row of red cells,
is drawn there, where the user sees it.

With the keyboard up, the Terminal shows a row of keys above it, Esc,
Ctrl, the arrows, and others that an on-screen keyboard lacks. The
test checks that the row is above the keyboard, that Ctrl locks on
when it is tapped, turns blue, and stays on for every key until it is
tapped again (a shell reads Ctrl, c, d, and then a plain c), that Ctrl
and c stops a `sleep`, and that the up arrow brings the last command
back.

It runs the system that scripts/make-world.sh built, which must include
the port linux-ports/ghostty, on a server of its own on a free port, or
the server at --url, which runs already. --web-dir serves another web
display, such as one built in place with world/viewwire/scripts/build-web.sh.

    uv run --with playwright --with pillow scripts/test-onscreen-keyboard.py

Screenshots go to out/onscreen-keyboard/. The exit status is 1 if a
check fails.
"""

import argparse
import contextlib
import io
import os
import socket
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

from PIL import Image
from playwright.sync_api import sync_playwright
import browser as browser_flags

ROOT = Path(__file__).resolve().parent.parent

# Playwright's iPad Pro 11, upright: 834 by 1194 CSS pixels, touch, and
# no mouse. The launcher app lays its home screen out for that width.
DEVICE = "iPad Pro 11"
# The Utilities folder on that home screen, the fourth icon of its first
# row, and the Terminal in the folder's panel, the second of two, in CSS
# pixels: read from a screenshot of apps/launcher's layout at that size.
UTILITIES = (483, 104)
TERMINAL = (480, 582)
# Inside the Terminal, below the bar, and on the bar's title, which is
# the launcher service's and takes no keys.
INSIDE_TERMINAL = (400, 600)
ON_THE_BAR = (400, 24)
# How long the page takes to load and the launcher app's folder to
# open, and the most the shell may take to answer, in seconds, with
# room for Chromium drawing in software: picked from runs here, on a
# busy machine.
LOAD_S = 4.0
FOLDER_S = 1.5
ANSWER_S = 10.0
# Software rendering is slow, and a screenshot waits for a frame: as in
# scripts/screenshots.py.
SCREENSHOT_TIMEOUT_MS = 180_000
# How long the Terminal may take to open, and how many times the
# folder and the Terminal are tapped: on a busy machine a tap can come
# before the folder has opened. Picked to cover a machine running
# other builds.
TERMINAL_TIMEOUT_S = 20.0
OPEN_TRIES = 3
# A square of the screen, in CSS pixels, below the folder's panel, that
# the Terminal fills with its flat background once it is open, and that
# the home screen's photograph shows otherwise. The background is one
# color, not black: its channels add up to more than FLAT_LEAST, out of
# 765, and differ by at most FLAT_SPREAD over the square, where the
# photograph shows reeds, whose sums there differ by hundreds.
TERMINAL_PROBE = {"x": 560, "y": 960, "width": 40, "height": 40}
FLAT_LEAST = 60
FLAT_SPREAD = 6
# A square around the Terminal's icon in the folder's panel, which
# changes when the panel opens over the home screen: by more than
# OPENED_LEAST on average over its channels, out of 255. Picked: the
# panel's icon and its blur differ from the photograph by tens.
ICON_PROBE = {"x": TERMINAL[0] - 30, "y": TERMINAL[1] - 30, "width": 60, "height": 60}
OPENED_LEAST = 10

# The command typed: it fills the screen's next lines with cells whose
# background is the theme's red, ANSI color 1, which the check counts.
COMMAND = "printf '\\033[41m%1500s\\033[0m\\n' ''"
# A pixel counts as red with more red than this and less green and
# blue, out of 255: the default theme's red, measured here, is
# (204, 102, 102), and the thresholds leave room around it.
RED_LEAST = 150
OTHER_MOST = 140
# Fewer red pixels than this, in device pixels, means the command did
# not run: 1500 cells are about 18 rows of the iPad's width, far more
# than the bar's or an icon's red.
RED_PIXELS_LEAST = 100_000

# The height of the on-screen keyboard put in, in CSS pixels: about an
# iPad's upright, with its row of suggestions, picked to cover the
# Terminal's last lines by far.
KEYBOARD_HEIGHT = 400
# The command typed with the keyboard up: lines enough to scroll the
# screen, then one row of red cells, which is drawn just above the
# prompt, at the bottom of the Terminal. The row is the iPad's width,
# about 80 cells, and RED_ROW_LEAST of its red pixels, in device pixels,
# about a quarter of a row's, are enough to say it is seen.
SCROLL_COMMAND = "seq 200; printf '\\033[41m%80s\\033[0m\\n' ''"
RED_ROW_LEAST = 8_000
# As the owner saw it on an iPad: the screen full of output, the
# cursor's line at the bottom, and then the keyboard brought up. The
# prompt, the cursor's line, is made pure green, a 24-bit color that
# nothing else draws, by PS1, before SCROLL_COMMAND fills the screen and
# leaves the red row just above it. PROMPT_LEAST green pixels, in device
# pixels, about a fifth of the prompt's ten cells, are enough to say it
# is seen; a pixel is green with more green than GREEN_LEAST and less
# red and blue than OTHER_LEAST, out of 255.
FULL_COMMAND = "PS1='\\[\\033[48;2;0;255;0m\\]          \\[\\033[0m\\] '; clear; " + SCROLL_COMMAND
PROMPT_LEAST = 1_500
GREEN_LEAST = 200
OTHER_LEAST = 60

# The row of keys that the Terminal draws above a soft keyboard, as the
# port's files/wireos/keybar.c lays it out: 44 CSS pixels high, at the
# bottom of the canvas, keys 48 wide, centered on the iPad's 834, so
# that the first begins at (834 - 17 * 48) / 2 = 9. A key is tapped at
# its middle.
ROW_HEIGHT = 44
KEY_WIDTH = 48
ROW_LEFT = 9
KEYS = ["Esc", "Ctrl", "Alt", "Tab", "Left", "Up", "Down", "Right"]
# A square of the Ctrl key's cap, in its top left corner, clear of its
# label: the cap is inset 3 pixels from the key's sides and 4 from the
# row's top. Its gray, CAP_COLOR, and the blue of a modifier that is on,
# Apple's systemBlue, are keybar.c's; a channel within COLOR_SLACK of
# them, out of 255, is that color.
CAP_PROBE = (ROW_LEFT + KEY_WIDTH + 5, 6, 4, 4)
CAP_GRAY = (0x3A, 0x3F, 0x4B)
CAP_BLUE = (0x0A, 0x84, 0xFF)
COLOR_SLACK = 12
# How long a key's color takes to change on the screen, at most, in
# seconds: as ANSWER_S, a round trip and a frame.
COLOR_S = 10.0
# What the shell runs to read three keys: in raw mode, so that Ctrl and
# c is a byte and no signal, it reads them, and paints the red of
# COMMAND only if they were ^C, ^D, and c, in hexadecimal 03, 04, 63.
READ_KEYS = (
    "clear; stty raw -echo; k=$(head -c 3 | od -An -tx1 | tr -d ' \\n'); stty sane; "
    "[ \"$k\" = 030463 ] && " + COMMAND
)
# A phone's width in CSS pixels, an iPhone 15's, where the row, 17 keys
# of 48, 816 wide, does not fit and is dragged sideways from the left
# edge. PgDn, the last key, is off the screen until the row is dragged
# by more than 816 - 48 - 390 = 378; two drags of DRAG_STEP each take it
# to its end, 816 - 390 = 426 from the start, where PgDn's middle is at
# 390 - 24. The drags start and end inside the screen.
PHONE = {"width": 390, "height": 844}
DRAG_STEP = 340
# What the shell runs to read the four bytes of PgDn, ESC [ 6 ~, and
# paint the red of COMMAND only if they came, and nothing before them.
READ_PGDN = (
    "clear; stty raw -echo; k=$(head -c 4 | od -An -tx1 | tr -d ' \\n'); stty sane; "
    "[ \"$k\" = 1b5b367e ] && " + COMMAND
)
# A command that runs long, which Ctrl and c is to stop: the red of
# COMMAND after it shows that the shell is back.
SLEEP_COMMAND = "clear; sleep 100"

# Replaces the page's visual viewport with one that a keyboard of the
# given height shrinks while `window.keyboardUp` is set: as Safari on
# iOS does, the layout viewport and window.innerHeight stay as they are.
# The visual viewport's scale with Safari's page zoom at 115%, which the
# owner's iPad had in a web app on its home screen, on iPadOS 26, with no
# pinch: the scale is not 1, and the visual viewport is as wide as the
# layout viewport. The display must not take it for a pinch.
PAGE_ZOOM = 1.15
FAKE_VISUAL_VIEWPORT = """
(() => {
  const real = window.visualViewport;
  const fake = new EventTarget();
  for (const name of ["offsetLeft", "offsetTop", "pageLeft", "pageTop", "width"]) {
    Object.defineProperty(fake, name, { get: () => real[name] });
  }
  Object.defineProperty(fake, "height", {
    get: () => real.height - (window.keyboardUp ? %d : 0),
  });
  Object.defineProperty(fake, "scale", { get: () => %s });
  Object.defineProperty(window, "visualViewport", { get: () => fake });
})();
""" % (KEYBOARD_HEIGHT, PAGE_ZOOM)


def pixels(png):
    """The (r, g, b) of each pixel of a screenshot."""
    data = Image.open(io.BytesIO(png)).convert("RGB").tobytes()
    return zip(data[0::3], data[1::3], data[2::3])


def red_pixels(png):
    return sum(1 for r, g, b in pixels(png) if r > RED_LEAST and g < OTHER_MOST and b < OTHER_MOST)


def ran(page, before, out):
    """Whether the command typed has painted its red, within ANSWER_S."""
    deadline = time.monotonic() + ANSWER_S
    while True:
        shot = page.screenshot(path=str(out))
        if red_pixels(shot) - before > RED_PIXELS_LEAST:
            return True
        if time.monotonic() > deadline:
            return False
        time.sleep(0.5)


def green_pixels(png):
    return sum(1 for r, g, b in pixels(png) if g > GREEN_LEAST and r < OTHER_LEAST and b < OTHER_LEAST)


def prompt_seen(page, out):
    """Whether the green prompt is drawn above the keyboard, within ANSWER_S."""
    visible = page.evaluate("visualViewport.offsetTop + visualViewport.height")
    clip = {"x": 0, "y": 0, "width": page.viewport_size["width"], "height": visible}
    deadline = time.monotonic() + ANSWER_S
    while True:
        if green_pixels(page.screenshot(clip=clip, path=str(out))) > PROMPT_LEAST:
            return True
        if time.monotonic() > deadline:
            return False
        time.sleep(0.5)


def red_row_seen(page, out):
    """Whether the red row is drawn above the keyboard, within ANSWER_S."""
    visible = page.evaluate("visualViewport.offsetTop + visualViewport.height")
    clip = {"x": 0, "y": 0, "width": page.viewport_size["width"], "height": visible}
    deadline = time.monotonic() + ANSWER_S
    while True:
        if red_pixels(page.screenshot(clip=clip, path=str(out))) > RED_ROW_LEAST:
            return True
        if time.monotonic() > deadline:
            return False
        time.sleep(0.5)


def key_point(page, name):
    """The middle of a key of the row, which ends where the canvas does."""
    return (ROW_LEFT + KEY_WIDTH * KEYS.index(name) + KEY_WIDTH // 2, canvas_bottom(page) - ROW_HEIGHT // 2)


def drag(page, start, end, steps=10):
    """A finger dragged from start to end, as touch events, which
    Playwright's touchscreen has no call for."""
    cdp = page.context.new_cdp_session(page)

    def touch(kind, x, y):
        points = [] if kind == "touchEnd" else [{"x": x, "y": y}]
        cdp.send("Input.dispatchTouchEvent", {"type": kind, "touchPoints": points})

    touch("touchStart", *start)
    for i in range(1, steps + 1):
        touch("touchMove", start[0] + (end[0] - start[0]) * i / steps, start[1] + (end[1] - start[1]) * i / steps)
    touch("touchEnd", *end)
    cdp.detach()


def cap_color(page):
    """The average color of the square of the Ctrl key's cap."""
    x, y, width, height = CAP_PROBE
    top = canvas_bottom(page) - ROW_HEIGHT
    shot = page.screenshot(clip={"x": x, "y": top + y, "width": width, "height": height})
    colors = list(pixels(shot))
    return tuple(sum(c[i] for c in colors) / len(colors) for i in range(3))


def cap_is(page, color):
    """Whether the Ctrl key's cap is color, within COLOR_S."""
    deadline = time.monotonic() + COLOR_S
    while True:
        seen = cap_color(page)
        if all(abs(a - b) <= COLOR_SLACK for a, b in zip(seen, color)):
            return True
        if time.monotonic() > deadline:
            print(f"     the cap is {seen}", flush=True)
            return False
        time.sleep(0.5)


def canvas_bottom(page):
    return page.evaluate("document.getElementById('viewwire').getBoundingClientRect().bottom")


def focused(page):
    return page.evaluate("document.activeElement.className")


def check(condition, message, failures):
    print(("ok   " if condition else "FAIL ") + message, flush=True)
    if not condition:
        failures.append(message)


def terminal_shown(page):
    sums = [r + g + b for r, g, b in pixels(page.screenshot(clip=TERMINAL_PROBE))]
    return min(sums) > FLAT_LEAST and max(sums) - min(sums) <= FLAT_SPREAD


def wait_for(condition):
    """Whether `condition` holds within TERMINAL_TIMEOUT_S."""
    deadline = time.monotonic() + TERMINAL_TIMEOUT_S
    while time.monotonic() < deadline:
        if condition():
            return True
        time.sleep(0.5)
    return False


def open_terminal(page, url, tap, out):
    page.goto(url + "/")
    time.sleep(LOAD_S)
    for _ in range(OPEN_TRIES):
        home = page.screenshot(clip=ICON_PROBE)

        def folder_open():
            now = page.screenshot(clip=ICON_PROBE)
            before, after = (Image.open(io.BytesIO(png)).convert("RGB").tobytes() for png in (home, now))
            differences = [abs(a - b) for a, b in zip(before, after)]
            return sum(differences) / len(differences) > OPENED_LEAST

        tap(*UTILITIES)
        if wait_for(folder_open):
            # The panel grows into place before its icons take taps.
            time.sleep(FOLDER_S)
            tap(*TERMINAL)
            if wait_for(lambda: terminal_shown(page)):
                return
        # The folder, if it opened late, is closed by going home.
        page.goto(url + "/")
        time.sleep(LOAD_S)
    page.screenshot(path=str(out / "not-open.png"))
    raise SystemExit(f"the Terminal did not open: see {out / 'not-open.png'}")


def check_phone_row(page, out, failures):
    """Checks that the row, wider than a phone, is dragged to show its
    last key, and that the drags type nothing."""
    page.set_viewport_size(PHONE)
    time.sleep(2)
    page.keyboard.insert_text(READ_PGDN)
    page.keyboard.insert_text("\n")
    time.sleep(1)
    before = red_pixels(page.screenshot())
    y = canvas_bottom(page) - ROW_HEIGHT // 2
    for _ in range(2):
        drag(page, (PHONE["width"] - 20, y), (PHONE["width"] - 20 - DRAG_STEP, y))
        time.sleep(0.5)
    page.screenshot(path=str(out / "phone-row-dragged.png"))
    page.touchscreen.tap(PHONE["width"] - KEY_WIDTH // 2, y)
    check(
        ran(page, before, out / "phone-row.png"),
        "on a phone the row is dragged to PgDn, and the drags type nothing",
        failures,
    )


def run(url, out):
    out.mkdir(parents=True, exist_ok=True)
    failures = []
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(args=browser_flags.chromium_flags([]))
        # With a finger, as on an iPad without a keyboard.
        context = browser.new_context(**playwright.devices[DEVICE])
        page = context.new_page()
        page.set_default_timeout(SCREENSHOT_TIMEOUT_MS)
        open_terminal(page, url, page.touchscreen.tap, out)
        check(focused(page) != "viewwire-keys", "the control waits for a tap", failures)
        page.touchscreen.tap(*INSIDE_TERMINAL)
        check(focused(page) == "viewwire-keys", "a tap on the Terminal focuses the control", failures)
        # Chromium has no keyboard to show, so the visual viewport stays
        # whole: as with an iPad's physical keyboard, there is no row.
        time.sleep(1)
        seen = cap_color(page)
        check(
            any(abs(a - b) > COLOR_SLACK for a, b in zip(seen, CAP_GRAY)),
            "no row of keys without an on-screen keyboard",
            failures,
        )
        before = red_pixels(page.screenshot())
        # As an on-screen keyboard types: input events, no key events.
        page.keyboard.insert_text(COMMAND)
        page.keyboard.insert_text("\n")
        check(ran(page, before, out / "touch.png"), "the shell ran what was typed", failures)
        value = page.evaluate("document.querySelector('.viewwire-keys').value")
        check(value == "", "the control is kept empty", failures)
        page.touchscreen.tap(*ON_THE_BAR)
        check(focused(page) != "viewwire-keys", "a tap on the bar puts the keyboard away", failures)
        # Its session ends, and its Terminal with it.
        context.close()

        # With a finger and an on-screen keyboard over the bottom of the
        # screen.
        context = browser.new_context(**playwright.devices[DEVICE])
        context.add_init_script(FAKE_VISUAL_VIEWPORT)
        page = context.new_page()
        page.set_default_timeout(SCREENSHOT_TIMEOUT_MS)
        open_terminal(page, url, page.touchscreen.tap, out)
        full = canvas_bottom(page)
        page.touchscreen.tap(*INSIDE_TERMINAL)
        # The screen fills with output before the keyboard is up, and the
        # cursor's line, the prompt, is on its bottom row.
        page.keyboard.insert_text(FULL_COMMAND)
        page.keyboard.insert_text("\n")
        check(prompt_seen(page, out / "full.png"), "the prompt is on the screen before the keyboard", failures)
        # The keyboard comes up for the control's focus.
        page.evaluate("window.keyboardUp = true; visualViewport.dispatchEvent(new Event('resize'))")
        visible = page.evaluate("visualViewport.offsetTop + visualViewport.height")
        wait_for(lambda: canvas_bottom(page) <= visible)
        check(canvas_bottom(page) <= visible, "the canvas ends above the keyboard", failures)
        check(prompt_seen(page, out / "keyboard.png"), "the cursor's line is above the keyboard", failures)
        check(red_row_seen(page, out / "keyboard.png"), "the line above the cursor's is above it too", failures)
        check_row(page, out, failures)
        check_phone_row(page, out, failures)
        page.set_viewport_size(playwright.devices[DEVICE]["viewport"])
        page.evaluate("window.keyboardUp = false; visualViewport.dispatchEvent(new Event('resize'))")
        page.touchscreen.tap(*ON_THE_BAR)
        wait_for(lambda: canvas_bottom(page) == full)
        check(canvas_bottom(page) == full, "the canvas fills the page once the keyboard is away", failures)
        context.close()

        # With a mouse, as with an iPad's trackpad: keys come from the
        # page. The iPad without its touch screen, so that the home
        # screen is laid out the same.
        page = browser.new_context(**{**playwright.devices[DEVICE], "has_touch": False}).new_page()
        page.set_default_timeout(SCREENSHOT_TIMEOUT_MS)
        open_terminal(page, url, page.mouse.click, out)
        page.mouse.click(*INSIDE_TERMINAL)
        check(focused(page) != "viewwire-keys", "a click leaves the control alone", failures)
        before = red_pixels(page.screenshot())
        page.keyboard.type(COMMAND)
        page.keyboard.press("Enter")
        check(ran(page, before, out / "mouse.png"), "keys typed with a mouse still work", failures)
        browser.close()
    return failures


def check_row(page, out, failures):
    """Checks the row of keys over the keyboard, which is up."""
    tap = page.touchscreen.tap
    check(cap_is(page, CAP_GRAY), "the row of keys is shown above the keyboard, Ctrl off", failures)
    # The row fits the iPad, centered, and a drag leaves it there.
    y = canvas_bottom(page) - ROW_HEIGHT // 2
    drag(page, (600, y), (300, y))
    time.sleep(1)
    check(cap_is(page, CAP_GRAY), "a row that fits the screen stays centered when dragged", failures)
    # Ctrl locks: c and d are control keys, and c a plain c once Ctrl is
    # tapped again.
    page.keyboard.insert_text(READ_KEYS)
    page.keyboard.insert_text("\n")
    time.sleep(1)
    tap(*key_point(page, "Ctrl"))
    check(cap_is(page, CAP_BLUE), "a tap on Ctrl turns it on, and blue", failures)
    check(focused(page) == "viewwire-keys", "a tap on the row leaves the keyboard up", failures)
    page.screenshot(path=str(out / "row-ctrl-on.png"))
    before = red_pixels(page.screenshot())
    page.keyboard.insert_text("c")
    page.keyboard.insert_text("d")
    check(cap_is(page, CAP_BLUE), "Ctrl stays on after the keys it changed", failures)
    tap(*key_point(page, "Ctrl"))
    check(cap_is(page, CAP_GRAY), "a second tap turns Ctrl off", failures)
    page.keyboard.insert_text("c")
    check(ran(page, before, out / "row-keys.png"), "Ctrl, c, d, Ctrl, c reach the shell as ^C ^D c", failures)
    # Ctrl and c stops a program.
    page.keyboard.insert_text(SLEEP_COMMAND)
    page.keyboard.insert_text("\n")
    time.sleep(1)
    tap(*key_point(page, "Ctrl"))
    page.keyboard.insert_text("c")
    tap(*key_point(page, "Ctrl"))
    cap_is(page, CAP_GRAY)
    before = red_pixels(page.screenshot())
    page.keyboard.insert_text(COMMAND)
    page.keyboard.insert_text("\n")
    check(ran(page, before, out / "row-interrupt.png"), "Ctrl and c from the row stops sleep", failures)
    # The up arrow brings the last command back: the red command, after
    # a clear that takes its red away.
    page.keyboard.insert_text("clear\n")
    time.sleep(2)
    before = red_pixels(page.screenshot())
    tap(*key_point(page, "Up"))
    tap(*key_point(page, "Up"))
    page.keyboard.insert_text("\n")
    check(ran(page, before, out / "row-up.png"), "the up arrow brings the last command back", failures)
    check(
        canvas_bottom(page) <= page.evaluate("visualViewport.offsetTop + visualViewport.height"),
        "the row stays above the keyboard",
        failures,
    )


@contextlib.contextmanager
def server(web_dir):
    """The system built in out/, on a free port, with the launcher app."""
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
    command = [
        str(ROOT / "out" / "bin" / "wireos-server"),
        "--listen",
        f"127.0.0.1:{port}",
        "--web-dir",
        str(web_dir),
        "--cache-dir",
        str(ROOT / "out" / "cache"),
    ]
    if os.environ.get("WIREOS_LIMITS") != "none":
        # The server limits each app in a cgroup delegated to it.
        command = ["systemd-run", "--user", "--scope", "--quiet", "--collect", "-p", "Delegate=yes", *command]
    environment = {key: value for key, value in os.environ.items() if key != "WIREOS_HOME"}
    process = subprocess.Popen(command, env=environment, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    url = f"http://127.0.0.1:{port}"
    try:
        deadline = time.monotonic() + 30
        while True:
            try:
                with urllib.request.urlopen(url + "/"):
                    break
            except OSError:
                if time.monotonic() > deadline:
                    raise SystemExit(f"{url} was not served within 30 s")
                time.sleep(0.2)
        yield url
    finally:
        process.terminate()
        process.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--url", help="test the server at URL, which runs already")
    parser.add_argument("--web-dir", type=Path, default=ROOT / "out" / "web", help="the web display to serve")
    parser.add_argument("--out", type=Path, default=ROOT / "out" / "onscreen-keyboard", help="where screenshots go")
    args = parser.parse_args()
    if not (ROOT / "out" / "images" / "linux-ports" / "ghostty").is_dir() and not args.url:
        raise SystemExit("the Terminal's image is not built: scripts/make-ports.sh linux-ports/ghostty")
    if args.url:
        failures = run(args.url.rstrip("/"), args.out)
    else:
        with server(args.web_dir) as url:
            failures = run(url, args.out)
    if failures:
        print(f"{len(failures)} failed. Screenshots are in {args.out}.")
        sys.exit(1)
    print("All passed.")


if __name__ == "__main__":
    main()
