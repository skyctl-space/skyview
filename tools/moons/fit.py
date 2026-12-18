#!/usr/bin/env python3
"""Fit the compact satellite theories of `planet_moons` to the JPL satellite ephemerides (as served by Horizons).

    python3 tools/moons/fit.py <data-dir from fetch.py> <out.rs> [moon ...]

For each moon: a precessing Kepler ellipse (mean motion, mean longitude with a quadratic and cubic term for the slow resonant
drift, eccentricity and node vectors with their precession) around the pole of its own mean orbit plane, fitted by least
squares to positions relative to the planet 2000 to 2050 (staged, so the phase is unwrapped from 30 periods to 50 years), then
the biggest periodic terms (radial, along-track and normal, in kilometres) chosen by matching pursuit among combinations of
the system's own mean longitudes, the moon's own apsis and node and the planet's mean longitude round the Sun. A term is kept
only while it is larger than 0.2 arcsecond as seen from the planet's closest approach to the Earth. The result is written as a
Rust file of constants: `crates/skyview-core/src/moons_data.rs` (never edited by hand).

Source of the numbers: NASA/JPL Horizons (public domain), JUP365, SAT441, MAR099, URA111, NEP097 satellite ephemerides
(R. A. Jacobson, M. Brozovic, R. S. Park and others, see docs/ephemeris.md). The code here is ours."""
import itertools, json, math, os, re, sys
import numpy as np
from scipy.optimize import least_squares

HERE = os.path.dirname(os.path.abspath(__file__))
J2000 = 2451545.0
AU_KM = 149597870.7
ARCSEC = math.pi / 180 / 3600
CFG = json.load(open(os.path.join(HERE, "moons.json")))
# closest approach to the Earth (AU) of each planet, for the size of the terms worth keeping
DELTA_MIN = {"mars": 0.37, "jupiter": 3.95, "saturn": 7.95, "uranus": 17.2, "neptune": 28.8}
# the planets' mean longitude round the Sun at J2000 (degrees) and per day, Standish table 1 (the Sun's pull on the moons)
PLANET_L = {"mars": (-4.55343205, 19140.30268499), "jupiter": (34.39644051, 3034.74612775), "saturn": (49.95424423, 1222.49362201),
            "uranus": (313.23810451, 428.48202785), "neptune": (-55.12002969, 218.45945325)}
# initial guesses of the node and apsis rotation (years of one turn; sign: apsis forward, node backward), Laplace-plane tables of
# the JPL mean elements: used only to start the fit
INIT_PERIODS = {"phobos": (1.1, 2.3), "deimos": (None, 56.2), "io": (1.333, None), "europa": (1.394, 30.2), "ganymede": (68.3, 137.8),
                "callisto": (277.9, 577.3), "mimas": (0.493, 0.986), "enceladus": (2.916, None), "tethys": (None, 4.98),
                "dione": (11.7, None), "rhea": (33.9, 35.8), "titan": (346.7, 687.4), "iapetus": (1662.9, 3130.3)}


def load(data, name, tag):
    rows = []
    on = False
    for line in open(os.path.join(data, "%s_%s.txt" % (name, tag))):
        if line.startswith("$$SOE"):
            on = True
        elif line.startswith("$$EOE"):
            break
        elif on:
            f = line.split(",")
            rows.append([float(x) for x in (f[0], f[2], f[3], f[4], f[5], f[6], f[7])])
    a = np.array(rows)
    return a[:, 0] - J2000, a[:, 1:4], a[:, 4:7] * 86400.0  # days, km, km/day


def unit(v):
    return v / np.linalg.norm(v, axis=-1, keepdims=True)


def pole_basis(ra, dec):
    p = np.array([math.cos(dec) * math.cos(ra), math.cos(dec) * math.sin(ra), math.sin(dec)])
    x0 = unit(np.cross([0.0, 0.0, 1.0], p))
    return x0, np.cross(p, x0), p


def kepler(m, e):
    ea = m + e * np.sin(m)
    for _ in range(8):
        ea = ea - (ea - e * np.sin(ea) - m) / (1 - e * np.cos(ea))
    return ea


# parameters: ra, dec, a, n, l0, c2, c3, e, w0, wd, inc, om0, omd   (angles in radians, rates per day)
NAMES = ["ra", "dec", "a", "n", "l0", "c2", "c3", "e", "w0", "wd", "inc", "om0", "omd"]


