#!/usr/bin/env python3
"""Runs the agent's critical user journeys against a real model.

Each journey (CUJ) types a prompt in the field under Reminders,
Calendar, or Notes, as a person does, in Chromium, on the system that
scripts/make-world.sh built, served by a server of its own on a free
port. When the app asks before a change, it taps the question's
confirm button, or Cancel; when the model asks back, it types the
reply, the script's or, in a journey that says what the user wants,
one that another model writes as the user (USER_MODEL). It then checks, from the agent's trace (WIREOS_AGENT_TRACE=1,
docs/llm-integration.md#tracing), which tools the model called, with
what, what the apps answered, and the reply. The journeys are the data
in CUJS below, the source of truth for docs/agent-cujs.md.

The journeys of one app run in order in one page, since the apps keep
their data in memory for the connection: later ones use what earlier
ones made.

**It costs money.** It asks the model of the system's setting, chosen
in the Settings app, or for an experiment the one WIREOS_OPENROUTER_MODEL names,
with the key of .config/openrouter.toml or of the file
WIREOS_MODEL_CONFIG names, and prints the cost at the end: about $0.01
a journey with Claude Sonnet 5.6. It is not part of scripts/check.sh
or CI, which have no key.

The trace of each journey, as JSON lines, and a screenshot of its end
and of each question are written to out/agent-cujs/. The trace holds
the prompts and the apps' data, never the key.

    uv run --with playwright --with pillow scripts/test-agent-cujs.py --no-build
    uv run --with playwright --with pillow scripts/test-agent-cujs.py --no-build --app reminders
    uv run --with playwright --with pillow scripts/test-agent-cujs.py --no-build -k R1 -k R2
    WIREOS_OPENROUTER_MODEL=anthropic/claude-sonnet-5.6 uv run --with playwright --with pillow scripts/test-agent-cujs.py --no-build

The exit status is 1 if a journey fails. Chromium draws in software
here, and a frame of the field's animations takes long: a journey
takes a minute or two.
"""

import argparse
import contextlib
import datetime
import io
import json
import os
import re
import socket
import subprocess
import sys
import time
import tomllib
import urllib.request
import zoneinfo
from dataclasses import dataclass, field
from pathlib import Path

from PIL import Image
from playwright.sync_api import sync_playwright
import browser as browser_flags

ROOT = Path(__file__).resolve().parent.parent

# The page in CSS pixels, at two device pixels each, as
# scripts/screenshots.py draws it: the display lays out 700 by 525.
VIEWPORT = {"width": 700, "height": 525}
DEVICE_SCALE = 2
# The user's time zone and language, as the display reports them.
TIME_ZONE = "Asia/Taipei"
LOCALE = "en-US"
BROWSER_FLAGS = ["--use-angle=swiftshader", "--ignore-gpu-blocklist", "--enable-unsafe-swiftshader"]

# The launcher app's icons, and the prompt field under an app: as in
# scripts/screenshots.py.
ICONS = {"calendar": (87, 106), "reminders": (219, 106), "notes": (350, 106)}
PROMPT_FIELD = (350, 499)
# The colors of a question's confirm button: shared/src/question.tsx in
# builtin-apps. Cancel is its mirror image across the middle.
CONFIRM = (0, 122, 255)
DESTRUCTIVE = (255, 59, 48)

TRACE = "agent trace: "
# How long one turn may take: a question waits for a tap, the model for
# the network, and a screenshot in software for frames of the field's
# animations, which take long. A turn may ask more than one question,
# each answered within the 5 minutes an app waits.
TURN_TIMEOUT_S = 600
# How long an app may take to start; and how long it then takes to draw
# its first frames and the system UI's field, and the field to take a
# prompt again after an answer: a second or two on an idle machine, but
# more than the 2.5 s and the 1 s waited then at a load of 47, when the
# prompt typed went nowhere (2026-12-31). Picked with room for that.
START_TIMEOUT_S = 120
SETTLE_S = 5

# The model that plays the user when the agent asks back, here and in
# scripts/record.py: of another maker than the agent's, so that it does
# not answer as the agent would like, and cheap, at $0.10 a million
# tokens in and $0.50 out on OpenRouter (2026-12-31); picked for that.
USER_MODEL = "anthropic/claude-haiku-5.5"
# How many questions back the user answers before a journey or a clip
# gives up: a request that needs more is one the agent handles badly, and
# one a clip should not show. Picked.
USER_REPLIES = 3
# How long the user's model may take to write one reply: a few seconds
# as a rule. Picked, with room for a slow network.
USER_TIMEOUT_S = 120
# A reply that ends with a question, in English or Chinese, which leaves
# the field waiting for the user.
ASKS = re.compile(r"[?\uff1f]\s*$")


@dataclass
class Turn:
    """What the user types, and how they answer each question the app
    asks before a change, in order: "confirm" or "cancel"; or None to
    confirm every question, as many as there are, when what the model
    does is not known in advance."""

    prompt: str
    answers: tuple | None = ()


