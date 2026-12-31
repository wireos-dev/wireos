#!/usr/bin/env python3
"""Generates apps from descriptions with a real model, end to end.

Each idea is typed in the home screen's field, as a person does, in
Chromium, on the system that scripts/make-world.sh built, served by a
server of its own on a free port (docs/generative-apps.md). The script
waits for the model to finish, takes a screenshot of the home screen,
opens the app it made from its icon, and takes screenshots of it, and of
it after each tap the idea lists. Whether an app works and looks right
is for a person to judge from the screenshots; the script says whether
an app was made, what the model said, and what it cost.

**It costs money.** It asks the model that WIREOS_OPENROUTER_MODEL names,
or else the system's setting, with the key of
.config/openrouter.toml (or of the file WIREOS_MODEL_CONFIG names), and prints
the cost of each app: from a few cents with DeepSeek to a dollar or more
with Claude. It is not part of scripts/check.sh or CI.

    uv run --with playwright scripts/test-generated-apps.py --no-build
    uv run --with playwright scripts/test-generated-apps.py --no-build -k tip -k pomodoro
    WIREOS_OPENROUTER_MODEL=anthropic/claude-sonnet-5.6 uv run --with playwright scripts/test-generated-apps.py --no-build

An idea may also be judged by the script: the moon idea's phases are
compared with the true ones (scripts/moon.py), read from the texts that
the app's scene graph carries to the display, which the script takes
from the WebSocket's frames. `--repeat N` generates each idea N times,
to see how often a model gets it right.

    uv run --with playwright scripts/test-generated-apps.py --no-build -k moon --repeat 3

Traces, logs, and screenshots go to out/generated-apps/, under the
model's name. Each idea runs on a connection of its own, so its app is
the first one generated there, at the first free place of the home
screen.
"""

import argparse
import contextlib
import datetime
import json
import os
import re
import socket
import subprocess
import sys
import time
import urllib.request
from dataclasses import dataclass, field, replace
from pathlib import Path
from zoneinfo import ZoneInfo

from playwright.sync_api import sync_playwright
import browser as browser_flags

import moon

ROOT = Path(__file__).resolve().parent.parent

# As scripts/test-agent-cujs.py: the display lays out 700 by 525.
VIEWPORT = {"width": 700, "height": 525}
DEVICE_SCALE = 2
TIME_ZONE = "America/Los_Angeles"
LOCALE = "en-US"
BROWSER_FLAGS = ["--use-angle=swiftshader", "--ignore-gpu-blocklist", "--enable-unsafe-swiftshader"]

# The home screen's field, and the place of the first app generated:
# after the six items of the registry, the second of the second row, as
# scripts/screenshots.py's icon() places the seventh.
HOME_FIELD = (350, 469)
# The service's question whether an app may reach a host: its Allow
# button, in the middle of the screen.
ALLOW = (439, 322)
FIRST_GENERATED_ICON = (218, 249)
TRACE = "agent trace: "
TIMEOUT_S = 1800


@dataclass
class Idea:
    id: str
    text: str
    # Taps in the app, in CSS pixels of the page, each followed by a
    # screenshot; or text to type, as ("type", "text"); or a scroll
    # down by a number of CSS pixels, as ("scroll", 300).
    taps: list = field(default_factory=list)
    # How many hosts the app is expected to ask for, each allowed.
    hosts: int = 0
    # Judges the app from the texts of its scene graph: returns whether
    # it is right, and lines that say why.
    judge: object = None


def judge_moon(texts):
    """Whether the app shows the next 7 days' phases: at least 6 of the
    days it names right by name, and by percent if it says percents, as
    the day is in the browser's time zone or in UTC, which an app in a
    sandbox may take for its own."""
    zones = [ZoneInfo(TIME_ZONE), datetime.timezone.utc]
    today = datetime.datetime.now(zones[0]).date()
    verdict = moon.judge(texts, today, zones)
    right = verdict["names"] >= 6 and (verdict["percents"] >= 6 or verdict["said_percents"] == 0)
    lines = [
        f"names {verdict['names']}/7 right of {verdict['said_names']} said, "
        f"percents {verdict['percents']}/7 right of {verdict['said_percents']} said",
        *verdict["lines"],
    ]
    return right, lines


