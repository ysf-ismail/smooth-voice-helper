"""The planner Pulse, for the bar: reads what it knows about today and the week, and ticks or changes what the bar was asked to.

The bar hands this file to Python, gives it one line and reads one (see crates/platform/src/pulse.rs).

    in    {"op": "read"}      or {"op": "write", "changes": [...]}
    out   {"ok": true, ...}   or {"ok": false, "why": "off"}

Only a Pulse that runs on this laptop is asked, at http://localhost:4870, and nothing else: there is no other address in here.
Where none runs the word is "off", and where it runs but has no door for the bar yet it is "old".

A day lasts until 6 in the morning, as in Pulse. The prayers have the date of the calendar. They have times only where Pulse
says the place and the way to count them; without these no time is made up.

No health, supplements, notes, goals or money leave this file, and no error says more than a word of ours.
"""
import datetime as dt
import json
import socket
import sys
import urllib.error
import urllib.request
from math import acos, asin, atan2, cos, degrees, floor, radians, sin, tan

PORT = 4870
MOST = 1_000_000
PRAYERS = ("fajr", "dhuhr", "asr", "maghrib", "isha")
# How far below the horizon the sun is at Fajr and at Isha, in degrees, by the name of the method in Pulse.
METHODS = {"mwl": (18, 17), "egypt": (19.5, 17.5), "isna": (15, 15), "karachi": (18, 18)}
DAY_STARTS = 6


class No(Exception):
    """One word of ours, and nothing of what went wrong."""


class Stays(urllib.request.HTTPRedirectHandler):
    """Nothing is followed: what is asked here stays on this laptop."""

    def redirect_request(self, *a):
        return None


def call(port, body, headers, wait):
    data = None if body is None else json.dumps(body).encode()
    req = urllib.request.Request("http://127.0.0.1:%d/api/bar" % port, data=data, headers=dict({"Content-Type": "application/json", "User-Agent": "Smooth"}, **headers))
    # Never by way of a proxy.
    with urllib.request.build_opener(Stays, urllib.request.ProxyHandler({})).open(req, timeout=wait) as r:
        got = r.read(MOST + 1)
    if len(got) > MOST:
        raise No("bad")
    return json.loads(got)


def there(port):
    """Windows takes two seconds to say that nobody is there, so that is asked first, and shortly."""
    try:
        socket.create_connection(("127.0.0.1", port), 0.3).close()
    except OSError:
        raise No("off")


def day_of(now):
    """What Pulse calls today."""
    return (now - dt.timedelta(hours=DAY_STARTS)).date()


def _sun(jd):
    d = jd - 2451545.0
    g, q = radians((357.529 + .98560028 * d) % 360), (280.459 + .98564736 * d) % 360
    lon = radians((q + 1.915 * sin(g) + .020 * sin(2 * g)) % 360)
    e = radians(23.439 - .00000036 * d)
    ra = (degrees(atan2(cos(e) * sin(lon), cos(lon))) / 15) % 24
    return asin(sin(e) * sin(lon)), (q / 15 - ra + 12) % 24 - 12


def prayer_times(day, lat, lon, tz=None, method="mwl"):
    """The same sum as Pulse's reminders.py, so that both show the same times."""
    if tz is None:
        tz = dt.datetime(day.year, day.month, day.day, 12).astimezone().utcoffset().total_seconds() / 3600
    jd = day.toordinal() + 1721424.5 - lon / 360
    la = radians(max(-89.9, min(89.9, lat)))
    fajr, isha = METHODS.get(method, METHODS["mwl"])

    def noon(t):
        return 12 - _sun(jd + t / 24)[1]

    def at(alt, t, sign):
        dec = _sun(jd + t / 24)[0]
        x = (sin(radians(alt)) - sin(la) * sin(dec)) / (cos(la) * cos(dec))
        return noon(t) + sign * degrees(acos(x)) / 15 if -1 <= x <= 1 else None

    dec = _sun(jd + 13 / 24)[0]
    asr = degrees(atan2(1, 1 + tan(abs(la - dec))))
    raw = {"fajr": at(-fajr, 5, -1), "sunrise": at(-.833, 6, -1), "dhuhr": noon(12), "asr": at(asr, 13, 1), "maghrib": at(-.833, 18, 1), "isha": at(-isha, 18, 1)}
    # Far in the north or the south the sun may not rise, or never get that low.
    if raw["sunrise"] is None or raw["maghrib"] is None:
        raw["sunrise"], raw["maghrib"] = raw["dhuhr"] - 6, raw["dhuhr"] + 6
    part = (raw["sunrise"] + 24 - raw["maghrib"]) / 7
    for k, other in (("fajr", raw["sunrise"] - part), ("isha", raw["maghrib"] + part), ("asr", raw["dhuhr"] + 3)):
        if raw[k] is None:
            raw[k] = other
    return {k: "%02d:%02d" % divmod(floor((raw[k] + tz - lon / 15) * 60 + .5) % 1440, 60) for k in PRAYERS}


def times_of(settings, date, tz):
    """Empty where prayers are hidden in Pulse, or where no place or no way to count is given: a guess could be wrong by an hour."""
    lat, lon, method = settings.get("lat"), settings.get("lon"), settings.get("pray_method")
    if settings.get("show_prayers") is False or method not in tuple(METHODS) or not all(type(x) in (int, float) for x in (lat, lon)) or abs(lat) > 90 or abs(lon) > 180:
        return {}
    return prayer_times(date, lat, lon, tz, method)