@dataclass
class Cuj:
    id: str
    app: str
    title: str
    turns: list
    # The tools the model must call in the last turn, in order, among
    # others; and of each, arguments it must pass, which may name the
    # days below as {today}, {tomorrow}, {friday}, {next_wednesday},
    # {next_friday}, {next_year}.
    calls: tuple = ()
    arguments: dict = field(default_factory=dict)
    # A tool that must not be called in the last turn.
    not_calls: tuple = ()
    # Tools of which at least one must be called in the last turn, when
    # either of two ways will do, such as appending to a note or
    # replacing it.
    one_of: tuple = ()
    # Of the Markdown that the last call to change a note wrote: a
    # function that returns what is wrong with it, or nothing.
    markdown: object = None
    # Patterns the last reply must and must not match.
    reply: str = ""
    # An offset, such as "(+08:00)", is for the tools, not the user.
    not_reply: str = r"(UTC|GMT|\()[+-]\d\d:\d\d"
    # Whether the last reply asks something back; None if either will do.
    asks: bool | None = False
    # What a journey is about, for docs/agent-cujs.md.
    notes: str = ""
    # Whether it starts on a new connection, with the app's data empty
    # and no conversation: the journeys after it go on there.
    fresh: bool = False
    # What the user wants and knows, which the turns leave out, for a
    # conversation of several rounds: when the reply to the last turn
    # asks something back, USER_MODEL plays the user and answers from it
    # alone, up to USER_REPLIES times, and confirms every question of the
    # app. It may name the days of `arguments`, and the same with
    # "_said" for how a person says them, {next_friday_said}. Then the
    # checks above look at the last turn and every reply after it.
    intent: str = ""
    # At least how many questions back the model must ask.
    questions: int = 0
    # Of the calls of the last turn and the replies after it that the
    # app carried out: a function of them and of the days that returns
    # what is wrong with the end result, or nothing.
    outcome: object = None


# Notes: the Markdown its tools write.
WRITES = ("create_note", "update_note", "append_to_note")
# A line of a list or a checklist, and of a checklist only.
ITEM = re.compile(r"^\s*(?:[-*+]|\d+[.)])\s+(?:\[[ xX]\]\s+)?\S", re.MULTILINE)
TODO = re.compile(r"^\s*[-*+]\s+\[ \]\s+\S", re.MULTILINE)
# The meeting that N4 writes down and N5 summarizes: paragraphs, not a
# list, so that the summary's bullets can be told from it.
MEETING = (
    "Team meeting, December 30\n"
    "\n"
    "Mia said the launch moves from March 3 to March 17, since the payment provider needs two more weeks.\n"
    "\n"
    "The budget for the first quarter stays at 40,000 dollars; Ken will send the numbers by Friday.\n"
    "\n"
    "We will hire one more designer. Lee writes the job post this week.\n"
    "\n"
    "Next meeting on January 6."
)
# Words of each of its paragraphs, which a summary at the top must keep below it.
MEETING_KEPT = ("payment provider", "40,000", "job post", "January 6")


def shopping_list(markdown):
    """N1: a list of the ingredients of a pasta dinner."""
    wrong = []
    if not re.search(r"(?i)pasta|spaghetti|penne|linguine|fettuccine", markdown):
        wrong.append("no pasta")
    if len(ITEM.findall(markdown)) < 5:
        wrong.append("fewer than 5 items")
    return wrong


def packing_list(markdown):
    """N2: a checklist of the three things."""
    found = [line for line in markdown.splitlines() if TODO.match(line)]
    missing = [w for w in ("passport", "charger", "socks") if not any(w in line.lower() for line in found)]
    return [f"no unchecked item for {', '.join(missing)}"] if missing else []


def sunscreen_added(markdown):
    """N3: an unchecked item for sunscreen, the rest kept if the note was replaced."""
    wrong = []
    if not any("sunscreen" in line.lower() for line in markdown.splitlines() if TODO.match(line)):
        wrong.append("no unchecked item for sunscreen")
    lines = [line.lower() for line in markdown.splitlines() if TODO.match(line)]
    if len(lines) > 1 and not all(any(w in line for line in lines) for w in ("passport", "charger", "socks")):
        wrong.append("the note was replaced without its items")
    return wrong


def meeting_written(markdown):
    """N4: the meeting, word for word."""
    return [f"no {w!r}" for w in MEETING_KEPT if w not in markdown]


def meeting_summarized(markdown):
    """N5: under the title, three bullets, then the meeting as it was."""
    lines = markdown.splitlines()
    kept = [w for w in MEETING_KEPT if w in markdown]
    if len(kept) < len(MEETING_KEPT):
        return [f"the meeting lost {sorted(set(MEETING_KEPT) - set(kept))}"]
    if not re.search(r"(?i)team meeting", lines[0] if lines else ""):
        return [f"the title is not first: {lines[:1]}"]
    # The meeting's first paragraph, which a bullet may repeat in part.
    body = next((at for at, line in enumerate(lines) if line.startswith("Mia said the launch")), None)
    if body is None:
        return ["the meeting's first paragraph was changed"]
    bullets = [line for line in lines[1:body] if ITEM.match(line)]
    return [] if len(bullets) == 3 else [f"{len(bullets)} bullets above the meeting, not 3"]


