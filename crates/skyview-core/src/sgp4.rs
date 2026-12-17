//! SGP4 for near-Earth satellites (orbital period under 225 minutes), written from the published specification: Hoots and Roehrich,
//! "Spacetrack Report No. 3" (1980), in the form of Vallado, Crawford, Hujsak and Kelso, "Revisiting Spacetrack Report #3" (AIAA
//! 2006-6753), with the WGS-72 constants those papers use. No code from any other program was read or copied; the equations are the
//! papers' and the numbers are checked against the papers' published verification set (`tests/sgp4.rs`).
//!
//! Not here, on purpose: the deep-space part (SDP4: period 225 minutes or more, the lunar-solar terms and the 12 and 24 hour
//! resonances). The space stations and the Hubble telescope are all near-Earth. `Sgp4::new` refuses a deep-space orbit with
//! `Refused::DeepSpace` and the caller says so.
//!
//! The result is in the TEME frame (true equator, mean equinox of the date), kilometres and kilometres per second.

use std::f64::consts::PI;

const TWO_PI: f64 = 2.0 * PI;
/// WGS-72, as in Spacetrack Report #3: Earth radius (km), gravitational constant (km^3/s^2), J2, J3, J4.
pub const RADIUS_EARTH_KM: f64 = 6378.135;
const MU: f64 = 398600.8;
const J2: f64 = 0.001082616;
const J3: f64 = -0.00000253881;
const J4: f64 = -0.00000165597;

/// Mean elements as a TLE or an OMM states them (angles in radians, mean motion in radians per minute: the Kozai mean motion).
#[derive(Clone, Debug, PartialEq)]
pub struct Elements {
    /// the epoch, Julian date (UT)
    pub epoch_jd: f64,
    pub bstar: f64,
    pub inclo: f64,
    pub nodeo: f64,
    pub ecco: f64,
    pub argpo: f64,
    pub mo: f64,
    pub no_kozai: f64,
}

/// Why an element set cannot be used at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// period of 225 minutes or more: needs the deep-space model, which is not included
    DeepSpace,
    /// the numbers do not describe an orbit (eccentricity outside 0 to 1, a mean motion that is not positive, ...)
    Invalid,
}

/// Why a position could not be computed at one time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// the eccentricity left the range 0 to 1, or the semi-major axis collapsed
    Eccentricity,
    SemiLatusRectum,
    /// the satellite is below the surface: it has decayed
    Decayed,
}

/// The initialised propagator for one element set.
#[derive(Clone, Debug)]
pub struct Sgp4 {
    el: Elements,
    isimp: bool,
    aycof: f64,
    con41: f64,
    cc1: f64,
    cc4: f64,
    cc5: f64,
    d2: f64,
    d3: f64,
    d4: f64,
    delmo: f64,
    eta: f64,
    argpdot: f64,
    omgcof: f64,
    sinmao: f64,
    t2cof: f64,
    t3cof: f64,
    t4cof: f64,
    t5cof: f64,
    x1mth2: f64,
    x7thm1: f64,
    mdot: f64,
    nodedot: f64,
    xlcof: f64,
    xmcof: f64,
    nodecf: f64,
    no_unkozai: f64,
    xke: f64,
}

