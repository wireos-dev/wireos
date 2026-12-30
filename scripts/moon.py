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

import contextlib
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


MONTHS = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"]
DATE = re.compile(r"\b(today|tomorrow|(?:" + "|".join(MONTHS) + r")[a-z]*\.? (\d{1,2}))\b", re.I)
TOKEN = re.compile(DATE.pattern + "|" + NAME.pattern + "|" + PERCENT.pattern + "|[" + EMOJI + "]", re.I)


def _date_of(match, today):
    """The date a match of DATE names, in the year nearest `today`."""
    word = match.lower()
    if word == "today":
        return today
    if word == "tomorrow":
        return today + timedelta(days=1)
    month = MONTHS.index(word[:3]) + 1
    day = int(re.search(r"\d+", word).group(0))
    candidates = []
    for year in (today.year - 1, today.year, today.year + 1):
        with contextlib.suppress(ValueError):
            candidates.append(datetime(year, month, day).date())
    return min(candidates, key=lambda date: abs(date - today)) if candidates else None


def per_day(texts, today):
    """What the texts say of each date they name: the first phase and the
    first percent after each mention of it, before the next date. A date
    named again, such as today's in a header and in the list, keeps what
    its last mention with something after it says."""
    said = {}
    date, current = None, {}
    for text in texts:
        for match in TOKEN.finditer(text):
            word = match.group(0)
            if DATE.fullmatch(word):
                if date is not None and current:
                    said[date] = current
                date, current = _date_of(word, today), {}
            elif date is None:
                continue
            elif PERCENT.fullmatch(word):
                current.setdefault("percent", float(PERCENT.fullmatch(word).group(1)))
            elif word in EMOJI:
                current.setdefault("name", PHASES[EMOJI.index(word)])
            else:
                current.setdefault("name", word.title().replace("Third", "Last"))
    if date is not None and current:
        said[date] = current
    return said


def judge(texts, today, zones, count=7, tolerance=3):
    """How many of the `count` days from `today` the texts got right, by
    the dates they name: a day's phase is right if it is one of the names
    a correct app may give it in any of `zones`, and its percent if it is
    within `tolerance` of the day's in any of them. An app may compute a
    day's phase at any hour of it, in its own time zone."""
    said = per_day(texts, today)
    truths = [{day["date"]: day for day in days(today, count, zone)} for zone in zones]
    names = percents = said_percents = said_names = 0
    lines = []
    for number in range(count):
        date = today + timedelta(days=number)
        of_day = [truth[date] for truth in truths]
        app = said.get(date, {})
        name, percent = app.get("name"), app.get("percent")
        name_right = name is not None and any(name in day["names"] for day in of_day)
        percent_right = percent is not None and any(
            day["low"] - tolerance <= percent <= day["high"] + tolerance for day in of_day
        )
        names += name_right
        percents += percent_right
        said_names += name is not None
        said_percents += percent is not None
        low = min(day["low"] for day in of_day)
        high = max(day["high"] for day in of_day)
        true_names = " or ".join(sorted(set().union(*(day["names"] for day in of_day))))
        lines.append(
            f"{date}: true {true_names}, {low:.0f}-{high:.0f}%; app {name or '-'}"
            f"{'' if name is None or name_right else ' (wrong)'}, "
            f"{'-' if percent is None else f'{percent:g}%'}"
            f"{'' if percent is None or percent_right else ' (wrong)'}"
        )
    return {
        "names": names,
        "percents": percents,
        "said_names": said_names,
        "said_percents": said_percents,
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
    texts = [
        "Full Moon",
        "99% lit",
        "Today \U0001f315 99%",
        "Mar 15 \u00b7 Waning gibbous",
        "96.4%",
        "Mar 16",
        "Waning Crescent",
        "50%",
    ]
    verdict = judge(texts, datetime(2025, 3, 14).date(), [utc], count=3)
    assert (verdict["names"], verdict["percents"]) == (2, 2), verdict
    assert verdict["said_names"] == 3 and "(wrong)" in verdict["lines"][2], verdict
    print("moon.py: ok")


if __name__ == "__main__":
    _check()