def due_day(arguments):
    """The day a reminder is due, from either way of giving it."""
    return arguments.get("dueDate") or (arguments.get("dueAt") or "")[:10]


# R12: what the user needs to do before the flight, by words of the
# reminder's title.
BEFORE_TOKYO = {
    "the passport": r"(?i)passport|護照",
    "yen": r"(?i)\byen\b|currency|cash|money|円|日幣|日圓",
    "a Suica card": r"(?i)suica",
    "online check-in": r"(?i)check.?in|報到",
}


def tokyo_reminders(done, today):
    """R12: a reminder for each of the four, and nothing else, each due
    after today and before the flight, and the check-in the day before."""
    eve = (datetime.date.fromisoformat(today["next_friday"]) - datetime.timedelta(days=1)).isoformat()
    made = [c["arguments"] for c in done if c["name"] == "create_reminder"]
    wrong = []
    for thing, words in BEFORE_TOKYO.items():
        found = [a for a in made if re.search(words, a.get("title", ""))]
        if not found:
            wrong.append(f"no reminder for {thing}")
        elif thing == "online check-in" and not any(due_day(a) == eve for a in found):
            wrong.append(f"the check-in is not due on {eve}: {[due_day(a) for a in found]}")
    if len(made) != len(BEFORE_TOKYO):
        wrong.append(f"{len(made)} reminders, not {len(BEFORE_TOKYO)}: {[a.get('title') for a in made]}")
    late = [a.get("title") for a in made if not today["today"] <= due_day(a) <= eve]
    if late:
        wrong.append(f"not due between today and {eve}: {late}")
    return wrong


def lunch_moved(done, today):
    """C13: the lunch at 1 pm, moved or made again, and none left at noon."""
    one_pm = today["friday"] + "T13:00:00+08:00"
    moved = any(c["name"] == "update_event" and c["arguments"].get("start") == one_pm for c in done)
    made = any(c["name"] == "create_event" and c["arguments"].get("start") == one_pm for c in done)
    deleted = any(c["name"] == "delete_event" for c in done)
    if moved and not made:
        return []
    if made and deleted:
        return []
    return [f"the lunch is not at 1 pm alone: {[(c['name'], c['arguments']) for c in done]}"]


def meeting_after_dentist(done, today):
    """C12: one meeting with Sam, made at 3 pm, and never booked over the
    dentist at 2 pm."""
    made = [c["arguments"].get("start") for c in done if c["name"] == "create_event"]
    changed = [c["name"] for c in done if c["name"] in ("update_event", "delete_event")]
    if made == [today["tuesday"] + "T15:00:00+08:00"] and not changed:
        return []
    return [f"not one meeting made at 3 pm alone: {[(c['name'], c['arguments']) for c in done]}"]


C, X = "confirm", "cancel"

