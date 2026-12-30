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

--dry-run plays a clip at about the real speed, without libfaketime,
and photographs a frame a second into out/recordings/NAME/dry-run/, to
see that the steps land where they should before the hour a clip takes.
Its pictures are not a clip: the page's clock and the apps' do not
agree.

A clip goes to out/recordings/NAME/: the frames, NAME.webp, a NAME-small
.webp at half the size, and NAME.mp4 if imageio-ffmpeg is there. Nothing
of it belongs in this repository.

Requires what scripts/screenshots.py requires, a system built into out/
(scripts/make-world.sh), and libfaketime (`sudo apt install libfaketime`,
or --faketime with the path of libfaketime.so.1). With uv:

    uv run --with playwright --with pillow --with imageio-ffmpeg scripts/record.py --clip tour
"""

import argparse
import asyncio
import contextlib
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

from PIL import Image, ImageDraw
from playwright.async_api import async_playwright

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
NOWHERE = (610, 470)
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
    """Presses where the pointer is and releases a moment later."""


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
    with a question, to which `answer`, if any, is typed."""

    text: str
    ms: int = 45
    pause_ms: int = 700
    # What the user types if the model asks back, `read_ms` after its
    # question is answered in full.
    answer: str = ""
    read_ms: int = 2500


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


def tap(at, ms=400):
    return [Glide(*at, ms), Tap()]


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
            answer="Yes, please",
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


# The home app of each clip that is not the launcher app's.
HOME_APPS = {"orchestrator": shots.ORCHESTRATOR}
# The clips that open a port, which starts only in the sandbox.
SANDBOXED = {"tour", "terminal"}
# The clips that ask the model, which .config/openrouter.toml, or the
# file WIREOS_MODEL_CONFIG names, sets. They cost money.
WITH_MODEL = {"calendar-llm", "reminders-llm"}
# How long, in real time, a prompt and its questions may take.
PROMPT_TIMEOUT_S = 900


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
    args = parser.parse_args()
    if args.dry_run:
        dry_run(args, ROOT / "out" / "recordings" / args.clip / "dry-run")
        return
    if not args.faketime.exists():
        raise SystemExit(f"{args.faketime} is not there; install libfaketime or pass --faketime")
    out = ROOT / "out" / "recordings" / args.clip
    if not args.encode_only:
        record(args, out)
    encode(out, args.clip, args.fps)


def record(args, out):
    frames = out / "frames"
    if frames.exists():
        for old in frames.iterdir():
            old.unlink()
    frames.mkdir(parents=True, exist_ok=True)
    # One frame of the clip is this much of the server's time, and
    # `frame_seconds` of real time.
    rate = 1 / args.fps / args.frame_seconds
    with server(args.faketime, rate, args.clip, out) as (url, log):
        pointer = asyncio.run(record_clip(f"{url}/?renderer={args.renderer}", CLIPS[args.clip], frames, args, log))
    (out / "pointer.txt").write_text("".join(f"{x} {y} {int(down)}\n" for x, y, down in pointer))


def dry_run(args, out):
    out.mkdir(parents=True, exist_ok=True)
    for old in out.glob("*.png"):
        old.unlink()
    with server(None, 1, args.clip, out) as (url, log):
        pointer = asyncio.run(record_clip(f"{url}/?renderer={args.renderer}", CLIPS[args.clip], out, args, log))
    print(f"{len(pointer)} frames, {len(pointer) / args.fps:.1f} s; pictures of every {args.fps}th in {out}")