def base(p, t):
    ra, dec, a, n, l0, c2, c3, e, w0, wd, inc, om0, omd = p
    x0, y0, pz = pole_basis(ra, dec)
    l = l0 + n * t + c2 * t * t + c3 * t ** 3
    w = w0 + wd * t
    om = om0 + omd * t
    ea = kepler(l - w, e)
    xp, yp = a * (np.cos(ea) - e), a * math.sqrt(1 - e * e) * np.sin(ea)
    om_ = w - om
    co, so, cw, sw, ci, si = np.cos(om), np.sin(om), np.cos(om_), np.sin(om_), math.cos(inc), math.sin(inc)
    x = xp * (co * cw - so * sw * ci) - yp * (co * sw + so * cw * ci)
    y = xp * (so * cw + co * sw * ci) - yp * (so * sw - co * cw * ci)
    z = xp * sw * si + yp * cw * si
    return x[:, None] * x0 + y[:, None] * y0 + z[:, None] * pz


def initial(data, name):
    t, r, v = load(data, name, "s0")
    h = np.cross(r, v)
    pz = unit(h.mean(axis=0))
    ra, dec = math.atan2(pz[1], pz[0]), math.asin(pz[2])
    x0, y0, pz = pole_basis(ra, dec)
    th = np.unwrap(np.arctan2(r @ y0, r @ x0))
    n, l0 = np.polyfit(t, th, 1)
    a = np.linalg.norm(r, axis=1).mean()
    # the full window: the rotation of the eccentricity and node vectors, from a periodogram of the osculating ones
    tf, rf, vf = load(data, name, "full")
    mu = n * n * a ** 3
    hf = np.cross(rf, vf)
    hz = unit(hf)
    evec = np.cross(vf, hf) / mu - unit(rf)
    ez = (evec @ x0) + 1j * (evec @ y0)
    nz = (hz @ x0) + 1j * (hz @ y0)
    yrs = tf / 365.25
    grid = np.linspace(-3, 3, 6001)  # turns per year

    def peak(z):
        zz = z - z.mean()
        sp = np.abs(np.exp(-2j * np.pi * np.outer(grid, yrs)) @ zz)
        return grid[int(np.argmax(sp))]
    wd = peak(ez) * 2 * math.pi / 365.25
    omd = peak(nz) * 2 * math.pi / 365.25
    e = abs(ez.mean()) if abs(ez.mean()) > 1e-4 else 0.003
    w0 = math.atan2(ez.mean().imag, ez.mean().real)
    inc = max(abs(nz.mean()), 1e-3)
    om0 = math.atan2(nz.mean().imag, nz.mean().real) + math.pi / 2
    return [ra, dec, a, n, l0, 0.0, 0.0, min(e, 0.3), w0, wd, inc, om0, omd]


def fit_stage(p, t, r, free, scale):
    p = np.array(p, float)
    idx = [NAMES.index(k) for k in free]

    def res(x):
        q = p.copy()
        q[idx] = x * np.array([scale[k] for k in free])
        return ((base(q, t) - r) / 100.0).ravel()
    x0 = p[idx] / np.array([scale[k] for k in free])
    s = least_squares(res, x0, method="lm", xtol=1e-15, ftol=1e-15, gtol=1e-15, max_nfev=400)
    q = p.copy()
    q[idx] = s.x * np.array([scale[k] for k in free])
    return q


SCALE = {"ra": 1e-3, "dec": 1e-3, "a": 1.0, "n": 1e-3, "l0": 1.0, "c2": 1e-9, "c3": 1e-14, "e": 1e-3, "w0": 1.0, "wd": 1e-3,
         "inc": 1e-3, "om0": 1.0, "omd": 1e-3}


def fit_moon(data, name):
    p = initial(data, name)
    stages = sorted(f[len(name) + 1:-4] for f in os.listdir(data) if f.startswith(name + "_s") and f.endswith(".txt"))
    stages = sorted(stages, key=lambda s: int(s[1:]))
    allp = ["ra", "dec", "a", "n", "l0", "e", "w0", "wd", "inc", "om0", "omd"]
    for k, s in enumerate(stages):
        t, r, _ = load(data, name, s)
        free = allp if k > 0 else ["ra", "dec", "a", "n", "l0", "e", "w0", "inc", "om0"]
        p = list(fit_stage(p, t, r, free, SCALE))
    t, r, _ = load(data, name, "full")
    p = list(fit_stage(p, t, r, allp + ["c2", "c3"], SCALE))
    p = list(fit_stage(p, t, r, allp + ["c2", "c3"], SCALE))
    return p


