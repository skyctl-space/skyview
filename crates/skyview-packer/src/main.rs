//! skyview-packer fetch|fetch-images|fetch-hips|fetch-colour|build, see docs/data-sources.md.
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
        // the pack index (ADR 0017, docs/pack-index.md): index-add --pack DIR [--index FILE] writes the entry of DIR/manifest.json;
        // index-check --pack DIR [--index FILE] fails unless the index lists exactly that manifest (CI and package-demo.sh run it)
        Some(cmd @ ("index-add" | "index-check")) => {
            use skyview_core::packfmt::{IndexEntry, PackIndex};
            let dir = PathBuf::from(arg(&a, "--pack").ok_or("--pack DIR is required")?);
            let ixp = PathBuf::from(arg(&a, "--index").unwrap_or("tools/pack/pack-index.json".into()));
            let m = std::fs::read(dir.join("manifest.json")).map_err(|e| format!("{}: {e}", dir.display()))?;
            let mut ix = match std::fs::read(&ixp) {
                Ok(b) => PackIndex::parse(&b).map_err(|e| format!("{}: {e}", ixp.display()))?,
                Err(_) if cmd == "index-add" => PackIndex::new(vec![]),
                Err(e) => return Err(format!("{}: {e}", ixp.display())),
            };
            if cmd == "index-check" {
                let e = ix.verify_manifest(&m, None, false).map_err(|e| e.to_string())?;
                println!("ok {} {}", e.pack_version, e.manifest_sha256);
            } else {
                let e = IndexEntry::for_manifest(&m).map_err(|e| e.to_string())?;
                println!("{} {} {} bytes", e.pack_version, e.manifest_sha256, e.total_bytes);
                ix.add(e);
                std::fs::write(&ixp, ix.to_json()).map_err(|e| e.to_string())?;
            }
            Ok(())
        }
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
                        // the mirror answers an error now and then under load (curl's own retries are not always enough, and the live service may
                        // answer with other bytes than the pinned ones, which would stop the build): ask again a few times before the service
                        for attempt in 0..3 {
                            if attempt > 0 {
                                std::thread::sleep(std::time::Duration::from_secs(10));
                            }
                            from_release = from_mirror(m, &t.file, &p);
                            if from_release {
                                break;
                            }
                        }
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
                for (o, tiles_) in regions::plan(&regs, 3) {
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
        Some("fetch-colour") => {
            // the DSS2 colour pack (colour.rs): from the CDS master only, one request at a time, at most 4 a second, each JPEG
            // turned into WebP as it arrives and thrown away. Resumable: a tile that is there is not asked for again.
            let out = PathBuf::from(arg(&a, "--out").ok_or("--out <folder>")?);
            let record = a.iter().any(|x| x == "--record");
            let dry = a.iter().any(|x| x == "--dry-run");
            let base: u32 = arg(&a, "--base-order").map_or(Ok(colour::BASE_ORDER), |v| v.parse().map_err(|_| "bad --base-order".to_string()))?;
            let detail: u32 = arg(&a, "--detail-order").map_or(Ok(colour::DETAIL_ORDER), |v| v.parse().map_err(|_| "bad --detail-order".to_string()))?;
            let q: f32 = arg(&a, "--quality").map_or(Ok(colour::WEBP_QUALITY), |v| v.parse().map_err(|_| "bad --quality".to_string()))?;
            let rp = arg(&a, "--regions").unwrap_or_else(|| "tools/pack/detail-regions.json".into());
            let rdoc: Value = serde_json::from_slice(&std::fs::read(&rp).map_err(|e| format!("{rp}: {e}"))?).map_err(|e| e.to_string())?;
            let circles: Vec<(f64, f64, f64)> = regions::parse(&rdoc, &framing_targets(&cache)?)?.iter().map(|r| (r.ra_deg, r.dec_deg, r.radius_deg)).collect();
            let set = colour::tiles(base, detail, &circles);
            for o in 0..=detail.max(base) {
                println!("order {o}: {} tiles", set.iter().filter(|t| t.0 == o).count());
            }
            if dry {
                return Ok(());
            }
            fetch_colour(&out, &set, &PathBuf::from(arg(&a, "--list").unwrap_or_else(|| "tools/pack/dss2-color-hips.json".into())), arg(&a, "--jpeg-cache").map(PathBuf::from), q, record)?;
            let bytes: u64 = set.iter().filter_map(|t| std::fs::metadata(out.join(colour::path(t.0, t.1, "webp"))).ok()).map(|m| m.len()).sum();
            let write = |n: &str, b: &[u8]| std::fs::write(out.join(n), b).map_err(|e| format!("{n}: {e}"));
            write("manifest.json", colour::manifest(&set, base, bytes, q).as_bytes())?;
            write("properties", colour::properties(detail.max(base)).as_bytes())?;
            let lic = sources_path.parent().unwrap_or(Path::new(".")).join("licenses").join(colour::LICENSE_FILE);
            write(colour::LICENSE_FILE, &std::fs::read(&lic).map_err(|e| format!("{}: {e}", lic.display()))?)?;
            println!("colour pack {}: {} tiles, {bytes} bytes of WebP", out.display(), set.len());
            Ok(())
        }
        Some("fetch-gaia") => {
            // ESA's Gaia all-sky colour image (one file, 193 MB), into <cache>/gaia/, checked against the pinned sha256
            let dir = cache.join("gaia");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let p = dir.join(GAIA_FILE);
            if !p.exists() {
                if let Some(m) = mirror_base(&doc, &a) {
                    if !from_mirror(&m, GAIA_FILE, &p) {
                        println!("the mirror has no {GAIA_FILE}: using ESA's server");
                    }
                }
            }
            if !p.exists() {
                let part = p.with_extension("part");
                let st = Command::new("curl").args(["-fsSL", "--retry", "5", "--retry-all-errors", "--retry-delay", "20", "--connect-timeout", "30", "-A", images::USER_AGENT, "-o"]).arg(&part).arg(GAIA_URL).status().map_err(|e| e.to_string())?;
                if !st.success() {
                    return Err("download of the Gaia image failed".into());
                }
                std::fs::rename(&part, &p).map_err(|e| e.to_string())?;
            }
            let got = sha256_hex(&std::fs::read(&p).map_err(|e| e.to_string())?);
            if got != GAIA_SHA256 {
                let _ = std::fs::remove_file(&p);
                return Err(format!("the Gaia image has sha256 {got}, pinned {GAIA_SHA256}"));
            }
            println!("ok {GAIA_FILE} {got}");
            Ok(())
        }
        Some("build-tiles") => {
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
            let files = tile_files(&doc, &cache, &cutouts, &arg(&a, "--source").unwrap_or("gaia".into()), order, w, q, &regs, true)?;
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            for t in files {
                println!("{:>10} {} ({} tiles, {})", t.bytes.len(), t.path, t.count, t.spdx);
                std::fs::write(out.join(&t.path), t.bytes).map_err(|e| e.to_string())?;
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
            let tiles: Option<Vec<TileOut>> = if real && a.iter().any(|x| x == "--tiles") {
                let rdoc: Value = serde_json::from_slice(&std::fs::read("tools/pack/detail-regions.json").map_err(|e| format!("tools/pack/detail-regions.json: {e}"))?).map_err(|e| e.to_string())?;
                // --no-detail: the Gaia base alone, without the DSS2 red detail tiles (the demo with the colour pack)
                let regs = if a.iter().any(|x| x == "--no-detail") { Vec::new() } else { regions::parse(&rdoc, &framing_targets(&cache)?)? };
                Some(tile_files(&doc, &cache, &cutouts, "gaia", regions::BASE_ORDER, regions::TILE_W, arg(&a, "--tile-quality").map_or(Ok(60.0), |v| v.parse().map_err(|_| "bad --tile-quality".to_string()))?, &regs, false)?)
            } else {
                None
            };
            let files = build(&Inputs { sources: &doc, file: &file, star_catalogue: star_catalogue.clone(), synthetic_count: n, esa_stars: real, allow_non_commercial: a.iter().any(|x| x == "--allow-non-commercial"), images: list.as_ref().map(|l| (l, quality)), tiles: tiles.as_deref() })?;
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
        Some("build-deep") => {
            // the deep star pack (docs/deep-stars.md): its own folder, its own manifest; the base pack is not touched
            let out = PathBuf::from(arg(&a, "--out").ok_or("--out <folder> is required")?);
            for (file, _, sha) in downloads(&doc).iter().filter(|d| d.0 == "hip_main.dat" || d.0.starts_with("tyc2.dat.")) {
                let got = sha256_hex(&std::fs::read(cache.join(file)).map_err(|e| format!("{file}: {e} (run fetch)"))?);
                if sha.is_empty() || &got != sha {
                    return Err(format!("{file}: sha256 mismatch with sources.json"));
                }
            }
            let file = |name: &str| std::fs::read(cache.join(name)).map_err(|e| format!("{name}: {e}"));
            let targets: Vec<(f64, f64)> = framing_targets(&cache)?.iter().map(|t| (t.ra_deg, t.dec_deg)).collect();
            let files = deep::build_deep(&doc, &file, &targets, a.iter().any(|x| x == "--allow-non-commercial"))?;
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
        _ => Err("usage: skyview-packer index-add|index-check --pack DIR [--index tools/pack/pack-index.json] (the pack index, docs/pack-index.md) | fetch [--record] [--upstream-only] [--mirror URL] | fetch-hips [--record] [--order 3] [--pause-ms 1000] (the CDS DSS2 colour tiles; slow, polite) | fetch-colour --out DIR [--record] [--jpeg-cache DIR] [--dry-run] (the DSS2 colour pack, WebP) | fetch-images [--record] [--skip-missing] [--upstream-only] [--cutouts DIR] (the DSS2 red cutouts; slow, polite) | build --out DIR --allow-non-commercial [--no-images] [--tiles [--no-detail]] [--webp-quality Q]   (real ESA stars and DSS pictures; refuses without the flag) | build-deep --out DIR --allow-non-commercial (the optional deep star pack, V 9 to 12, a separate archive) | build --out DIR --synthetic-stars N   (placeholder field, tests) | build --out DIR --star-catalogue CSV --star-source ID  (--sources, --cache)".into()),
    }
}

/// The framing targets (Messier, Caldwell, planetary nebulae) from the cached OpenNGC files.
/// Fetch and convert the tiles that are not there yet. Every JPEG is checked against its pin in `list` (`--record` adds the new ones).
fn fetch_colour(
    out: &Path,
    set: &std::collections::BTreeSet<(u32, u32)>,
    list_path: &Path,
    jpeg_cache: Option<PathBuf>,
    q: f32,
    record: bool,
) -> Result<(), String> {
    let mut list: Value = serde_json::from_slice(
        &std::fs::read(list_path).map_err(|e| format!("{}: {e}", list_path.display()))?,
    )
    .map_err(|e| e.to_string())?;
    let mut pins: std::collections::BTreeMap<(u32, u32), String> = list["tiles"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            Some((
                (
                    t["order"].as_u64().unwrap_or(3) as u32,
                    t["npix"].as_u64()? as u32,
                ),
                t["sha256"].as_str()?.to_string(),
            ))
        })
        .collect();
    let tmp = out.join("tmp");
    let todo: Vec<(u32, u32)> = set
        .iter()
        .copied()
        .filter(|t| !out.join(colour::path(t.0, t.1, "webp")).exists())
        .collect();
    println!(
        "{} tiles to fetch, {} there",
        todo.len(),
        set.len() - todo.len()
    );
    let save = |list: &mut Value,
                pins: &std::collections::BTreeMap<(u32, u32), String>|
     -> Result<(), String> {
        list["tiles"] = pins
            .iter()
            .map(|(t, h)| serde_json::json!({"order": t.0, "npix": t.1, "sha256": h}))
            .collect();
        let mut t = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
        t.push('\n');
        std::fs::write(list_path, t).map_err(|e| e.to_string())
    };
    let mut done = 0;
    for chunk in todo.chunks(20) {
        std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
        let mut jpegs: Vec<PathBuf> = Vec::new();
        let mut curl = Command::new("curl");
        curl.args([
            "-fsS",
            "--rate",
            "4/s",
            "--retry",
            "5",
            "--retry-all-errors",
            "--retry-delay",
            "20",
            "--connect-timeout",
            "30",
            "--max-time",
            "600",
            "-A",
            images::USER_AGENT,
        ]);
        let mut asked = 0;
        for &(o, n) in chunk {
            // an order-3 tile the evaluation cache of `fetch-hips` already has is not asked for again
            if let Some(p) = jpeg_cache
                .as_ref()
                .filter(|_| o == 3)
                .map(|d| d.join(format!("Npix{n}.jpg")))
                .filter(|p| p.exists())
            {
                jpegs.push(p);
                continue;
            }
            let p = tmp.join(format!("o{o}-{n}.jpg"));
            curl.arg("-o").arg(&p).arg(format!(
                "{}/{}",
                colour::SURVEY_URL,
                colour::path(o, n, "jpg")
            ));
            jpegs.push(p);
            asked += 1;
        }
        if asked > 0 && !curl.status().map_err(|e| e.to_string())?.success() {
            return Err(
                "a download from the CDS failed (run again: what is done stays done)".into(),
            );
        }
        for (&(o, n), p) in chunk.iter().zip(&jpegs) {
            let b = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
            let got = sha256_hex(&b);
            match pins.get(&(o, n)) {
                Some(h) if *h != got => {
                    return Err(format!(
                        "order {o} Npix{n}: sha256 {got} differs from the list ({h})"
                    ))
                }
                None if !record => {
                    return Err(format!(
                        "order {o} Npix{n}: not in the list; use --record for a new set"
                    ))
                }
                _ => {}
            }
            pins.insert((o, n), got);
            let webp = out.join(colour::path(o, n, "webp"));
            std::fs::create_dir_all(webp.parent().unwrap_or(out)).map_err(|e| e.to_string())?;
            let part = webp.with_extension("part");
            std::fs::write(&part, colour::convert(&b, q)?).map_err(|e| e.to_string())?;
            std::fs::rename(&part, &webp).map_err(|e| e.to_string())?;
            if p.starts_with(&tmp) {
                let _ = std::fs::remove_file(p);
            }
        }
        done += chunk.len();
        if record {
            save(&mut list, &pins)?;
        }
        if done % 200 == 0 {
            println!("{done}/{}", todo.len());
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(())
}

fn framing_targets(cache: &Path) -> Result<Vec<images::Target>, String> {
    let read = |n: &str| {
        std::fs::read_to_string(cache.join(n)).map_err(|e| format!("{n}: {e} (run fetch first)"))
    };
    let mut objs = parse_openngc(&read("OpenNGC-NGC.csv")?)?;
    objs.extend(parse_openngc(&read("OpenNGC-addendum.csv")?)?);
    Ok(images::plan(&objs))
}

/// Where the Gaia map is, and the pinned sha256 of the file the ESA page serves.
const GAIA_FILE: &str = "gaia-dr4-rgb-cartesian-16000x8000.png";
const GAIA_URL: &str = "https://media.esa.int/global/public/common/image/2026/11/gaia-dr4-rgb-cartesian-16000x8000.png?dl";
const GAIA_SHA256: &str = "4fda12e280f5a547aeaef352da0512539ee6c32cf89e1b687effb18077d85a4c";

/// The DSS2 red cutouts as luminance pictures (the framing targets that have one), for the detail tiles.
fn cutouts_for_tiles(doc: &Value, cutouts: &Path, cache: &Path) -> Result<Vec<gaia::Cut>, String> {
    let list_path = source(doc, "dss2-red")?["cutouts"]
        .as_str()
        .ok_or("dss2-red has no cutout list")?
        .to_string();
    let list: Value = serde_json::from_slice(
        &std::fs::read(&list_path).map_err(|e| format!("{list_path}: {e}"))?,
    )
    .map_err(|e| e.to_string())?;
    let targets = framing_targets(cache)?;
    let mut out = Vec::new();
    for t in &targets {
        let Some(e) = list["cutouts"]
            .as_array()
            .and_then(|l| l.iter().find(|e| e["file"] == t.file.as_str()))
        else {
            continue;
        };
        if e.get("missing").is_some() {
            continue;
        }
        let Ok(bytes) = std::fs::read(cutouts.join(&t.file)) else {
            continue;
        };
        let fits = images::gunzip(&bytes)?;
        if e["sha256"] != sha256_hex(&fits).as_str() {
            return Err(format!("{}: sha256 differs from the cutout list", t.file));
        }
        let (grey, wcs) = images::render_tile(&images::parse_fits(&fits)?)
            .map_err(|e| format!("{}: {e}", t.file))?;
        out.push(gaia::Cut::new(&grey, images::SIDE, wcs));
    }
    Ok(out)
}

/// The tile files: (name, bytes). `source` is "gaia" (the licensed one) or "cds" (local evaluation only). Prints what each region
/// costs when `report`.
#[allow(clippy::too_many_arguments)]
fn tile_files(
    doc: &Value,
    cache: &Path,
    cutouts: &Path,
    source_name: &str,
    base_order: u32,
    w: usize,
    q: f32,
    regs: &[regions::Region],
    report: bool,
) -> Result<Vec<TileOut>, String> {
    let plan = regions::plan(regs, base_order);
    let (base, det, ncut) = if source_name == "cds" {
        let dir = cache.join("hips").join("dss2c");
        let jpeg = |k: u32, n: u32| {
            let p = if k == 3 {
                dir.join(format!("Npix{n}.jpg"))
            } else {
                dir.join(format!("Norder{k}")).join(format!("Npix{n}.jpg"))
            };
            std::fs::read(&p).map_err(|e| format!("{}: {e} (run fetch-hips)", p.display()))
        };
        (
            hips::build(&jpeg, base_order, w, q)?,
            hips::build_regions(&jpeg, &plan, w, q)?,
            0,
        )
    } else {
        let path = cache.join("gaia").join(GAIA_FILE);
        let g = gaia::Gaia::load(&path)?;
        let cuts = if regs.is_empty() {
            Vec::new()
        } else {
            cutouts_for_tiles(doc, cutouts, cache)?
        };
        let n = cuts.len();
        let base = hips::build_with(
            &mut |p| Ok(gaia::tile(&g, base_order, p, w)),
            base_order,
            w,
            q,
        )?;
        let det = hips::build_regions_with(&plan, w, q, &mut |o, p| {
            Ok(gaia::dss_tile(&cuts, o, p as u64, w))
        })?;
        (base, det, n)
    };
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
        println!("source {source_name}; {ncut} cutouts, DSS-only detail tiles");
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
    let w16 = w as u16;
    // the whole-sky base in two files: the coarse orders (a few hundred KB, they give the first picture) and the fine ones
    const COARSE: u8 = 3;
    let mut out = Vec::new();
    for (name, lo, hi) in [
        ("tiles-sky-0.svt", 0u8, COARSE.min(base_order as u8)),
        ("tiles-sky-1.svt", COARSE + 1, base_order as u8),
    ] {
        let tl: Vec<(u8, u32, Vec<u8>)> = base
            .iter()
            .filter(|t| t.0 >= lo && t.0 <= hi)
            .cloned()
            .collect();
        if !tl.is_empty() {
            out.push(TileOut {
                path: name.into(),
                count: tl.len(),
                bytes: skyview_core::packfmt::tiles::write(lo, hi, w16, &tl),
                sources: vec!["gaia-sky-dr4"],
                spdx: "CC-BY-SA-3.0-IGO",
            });
        }
    }
    // the DSS detail (orders above the base): luminance only, no Gaia pixel in it, its own file and licence (CC BY-NC-SA 4.0)
    for (name, blended) in [("tiles-sky-2.svt", true)] {
        let tl: Vec<(u8, u32, Vec<u8>)> = det
            .iter()
            .filter(|t| (t.order > base_order as u8) == blended)
            .map(|t| (t.order, t.npix, t.bytes.clone()))
            .collect();
        if tl.is_empty() {
            continue;
        }
        let omin = tl.iter().map(|t| t.0).min().unwrap();
        let omax = tl.iter().map(|t| t.0).max().unwrap();
        out.push(TileOut {
            path: name.into(),
            count: tl.len(),
            bytes: skyview_core::packfmt::tiles::write_kind(
                omin,
                omax,
                w16,
                &tl,
                blended && source_name != "cds",
            ),
            sources: if blended {
                vec!["dss2-red"]
            } else {
                vec!["gaia-sky-dr4"]
            },
            spdx: if blended {
                "CC-BY-NC-SA-4.0"
            } else {
                "CC-BY-SA-3.0-IGO"
            },
        });
    }
    Ok(out)
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
