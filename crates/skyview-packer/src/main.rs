//! skyview-packer fetch|fetch-images|fetch-hips|build, see docs/data-sources.md.
use serde_json::Value;
use skyview_core::packfmt::sha256_hex;
use skyview_packer::*;
use std::path::{Path, PathBuf};
use std::process::Command;

fn arg(a: &[String], k: &str) -> Option<String> {
    a.iter()
        .position(|x| x == k)
        .and_then(|i| a.get(i + 1))
        .cloned()
}

fn downloads(doc: &Value) -> Vec<(String, String, String)> {
    let mut v = Vec::new();
    for s in doc["sources"].as_array().into_iter().flatten() {
        for d in s["downloads"].as_array().into_iter().flatten() {
            let g = |k: &str| d[k].as_str().unwrap_or("").to_string();
            v.push((g("file"), g("url"), g("sha256")));
        }
    }
    v
}

/// Where the mirrored source files are (ADR 0015): `--mirror URL` or `SKYVIEW_MIRROR` (a folder with `file://` works too, for tests), else
/// the release named in sources.json (`mirror.repo`, `mirror.tag`). None with `--upstream-only` (refreshing: the point is to ask the
/// original source) and with `--record` (a new source has no mirror yet).
fn mirror_base(doc: &Value, a: &[String]) -> Option<String> {
    if a.iter().any(|x| x == "--upstream-only" || x == "--record") {
        return None;
    }
    if let Some(u) = arg(a, "--mirror").or_else(|| {
        std::env::var("SKYVIEW_MIRROR")
            .ok()
            .filter(|v| !v.is_empty())
    }) {
        return Some(u.trim_end_matches('/').to_string());
    }
    let m = doc.get("mirror")?;
    Some(format!(
        "https://github.com/{}/releases/download/{}",
        m["repo"].as_str()?,
        m["tag"].as_str()?
    ))
}

/// Ask the mirror for `file`; true when it was written to `dest`. Any answer other than the file (no release yet, no such asset, a
/// network error after retries) is "not there": the caller says so and uses the upstream URL. A file that IS there is checked by
/// the caller against the pinned hash, and a mismatch is an error, never a fallback.
fn from_mirror(base: &str, file: &str, dest: &Path) -> bool {
    let part = dest.with_extension("mirror-part");
    let ok = Command::new("curl")
        .args([
            "-fsSL",
            "--retry",
            "3",
            "--retry-delay",
            "3",
            "--connect-timeout",
            "30",
            "-A",
            "skyview-packer",
            "-o",
        ])
        .arg(&part)
        .arg(format!("{base}/{file}"))
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok && std::fs::rename(&part, dest).is_ok() {
        return true;
    }
    let _ = std::fs::remove_file(&part);
    false
}

