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
import math
import os
import subprocess
import sys
import time
from dataclasses import dataclass
from pathlib import Path

from PIL import Image, ImageDraw
from playwright.async_api import async_playwright

sys.path.insert(0, str(Path(__file__).resolve().parent))
import screenshots as shots  # noqa: E402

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
START = (430, 340)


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


def tap(at, ms=400):
    return [Glide(*at, ms), Tap()]


def menu_pick(item):
    """Opens the menu of the app in front and picks `item`."""
    return [*tap(MENU_BUTTON, 350), Hold(250), *tap(item, 300), Hold(500)]


CLIPS = {
    # The home screen, the calculator out of Utilities, back, and a card out
    # of the demos' folder;
    # then the Terminal: fastfetch, btop, three themes from its system menu, and
    # a larger font, and Home.
    "tour": [
        Hold(700),
        Glide(*shots.icon("Utilities"), 600),
        Hold(400),
        Tap(),
        Hold(700),
        *tap(shots.CALCULATOR_ICON, 350),
        Hold(1000),
        *tap(shots.CALCULATOR_KEYS["7"]),
        *tap(shots.CALCULATOR_KEYS["×"], 350),
        *tap(shots.CALCULATOR_KEYS["8"], 350),
        *tap(shots.CALCULATOR_KEYS["="], 350),
        Hold(800),
        *tap(HOME_BUTTON, 500),
        Hold(900),
        *tap(NOWHERE, 450),
        Hold(300),
        *tap(shots.FOLDER_ICON, 450),
        Hold(700),
        *tap(shots.CARDS_ICON, 350),
        Hold(1200),
        *tap(shots.CARD),
        Hold(1400),
        *tap(HOME_BUTTON, 500),
        Hold(800),
        *tap(NOWHERE, 450),
        Hold(300),
        *tap(shots.icon("Utilities"), 450),
        Hold(700),
        *tap(shots.TERMINAL_ICON, 350),
        Hold(1100),
        Type("fastfetch"),
        Key("Enter"),
        Hold(1500),
        Type("btop -p 1"),
        Key("Enter"),
        Hold(2200),
        Type("q"),
        Hold(500),
        *menu_pick(DRACULA),
        *menu_pick(SOLARIZED_LIGHT),
        *menu_pick(TOKYO_NIGHT),
        # A larger font takes fewer columns, and the lines on screen
        # would be wrapped again: clear them first.
        Type("clear"),
        Key("Enter"),
        Hold(300),
        *menu_pick(LARGER),
        *menu_pick(LARGER),
        Hold(300),
        *tap(HOME_BUTTON, 450),
        Hold(700),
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
SANDBOXED = {"tour"}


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
    home = HOME_APPS.get(args.clip, shots.LAUNCHER)
    with server(args.faketime, rate, home, args.clip in SANDBOXED) as url:
        pointer = asyncio.run(record_clip(f"{url}/?renderer={args.renderer}", CLIPS[args.clip], frames, args))
    (out / "pointer.txt").write_text("".join(f"{x} {y} {int(down)}\n" for x, y, down in pointer))


def dry_run(args, out):
    out.mkdir(parents=True, exist_ok=True)
    for old in out.glob("*.png"):
        old.unlink()
    with server(None, 1, HOME_APPS.get(args.clip, shots.LAUNCHER), True) as url:
        pointer = asyncio.run(record_clip(f"{url}/?renderer={args.renderer}", CLIPS[args.clip], out, args))
    print(f"{len(pointer)} frames, {len(pointer) / args.fps:.1f} s; pictures of every {args.fps}th in {out}")


@contextlib.contextmanager
def server(faketime, rate, home, sandboxed):
    """The system in out/, with `home` as its home app, and with a clock
    that runs at `rate` of the real one, by libfaketime, unless faketime
    is None. Without `sandboxed`, the apps run without a sandbox, which
    would keep libfaketime out of them. The apps keep their resource
    limits, as `shots.delegated` gives them."""
    port = shots.free_port()
    built = ROOT / "out"
    environment = {**os.environ, "WIREOS_HOME": home}
    if not sandboxed:
        environment["WIREOS_SANDBOX"] = "none"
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
    process = subprocess.Popen(
        shots.delegated(command), env=environment, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
    )
    url = f"http://127.0.0.1:{port}"
    try:
        shots.wait_until_served(url + "/")
        shots.wait_until_served(url + "/images/andromeda.jpg", timeout_s=120)
        yield url
    finally:
        process.terminate()
        process.wait()


async def record_clip(url, steps, frames, args):
    """Plays `steps` and photographs every frame. Returns where the pointer
    was in each, and whether it was pressed."""
    frame_ms = 1000 / args.fps
    pointer = []
    position = list(START)
    down = False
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
            nonlocal late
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

        for step in steps:
            if isinstance(step, Hold):
                for _ in range(round(step.ms / frame_ms)):
                    await frame()
            elif isinstance(step, Glide):
                count = max(round(step.ms / frame_ms), 1)
                x0, y0 = position
                for index in range(1, count + 1):
                    # Slow at both ends, as a hand is.
                    t = (1 - math.cos(math.pi * index / count)) / 2
                    position[:] = [x0 + (step.x - x0) * t, y0 + (step.y - y0) * t]
                    await page.mouse.move(*position)
                    await frame()
            elif isinstance(step, (Tap, Down)):
                await page.mouse.down()
                down = True
                await frame()
                await frame()
                if isinstance(step, Tap):
                    await page.mouse.up()
                    down = False
                    await frame()
            elif isinstance(step, Up):
                await page.mouse.up()
                down = False
                await frame()
            elif isinstance(step, Type):
                for character in step.text:
                    await page.keyboard.type(character)
                    for _ in range(max(round(step.ms / frame_ms), 1)):
                        await frame()
            elif isinstance(step, Key):
                await page.keyboard.press(step.name)
                await frame()
        await browser.close()
    print(f"{len(pointer)} frames, {late} of them took longer than --frame-seconds")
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