def frame(p, t, r_model):
    """Unit vectors along the radius, along the motion and the pole at each time."""
    x0, y0, pz = pole_basis(p[0], p[1])
    rh = unit(r_model)
    ah = unit(np.cross(pz, rh))
    return rh, ah, np.broadcast_to(pz, rh.shape)


def arguments(planet, fits, name):
    """The angles (rad at t, rad per day) a term of this moon may be built from."""
    out = {}
    for k, (nm, p) in enumerate(fits.items()):
        out["L_" + nm] = (p[4], p[3])
    p = fits[name]
    out["w"] = (p[8], p[9])
    out["om"] = (p[11], p[12])
    l0, ld = PLANET_L[planet]
    out["S"] = (math.radians(l0), math.radians(ld) / 36525.0)
    return out


def candidates(args, span_days):
    keys = list(args)
    seen = {}
    for nz in (1, 2, 3):
        for ks in itertools.combinations(keys, nz):
            for cs in itertools.product((-2, -1, 1, 2), repeat=nz):
                if cs[0] < 0:
                    continue  # a term and its negative are the same sinusoid
                f = sum(c * args[k][1] for c, k in zip(cs, ks))
                ph = sum(c * args[k][0] for c, k in zip(cs, ks))
                if abs(f) * span_days < 2 * math.pi * 1.5:  # slower than 1.5 turns in the window: the elements take it
                    continue
                if abs(f) > 25.0:  # faster than the shortest orbit: not a perturbation
                    continue
                key = (round(f, 9))
                if key in seen:
                    continue
                seen[key] = (f, ph, dict(zip(ks, cs)))
    # slow free oscillations (the libration of a resonance has no combination of mean motions): periods of 5 to 100 years
    for yrs in np.geomspace(5.0, 100.0, 60):
        f = 2 * math.pi / (yrs * 365.25)
        seen[("free", round(yrs, 6))] = (f, 0.0, {"free_years": float(yrs)})
    return list(seen.values())


def pursue(t, d, cands, limit_km, check, max_terms=14):
    """d: residuals (N, 3) in km (radial, along, normal). Greedy choice, then least squares for all the chosen amplitudes."""
    chosen, cols = [], []
    res = d.copy()
    fs = np.array([c[0] for c in cands])
    ps = np.array([c[1] for c in cands])
    for _ in range(max_terms):
        ph = np.outer(t, fs) + ps  # (N, C)
        s, c = np.sin(ph), np.cos(ph)
        gain = np.zeros(len(cands))
        for k in range(3):
            gain += ((s.T @ res[:, k]) ** 2 + (c.T @ res[:, k]) ** 2) / (len(t) / 2)
        for j in chosen:
            gain[j] = 0
        j = int(np.argmax(gain))
        amp = math.sqrt(gain[j] / len(t) * 2)  # rms-ish amplitude of the best candidate
        if amp < limit_km:
            break
        chosen.append(j)
        cols = np.column_stack([np.column_stack([np.sin(t * fs[i] + ps[i]), np.cos(t * fs[i] + ps[i])]) for i in chosen])
        coef, *_ = np.linalg.lstsq(cols, d, rcond=None)
        res = d - cols @ coef
    if not chosen:
        return [], res
    # keep the first k terms that make the independent check set better (a term that only fits the training times is dropped)
    tc, dc = check
    best_k, best_err = 0, float(np.sqrt((dc ** 2).sum(1).mean()))
    for k in range(1, len(chosen) + 1):
        cols = np.column_stack([np.column_stack([np.sin(t * fs[i] + ps[i]), np.cos(t * fs[i] + ps[i])]) for i in chosen[:k]])
        coef, *_ = np.linalg.lstsq(cols, d, rcond=None)
        colc = np.column_stack([np.column_stack([np.sin(tc * fs[i] + ps[i]), np.cos(tc * fs[i] + ps[i])]) for i in chosen[:k]])
        err = float(np.sqrt(((dc - colc @ coef) ** 2).sum(1).mean()))
        if err < best_err * 0.97:
            best_k, best_err = k, err
    if best_k == 0:
        return [], d
    cols = np.column_stack([np.column_stack([np.sin(t * fs[i] + ps[i]), np.cos(t * fs[i] + ps[i])]) for i in chosen[:best_k]])
    coef, *_ = np.linalg.lstsq(cols, d, rcond=None)
    out = [(fs[j], ps[j], coef[2 * i:2 * i + 2]) for i, j in enumerate(chosen[:best_k])]
    return out, d - cols @ coef