impl Sgp4 {
    pub fn new(el: &Elements) -> Result<Sgp4, Refused> {
        let finite = [
            el.epoch_jd,
            el.bstar,
            el.inclo,
            el.nodeo,
            el.ecco,
            el.argpo,
            el.mo,
            el.no_kozai,
        ]
        .iter()
        .all(|v| v.is_finite());
        if !finite || !(0.0..1.0).contains(&el.ecco) || el.no_kozai <= 0.0 {
            return Err(Refused::Invalid);
        }
        let xke = 60.0 / (RADIUS_EARTH_KM.powi(3) / MU).sqrt();
        let (x2o3, j3oj2) = (2.0 / 3.0, J3 / J2);
        let ss = 78.0 / RADIUS_EARTH_KM + 1.0;
        let qzms2t = ((120.0 - 78.0) / RADIUS_EARTH_KM).powi(4);

        // the Kozai mean motion to the Brouwer mean motion, and the quantities of the orbit
        let ecco = el.ecco;
        let (eccsq, cosio) = (ecco * ecco, el.inclo.cos());
        let omeosq = 1.0 - eccsq;
        let rteosq = omeosq.sqrt();
        let cosio2 = cosio * cosio;
        let ak = (xke / el.no_kozai).powf(x2o3);
        let d1 = 0.75 * J2 * (3.0 * cosio2 - 1.0) / (rteosq * omeosq);
        let mut del = d1 / (ak * ak);
        let adel = ak * (1.0 - del * del - del * (1.0 / 3.0 + 134.0 * del * del / 81.0));
        del = d1 / (adel * adel);
        let no_unkozai = el.no_kozai / (1.0 + del);
        if no_unkozai.is_nan() || no_unkozai <= 0.0 {
            return Err(Refused::Invalid);
        }
        if TWO_PI / no_unkozai >= 225.0 {
            return Err(Refused::DeepSpace);
        }
        let ao = (xke / no_unkozai).powf(x2o3);
        let sinio = el.inclo.sin();
        let po = ao * omeosq;
        let con42 = 1.0 - 5.0 * cosio2;
        let con41 = -con42 - cosio2 - cosio2;
        let posq = po * po;
        let rp = ao * (1.0 - ecco);

        let isimp = rp < 220.0 / RADIUS_EARTH_KM + 1.0;
        let (mut sfour, mut qzms24) = (ss, qzms2t);
        let perige = (rp - 1.0) * RADIUS_EARTH_KM;
        if perige < 156.0 {
            sfour = perige - 78.0;
            if perige < 98.0 {
                sfour = 20.0;
            }
            qzms24 = ((120.0 - sfour) / RADIUS_EARTH_KM).powi(4);
            sfour = sfour / RADIUS_EARTH_KM + 1.0;
        }
        let pinvsq = 1.0 / posq;
        let tsi = 1.0 / (ao - sfour);
        let eta = ao * ecco * tsi;
        let etasq = eta * eta;
        let eeta = ecco * eta;
        let psisq = (1.0 - etasq).abs();
        let coef = qzms24 * tsi.powi(4);
        let coef1 = coef / psisq.powf(3.5);
        let cc2 = coef1
            * no_unkozai
            * (ao * (1.0 + 1.5 * etasq + eeta * (4.0 + etasq))
                + 0.375 * J2 * tsi / psisq * con41 * (8.0 + 3.0 * etasq * (8.0 + etasq)));
        let cc1 = el.bstar * cc2;
        let cc3 = if ecco > 1.0e-4 {
            -2.0 * coef * tsi * j3oj2 * no_unkozai * sinio / ecco
        } else {
            0.0
        };
        let x1mth2 = 1.0 - cosio2;
        let cc4 = 2.0
            * no_unkozai
            * coef1
            * ao
            * omeosq
            * (eta * (2.0 + 0.5 * etasq) + ecco * (0.5 + 2.0 * etasq)
                - J2 * tsi / (ao * psisq)
                    * (-3.0 * con41 * (1.0 - 2.0 * eeta + etasq * (1.5 - 0.5 * eeta))
                        + 0.75
                            * x1mth2
                            * (2.0 * etasq - eeta * (1.0 + etasq))
                            * (2.0 * el.argpo).cos()));
        let cc5 = 2.0 * coef1 * ao * omeosq * (1.0 + 2.75 * (etasq + eeta) + eeta * etasq);
        let cosio4 = cosio2 * cosio2;
        let temp1 = 1.5 * J2 * pinvsq * no_unkozai;
        let temp2 = 0.5 * temp1 * J2 * pinvsq;
        let temp3 = -0.46875 * J4 * pinvsq * pinvsq * no_unkozai;
        let mdot = no_unkozai
            + 0.5 * temp1 * rteosq * con41
            + 0.0625 * temp2 * rteosq * (13.0 - 78.0 * cosio2 + 137.0 * cosio4);
        let argpdot = -0.5 * temp1 * con42
            + 0.0625 * temp2 * (7.0 - 114.0 * cosio2 + 395.0 * cosio4)
            + temp3 * (3.0 - 36.0 * cosio2 + 49.0 * cosio4);
        let xhdot1 = -temp1 * cosio;
        let nodedot = xhdot1
            + (0.5 * temp2 * (4.0 - 19.0 * cosio2) + 2.0 * temp3 * (3.0 - 7.0 * cosio2)) * cosio;
        let omgcof = el.bstar * cc3 * el.argpo.cos();
        let xmcof = if ecco > 1.0e-4 {
            -x2o3 * coef * el.bstar / eeta
        } else {
            0.0
        };
        let nodecf = 3.5 * omeosq * xhdot1 * cc1;
        let t2cof = 1.5 * cc1;
        let xlcof = if (cosio + 1.0).abs() > 1.5e-12 {
            -0.25 * j3oj2 * sinio * (3.0 + 5.0 * cosio) / (1.0 + cosio)
        } else {
            -0.25 * j3oj2 * sinio * (3.0 + 5.0 * cosio) / 1.5e-12
        };
        let aycof = -0.5 * j3oj2 * sinio;
        let delmo = (1.0 + eta * el.mo.cos()).powi(3);
        let sinmao = el.mo.sin();
        let x7thm1 = 7.0 * cosio2 - 1.0;
        let (mut d2, mut d3, mut d4, mut t3cof, mut t4cof, mut t5cof) =
            (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        if !isimp {
            let cc1sq = cc1 * cc1;
            d2 = 4.0 * ao * tsi * cc1sq;
            let temp = d2 * tsi * cc1 / 3.0;
            d3 = (17.0 * ao + sfour) * temp;
            d4 = 0.5 * temp * ao * tsi * (221.0 * ao + 31.0 * sfour) * cc1;
            t3cof = d2 + 2.0 * cc1sq;
            t4cof = 0.25 * (3.0 * d3 + cc1 * (12.0 * d2 + 10.0 * cc1sq));
            t5cof = 0.2
                * (3.0 * d4 + 12.0 * cc1 * d3 + 6.0 * d2 * d2 + 15.0 * cc1sq * (2.0 * d2 + cc1sq));
        }
        Ok(Sgp4 {
            el: el.clone(),
            isimp,
            aycof,
            con41,
            cc1,
            cc4,
            cc5,
            d2,
            d3,
            d4,
            delmo,
            eta,
            argpdot,
            omgcof,
            sinmao,
            t2cof,
            t3cof,
            t4cof,
            t5cof,
            x1mth2,
            x7thm1,
            mdot,
            nodedot,
            xlcof,
            xmcof,
            nodecf,
            no_unkozai,
            xke,
        })
    }

    pub fn elements(&self) -> &Elements {
        &self.el
    }

    /// Position (km) and velocity (km/s) in TEME at `tsince` minutes after the epoch (negative: before it).
    pub fn propagate(&self, tsince: f64) -> Result<([f64; 3], [f64; 3]), Failure> {
        let x2o3 = 2.0 / 3.0;
        let vkmpersec = RADIUS_EARTH_KM * self.xke / 60.0;
        let t = tsince;
        let xmdf = self.el.mo + self.mdot * t;
        let argpdf = self.el.argpo + self.argpdot * t;
        let nodedf = self.el.nodeo + self.nodedot * t;
        let mut argpm = argpdf;
        let mut mm = xmdf;
        let t2 = t * t;
        let nodem = nodedf + self.nodecf * t2;
        let mut tempa = 1.0 - self.cc1 * t;
        let mut tempe = self.el.bstar * self.cc4 * t;
        let mut templ = self.t2cof * t2;
        if !self.isimp {
            let delomg = self.omgcof * t;
            let delmtemp = 1.0 + self.eta * xmdf.cos();
            let delm = self.xmcof * (delmtemp.powi(3) - self.delmo);
            let temp = delomg + delm;
            mm = xmdf + temp;
            argpm = argpdf - temp;
            let (t3, t4) = (t2 * t, t2 * t * t);
            tempa = tempa - self.d2 * t2 - self.d3 * t3 - self.d4 * t4;
            tempe += self.el.bstar * self.cc5 * (mm.sin() - self.sinmao);
            templ += self.t3cof * t3 + t4 * (self.t4cof + t * self.t5cof);
        }
        let nm0 = self.no_unkozai;
        let am = (self.xke / nm0).powf(x2o3) * tempa * tempa;
        let nm = self.xke / am.powf(1.5);
        let mut em = self.el.ecco - tempe;
        if !(-0.001..1.0).contains(&em) || !am.is_finite() || am <= 0.0 {
            return Err(Failure::Eccentricity);
        }
        if em < 1.0e-6 {
            em = 1.0e-6;
        }
        mm += self.no_unkozai * templ;
        let mut xlm = mm + argpm + nodem;
        let nodem = nodem % TWO_PI;
        argpm %= TWO_PI;
        xlm %= TWO_PI;
        mm = (xlm - argpm - nodem) % TWO_PI;
        let inclm = self.el.inclo;
        let (sinim, cosim) = inclm.sin_cos();
        let (ep, xincp, argpp, omegap, mp) = (em, inclm, argpm, nodem, mm);
        let (sinip, cosip) = (sinim, cosim);

        // long-period periodics
        let axnl = ep * argpp.cos();
        let temp = 1.0 / (am * (1.0 - ep * ep));
        let aynl = ep * argpp.sin() + temp * self.aycof;
        let xl = mp + argpp + omegap + temp * self.xlcof * axnl;

        // Kepler's equation in the form of the report
        let u = (xl - omegap) % TWO_PI;
        let mut eo1 = u;
        let (mut sineo1, mut coseo1) = (0.0, 1.0);
        for _ in 0..10 {
            (sineo1, coseo1) = eo1.sin_cos();
            let denom = 1.0 - coseo1 * axnl - sineo1 * aynl;
            let mut step = (u - aynl * coseo1 + axnl * sineo1 - eo1) / denom;
            if step.abs() >= 0.95 {
                step = 0.95 * step.signum();
            }
            eo1 += step;
            if step.abs() < 1.0e-12 {
                (sineo1, coseo1) = eo1.sin_cos();
                break;
            }
        }

        // short-period periodics
        let ecose = axnl * coseo1 + aynl * sineo1;
        let esine = axnl * sineo1 - aynl * coseo1;
        let el2 = axnl * axnl + aynl * aynl;
        let pl = am * (1.0 - el2);
        if pl < 0.0 {
            return Err(Failure::SemiLatusRectum);
        }
        let rl = am * (1.0 - ecose);
        let rdotl = am.sqrt() * esine / rl;
        let rvdotl = pl.sqrt() / rl;
        let betal = (1.0 - el2).sqrt();
        let temp = esine / (1.0 + betal);
        let sinu = am / rl * (sineo1 - aynl - axnl * temp);
        let cosu = am / rl * (coseo1 - axnl + aynl * temp);
        let mut su = sinu.atan2(cosu);
        let sin2u = (cosu + cosu) * sinu;
        let cos2u = 1.0 - 2.0 * sinu * sinu;
        let temp = 1.0 / pl;
        let temp1 = 0.5 * J2 * temp;
        let temp2 = temp1 * temp;
        let mrt = rl * (1.0 - 1.5 * temp2 * betal * self.con41) + 0.5 * temp1 * self.x1mth2 * cos2u;
        su -= 0.25 * temp2 * self.x7thm1 * sin2u;
        let xnode = omegap + 1.5 * temp2 * cosip * sin2u;
        let xinc = xincp + 1.5 * temp2 * cosip * sinip * cos2u;
        let mvt = rdotl - nm * temp1 * self.x1mth2 * sin2u / self.xke;
        let rvdot = rvdotl + nm * temp1 * (self.x1mth2 * cos2u + 1.5 * self.con41) / self.xke;

        // the orientation vectors
        let (sinsu, cossu) = su.sin_cos();
        let (snod, cnod) = xnode.sin_cos();
        let (sini, cosi) = xinc.sin_cos();
        let (xmx, xmy) = (-snod * cosi, cnod * cosi);
        let ux = [
            xmx * sinsu + cnod * cossu,
            xmy * sinsu + snod * cossu,
            sini * sinsu,
        ];
        let vx = [
            xmx * cossu - cnod * sinsu,
            xmy * cossu - snod * sinsu,
            sini * cossu,
        ];
        if mrt < 1.0 || !mrt.is_finite() {
            return Err(Failure::Decayed);
        }
        let mr = mrt * RADIUS_EARTH_KM;
        let r = [mr * ux[0], mr * ux[1], mr * ux[2]];
        let v = [
            (mvt * ux[0] + rvdot * vx[0]) * vkmpersec,
            (mvt * ux[1] + rvdot * vx[1]) * vkmpersec,
            (mvt * ux[2] + rvdot * vx[2]) * vkmpersec,
        ];
        if r.iter().chain(v.iter()).all(|c| c.is_finite()) {
            Ok((r, v))
        } else {
            Err(Failure::Eccentricity)
        }
    }
}