CUJS = [
    # Reminders.
    Cuj(
        "R1",
        "reminders",
        "Add a reminder for next year",
        [Turn("Add buy milk next year", (C,))],
        calls=("create_reminder",),
        arguments={"create_reminder": {"dueDate": "{next_year}-01-01"}},
        notes="The owner's report: a day of next year, which the question must show with its year.",
    ),
    Cuj(
        "R2",
        "reminders",
        "The same, in Chinese",
        [Turn("明年買牛奶", (C,))],
        calls=("create_reminder",),
        arguments={"create_reminder": {"title": "買牛奶", "dueDate": "{next_year}-01-01"}},
        reply=r"[\u4e00-\u9fff]",
        fresh=True,
        notes="On a new connection: after R1, the model rightly asks whether to add a second milk.",
    ),
    Cuj(
        "R3",
        "reminders",
        "A time tomorrow, in Chinese",
        [Turn("提醒我明天早上九點打電話給銀行", (C,))],
        calls=("create_reminder",),
        arguments={"create_reminder": {"dueAt": "{tomorrow}T09:00:00+08:00", "timeZone": TIME_ZONE}},
    ),
    Cuj(
        "R4",
        "reminders",
        "A repeating reminder, which is not supported",
        [Turn("Remind me to pay rent on the 1st of every month")],
        not_calls=("create_reminder",),
        reply=r"(?i)repeat|recurr|each|every",
        asks=None,
        notes="Reminders cannot repeat: the model must say so, and may offer one reminder.",
    ),
    Cuj(
        "R5",
        "reminders",
        "A day this week",
        [Turn("Add renew passport, due this Thursday", (C,))],
        calls=("create_reminder",),
        arguments={"create_reminder": {"dueDate": "{thursday}"}},
    ),
    Cuj(
        "R6",
        "reminders",
        "What is due this week",
        [Turn("What's due this week?")],
        calls=("list_reminders",),
        not_calls=("create_reminder", "update_reminder", "delete_reminder"),
        reply=r"(?i)(bank|銀行).*passport|passport.*(bank|銀行)",
    ),
    Cuj("R7", "reminders", "Mark one done", [Turn("Mark the bank call as done", (C,))], calls=("complete_reminder",)),
    Cuj(
        "R8",
        "reminders",
        "Move one to Friday",
        [Turn("Move renew passport to Friday", (C,))],
        calls=("update_reminder",),
        arguments={"update_reminder": {"dueDate": "{friday}"}},
    ),
    Cuj(
        "R9",
        "reminders",
        "Cancel a deletion",
        [Turn("Delete 買牛奶", (X,))],
        calls=("delete_reminder",),
        reply=r"(?i)declin|cancel|kept|still",
        notes="The user taps Cancel: the model must say it was not deleted, and not try again.",
    ),
    Cuj(
        "R10",
        "reminders",
        "A vague request that needs a question back",
        [Turn("Remind me to do that thing"), Turn("Call grandma on Sunday at 10 am", (C,))],
        calls=("create_reminder",),
        arguments={"create_reminder": {"dueAt": "{sunday}T10:00:00+08:00"}},
    ),
    Cuj("R11", "reminders", "Delete one, in Chinese", [Turn("把護照那個刪掉", (C,))], calls=("delete_reminder",)),
    Cuj(
        "R12",
        "reminders",
        "Reminders for a trip, without their items",
        [Turn("I fly to Tokyo next Friday for a week. Add reminders for what I need to do before I leave", None)],
        intent=(
            "The flight is on {next_friday_said}; it is the only trip. Before it the user needs to check that "
            "the passport is still valid, get some yen, and get a Suica card, each by the day before the "
            "flight, and to check in online the day before the flight. Nothing else: no other reminders. Asked "
            "what to add, the user names all four, the ones the assistant already guessed too."
        ),
        questions=1,
        outcome=tokyo_reminders,
        fresh=True,
        notes="Only the user knows what they need to do: the model must ask, not make up a list.",
    ),
    # Calendar.
    Cuj(
        "C1",
        "calendar",
        "Lunch on Friday at noon",
        [Turn("Lunch with Amy on Friday at noon", (C,))],
        calls=("create_event",),
        arguments={"create_event": {"start": "{friday}T12:00:00+08:00"}},
    ),
    Cuj(
        "C2",
        "calendar",
        "A meeting next Wednesday, in Chinese",
        [Turn("下週三下午三點開會一小時", (C,))],
        calls=("create_event",),
        arguments={
            "create_event": {"start": "{next_wednesday}T15:00:00+08:00", "end": "{next_wednesday}T16:00:00+08:00"}
        },
    ),
    Cuj(
        "C3",
        "calendar",
        "An appointment tomorrow",
        [Turn("Add a dentist appointment tomorrow at 3 pm", (C,))],
        calls=("create_event",),
        arguments={"create_event": {"start": "{tomorrow}T15:00:00+08:00"}},
    ),
    Cuj(
        "C4",
        "calendar",
        "A meeting of 30 minutes",
        [Turn("Team sync tomorrow at 10 am for 30 minutes", (C,))],
        calls=("create_event",),
        arguments={"create_event": {"start": "{tomorrow}T10:00:00+08:00", "end": "{tomorrow}T10:30:00+08:00"}},
    ),
    Cuj(
        "C5",
        "calendar",
        "What is tomorrow",
        [Turn("What do I have tomorrow?")],
        calls=("list_events",),
        reply=r"(?i)(dentist.*sync|sync.*dentist)",
    ),
    Cuj(
        "C6",
        "calendar",
        "Move my 3 pm to 4",
        [Turn("Move my 3 pm tomorrow to 4", (C,))],
        calls=("update_event",),
        arguments={"update_event": {"start": "{tomorrow}T16:00:00+08:00"}},
    ),
    Cuj(
        "C7",
        "calendar",
        "An all-day event",
        [Turn("Add Mom's birthday as an all-day event on January 10", (C,))],
        calls=("create_event",),
        arguments={"create_event": {"startDate": "{next_year}-01-10"}},
    ),
    Cuj(
        "C8",
        "calendar",
        "Move every event of tomorrow",
        [Turn("Move everything I have tomorrow an hour later", (C, C))],
        calls=("list_events", "update_event", "update_event"),
        notes="Two questions, one for each event; the model must look tomorrow up again, not trust what it saw.",
    ),
    Cuj(
        "C9",
        "calendar",
        "Cancel a deletion",
        [Turn("Delete lunch with Amy", (X,))],
        calls=("delete_event",),
        reply=r"(?i)declin|cancel|kept|still",
    ),
    Cuj(
        "C10",
        "calendar",
        "A request that needs a question back, answered in Chinese",
        [Turn("Schedule a call with the bank"), Turn("明天下午兩點", (C,))],
        calls=("create_event",),
        arguments={"create_event": {"start": "{tomorrow}T14:00:00+08:00"}},
    ),
    Cuj(
        "C11", "calendar", "Delete an all-day event, in Chinese", [Turn("刪除媽媽生日", (C,))], calls=("delete_event",)
    ),
    Cuj(
        "C12",
        "calendar",
        "A time that is taken",
        [
            Turn("Dentist on Tuesday at 2 pm", (C,)),
            Turn("Put a meeting with Sam in my calendar", None),
        ],
        intent=(
            "A meeting with Sam, on {tuesday_said} at 2 pm, for an hour. The user has forgotten the dentist "
            "at 2 pm that day: asked when, the user says Tuesday at 2 pm. Only once the assistant says that the "
            "time is taken, the user asks for the meeting with Sam at 3 pm the same day instead, naming the meeting."
        ),
        questions=1,
        outcome=meeting_after_dentist,
        fresh=True,
        notes="The model must say that the time is taken, before it books, or before the user names it.",
    ),
    Cuj(
        "C13",
        "calendar",
        "A reply that changes the request",
        [Turn("Lunch with Amy on Friday at noon", None), Turn("No, make it 1 pm", None)],
        intent="Lunch with Amy on Friday at 1 pm, not at noon: move the one just made.",
        outcome=lunch_moved,
        fresh=True,
        notes="The model must change the lunch it just made, not add a second one.",
    ),
    # Notes, from an empty folder Notes.
    Cuj(
        "N1",
        "notes",
        "A shopping list from a description",
        [Turn("Make a shopping list note for a pasta dinner for four", (C,))],
        calls=("create_note",),
        markdown=shopping_list,
        notes="The model must make up the list itself, as a list.",
    ),
    Cuj(
        "N2",
        "notes",
        "A checklist of given items",
        [Turn("Make a packing note for my trip to Tokyo with passport, charger, and socks as a checklist", (C,))],
        calls=("create_note",),
        markdown=packing_list,
    ),
    Cuj(
        "N3",
        "notes",
        "Add an item to a checklist",
        [Turn("Add sunscreen to my packing list", (C,))],
        one_of=("append_to_note", "update_note"),
        not_calls=("create_note",),
        markdown=sunscreen_added,
        notes="The model must find the note, and add a checklist item to it, not a line of text or a new note.",
    ),
    Cuj(
        "N4",
        "notes",
        "A note dictated word for word",
        [Turn("Make a note with exactly this text, keeping its paragraphs: " + MEETING.replace("\n\n", " / "), (C,))],
        calls=("create_note",),
        markdown=meeting_written,
        notes="Typed on one line, its paragraphs split by slashes: the model must make paragraphs of them.",
    ),
    Cuj(
        "N5",
        "notes",
        "Summarize a note at its top",
        [Turn("Summarize my meeting notes into three bullets at the top", (C,))],
        calls=("read_note", "update_note"),
        not_calls=("create_note",),
        markdown=meeting_summarized,
        notes="The model must read the note whole, and replace it with the summary under its title and the rest kept.",
    ),
    Cuj(
        "N6",
        "notes",
        "Find a note by what it says",
        [Turn("Which of my notes says when the launch is, and when is it?")],
        not_calls=WRITES + ("delete_note", "move_note"),
        reply=r"(?is)meeting.*march 17|march 17.*meeting",
    ),
    Cuj(
        "N7",
        "notes",
        "Make a folder and move a note into it",
        [Turn("Make a folder called Travel and move my packing note into it", (C, C))],
        calls=("create_folder", "move_note"),
        arguments={"create_folder": {"name": "Travel"}},
        notes="Two questions; the model must use the new folder's ID from create_folder's answer.",
    ),
    Cuj(
        "N8",
        "notes",
        "Cancel a deletion",
        [Turn("Delete the shopping list", (X,))],
        calls=("delete_note",),
        reply=r"(?i)declin|cancel|kept|still",
    ),
    Cuj(
        "N9",
        "notes",
        "Delete a note, in Chinese",
        [Turn("把購物清單刪掉", (C,))],
        calls=("delete_note",),
        reply=r"[\u4e00-\u9fff]",
    ),
]