def happens(task, day):
    """As parse.js has it."""
    iso, repeat = day.isoformat(), task.get("repeat") or []
    if not repeat:
        return task.get("date") == iso
    return iso >= str(task.get("date")) and (day.weekday() + 1) % 7 in repeat and iso not in (task.get("skip") or [])


def short(x):
    return " ".join(str(x).split())[:160]


def facts(plan, now, tz=None, today=None):
    """Only what the bar may tell: blocks and tasks of seven days, exams, the names of the subjects, and the prayers of today."""
    today, date = today or day_of(now), now.date()
    days = [today + dt.timedelta(days=i) for i in range(7)]
    iso = {d.isoformat() for d in days}
    study = plan.get("study") or {}
    subjects, done = study.get("subjects") or {}, study.get("done") or {}

    def name(k):
        return short((subjects.get(k) or {}).get("name", k))

    blocks = []
    for b in study.get("blocks") or []:
        if b.get("date") not in iso:
            continue
        keys = ["%s:L%s" % (b.get("s"), n) for n in b.get("L") or []] + ["%s:T%s" % (b.get("s"), n) for n in b.get("T") or []]
        over = all(done.get(k) for k in keys) if keys else bool(b.get("done"))
        blocks.append({"id": str(b.get("id")), "date": b["date"], "start": str(b.get("a")), "end": str(b.get("b")),
                       "subject": str(b.get("s")), "name": name(b.get("s")), "title": short(b.get("h", "")), "done": over,
                       "exam": bool(b.get("exam"))})
    blocks.sort(key=lambda b: (b["date"], b["start"]))
    tasks = [{"id": str(t.get("id")), "title": short(t.get("title", "")), "date": d.isoformat(), "time": str(t.get("time") or ""),
              "done": bool((t.get("done") or {}).get(d.isoformat())), "repeats": bool(t.get("repeat"))} for d in days for t in plan.get("tasks") or [] if happens(t, d)]
    exams = []
    for k, s in subjects.items():
        if str(s.get("exam") or "") < today.isoformat():
            continue
        parts = ["L%d" % n for n in range(1, int(s.get("lectures") or 0) + 1)] + ["T%s" % n for n in s.get("tutorials") or []]
        over = [p for p in parts if done.get("%s:%s" % (k, p))]
        exams.append({"subject": k, "name": name(k), "date": s["exam"], "time": str(s.get("at") or ""), "parts": parts, "over": over})
    exams.sort(key=lambda e: e["date"])
    ticked = plan.get("prayers") or {}

    def of(d):
        return [p for p in PRAYERS if (ticked.get(d.isoformat()) or {}).get(p)]

    return {"day": today.isoformat(), "blocks": blocks, "tasks": tasks, "exams": exams, "subjects": [{"id": k, "name": name(k)} for k in subjects],
            "prayers": {"day": date.isoformat(), "times": times_of(plan.get("settings") or {}, date, tz), "done": of(date), "before": of(date - dt.timedelta(days=1))}}


def read(port=PORT, now=None, tz=None):
    there(port)
    try:
        got = call(port, None, {}, 2)
    except urllib.error.HTTPError as e:
        # It runs, and has no such door.
        raise No("old" if e.code in (403, 404) else "bad")
    except (OSError, ValueError):
        raise No("bad")
    try:
        today = dt.date.fromisoformat(got["today"]) if "today" in got else None
        rev = got["rev"] if isinstance(got.get("rev"), int) else -1
        return dict(facts(got["plan"], now or dt.datetime.now(), tz, today), ok=True, rev=rev)
    except (AttributeError, KeyError, TypeError, ValueError):
        raise No("bad")


def write(changes, port=PORT):
    there(port)
    # From here on it may be saved: only a clear "no", or no connection at all, says that it was not.
    try:
        got = call(port, {"changes": changes}, {"X-Smooth": "1"}, 2)
        over = got.get("overlaps")
        out = {"ok": True, "changed": got["changed"], "overlaps": [short(o) for o in over[:3]] if isinstance(over, list) else []}
        # What was changed again since is not taken back by an undo.
        return dict(out, kept=True) if got.get("kept_newer") else out
    except urllib.error.HTTPError as e:
        raise No("old" if e.code in (403, 404) else "refused" if e.code < 500 else "unsure")
    except urllib.error.URLError as e:
        raise No("off" if isinstance(e.reason, ConnectionRefusedError) else "unsure")
    except Exception:
        raise No("unsure")


def answer(line, port=PORT):
    try:
        q = json.loads(line)
        if q["op"] == "read":
            return read(port)
        if q["op"] == "write" and isinstance(q["changes"], list):
            return write(q["changes"], port)
        return {"ok": False, "why": "bad"}
    except No as e:
        return {"ok": False, "why": str(e)}
    except Exception:
        return {"ok": False, "why": "bad"}


def main():
    line = sys.stdin.buffer.readline(100_000).decode("utf-8", "replace")
    sys.stdout.buffer.write((json.dumps(answer(line), ensure_ascii=False) + "\n").encode("utf-8"))


if __name__ == "__main__":
    main()
