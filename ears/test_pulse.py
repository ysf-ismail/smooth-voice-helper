"""python -B test_pulse.py     A stand-in for Pulse on 127.0.0.1, with a made-up plan."""
import datetime as dt
import json
import re
import threading
import time
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import pulse

NOW = dt.datetime(2027, 5, 12, 14, 0)
PLAN = {
    "tasks": [{"id": "t1", "title": "Choir", "date": "2027-04-14", "time": "17:15", "repeat": [3], "done": {}},
              {"id": "t2", "title": "Old", "date": "2027-04-14", "time": "", "repeat": [], "done": {}}],
    "prayers": {"2027-05-12": {"fajr": True}, "2027-05-11": {"isha": True}},
    "settings": {"lat": 5.6, "lon": -0.19, "pray_method": "mwl"},
    "supplements": [{"name": "SECRET-PILL"}], "notes": {"2027-05-12": "SECRET-NOTE"}, "goals": [{"title": "SECRET-GOAL"}],
    "study": {"subjects": {"ge": {"name": "Geometry", "exam": "2027-05-24", "at": "15:45", "lectures": 3, "tutorials": [1]}},
              "done": {"ge:L1": True},
              "blocks": [{"id": "b1", "date": "2027-05-12", "a": "08:30", "b": "10:30", "s": "ge", "h": "Video 1", "x": "SECRET-DETAIL", "L": [1], "T": []},
                         {"id": "b2", "date": "2027-07-20", "a": "08:30", "b": "10:30", "s": "ge", "h": "Far away", "L": [], "T": []}]}}


class Stand(BaseHTTPRequestHandler):
    seen = []
    code = 200
    slow = 0
    junk = False
    more = {}

    def log_message(self, *a):
        pass

    def answer(self):
        n = int(self.headers.get("Content-Length") or 0)
        Stand.seen.append((self.command, self.path, dict(self.headers), self.rfile.read(n)))
        body = json.dumps(dict({"rev": 1, "plan": PLAN, "changed": ["b1"]}, **Stand.more)).encode()
        if Stand.junk:
            body = b"<html>not json"
        time.sleep(Stand.slow)
        self.send_response(Stand.code)
        if Stand.code == 302:
            self.send_header("Location", "/elsewhere")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    do_GET = do_POST = answer


