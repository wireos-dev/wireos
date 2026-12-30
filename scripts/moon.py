#!/usr/bin/env python3
"""The Moon's phases, to judge an AI-generated app that shows them.

The phase angle is Meeus's low-precision one (Astronomical Algorithms,
2nd ed., chapter 48), good to about a percent of the illuminated
fraction, and the instants of the principal phases are found from it,
good to about an hour, which is more than an app that shows a phase a
day needs. Run it to check it against two eclipses, whose instants are
known to the minute:

    python3 scripts/moon.py
"""

import math
import re
from datetime import datetime, timedelta, timezone

# The names an app may give the eight phases, and the emoji it may draw
# them with, in order from the new moon.
PHASES = [
    "New Moon",
    "Waxing Crescent",
    "First Quarter",
    "Waxing Gibbous",
    "Full Moon",
    "Waning Gibbous",
    "Last Quarter",
    "Waning Crescent",
]
EMOJI = "\U0001f311\U0001f312\U0001f313\U0001f314\U0001f315\U0001f316\U0001f317\U0001f318"
PRINCIPAL = {0: "New Moon", 90: "First Quarter", 180: "Full Moon", 270: "Last Quarter"}
# How near a principal phase's instant a time is said to be that phase.
PRINCIPAL_HOURS = 18


def _julian_day(when):
    return when.timestamp() / 86400 + 2440587.5


def elongation(when):
    """The Moon's elongation from the Sun, in degrees from 0 to 360,
    growing from the new moon: 180 less the phase angle."""
    t = (_julian_day(when) - 2451545) / 36525
    d = 297.8501921 + 445267.1114034 * t - 0.0018819 * t**2 + t**3 / 545868 - t**4 / 113065000
    m = 357.5291092 + 35999.0502909 * t - 0.0001536 * t**2 + t**3 / 24490000
    mp = 134.9633964 + 477198.8675055 * t + 0.0087414 * t**2 + t**3 / 69699 - t**4 / 14712000
    s = lambda degrees: math.sin(math.radians(degrees))  # noqa: E731
    i = (
        180
        - d
        - 6.289 * s(mp)
        + 2.100 * s(m)
        - 1.274 * s(2 * d - mp)
        - 0.658 * s(2 * d)
        - 0.214 * s(2 * mp)
        - 0.110 * s(d)
    )
    return (180 - i) % 360


def illuminated(when):
    """The illuminated fraction of the Moon's disk, from 0 to 1."""
    return (1 - math.cos(math.radians(elongation(when)))) / 2


def principal_phases(start, end):
    """The principal phases from `start` to `end`: (instant, name)."""
    found = []
    step = timedelta(hours=1)
    before, t = elongation(start), start
    while t < end:
        after = elongation(t + step)
        for angle, name in PRINCIPAL.items():
            # The elongation grows about half a degree an hour, and
            # wraps from 360 to 0 at the new moon.
            if (before - angle) % 360 > 300 and (after - angle) % 360 < 60:
                lo, hi = t, t + step
                for _ in range(20):
                    mid = lo + (hi - lo) / 2
                    if (elongation(mid) - angle) % 360 > 180:
                        lo = mid
                    else:
                        hi = mid
                found.append((lo, name))
        before, t = after, t + step
    return found


def phase_name(when, principals):
    """What the phase at `when` is called: a principal phase within
    PRINCIPAL_HOURS of its instant, else the crescent or gibbous."""
    for instant, name in principals:
        if abs(instant - when) <= timedelta(hours=PRINCIPAL_HOURS):
            return name
    return octant_name(when)


def octant_name(when):
    """The crescent or gibbous that `when` is in, never a principal
    phase."""
    e = elongation(when)
    waxing = e < 180
    crescent = e < 90 or e > 270
    return ("Waxing " if waxing else "Waning ") + ("Crescent" if crescent else "Gibbous")


def days(first_day, count, zone):
    """For each of `count` days from `first_day` (a date) in `zone`: its
    date, the names a correct app may give it, its illuminated percent at
    noon, and the lowest and highest percent of the day."""
    start = datetime(first_day.year, first_day.month, first_day.day, tzinfo=zone)
    principals = principal_phases(start - timedelta(days=2), start + timedelta(days=count + 2))
    result = []
    for number in range(count):
        midnight = start + timedelta(days=number)
        times = [midnight + timedelta(hours=h) for h in range(0, 25, 3)]
        noon = midnight + timedelta(hours=12)
        names = {phase_name(t, principals) for t in times} | {octant_name(noon)}
        percents = [100 * illuminated(t) for t in times]
        result.append(
            {
                "date": midnight.date(),
                "names": names,
                "name": phase_name(noon, principals),
                "percent": 100 * illuminated(noon),
                "low": min(percents),
                "high": max(percents),
            }
        )
    return result


