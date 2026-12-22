"""Record the cronsim test cases for the Rust compatibility tests.

Run `python3 -B gen_vectors.py > vectors.json` here with Python 3.10 or later.

cronsim.py, test_cronsim.py and LICENSE come from cronsim 2.7 at
https://github.com/cuu508/cronsim/tree/fd2e617787e94b15beee27fee6ebe6cbe79a72a2.

We record rejected expressions and the runs each iterator yields in either
direction. For parse-only tests we also collect eight runs starting in 2020.
Timestamps use UTC. An empty zone means the input was naive or in UTC.
"""

import json
import sys
import unittest
from datetime import datetime, timezone
from zoneinfo import ZoneInfo

import cronsim
import test_cronsim

REAL = cronsim.CronSim
rejects = []
sequences = []
accepted = []


def utc(dt):
    if dt.tzinfo is None:
        dt = dt.replace(tzinfo=timezone.utc)
    return dt.astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def zone_name(dt):
    if dt.tzinfo is None or dt.tzinfo == timezone.utc:
        return ""
    return str(dt.tzinfo)


class Recording(REAL):
    def __init__(self, expr, dt, reverse=False):
        try:
            super().__init__(expr, dt, reverse)
        except cronsim.CronSimError:
            if expr not in rejects:
                rejects.append(expr)
            raise
        if expr not in accepted:
            accepted.append(expr)
        self._record = {
            "expr": expr,
            "tz": zone_name(dt),
            "start": utc(dt),
            "reverse": reverse,
            "fires": [],
        }
        sequences.append(self._record)

    def __next__(self):
        fire = super().__next__()
        self._record["fires"].append(utc(fire))
        return fire


test_cronsim.CronSim = Recording
suite = unittest.defaultTestLoader.loadTestsFromModule(test_cronsim)
# The explain tests need cronsim's explain module, which is not vendored.
suite = unittest.TestSuite(
    t for group in suite for t in group if "TestExplain" not in t.id()
)
result = unittest.TextTestRunner(stream=sys.stderr, verbosity=0).run(suite)
if not result.wasSuccessful():
    sys.exit("cronsim's own tests failed; vectors not written")

sequences = [s for s in sequences if s["fires"]]
start = datetime(2020, 1, 1, tzinfo=timezone.utc)
for expr in accepted:
    it = REAL(expr, start)
    fires = []
    for _ in range(8):
        try:
            fires.append(utc(next(it)))
        except StopIteration:
            break
    if fires:
        sequences.append(
            {"expr": expr, "tz": "", "start": utc(start), "reverse": False, "fires": fires}
        )

json.dump(
    {
        "source": "cronsim 2.7, commit fd2e617787e94b15beee27fee6ebe6cbe79a72a2",
        "rejects": rejects,
        "sequences": sequences,
    },
    sys.stdout,
    indent=1,
)
sys.stdout.write("\n")