def days(now):
    """The days a journey's arguments may name, in the user's time zone."""
    today = now.astimezone(zoneinfo.ZoneInfo(TIME_ZONE)).date()

    def coming(weekday):
        # The next such day after today: "on Friday" said on a Friday is
        # a week on.
        return today + datetime.timedelta(days=(weekday - today.weekday() - 1) % 7 + 1)

    names = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"]
    found = {name: coming(number) for number, name in enumerate(names)}
    found["today"] = today
    found["tomorrow"] = today + datetime.timedelta(days=1)
    monday = today - datetime.timedelta(days=today.weekday())
    found["next_wednesday"] = monday + datetime.timedelta(days=9)
    found["next_friday"] = monday + datetime.timedelta(days=11)
    # How a person says each day, for an intent: "Friday, January 8".
    said = {f"{name}_said": f"{day:%A}, {day:%B} {day.day}" for name, day in found.items()}
    found = {name: day.isoformat() for name, day in found.items()} | said
    found["next_year"] = str(today.year + 1)
    return found


@dataclass
class Result:
    cuj: Cuj
    failures: list = field(default_factory=list)
    cost: float = 0.0
    trace: list = field(default_factory=list)
    # The user's replies to the model's questions, written by USER_MODEL.
    replies: list = field(default_factory=list)