@contextlib.contextmanager
def server(faketime, rate, clip, out):
    """The system in out/, as `clip` needs it, with a clock that runs at
    `rate` of the real one, by libfaketime, unless faketime is None. Only
    the clips in SANDBOXED run the apps in a sandbox, which would keep
    libfaketime out of them; a dry run always does. The apps keep their
    resource limits, as `shots.delegated` gives them. Yields the URL,
    and the server's log, which `out` keeps, if the clip asks the model;
    or None."""
    port = shots.free_port()
    built = ROOT / "out"
    environment = {**os.environ, "WIREOS_HOME": HOME_APPS.get(clip, shots.LAUNCHER)}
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
    slowed = [] if faketime is None else [f"LD_PRELOAD={faketime}", f"FAKETIME=+0 x{rate:.9f}"]
    command = [
        "env",
        *slowed,
        str(built / "bin" / "wireos-server"),
        "--listen",
        f"127.0.0.1:{port}",
        "--web-dir",
        str(built / "web"),
    ]
    with open(log or os.devnull, "w") as output:
        process = subprocess.Popen(shots.delegated(command), env=environment, stdout=output, stderr=output)
    url = f"http://127.0.0.1:{port}"
    try:
        shots.wait_until_served(url + "/")
        shots.wait_until_served(url + "/images/andromeda.jpg", timeout_s=120)
        yield url, (cujs.Log(log) if log else None)
    finally:
        process.terminate()
        process.wait()


async def record_clip(url, steps, frames, args, log=None):
    """Plays `steps` and photographs every frame. Returns where the pointer
    was in each, and whether it was pressed. `log` is the server's, read
    for the agent's trace in a clip that asks the model."""
    frame_ms = 1000 / args.fps
    pointer = []
    position = list(START)
    down = False
    # Whether frames are photographed: not those of Offstage.
    seen = True
    cost = 0.0
    async with async_playwright() as playwright:
        browser = await playwright.chromium.launch(args=shots.BROWSER_FLAGS)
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

        async def press(release=True):
            nonlocal down
            await page.mouse.down()
            down = True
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

        async def prompt(step, text=None):
            """Asks the model, and answers the app's questions, until the
            service says that the prompt is done."""
            nonlocal cost
            text = step.text if text is None else text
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
            if step.answer and text != step.answer and re.search(r"[?\uff1f]\s*$", "".join(reply)):
                await hold(step.read_ms)
                await prompt(step, step.answer)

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
                    await press(isinstance(step, Tap))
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
    pointer = [line.split() for line in (out / "pointer.txt").read_text().splitlines()]
    paths = sorted((out / "frames").glob("*.png"))
    if len(paths) != len(pointer):
        raise SystemExit(f"{len(paths)} frames and {len(pointer)} places of the pointer")

    def frames(scale):
        """The frames, one at a time: all of them at once do not fit in
        memory."""
        for path, (x, y, down) in zip(paths, pointer):
            image = with_pointer(Image.open(path).convert("RGB"), float(x), float(y), down == "1")
            if scale != 1:
                image = image.resize((image.width // scale, image.height // scale), Image.LANCZOS)
            yield image

    for label, scale in ((name, 1), (f"{name}-small", 2)):
        path = out / f"{label}.webp"
        sequence = frames(scale)
        next(sequence).save(
            path, save_all=True, append_images=sequence, duration=round(1000 / fps), loop=0, quality=70, method=4
        )
        print(f"{path}: {path.stat().st_size / 1e6:.1f} MB", flush=True)
    with contextlib.suppress(ImportError):
        import imageio_ffmpeg

        path = out / f"{name}.mp4"
        width, height = Image.open(paths[0]).size
        command = [imageio_ffmpeg.get_ffmpeg_exe(), "-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgb24"]
        command += ["-s", f"{width}x{height}", "-r", str(fps), "-i", "-", "-c:v", "libx264", "-pix_fmt", "yuv420p"]
        command += ["-crf", "20", "-movflags", "+faststart", str(path)]
        with subprocess.Popen(command, stdin=subprocess.PIPE) as ffmpeg:
            for image in frames(1):
                ffmpeg.stdin.write(image.tobytes())
            ffmpeg.stdin.close()
            if ffmpeg.wait() != 0:
                raise SystemExit(f"ffmpeg could not write {path}")
        print(f"{path}: {path.stat().st_size / 1e6:.1f} MB", flush=True)


def with_pointer(image, x, y, down):
    """`image` with an arrow whose tip is at (x, y) in CSS pixels, and a
    ring around the tip while the pointer is pressed."""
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