def model_with_terms(p, terms, t):
    r = base(p, t)
    rh, ah, pz = frame(p, t, r)
    corr = np.zeros((len(t), 3))
    for f, ph, a in terms:
        s, c = np.sin(f * t + ph), np.cos(f * t + ph)
        corr += s[:, None] * a[0] + c[:, None] * a[1]
    return r + corr[:, :1] * rh + corr[:, 1:2] * ah + corr[:, 2:3] * pz


def main(data, outpath, only):
    fits, res = {}, {}
    for planet, spec in CFG["planets"].items():
        sel = [m[0] for m in spec["moons"] if not only or m[0] in only]
        for name in sel:
            fits.setdefault(planet, {})[name] = fit_moon(data, name)
            print(name, "base fitted", flush=True)
    lines = ["// GENERATED by tools/moons/fit.py from the JPL satellite ephemerides (Horizons; our own least-squares fit). Do not edit.",
             "// Each moon: a precessing Kepler ellipse round its pole plus periodic terms in km (see crates/skyview-core/src/moons.rs).",
             "#![allow(clippy::excessive_precision)]",
        "#![allow(clippy::excessive_precision)]", "use crate::moons::{MoonTheory, Term};", ""]
    summary = {}
    for planet, spec in CFG["planets"].items():
        if planet not in fits:
            continue
        for name, hid, period in spec["moons"]:
            if name not in fits[planet]:
                continue
            p = fits[planet][name]
            t, r, _ = load(data, name, "full")
            args = arguments(planet, fits[planet], name)
            rm = base(p, t)
            rh, ah, pz = frame(p, t, rm)
            d = r - rm
            dd = np.column_stack([(d * rh).sum(1), (d * ah).sum(1), (d * pz).sum(1)])
            lim = 0.2 * ARCSEC * DELTA_MIN[planet] * AU_KM
            tc, rc, _ = load(data, name, "check")
            rmc = base(p, tc)
            rhc, ahc, pzc = frame(p, tc, rmc)
            dcc = rc - rmc
            ddc = np.column_stack([(dcc * rhc).sum(1), (dcc * ahc).sum(1), (dcc * pzc).sum(1)])
            terms, _ = pursue(t, dd, candidates(args, t[-1] - t[0]), lim, (tc, ddc))
            err0 = np.linalg.norm(base(p, tc) - rc, axis=1)
            err = np.linalg.norm(model_with_terms(p, terms, tc) - rc, axis=1)
            to_arcsec = lambda km: km / (DELTA_MIN[planet] * AU_KM) / ARCSEC
            summary[name] = dict(terms=len(terms), base_rms_km=float(np.sqrt((err0 ** 2).mean())), rms_km=float(np.sqrt((err ** 2).mean())),
                                 max_km=float(err.max()), rms_arcsec_closest=to_arcsec(float(np.sqrt((err ** 2).mean()))),
                                 max_arcsec_closest=to_arcsec(float(err.max())))
            print(name, json.dumps(summary[name]), flush=True)
            fmt = lambda x: repr(float(x))
            lines.append("pub const %s: MoonTheory = MoonTheory {" % name.upper())
            lines.append("    pole_ra: %s, pole_dec: %s, a: %s, n: %s, l0: %s, c2: %s, c3: %s," % tuple(fmt(p[i]) for i in range(7)))
            lines.append("    e: %s, w0: %s, wd: %s, inc: %s, om0: %s, omd: %s," % tuple(fmt(p[i]) for i in range(7, 13)))
            lines.append("    terms: &[")
            for f, ph, a in terms:
                lines.append("        Term { f: %s, p: %s, rs: %.2f, rc: %.2f, as_: %.2f, ac: %.2f, ns: %.2f, nc: %.2f }," % (
                    fmt(f), fmt(math.fmod(ph, 2 * math.pi)), a[0][0], a[1][0], a[0][1], a[1][1], a[0][2], a[1][2]))
            lines.append("    ],")
            lines.append("};")
            lines.append("")
    open(outpath, "w").write("\n".join(lines))
    json.dump(summary, open(os.path.join(data, "summary.json"), "w"), indent=1)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3:])