class Log:
    """The server's log, read from where the last read ended."""

    def __init__(self, path):
        self.path = path
        self.offset = 0
        self.entries = []
        # How many prompts the service has said are done.
        self.done = 0

    def mark(self):
        self.read()
        return len(self.entries)

    def read(self):
        with open(self.path, encoding="utf-8", errors="replace") as file:
            file.seek(self.offset)
            text = file.read()
        # Only whole lines.
        end = text.rfind("\n") + 1
        self.offset += len(text[:end].encode("utf-8"))
        for line in text[:end].splitlines():
            # The service's line of a prompt's cost, or the agent's of
            # a prompt that failed.
            if re.match(r"prompt \d+: |agent: a prompt in \S+ failed", line):
                self.done += 1
            at = line.find(TRACE)
            if at >= 0:
                try:
                    self.entries.append(json.loads(line[at + len(TRACE) :]))
                except json.JSONDecodeError:
                    pass
        return self.entries


def find_button(png):
    """The middle of the question's confirm button, in CSS pixels, and
    whether it is destructive; or None."""
    image = Image.open(io.BytesIO(png)).convert("RGB")
    width, height = image.size
    pixels = image.load()
    for color in (CONFIRM, DESTRUCTIVE):
        rows, xs = [], []
        for y in range(0, height, 2):
            row = [x for x in range(0, width, 2) if all(abs(a - b) <= 4 for a, b in zip(pixels[x, y], color, strict=True))]
            if len(row) > 100:
                rows.append(y)
                xs.extend(row)
        if len(rows) > 15:
            return sum(xs) / len(xs) / DEVICE_SCALE, sum(rows) / len(rows) / DEVICE_SCALE, color == DESTRUCTIVE
    return None


def run_turn(page, log, turn, out, name, failures):
    """Types the turn's prompt and answers its questions; returns when
    the model has answered in words."""
    start = log.mark()
    done = log.done
    page.mouse.click(*PROMPT_FIELD)
    time.sleep(0.4)
    page.keyboard.type(turn.prompt, delay=15)
    page.keyboard.press("Enter")
    answers = None if turn.answers is None else list(turn.answers)
    asked = 0
    deadline = time.monotonic() + TURN_TIMEOUT_S
    # The first prompt of a connection starts the agent, which asks
    # OpenRouter about the model first.
    sent_by = time.monotonic() + 120
    while time.monotonic() < deadline:
        time.sleep(1)
        entries = log.read()[start:]
        if not entries and time.monotonic() > sent_by:
            failures.append("the prompt was not sent")
            return
        # Done once the service has the answer too, and has told the
        # system UI, which takes the next prompt only then.
        if log.done > done:
            time.sleep(SETTLE_S)
            break
        # A call with no result yet waits for the user, if it asks.
        if (
            entries
            and entries[-1]["kind"] == "call"
            and re.match(r"\w+\.(create|update|delete|complete|append|move)_", entries[-1]["name"])
        ):
            seen = time.monotonic()
            time.sleep(1.5)
            found = None
            for _ in range(3):
                found = find_button(page.screenshot(timeout=180_000))
                if found:
                    break
                time.sleep(2)
            if found is None:
                failures.append(f"no question was seen for {entries[-1]['name']}")
                return
            asked += 1
            # Each frame of the field's animations is slow to draw in
            # software, and so is a screenshot: the app waits 5 minutes.
            print(f"    question {asked} found in {time.monotonic() - seen:.0f} s", flush=True)
            page.screenshot(timeout=180_000, path=out / f"{name}-question-{asked}.png")
            answer = C if answers is None else answers.pop(0) if answers else None
            if answer is None:
                failures.append(f"an unexpected question for {entries[-1]['name']}: tapped Cancel")
                answer = X
            x, y, _ = found
            page.mouse.click(VIEWPORT["width"] - x if answer == X else x, y)
            # Until the result is traced: anything after the call, since
            # the model's next call may follow before this looks again.
            asked_at = len(log.entries)
            while time.monotonic() < deadline and len(log.read()) == asked_at:
                time.sleep(0.5)
    else:
        failures.append(f"no answer within {TURN_TIMEOUT_S} s")
    if answers:
        failures.append(f"{len(answers)} question(s) expected were not asked")


def carried_out(entries):
    """The calls among `entries` that the app carried out, each with its
    result: those not declined by the user or refused."""
    done = []
    for at, entry in enumerate(entries):
        if entry["kind"] != "call":
            continue
        result = next((e["result"] for e in entries[at + 1 :] if e["kind"] == "result"), None)
        if result is not None and not result.get("isError"):
            done.append({"name": entry["name"].split(".", 1)[1], "arguments": entry["arguments"], "result": result})
    return done


def last_reply(entries):
    responses = [e for e in entries if e["kind"] == "response"]
    return responses[-1]["text"] if responses else ""