class Asking(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.srv = ThreadingHTTPServer(("127.0.0.1", 0), Stand)
        cls.port = cls.srv.server_address[1]
        threading.Thread(target=cls.srv.serve_forever, daemon=True).start()
        shut = ThreadingHTTPServer(("127.0.0.1", 0), Stand)
        cls.dead = shut.server_address[1]
        shut.server_close()

    @classmethod
    def tearDownClass(cls):
        cls.srv.shutdown()
        cls.srv.server_close()

    def setUp(self):
        Stand.seen.clear()
        Stand.code = 200
        Stand.slow, Stand.junk, Stand.more = 0, False, {}

    def test_there_is_one_address_and_it_is_this_laptop(self):
        code = Path(pulse.__file__).read_text(encoding="utf-8")
        self.assertEqual(pulse.PORT, 4870)
        self.assertEqual(set(re.findall(r"https?://[^/\" ,]+", code)), {"http://127.0.0.1:%d", "http://localhost:4870"})
        for no in (" open(", "Path(", "expanduser", "environ", "https://"):
            self.assertNotIn(no, code)

    def test_a_write_that_may_be_saved_is_not_called_off(self):
        line = '{"op":"write","changes":[{"kind":"task","id":"t1","date":"2027-05-12","on":true}]}'
        for slow, junk, code in ((2.6, False, 200), (0, True, 200), (0, False, 500)):
            Stand.slow, Stand.junk, Stand.code = slow, junk, code
            Stand.seen.clear()
            self.assertEqual(pulse.answer(line, self.port), {"ok": False, "why": "unsure"}, (slow, junk, code))
            self.assertEqual(len(Stand.seen), 1, "sent once, and not again")

    def test_only_what_may_be_told_comes_out(self):
        got = pulse.read(self.port, NOW, 0)
        self.assertEqual([s[:2] for s in Stand.seen], [("GET", "/api/bar")])
        self.assertNotIn("SECRET", json.dumps(got))
        self.assertEqual([(b["id"], b["done"], b["name"]) for b in got["blocks"]], [("b1", True, "Geometry")])
        self.assertEqual([(t["id"], t["date"], t["repeats"]) for t in got["tasks"]], [("t1", "2027-05-12", True)])
        self.assertEqual(got["subjects"], [{"id": "ge", "name": "Geometry"}])
        self.assertEqual((got["exams"][0]["over"], got["exams"][0]["parts"]), (["L1"], ["L1", "L2", "L3", "T1"]))
        self.assertEqual((got["prayers"]["done"], got["prayers"]["before"]), (["fajr"], ["isha"]))
        times = got["prayers"]["times"]
        self.assertEqual(sorted(times), sorted(pulse.PRAYERS))
        self.assertTrue("04:25" < times["fajr"] < "04:40" and "11:50" < times["dhuhr"] < "12:05" and "19:10" < times["isha"] < "19:25", times)

    def test_no_prayer_time_is_made_up(self):
        good = {"lat": 5.6, "lon": -0.2, "pray_method": "isna"}
        for settings in ({}, dict(good, lat=None), dict(good, lat="5"), dict(good, lat=95), dict(good, show_prayers=False), {"lat": 5.6, "lon": -0.2}, dict(good, pray_method="other"), dict(good, pray_method=[])):
            Stand.more = {"plan": dict(PLAN, settings=settings)}
            self.assertEqual(pulse.read(self.port, NOW, 0)["prayers"]["times"], {}, settings)
        egypt, other = (pulse.prayer_times(NOW.date(), 5.6, -0.2, 0, m) for m in ("egypt", "isna"))
        self.assertTrue(egypt["fajr"] < other["fajr"] and egypt["dhuhr"] == other["dhuhr"])
        self.assertEqual(len(pulse.prayer_times(NOW.date(), 78.2, 15.6, 1)), 5, "where the sun does not rise")

    def test_a_day_lasts_until_six_and_the_prayers_go_by_the_calendar(self):
        night = dt.datetime(2027, 5, 13, 2, 0)
        for more in ({}, {"today": "2027-05-12", "day_start": 6}):
            Stand.more = more
            got = pulse.read(self.port, night, 0)
            self.assertEqual((got["day"], got["rev"], [b["id"] for b in got["blocks"]]), ("2027-05-12", 1, ["b1"]))
            self.assertEqual((got["prayers"]["day"], got["prayers"]["done"], got["prayers"]["before"]), ("2027-05-13", [], ["fajr"]))
        Stand.more = {"today": "nonsense"}
        self.assertEqual(pulse.answer('{"op":"read"}', self.port), {"ok": False, "why": "bad"})

    def test_what_is_changed_is_sent_as_it_is(self):
        for c in ({"kind": "task_add", "title": "Choir", "date": "2027-05-13", "time": ""}, {"kind": "block_delete", "id": "b1"}, {"kind": "undo"}):
            line = json.dumps({"op": "write", "changes": [c]})
            Stand.more = {"overlaps": ['"A" overlaps "B"'] * 5}
            Stand.seen.clear()
            got = pulse.answer(line, self.port)
            self.assertEqual((got["ok"], len(got["overlaps"]), json.loads(Stand.seen[0][3])), (True, 3, {"changes": [c]}))
            self.assertEqual((Stand.seen[0][:2], Stand.seen[0][2].get("X-Smooth")), (("POST", "/api/bar"), "1"))

    def test_without_pulse_nobody_else_is_asked(self):
        for line in ('{"op":"read"}', '{"op":"write","changes":[{"kind":"undo"}]}'):
            self.assertEqual((pulse.answer(line, self.dead), Stand.seen), ({"ok": False, "why": "off"}, []))

    def test_what_goes_wrong_is_one_word(self):
        write = '{"op":"write","changes":[{"kind":"undo"}]}'
        for code, reads, writes in ((403, "old", "old"), (404, "old", "old"), (400, "bad", "refused"), (302, "bad", "refused"), (500, "bad", "unsure")):
            Stand.code = code
            Stand.seen.clear()
            self.assertEqual(pulse.answer('{"op":"read"}', self.port), {"ok": False, "why": reads}, code)
            self.assertEqual(pulse.answer(write, self.port), {"ok": False, "why": writes}, code)
            self.assertEqual(len(Stand.seen), 2, "nothing is followed")
        Stand.code, Stand.junk = 200, True
        self.assertEqual(pulse.answer('{"op":"read"}', self.port), {"ok": False, "why": "bad"})
        self.assertEqual(pulse.answer("nonsense", self.port), {"ok": False, "why": "bad"})


if __name__ == "__main__":
    unittest.main()