IDEAS = [
    Idea("tip", "a tip calculator", taps=[(180, 190), ("type", "84.50"), (218, 333)]),
    Idea("pomodoro", "a pomodoro timer with start/pause", taps=[(350, 330), "wait 3"]),
    Idea("habits", "a habit tracker with a list I can add to and check off"),
    Idea("bounce", "a bouncing-ball toy with 3D cards", taps=[(350, 280)]),
    Idea("clouds", "the satellite cloud imagery near me", hosts=2),
    # GPT-6 Luna once drew this with phases that were not the Moon's.
    Idea("moon", "moon phase of the next 7 days", taps=[("scroll", 300), ("scroll", 300)], judge=judge_moon),
]


def texts_of(frame):
    """The texts in a frame of the protocol: the runs of printable
    UTF-8 that Protocol Buffers carries strings as, emoji included."""
    if isinstance(frame, str):
        frame = frame.encode()
    runs = re.findall(rb"(?:[\x20-\x7e]|[\xc2-\xf4][\x80-\xbf]+){2,}", frame)
    return [run.decode("utf-8", errors="ignore") for run in runs]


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


@contextlib.contextmanager
def server(log_path):
    port = free_port()
    command = [
        str(ROOT / "out" / "bin" / "wireos-server"),
        "--listen",
        f"127.0.0.1:{port}",
        "--web-dir",
        str(ROOT / "out" / "web"),
        "--cache-dir",
        str(ROOT / "out" / "cache"),
    ]
    if os.environ.get("WIREOS_LIMITS") != "none":
        command = ["systemd-run", "--user", "--scope", "--quiet", "--collect", "-p", "Delegate=yes", *command]
    environment = {key: value for key, value in os.environ.items() if key != "WIREOS_HOME"}
    environment["WIREOS_AGENT_TRACE"] = "1"
    config = os.environ.get("WIREOS_MODEL_CONFIG") or str(ROOT / ".config" / "openrouter.toml")
    if not Path(config).is_file():
        raise SystemExit(f"no model: {config} is not there (see .config/README.md)")
    environment["WIREOS_MODEL_CONFIG"] = config
    with open(log_path, "w") as log:
        process = subprocess.Popen(command, env=environment, stdout=log, stderr=log, cwd=ROOT)
    url = f"http://127.0.0.1:{port}"
    try:
        wait_until_served(url + "/")
        yield url
    finally:
        process.terminate()
        process.wait()


def read_from(path, offset):
    with open(path, encoding="utf-8", errors="replace") as file:
        file.seek(offset)
        return file.read()