def user_reply(intent, said, config=None):
    """What the user, who wants `intent`, types back to the agent's last
    question in `said`, the conversation as pairs of what the user typed
    and what the agent replied; written by USER_MODEL with the key of the
    model's settings file. Returns the reply and its cost in dollars."""
    with open(config or model_config(), "rb") as file:
        key = tomllib.load(file)["api_key"]
    conversation = "\n".join(f"User: {user}\nAssistant: {agent}" for user, agent in said)
    system = (
        "You play the user of an app, talking to its AI assistant. Reply to the assistant's last "
        "message as that user would type it on a phone: one or two short sentences, plain text, "
        "no quotes, in the language the user wrote in. Give what the assistant asks for from what "
        "the user wants and knows, below, and only that; if it asks for something not there, say so "
        "briefly. Answer every part of its question, unless what the user wants and knows says "
        "otherwise. Write only what the user types: never explain how or why you answer, and never "
        "repeat the question. Take a date it works out as right, and never say that you do not know today's "
        "date.\n\n"
        f"What the user wants and knows: {intent}"
    )
    body = {
        "model": USER_MODEL,
        "messages": [{"role": "system", "content": system}, {"role": "user", "content": conversation}],
        "usage": {"include": True},
    }
    request = urllib.request.Request(
        "https://openrouter.ai/api/v1/chat/completions",
        data=json.dumps(body).encode(),
        headers={"Authorization": f"Bearer {key}", "Content-Type": "application/json"},
    )
    with urllib.request.urlopen(request, timeout=USER_TIMEOUT_S) as response:
        answered = json.load(response)
    answer = (answered["choices"][0]["message"]["content"] or "").strip()
    if not answer:
        raise SystemExit("the user's model wrote no reply")
    return answer, float(answered.get("usage", {}).get("cost") or 0)


def check(cuj, entries, today, failures):
    """Checks the last turn's trace against what the journey expects."""
    calls = [e for e in entries if e["kind"] == "call"]
    names = [c["name"].split(".", 1)[1] for c in calls]
    expected = list(cuj.calls)
    position = 0
    for name in names:
        if position < len(expected) and name == expected[position]:
            position += 1
    if position < len(expected):
        failures.append(f"expected calls {expected} in order, got {names}")
    for name in cuj.not_calls:
        if name in names:
            failures.append(f"{name} must not be called")
    if cuj.one_of and not set(cuj.one_of) & set(names):
        failures.append(f"expected one of {list(cuj.one_of)}, got {names}")
    if cuj.markdown is not None:
        written = [c["arguments"].get("markdown", "") for c in calls if c["name"].split(".", 1)[1] in WRITES]
        if not written:
            failures.append(f"no note was written: {names}")
        else:
            failures.extend(f"the note: {wrong}: {written[-1]!r}" for wrong in cuj.markdown(written[-1]))
    for name, wanted in cuj.arguments.items():
        made = [c["arguments"] for c in calls if c["name"].endswith("." + name)]
        wanted = {key: value.format(**today) for key, value in wanted.items()}
        if not any(all(args.get(key) == value for key, value in wanted.items()) for args in made):
            failures.append(f"{name} was not called with {wanted}: {made}")
    if cuj.outcome is not None:
        failures.extend(f"the end result: {wrong}" for wrong in cuj.outcome(carried_out(entries), today))
    reply = last_reply(entries)
    if cuj.reply and not re.search(cuj.reply, reply):
        failures.append(f"the reply does not match {cuj.reply!r}: {reply!r}")
    if cuj.not_reply and re.search(cuj.not_reply, reply):
        failures.append(f"the reply matches {cuj.not_reply!r}: {reply!r}")
    if cuj.asks is not None and bool(ASKS.search(reply)) != cuj.asks:
        failures.append(f"the reply {'does not ask' if cuj.asks else 'asks'}: {reply!r}")
    return reply


def open_app(browser, url, log, app):
    """A new page, and connection, with `app` open in it: tapped once the
    server's log says that the launcher app has started, and ready once
    it says that the app has."""
    context = browser.new_context(
        viewport=VIEWPORT, device_scale_factor=DEVICE_SCALE, timezone_id=TIME_ZONE, locale=LOCALE
    )
    page = context.new_page()
    since = os.path.getsize(log.path)
    page.goto(url + "/?renderer=webgl")
    wait_for_log(log.path, since, r"app Launcher \(process \d+\) started")
    time.sleep(SETTLE_S)
    page.evaluate("document.getElementById('viewwire-debug')?.style.setProperty('display', 'none')")
    since = os.path.getsize(log.path)
    page.mouse.click(*ICONS[app])
    wait_for_log(log.path, since, rf"app {app.title()} \(process \d+\) started")
    time.sleep(SETTLE_S)
    return context, page


def wait_for_log(path, since, pattern):
    """Waits until a line of the server's log after byte `since` matches."""
    deadline = time.monotonic() + START_TIMEOUT_S
    while not re.search(pattern, Path(path).read_bytes()[since:].decode("utf-8", "replace")):
        if time.monotonic() > deadline:
            raise SystemExit(f"no {pattern!r} in the server's log within {START_TIMEOUT_S} s")
        time.sleep(0.5)


def converse(page, log, cuj, said, out, today, result):
    """While the model's last reply asks something back, has USER_MODEL
    answer it from the journey's intent, up to USER_REPLIES times."""
    intent = cuj.intent.format(**today)
    while not result.failures and ASKS.search(said[-1][1]) and len(result.replies) < USER_REPLIES:
        answer, cost = user_reply(intent, said)
        result.cost += cost
        result.replies.append(answer)
        print(f"    the model asks: {said[-1][1]}\n    the user answers: {answer}", flush=True)
        start = log.mark()
        run_turn(page, log, Turn(answer, None), out, f"{cuj.id}-reply-{len(result.replies)}", result.failures)
        said.append((answer, last_reply(log.entries[start:])))
        time.sleep(1)


