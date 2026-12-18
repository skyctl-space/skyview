#!/usr/bin/env python3
"""Fetch the test fixtures of the moons from NASA/JPL Horizons (public domain) at fixed UTC times and write
crates/skyview-core/tests/data/moons-horizons.json: for each time and moon, the astrometric offset of the moon from its planet
(gnomonic east and north in arcseconds, from the two geocentric J2000 directions) and the difference of the two distances (km).
Usage: python3 tools/moons/fixtures.py <out.json>"""
import json, math, os, sys, time, urllib.parse, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
API = "https://ssd.jpl.nasa.gov/api/horizons.api"
AU_KM = 149597870.7
# (label, Julian date UT): in the window of the fit (2000 to 2050) and two outside it, to show how the error grows
import datetime
# UTC times: in the window of the fit (2000 to 2050) and two outside it, to show how the error grows. The Julian dates are made from the
# labels (Horizons sorts a time list, so every row is matched to its time by its own Julian date)
LABELS = ["2000-03-05T00:00:00Z", "2013-09-14T06:00:00Z", "2025-11-21T00:00:00Z", "2026-12-18T12:00:00Z", "2033-06-15T18:30:00Z",
          "2041-02-03T03:15:00Z", "2049-08-10T00:00:00Z", "1995-06-01T00:00:00Z", "2058-06-01T00:00:00Z"]


def jd_of(label):
    d = datetime.datetime.strptime(label, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=datetime.timezone.utc)
    return 2440587.5 + d.timestamp() / 86400.0


TIMES = sorted((jd_of(l), l) for l in LABELS)
TIMES = [(l, jd) for jd, l in TIMES]
PLANETS = {"mars": "499", "jupiter": "599", "saturn": "699", "uranus": "799", "neptune": "899"}


def ask(command):
    q = {"COMMAND": command, "OBJ_DATA": "NO", "MAKE_EPHEM": "YES", "EPHEM_TYPE": "OBSERVER", "CENTER": "500", "TLIST": " ".join("%.8f" % t[1] for t in TIMES),
         "QUANTITIES": "1,20", "ANG_FORMAT": "DEG", "EXTRA_PREC": "YES", "CSV_FORMAT": "YES", "CAL_FORMAT": "JD", "REF_SYSTEM": "ICRF"}
    url = API + "?" + urllib.parse.urlencode({k: "'%s'" % v for k, v in q.items()}) + "&format=text"
    for attempt in range(5):
        try:
            text = urllib.request.urlopen(url, timeout=120).read().decode()
            break
        except Exception as e:
            print("retry", e, file=sys.stderr)
            time.sleep(5)
    rows, on = [], False
    for line in text.splitlines():
        if line.startswith("$$SOE"):
            on = True
        elif line.startswith("$$EOE"):
            break
        elif on:
            f = [x.strip() for x in line.split(",")]
            # JDUT, flags, flags, RA, DEC, delta, deldot
            nums = [x for x in f if x]
            rows.append((float(nums[-4]), float(nums[-3]), float(nums[-2]), float(nums[0])))
    assert len(rows) == len(TIMES), (command, len(rows), text[:400])
    for (label, jd), row in zip(TIMES, rows):
        assert abs(row[3] - jd) < 1e-6, (command, label, jd, row[3])
    return rows


def gnomonic(ra0, dec0, ra, dec):
    ra0, dec0, ra, dec = map(math.radians, (ra0, dec0, ra, dec))
    c = math.sin(dec0) * math.sin(dec) + math.cos(dec0) * math.cos(dec) * math.cos(ra - ra0)
    xi = math.cos(dec) * math.sin(ra - ra0) / c
    eta = (math.cos(dec0) * math.sin(dec) - math.sin(dec0) * math.cos(dec) * math.cos(ra - ra0)) / c
    return xi * 206264.806247096, eta * 206264.806247096


def main(out):
    cfg = json.load(open(os.path.join(HERE, "moons.json")))
    rows = []
    for planet, spec in cfg["planets"].items():
        pr = ask(PLANETS[planet])
        time.sleep(0.4)
        for name, hid, _ in spec["moons"]:
            mr = ask(str(hid))
            time.sleep(0.4)
            for (label, jd), p, m in zip(TIMES, pr, mr):
                xi, eta = gnomonic(p[0], p[1], m[0], m[1])
                rows.append({"when": label, "jd_ut": jd, "planet": planet, "moon": name, "east_arcsec": round(xi, 4), "north_arcsec": round(eta, 4),
                             "planet_ra_deg": round(p[0], 6), "planet_dec_deg": round(p[1], 6), "planet_delta_au": round(p[2], 8),
                             "behind_km": round((m[2] - p[2]) * AU_KM, 1)})
            print(name, flush=True)
    json.dump({"source": "NASA/JPL Horizons API, OBSERVER table, geocentric, astrometric ICRF, fetched 2026-12-18; satellite ephemerides "
               "MAR099, JUP365, SAT441, URA111, NEP097 (see docs/ephemeris.md)", "rows": rows}, open(out, "w"), indent=0)


main(sys.argv[1])
