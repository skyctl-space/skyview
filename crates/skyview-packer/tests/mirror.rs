//! The mirror (ADR 0015): `fetch` asks the release first, falls back to the upstream URL and says so, and refuses a mirrored file whose
//! hash does not match the pin. The "release" and the "upstream" are folders read with file:// URLs.
use skyview_core::packfmt::sha256_hex;
use std::path::{Path, PathBuf};
use std::process::Command;

fn folder(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("skyview-mirror-test-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn url(p: &Path) -> String {
    format!("file://{}", p.display())
}
fn sources(upstream: &Path, files: &[(&str, &[u8])]) -> String {
    let dl: Vec<String> = files
        .iter()
        .map(|(n, b)| {
            format!(
                r#"{{"file":"{n}","url":"{}/{n}","sha256":"{}"}}"#,
                url(upstream),
                sha256_hex(b)
            )
        })
        .collect();
    format!(
        r#"{{"sources":[{{"id":"t","downloads":[{}]}}]}}"#,
        dl.join(",")
    )
}
fn fetch(dir: &Path, mirror: Option<&Path>, extra: &[&str]) -> (bool, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_skyview-packer"));
    c.arg("fetch")
        .arg("--sources")
        .arg(dir.join("sources.json"))
        .arg("--cache")
        .arg(dir.join("cache"));
    if let Some(m) = mirror {
        c.arg("--mirror").arg(url(m));
    }
    c.args(extra);
    let o = c.output().unwrap();
    (
        o.status.success(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout),
            String::from_utf8_lossy(&o.stderr)
        ),
    )
}

#[test]
fn the_release_is_asked_first_then_the_upstream_and_a_bad_hash_is_refused() {
    let (a, b): (&[u8], &[u8]) = (b"first file", b"second file");
    let (up, mir, work) = (folder("up"), folder("mir"), folder("work"));
    std::fs::write(up.join("a.txt"), a).unwrap();
    std::fs::write(up.join("b.txt"), b).unwrap();
    std::fs::write(
        work.join("sources.json"),
        sources(&up, &[("a.txt", a), ("b.txt", b)]),
    )
    .unwrap();

    // the release has a.txt only: a.txt comes from it, b.txt from the upstream, and the packer says so
    std::fs::write(mir.join("a.txt"), a).unwrap();
    let (ok, out) = fetch(&work, Some(&mir), &[]);
    assert!(ok, "{out}");
    assert!(
        out.contains("ok a.txt") && out.contains("(mirror)"),
        "{out}"
    );
    assert!(
        out.contains("the mirror has no b.txt: using the upstream URL"),
        "{out}"
    );
    assert_eq!(std::fs::read(work.join("cache/b.txt")).unwrap(), b);

    // a mirrored file with the wrong content is an error, is not kept, and the upstream copy is not used instead
    std::fs::remove_dir_all(work.join("cache")).unwrap();
    std::fs::write(mir.join("a.txt"), b"tampered").unwrap();
    let (ok, out) = fetch(&work, Some(&mir), &[]);
    assert!(!ok && out.contains("refusing it"), "{out}");
    assert!(!work.join("cache/a.txt").exists());

    // --upstream-only never looks at the release
    let (ok, out) = fetch(&work, Some(&mir), &["--upstream-only"]);
    assert!(
        ok && !out.contains("(mirror)") && !out.contains("the mirror has no"),
        "{out}"
    );
    for d in [up, mir, work] {
        let _ = std::fs::remove_dir_all(d);
    }
}