NAME = re.compile(
    r"\b(new moon|full moon|first quarter|(?:last|third) quarter|(?:waxing|waning) (?:crescent|gibbous))\b",
    re.I,
)
PERCENT = re.compile(r"(?<![\d.])(\d{1,3}(?:\.\d+)?)\s?%")


def said(texts):
    """The phases and percents in an app's texts, in their order: each
    phase as a name of PHASES, from words or an emoji."""
    names, percents = [], []
    for text in texts:
        for match in re.finditer(NAME.pattern + "|[" + EMOJI + "]", text, re.I):
            word = match.group(0)
            if word in EMOJI:
                names.append(PHASES[EMOJI.index(word)])
            else:
                word = word.title().replace("Third", "Last")
                names.append(word)
        percents += [float(p) for p in PERCENT.findall(text)]
    return names, percents


def judge(texts, truth, tolerance=4):
    """How many of the days in `truth` the texts got right, by name and
    by percent, in the best window of consecutive values; and a line for
    each day. An app may say today's phase first and then the week's, so
    every window is tried."""
    names, percents = said(texts)

    def best(values, right):
        scores = []
        for at in range(max(len(values) - len(truth) + 1, 1)):
            window = values[at : at + len(truth)]
            marks = [right(v, day) for v, day in zip(window, truth)]
            scores.append((sum(marks), at, window, marks))
        return max(scores, key=lambda s: (s[0], -s[1])) if values else (0, 0, [], [])

    by_name = best(names, lambda v, day: v in day["names"])
    by_percent = best(percents, lambda v, day: day["low"] - tolerance <= v <= day["high"] + tolerance)
    lines = []
    for number, day in enumerate(truth):
        name = by_name[2][number] if number < len(by_name[2]) else "-"
        percent = by_percent[2][number] if number < len(by_percent[2]) else None
        lines.append(
            f"{day['date']}: true {day['name']} {day['percent']:.0f}% ({day['low']:.0f}-{day['high']:.0f}); "
            f"app {name}{'' if number >= len(by_name[3]) or by_name[3][number] else ' (wrong)'}, "
            f"{'-' if percent is None else f'{percent:g}%'}"
            f"{'' if number >= len(by_percent[3]) or by_percent[3][number] else ' (wrong)'}"
        )
    return {
        "names": by_name[0],
        "percents": by_percent[0],
        "said_names": len(names),
        "said_percents": len(percents),
        "lines": lines,
    }


def _check():
    """The instants of two eclipses, to the hour."""
    utc = timezone.utc
    known = [
        (datetime(2024, 4, 8, 18, 21, tzinfo=utc), "New Moon"),
        (datetime(2025, 3, 14, 6, 55, tzinfo=utc), "Full Moon"),
    ]
    for instant, name in known:
        found = [
            (t, n) for t, n in principal_phases(instant - timedelta(days=1), instant + timedelta(days=1)) if n == name
        ]
        assert len(found) == 1, (instant, found)
        assert abs(found[0][0] - instant) < timedelta(hours=1), (instant, found)
    assert illuminated(datetime(2025, 3, 14, 6, 55, tzinfo=utc)) > 0.99
    assert illuminated(datetime(2024, 4, 8, 18, 21, tzinfo=utc)) < 0.01
    # A week after the full moon, the Moon is about half lit and waning.
    week = datetime(2025, 3, 22, 11, 0, tzinfo=utc)
    assert octant_name(week) in ("Waning Gibbous", "Waning Crescent")
    truth = [
        {"date": None, "names": {"Full Moon"}, "name": "Full Moon", "percent": 99, "low": 98, "high": 100},
        {"date": None, "names": {"Waning Gibbous"}, "name": "Waning Gibbous", "percent": 96, "low": 95, "high": 97},
    ]
    verdict = judge(["Today", "\U0001f315 99%", "Waning gibbous", "96.4%"], truth)
    assert (verdict["names"], verdict["percents"]) == (2, 2), verdict
    print("moon.py: ok")


if __name__ == "__main__":
    _check()
