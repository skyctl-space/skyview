#!/usr/bin/env python3
"""Fetch the training data of the satellite fit from NASA/JPL Horizons (public domain), one text file per request, into a
folder OUTSIDE the repository (nothing from here is committed except the fitted numbers and the small test fixtures).
Usage: python3 -I tools/moons/fetch.py <out-dir>   (about 130 requests, a few minutes)"""
import json, os, sys, time, urllib.parse, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
API = "https://ssd.jpl.nasa.gov/api/horizons.api"


def horizons(params):
    q = {k: "'%s'" % v for k, v in params.items()}
    q["format"] = "text"
    url = API + "?" + urllib.parse.urlencode(q)
    for attempt in range(5):
        try:
            with urllib.request.urlopen(url, timeout=180) as r:
                return r.read().decode()
        except Exception as e:  # network trouble: wait and try again
            print("retry", attempt, e, file=sys.stderr)
            time.sleep(5 * (attempt + 1))
    raise SystemExit("Horizons did not answer")


def vectors(command, centre, start, stop, steps):
    return horizons({
        "COMMAND": command, "OBJ_DATA": "NO", "MAKE_EPHEM": "YES", "EPHEM_TYPE": "VECTORS",
        "CENTER": "500@" + centre, "START_TIME": "JD %.1f" % start, "STOP_TIME": "JD %.1f" % stop,
        "STEP_SIZE": str(steps), "VEC_TABLE": "2", "REF_PLANE": "FRAME", "REF_SYSTEM": "ICRF",
        "OUT_UNITS": "KM-S", "CSV_FORMAT": "YES"})


def main(out):
    cfg = json.load(open(os.path.join(HERE, "moons.json")))
    t0, t1 = cfg["window_jd"]
    os.makedirs(out, exist_ok=True)
    for planet, spec in cfg["planets"].items():
        for name, hid, period in spec["moons"]:
            # the stages: 30 periods, then 8 times longer each, up to the whole window (the fit unwraps the phase stage by stage)
            spans, s = [], 30 * period
            while s < t1 - t0:
                spans.append(s)
                s *= 8
            spans.append(t1 - t0)
            jobs = [("s%d" % k, t0, t0 + sp, 2400 if k else 800) for k, sp in enumerate(spans)]
            jobs.append(("full", t0, t1, 7213))
            jobs.append(("check", t0 + 1.37, t1 - 2.11, 3001))  # a different set of times in the same window
            for tag, a, b, n in jobs:
                f = os.path.join(out, "%s_%s.txt" % (name, tag))
                if os.path.exists(f):
                    continue
                open(f, "w").write(vectors(str(hid), spec["centre"], a, b, n))
                time.sleep(0.4)
            print(name, "done", flush=True)


main(sys.argv[1])