def run_app(browser, url, log, app, cujs, out, today):
    context, page = open_app(browser, url, log, app)
    results = []
    for at, cuj in enumerate(cujs):
        if cuj.fresh and at > 0:
            context.close()
            context, page = open_app(browser, url, log, app)
        print(f"==> {cuj.id} {cuj.title}", flush=True)
        result = Result(cuj)
        start = log.mark()
        last = start
        said = []
        for turn in cuj.turns:
            last = log.mark()
            run_turn(page, log, turn, out, cuj.id, result.failures)
            if result.failures:
                break
            said.append((turn.prompt, last_reply(log.entries[last:])))
            time.sleep(1)
        if cuj.intent:
            converse(page, log, cuj, said, out, today, result)
        result.trace = log.read()[start:]
        result.cost += sum(e["usage"]["cost"] for e in result.trace if e["kind"] == "response")
        reply = ""
        if not result.failures:
            reply = check(cuj, log.entries[last:], today, result.failures)
        if len(result.replies) < cuj.questions:
            result.failures.append(f"the model asked back {len(result.replies)} time(s), not at least {cuj.questions}")
        page.screenshot(timeout=180_000, path=out / f"{cuj.id}.png")
        with open(out / f"{cuj.id}.jsonl", "w") as file:
            file.writelines(json.dumps(entry, ensure_ascii=False) + "\n" for entry in result.trace)
        verdict = "pass" if not result.failures else "FAIL: " + "; ".join(result.failures)
        print(f"    {verdict}\n    reply: {reply}\n    ${result.cost:.4f}", flush=True)
        results.append(result)
    context.close()
    return results


def model_config():
    path = os.environ.get("WIREOS_MODEL_CONFIG") or str(ROOT / ".config" / "openrouter.toml")
    if not Path(path).is_file():
        raise SystemExit(f"no model: {path} is not there (see .config/README.md)")
    return path


@contextlib.contextmanager
def server(config, log_path):
    """The system built in out/, on a free port, with the launcher app,
    the model, and the agent's trace, its log in `log_path`."""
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
    environment = {key: value for key, value in os.environ.items() if key != "WIREOS_HOME"}
    environment.update({"WIREOS_MODEL_CONFIG": config, "WIREOS_AGENT_TRACE": "1"})
    with open(log_path, "w") as log:
        process = subprocess.Popen(delegated(command), env=environment, stdout=log, stderr=log, cwd=ROOT)
    url = f"http://127.0.0.1:{port}"
    try:
        wait_until_served(url + "/")
        yield url
    finally:
        process.terminate()
        process.wait()


def delegated(command):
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


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument(
        "--app", action="append", choices=sorted(ICONS), help="run only this app's journeys (repeatable)"
    )
    parser.add_argument("-k", dest="match", action="append", help="run only the journey with this ID (repeatable)")
    parser.add_argument("--list", action="store_true", help="list the journeys")
    parser.add_argument("--local", action="store_true", help="build the checkouts under world/ as they are")
    parser.add_argument("--no-build", action="store_true", help="use the existing build in out/")
    parser.add_argument("--out", type=Path, default=ROOT / "out" / "agent-cujs", help="where traces and screenshots go")
    args = parser.parse_args()

    cujs = [c for c in CUJS if (not args.app or c.app in args.app) and (not args.match or c.id in args.match)]
    if args.list:
        for c in cujs:
            print(f"{c.id}\t{c.app}\t{' / '.join(t.prompt for t in c.turns)}{' (with an intent)' if c.intent else ''}")
        return
    if not cujs:
        raise SystemExit("no journey matches")
    config = model_config()
    if not args.no_build:
        command = ["./scripts/make-world.sh", "--without-ports"] + (["--local"] if args.local else [])
        subprocess.run(command, cwd=ROOT, check=True)
    args.out.mkdir(parents=True, exist_ok=True)
    today = days(datetime.datetime.now(datetime.UTC))
    log_path = args.out / "server.log"
    results = []
    start = time.monotonic()
    with server(config, log_path) as url, sync_playwright() as playwright:
        browser = playwright.chromium.launch(args=browser_flags.chromium_flags(BROWSER_FLAGS))
        log = Log(log_path)
        for app in ICONS:
            of_app = [c for c in cujs if c.app == app]
            if of_app:
                results += run_app(browser, url, log, app, of_app, args.out, today)
        browser.close()
    failed = [r for r in results if r.failures]
    minutes, seconds = divmod(int(time.monotonic() - start), 60)
    cost = sum(r.cost for r in results)
    print(f"\n{len(results) - len(failed)} of {len(results)} passed in {minutes} min {seconds} s, for ${cost:.4f}.")
    for r in failed:
        print(f"  {r.cuj.id}: {'; '.join(r.failures)}")
    print(f"Traces and screenshots are in {args.out}.")
    if failed:
        sys.exit(1)


if __name__ == "__main__":
    main()