def generate(browser, url, log_path, idea, out):
    """Generates the app of `idea`; returns what it cost, the reply, and
    whether the model finished."""
    context = browser.new_context(
        viewport=VIEWPORT, device_scale_factor=DEVICE_SCALE, timezone_id=TIME_ZONE, locale=LOCALE
    )
    page = context.new_page()
    frames = []
    page.on("websocket", lambda socket: socket.on("framereceived", frames.append))
    page.goto(url + "/?renderer=webgl")
    time.sleep(6)
    page.evaluate("document.getElementById('viewwire-debug')?.style.setProperty('display', 'none')")
    offset = os.path.getsize(log_path)
    started = time.monotonic()
    page.mouse.click(*HOME_FIELD)
    time.sleep(0.5)
    page.keyboard.type(idea.text, delay=15)
    page.keyboard.press("Enter")
    done = None
    working_shot = False
    while time.monotonic() - started < TIMEOUT_S:
        time.sleep(2)
        if not working_shot and time.monotonic() - started > 25:
            # What the field says while the model works.
            working_shot = True
            page.screenshot(timeout=180_000, path=out / f"{idea.id}-working.png")
        text = read_from(log_path, offset)
        done = re.search(r"^prompt \d+: .*$|^agent: a prompt in \S+ failed.*$", text, re.M)
        if done:
            break
    elapsed = time.monotonic() - started
    text = read_from(log_path, offset)
    entries = []
    for line in text.splitlines():
        at = line.find(TRACE)
        if at >= 0:
            with contextlib.suppress(json.JSONDecodeError):
                entries.append(json.loads(line[at + len(TRACE) :]))
    with open(out / f"{idea.id}.jsonl", "w") as file:
        file.writelines(json.dumps(entry, ensure_ascii=False) + "\n" for entry in entries)
    (out / f"{idea.id}.log").write_text(text)
    cost = sum(e["usage"]["cost"] for e in entries if e.get("kind") == "response" and e.get("usage"))
    responses = [e for e in entries if e.get("kind") == "response"]
    reply = responses[-1].get("text", "") if responses else ""
    calls = [e["name"] for e in entries if e.get("kind") == "call"]
    finished = any(name.endswith(".finish") for name in calls) and "is on the home screen" in text
    time.sleep(2)
    page.screenshot(timeout=180_000, path=out / f"{idea.id}-home.png")
    verdict = None
    if finished or "generated-1" in text:
        opened = len(frames)
        page.mouse.click(*FIRST_GENERATED_ICON)
        time.sleep(5)
        for number in range(1, idea.hosts + 1):
            page.screenshot(timeout=180_000, path=out / f"{idea.id}-question-{number}.png")
            page.mouse.click(*ALLOW)
            time.sleep(4)
        page.screenshot(timeout=180_000, path=out / f"{idea.id}-app.png")
        for number, tap in enumerate(idea.taps, 1):
            if isinstance(tap, str) and tap.startswith("wait "):
                time.sleep(float(tap.split()[1]))
            elif isinstance(tap, tuple) and tap[0] == "scroll":
                page.mouse.move(VIEWPORT["width"] / 2, VIEWPORT["height"] / 2)
                page.mouse.wheel(0, tap[1])
            elif isinstance(tap, tuple) and tap[0] == "type":
                page.keyboard.type(tap[1], delay=20)
                page.keyboard.press("Enter")
            else:
                page.mouse.click(*tap)
            time.sleep(2)
            page.screenshot(timeout=180_000, path=out / f"{idea.id}-app-{number}.png")
        app_log = read_from(log_path, offset)[len(text) :]
        (out / f"{idea.id}-app.log").write_text(app_log)
        texts = [text for frame in frames[opened:] for text in texts_of(frame)]
        (out / f"{idea.id}-texts.txt").write_text("\n".join(texts) + "\n")
        if idea.judge is not None:
            verdict = idea.judge(texts)
    context.close()
    return cost, reply, finished, elapsed, len(responses), calls, (done.group(0) if done else ""), verdict


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("-k", dest="match", action="append", help="run only the idea with this ID (repeatable)")
    parser.add_argument("--idea", help="generate this description instead, under the ID custom")
    parser.add_argument("--no-build", action="store_true", help="use the existing build in out/")
    parser.add_argument("--repeat", type=int, default=1, help="generate each idea this many times")
    parser.add_argument("--out", type=Path, default=ROOT / "out" / "generated-apps")
    parser.add_argument("--time-zone", default=TIME_ZONE, help="the browser's time zone, which the model is told")
    parser.add_argument("--locale", default=LOCALE, help="the browser's locale")
    args = parser.parse_args()
    globals().update(TIME_ZONE=args.time_zone, LOCALE=args.locale)
    ideas = [Idea("custom", args.idea)] if args.idea else [i for i in IDEAS if not args.match or i.id in args.match]
    if not ideas:
        raise SystemExit("no idea matches")
    if args.repeat > 1:
        ideas = [replace(i, id=f"{i.id}-{n}") for i in ideas for n in range(1, args.repeat + 1)]
    if not args.no_build:
        subprocess.run(["./scripts/make-world.sh", "--without-ports", "--local"], cwd=ROOT, check=True)
    model = os.environ.get("WIREOS_OPENROUTER_MODEL", "default")
    out = args.out / model.replace("/", "_")
    out.mkdir(parents=True, exist_ok=True)
    log_path = out / "server.log"
    total = 0.0
    with server(log_path) as url, sync_playwright() as playwright:
        browser = playwright.chromium.launch(args=browser_flags.chromium_flags(BROWSER_FLAGS))
        for idea in ideas:
            print(f"==> {idea.id}: {idea.text}", flush=True)
            cost, reply, finished, elapsed, requests, calls, line, verdict = generate(browser, url, log_path, idea, out)
            total += cost
            builds = sum(1 for name in calls if name.endswith("build_and_try"))
            print(f"    {'made' if finished else 'NOT MADE'} in {elapsed / 60:.1f} min, {requests} requests, {builds} builds, ${cost:.4f}")
            print(f"    {line}")
            print(f"    reply: {reply}", flush=True)
            if verdict is not None:
                right, lines = verdict
                print(f"    {'RIGHT' if right else 'WRONG'}: " + "\n      ".join(lines), flush=True)
        browser.close()
    print(f"\n${total:.4f} in all. Screenshots and traces are in {out}.")


if __name__ == "__main__":
    main()