fn run() -> Res<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let sources_path =
        PathBuf::from(arg(&a, "--sources").unwrap_or("tools/pack/sources.json".into()));
    let cache = PathBuf::from(arg(&a, "--cache").unwrap_or(".cache/skyview-pack".into()));
    // the DSS cutouts can live in a folder of their own (a separate CI cache): --cutouts
    let cutouts =
        PathBuf::from(arg(&a, "--cutouts").unwrap_or_else(|| cache.display().to_string()));
    let mut doc: Value =
        serde_json::from_slice(&std::fs::read(&sources_path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    match a.first().map(String::as_str) {
        Some("fetch") => {
            std::fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
            let record = a.iter().any(|x| x == "--record");
            let mirror = mirror_base(&doc, &a);
            for (file, url, sha) in downloads(&doc) {
                let p = cache.join(&file);
                let mut from_release = false;
                if !p.exists() {
                    if let Some(m) = &mirror {
                        from_release = from_mirror(m, &file, &p);
                        if !from_release {
                            println!("the mirror has no {file}: using the upstream URL");
                        }
                    }
                }
                if !p.exists() {
                    // the mirror answers 504 now and then under load: retry (also on HTTP errors) and write a partial file first
                    let part = cache.join(format!("{file}.part"));
                    let st = Command::new("curl")
                        .args(["-fsSL", "--retry", "8", "--retry-all-errors", "--retry-delay", "10", "--connect-timeout", "30", "-A", "skyview-packer", "-o"])
                        .arg(&part)
                        .arg(&url)
                        .status()
                        .map_err(|e| e.to_string())?;
                    if !st.success() {
                        return Err(format!("download of {url} failed"));
                    }
                    std::fs::rename(&part, &p).map_err(|e| e.to_string())?;
                }
                let got = sha256_hex(&std::fs::read(&p).map_err(|e| e.to_string())?);
                if sha.is_empty() && record {
                    for s in doc["sources"].as_array_mut().into_iter().flatten() {
                        for d in s["downloads"].as_array_mut().into_iter().flatten() {
                            if d["file"] == file.as_str() {
                                d["sha256"] = got.clone().into();
                            }
                        }
                    }
                    println!("recorded {file} {got}");
                } else if sha != got {
                    if from_release {
                        // a bad file is never kept or used: the next run asks again
                        let _ = std::fs::remove_file(&p);
                        return Err(format!("{file}: the mirror's copy has sha256 {got}, sources.json pins {sha}; refusing it"));
                    }
                    return Err(format!("{file}: sha256 {got} differs from sources.json ({sha}); use --record only for a new source"));
                } else {
                    println!("ok {file} {got}{}", if from_release { " (mirror)" } else { "" });
                }
            }
            if record {
                let mut t = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
                t.push('\n');
                std::fs::write(&sources_path, t).map_err(|e| e.to_string())?;
            }
            Ok(())
        }
        Some("fetch-images") => {
            // the DSS2 red cutouts of the plan, one request at a time, politely; results go into the cache as gzip files and
            // into the list (tools/pack/dss2-red-cutouts.json) with the sha256 of the decompressed FITS
            let record = a.iter().any(|x| x == "--record");
            let skip_missing = a.iter().any(|x| x == "--skip-missing");
            let src = source(&doc, "dss2-red")?;
            let list_path = PathBuf::from(
                src["cutouts"].as_str().ok_or("dss2-red has no \"cutouts\" list")?,
            );
            let pause = std::time::Duration::from_millis(src["service"]["pause_ms"].as_u64().unwrap_or(1500));
            let read = |n: &str| std::fs::read_to_string(cache.join(n)).map_err(|e| format!("{n}: {e} (run fetch first)"));
            let mut objs = parse_openngc(&read("OpenNGC-NGC.csv")?)?;
            objs.extend(parse_openngc(&read("OpenNGC-addendum.csv")?)?);
            let targets = images::plan(&objs);
            let mut list: Value = std::fs::read(&list_path)
                .ok()
                .and_then(|b| serde_json::from_slice(&b).ok())
                .unwrap_or_else(|| serde_json::json!({"survey": images::SURVEY, "cutouts": []}));
            std::fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
            println!("{} targets", targets.len());
            let mut fetched = 0;
            let mirror = mirror_base(&doc, &a);
            for t in &targets {
                let known = list["cutouts"].as_array().and_then(|l| l.iter().find(|e| e["file"] == t.file.as_str())).cloned();
                if known.as_ref().is_some_and(|e| e.get("missing").is_some()) {
                    println!("skip {} (recorded as missing)", t.file);
                    continue;
                }
                std::fs::create_dir_all(&cutouts).map_err(|e| e.to_string())?;
                let p = cutouts.join(&t.file);
                let mut from_release = false;
                if !p.exists() && known.is_some() {
                    if let Some(m) = &mirror {
                        from_release = from_mirror(m, &t.file, &p);
                        if !from_release {
                            println!("the mirror has no {}: using the service", t.file);
                        }
                    }
                }
                if !p.exists() {
                    if fetched > 0 {
                        std::thread::sleep(pause);
                    }
                    fetched += 1;
                    let part = cutouts.join(format!("{}.part", t.file));
                    let st = Command::new("curl")
                        .args(["-fsSL", "--retry", "5", "--retry-all-errors", "--retry-delay", "20", "--connect-timeout", "30", "--max-time", "600", "-A", images::USER_AGENT, "-o"])
                        .arg(&part)
                        .arg(&t.url)
                        .status()
                        .map_err(|e| e.to_string())?;
                    let got = if st.success() {
                        std::fs::read(&part).map_err(|e| e.to_string()).and_then(|b| images::gunzip(&b)).and_then(|f| images::parse_fits(&f).map(|_| f))
                    } else {
                        Err(format!("download failed ({st})"))
                    };
                    let _ = std::fs::remove_file(&part);
                    match got {
                        Ok(fits) => std::fs::write(&p, images::gzip(&fits)).map_err(|e| e.to_string())?,
                        Err(e) if skip_missing && record => {
                            println!("missing {} : {e}", t.file);
                            list["cutouts"].as_array_mut().unwrap().push(serde_json::json!({"file": t.file, "name": t.names[0], "url": t.url, "missing": e}));
                            continue;
                        }
                        Err(e) => return Err(format!("{}: {e} (use --skip-missing with --record to note it)", t.file)),
                    }
                }
                let fits = match images::gunzip(&std::fs::read(&p).map_err(|e| e.to_string())?) {
                    Ok(f) => f,
                    Err(e) => {
                        if from_release {
                            let _ = std::fs::remove_file(&p);
                        }
                        return Err(format!("{}: {e}", t.file));
                    }
                };
                let got = sha256_hex(&fits);
                match known {
                    Some(e) if e["sha256"] == got.as_str() => println!("ok {} {got}{}", t.file, if from_release { " (mirror)" } else { "" }),
                    Some(e) => {
                        if from_release {
                            let _ = std::fs::remove_file(&p);
                        }
                        return Err(format!("{}: sha256 {got} differs from the list ({}){}", t.file, e["sha256"], if from_release { "; the mirror's copy is refused" } else { "" }));
                    }
                    None if record => {
                        list["cutouts"].as_array_mut().unwrap().push(serde_json::json!({"file": t.file, "name": t.names[0], "url": t.url, "sha256": got}));
                        println!("recorded {} {got}", t.file);
                    }
                    None => return Err(format!("{}: not in the list; use --record for a new set", t.file)),
                }
            }
            if record {
                list["cutouts"].as_array_mut().unwrap().sort_by(|x, y| x["file"].as_str().cmp(&y["file"].as_str()));
                let mut t = serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?;
                t.push('\n');
                std::fs::write(&list_path, t).map_err(|e| e.to_string())?;
            }
            Ok(())
        }
        Some("fetch-hips") => {
            // the CDS DSS2 colour HiPS: every tile of order 3 (512-pixel JPEG), then the finer tiles the detail regions are made from
            // (`--regions FILE`); sequential and polite, into <cache>/hips/dss2c/, pinned per tile in tools/pack/dss2-color-hips.json
            let record = a.iter().any(|x| x == "--record");
            let pause = std::time::Duration::from_millis(arg(&a, "--pause-ms").map_or(Ok(1000), |v| v.parse().map_err(|_| "bad --pause-ms".to_string()))?);
            let list_path = PathBuf::from(arg(&a, "--list").unwrap_or_else(|| "tools/pack/dss2-color-hips.json".into()));
            let dir = cache.join("hips").join("dss2c");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let base = "https://alasky.cds.unistra.fr/DSS/DSSColor";
            let mut list: Value = std::fs::read(&list_path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| {
                serde_json::json!({"survey": "CDS DSS2 colour (HiPS)", "base_url": base, "tile_w": 512, "format": "jpeg", "tiles": []})
            });
            let known: std::collections::HashMap<(u64, u64), String> = list["tiles"].as_array().into_iter().flatten().filter_map(|t| Some(((t["order"].as_u64().unwrap_or(3), t["npix"].as_u64()?), t["sha256"].as_str()?.to_string()))).collect();
            // the tiles wanted: all of order 3, and the source tiles of the regions
            let mut want: Vec<(u32, u32)> = (0..skyview_core::healpix::npix(3) as u32).map(|n| (3, n)).collect();
            if let Some(rp) = arg(&a, "--regions") {
                let rdoc: Value = serde_json::from_slice(&std::fs::read(&rp).map_err(|e| format!("{rp}: {e}"))?).map_err(|e| e.to_string())?;
                let regs = regions::parse(&rdoc, &framing_targets(&cache)?)?;
                let mut extra = std::collections::BTreeSet::new();
                for (o, tiles_) in regions::plan(&regs) {
                    for p in tiles_.keys() {
                        let (k, n) = regions::source_of(o, *p);
                        if k > 3 {
                            extra.insert((k, n));
                        }
                    }
                }
                want.extend(extra);
            }
            let total = want.len();
            let mut fetched = 0;
            let mut tiles: Vec<Value> = Vec::new();
            let mirror = mirror_base(&doc, &a);
            for (i, &(k, n)) in want.iter().enumerate() {
                let file = format!("Npix{n}.jpg");
                let p = if k == 3 { dir.join(&file) } else { dir.join(format!("Norder{k}")).join(&file) };
                std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
                if !p.exists() {
                    if let (Some(m), true) = (&mirror, known.contains_key(&(k as u64, n as u64))) {
                        from_mirror(m, &format!("dss2c-o{k}-{file}"), &p);
                    }
                }
                if !p.exists() {
                    if fetched > 0 {
                        std::thread::sleep(pause);
                    }
                    fetched += 1;
                    let url = format!("{base}/Norder{k}/Dir{}/{file}", (n / 10000) * 10000);
                    let part = p.with_extension("part");
                    let st = Command::new("curl")
                        .args(["-fsSL", "--retry", "5", "--retry-all-errors", "--retry-delay", "20", "--connect-timeout", "30", "--max-time", "300", "-A", images::USER_AGENT, "-o"])
                        .arg(&part)
                        .arg(&url)
                        .status()
                        .map_err(|e| e.to_string())?;
                    if !st.success() {
                        let _ = std::fs::remove_file(&part);
                        return Err(format!("download of {url} failed"));
                    }
                    std::fs::rename(&part, &p).map_err(|e| e.to_string())?;
                }
                let got = sha256_hex(&std::fs::read(&p).map_err(|e| e.to_string())?);
                match known.get(&(k as u64, n as u64)) {
                    Some(h) if *h != got => return Err(format!("order {k} {file}: sha256 {got} differs from the list ({h})")),
                    None if !record => return Err(format!("order {k} {file}: not in the list; use --record for a new set")),
                    _ => {}
                }
                tiles.push(serde_json::json!({"order": k, "npix": n, "sha256": got}));
                if i % 50 == 0 {
                    println!("{i}/{total}");
                }
            }
            if record {
                list["tiles"] = Value::Array(tiles);
                let mut t = serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?;
                t.push('\n');
                std::fs::write(&list_path, t).map_err(|e| e.to_string())?;
            }
            println!("{total} tiles ok ({fetched} fetched)");
            Ok(())
        }
        Some("tiles-test") => {
            // the tile files from the cached CDS tiles: the whole-sky base to `--base-order` (default 4) at `--width` (64), plus the
            // detail regions of `--regions FILE`; prints the size per region. Into `--out` (an experiment; `build` does the same).
            let out = PathBuf::from(arg(&a, "--out").ok_or("--out <folder>")?);
            let order: u32 = arg(&a, "--base-order").map_or(Ok(regions::BASE_ORDER), |v| v.parse().map_err(|_| "bad --base-order".to_string()))?;
            let w: usize = arg(&a, "--width").map_or(Ok(regions::TILE_W), |v| v.parse().map_err(|_| "bad --width".to_string()))?;
            let q: f32 = arg(&a, "--quality").map_or(Ok(60.0), |v| v.parse().map_err(|_| "bad --quality".to_string()))?;
            let rdoc: Option<Value> = match arg(&a, "--regions") {
                Some(rp) => Some(serde_json::from_slice(&std::fs::read(&rp).map_err(|e| format!("{rp}: {e}"))?).map_err(|e| e.to_string())?),
                None => None,
            };
            let regs = match &rdoc {
                Some(d) => regions::parse(d, &framing_targets(&cache)?)?,
                None => vec![],
            };
            let files = tile_files(&cache, order, w, q, &regs, true)?;
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            for (f, b) in files {
                println!("{:>10} {f}", b.len());
                std::fs::write(out.join(f), b).map_err(|e| e.to_string())?;
            }
            Ok(())
        }
        Some("build") => {
            let out = PathBuf::from(arg(&a, "--out").ok_or("--out <folder> is required")?);
            // every download must be present and match its recorded sha256, or the build stops
            let dl = downloads(&doc);
            for (file, _, sha) in &dl {
                if sha.is_empty() {
                    return Err(format!("{file}: no sha256 in sources.json (run fetch --record once)"));
                }
                let got = sha256_hex(&std::fs::read(cache.join(file)).map_err(|e| format!("{file}: {e} (run fetch)"))?);
                if &got != sha {
                    return Err(format!("{file}: sha256 mismatch"));
                }
            }
            let star_catalogue = match (arg(&a, "--star-catalogue"), arg(&a, "--star-source")) {
                (Some(p), Some(id)) => Some((id, std::fs::read_to_string(p).map_err(|e| e.to_string())?)),
                (None, None) => None,
                _ => return Err("--star-catalogue and --star-source go together".into()),
            };
            let synthetic = arg(&a, "--synthetic-stars");
            let n: usize = synthetic.as_deref().map_or(Ok(130_000), |v| v.parse().map_err(|_| "bad --synthetic-stars".to_string()))?;
            let file = |name: &str| std::fs::read(if name.starts_with("dss2r-") { cutouts.join(name) } else { cache.join(name) }).map_err(|e| format!("{name}: {e}"));
            let real = synthetic.is_none() && star_catalogue.is_none();
            // the sky pictures: with the real stars, unless --no-images; the cutout list must be there
            let list: Option<Value> = if real && !a.iter().any(|x| x == "--no-images") {
                let p = source(&doc, "dss2-red")?["cutouts"].as_str().ok_or("dss2-red has no cutout list")?.to_string();
                Some(serde_json::from_slice(&std::fs::read(&p).map_err(|e| format!("{p}: {e}"))?).map_err(|e| e.to_string())?)
            } else {
                None
            };
            let quality: f32 = arg(&a, "--webp-quality").map_or(Ok(images::DEFAULT_QUALITY), |v| v.parse().map_err(|_| "bad --webp-quality".to_string()))?;
            let files = build(&Inputs { sources: &doc, file: &file, star_catalogue: star_catalogue.clone(), synthetic_count: n, esa_stars: real, allow_non_commercial: a.iter().any(|x| x == "--allow-non-commercial"), images: list.as_ref().map(|l| (l, quality)) })?;
            if out.exists() {
                std::fs::remove_dir_all(&out).map_err(|e| e.to_string())?;
            }
            for (p, b) in &files {
                let path: &Path = &out.join(p);
                std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
                std::fs::write(path, b).map_err(|e| e.to_string())?;
                println!("{:>9} {}", b.len(), p);
            }
            Ok(())
        }
        _ => Err("usage: skyview-packer fetch [--record] [--upstream-only] [--mirror URL] | fetch-hips [--record] [--order 3] [--pause-ms 1000] (the CDS DSS2 colour tiles; slow, polite) | fetch-images [--record] [--skip-missing] [--upstream-only] [--cutouts DIR] (the DSS2 red cutouts; slow, polite) | build --out DIR --allow-non-commercial [--no-images] [--webp-quality Q]   (real ESA stars and DSS pictures; refuses without the flag) | build --out DIR --synthetic-stars N   (placeholder field, tests) | build --out DIR --star-catalogue CSV --star-source ID  (--sources, --cache)".into()),
    }
}

/// The framing targets (Messier, Caldwell, planetary nebulae) from the cached OpenNGC files.
fn framing_targets(cache: &Path) -> Result<Vec<images::Target>, String> {
    let read = |n: &str| {
        std::fs::read_to_string(cache.join(n)).map_err(|e| format!("{n}: {e} (run fetch first)"))
    };
    let mut objs = parse_openngc(&read("OpenNGC-NGC.csv")?)?;
    objs.extend(parse_openngc(&read("OpenNGC-addendum.csv")?)?);
    Ok(images::plan(&objs))
}

/// The tile files: (name, bytes). Prints what each region costs when `report`.
fn tile_files(
    cache: &Path,
    base_order: u32,
    w: usize,
    q: f32,
    regs: &[regions::Region],
    report: bool,
) -> Result<Vec<(String, Vec<u8>)>, String> {
    let dir = cache.join("hips").join("dss2c");
    let jpeg = |k: u32, n: u32| {
        let p = if k == 3 {
            dir.join(format!("Npix{n}.jpg"))
        } else {
            dir.join(format!("Norder{k}")).join(format!("Npix{n}.jpg"))
        };
        std::fs::read(&p).map_err(|e| format!("{}: {e} (run fetch-hips)", p.display()))
    };
    let base = hips::build(&jpeg, base_order, w, q)?;
    let plan = regions::plan(regs);
    let det = hips::build_regions(&jpeg, &plan, w, q)?;
    if report {
        let mut per: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
        for t in &det {
            let e = per
                .entry(t.region.split(':').next().unwrap_or("").to_string())
                .or_default();
            e.0 += 1;
            e.1 += t.bytes.len();
        }
        let bb: usize = base.iter().map(|t| t.2.len()).sum();
        println!(
            "base: orders 0-{base_order}, {} tiles, {bb} bytes",
            base.len()
        );
        for (r, (n, b)) in &per {
            println!("region {r}: {n} tiles, {b} bytes");
        }
        println!(
            "detail total: {} tiles, {} bytes",
            det.len(),
            det.iter().map(|t| t.bytes.len()).sum::<usize>()
        );
    }
    let mut out = vec![(
        "tiles-dss2c-0.svt".to_string(),
        skyview_core::packfmt::tiles::write(0, base_order as u8, w as u16, &base),
    )];
    if !det.is_empty() {
        let omin = det.iter().map(|t| t.order).min().unwrap();
        let omax = det.iter().map(|t| t.order).max().unwrap();
        let tl: Vec<(u8, u32, Vec<u8>)> = det
            .into_iter()
            .map(|t| (t.order, t.npix, t.bytes))
            .collect();
        out.push((
            "tiles-dss2c-1.svt".to_string(),
            skyview_core::packfmt::tiles::write(omin, omax, w as u16, &tl),
        ));
    }
    Ok(out)
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
