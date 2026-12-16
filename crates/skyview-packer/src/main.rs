//! skyview-packer fetch|build, see docs/data-sources.md.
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

fn run() -> Res<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let sources_path =
        PathBuf::from(arg(&a, "--sources").unwrap_or("tools/pack/sources.json".into()));
    let cache = PathBuf::from(arg(&a, "--cache").unwrap_or(".cache/skyview-pack".into()));
    let mut doc: Value =
        serde_json::from_slice(&std::fs::read(&sources_path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    match a.first().map(String::as_str) {
        Some("fetch") => {
            std::fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
            let record = a.iter().any(|x| x == "--record");
            for (file, url, sha) in downloads(&doc) {
                let p = cache.join(&file);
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
                    return Err(format!("{file}: sha256 {got} differs from sources.json ({sha}); use --record only for a new source"));
                } else {
                    println!("ok {file} {got}");
                }
            }
            if record {
                let mut t = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
                t.push('\n');
                std::fs::write(&sources_path, t).map_err(|e| e.to_string())?;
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
            let file = |name: &str| std::fs::read(cache.join(name)).map_err(|e| format!("{name}: {e}"));
            let files = build(&Inputs { sources: &doc, file: &file, star_catalogue: star_catalogue.clone(), synthetic_count: n, esa_stars: synthetic.is_none() && star_catalogue.is_none(), allow_non_commercial: a.iter().any(|x| x == "--allow-non-commercial") })?;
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
        _ => Err("usage: skyview-packer fetch [--record] | build --out DIR --allow-non-commercial   (real ESA stars; refuses without the flag) | build --out DIR --synthetic-stars N   (placeholder field, tests) | build --out DIR --star-catalogue CSV --star-source ID  (--sources, --cache)".into()),
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}
