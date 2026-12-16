//! `manifest.json`: the table of contents of a pack, with the sha256 of every file and the licence of every source.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub url: String,
    /// SPDX identifier (or `LicenseRef-...`)
    pub spdx: String,
    pub license: String,
    #[serde(default)]
    pub license_url: String,
    /// the credit line to show
    pub attribution: String,
    #[serde(default)]
    pub retrieved: String,
    /// true when the licence forbids commercial use (for example CC BY-NC): a host must say so and a commercial user must swap the file
    #[serde(default)]
    pub non_commercial: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FileEntry {
    /// relative path inside the pack: no leading `/`, no `..`, no `\`
    pub path: String,
    /// `stars`, `objects`, `names`, `lines` or `license`; other roles are ignored by a reader
    pub role: String,
    pub sha256: String,
    pub bytes: u64,
    /// ids of the manifest `sources` the file's data comes from
    #[serde(default)]
    pub sources: Vec<String>,
    /// SPDX of the file as a whole (the most restrictive of its sources)
    #[serde(default)]
    pub spdx: String,
    /// stars only: the layer number, the magnitude band `[mag_lo, mag_hi)`, the star count and the HEALPix order
    #[serde(default)]
    pub layer: Option<u8>,
    #[serde(default)]
    pub mag_lo: Option<f64>,
    #[serde(default)]
    pub mag_hi: Option<f64>,
    #[serde(default)]
    pub order: Option<u8>,
    #[serde(default)]
    pub count: Option<u64>,
    /// `base` files are fetched at start-up; the others are optional layers
    #[serde(default)]
    pub optional: bool,
    /// true when the data is generated, not observed (a demo placeholder): a host must say so on screen
    #[serde(default)]
    pub synthetic: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: String,
    pub format_version: u16,
    /// the pack's own version (a date-based string, e.g. `2026.12.1`)
    pub pack_version: String,
    /// `YYYY-MM-DD`; taken from the sources manifest, never from the clock, so builds are reproducible
    pub generated: String,
    #[serde(default)]
    pub name: String,
    /// which id the star `id` field holds (`HIP`)
    #[serde(default)]
    pub star_id_scheme: String,
    /// text a host should show with the pack (for example that some stars are synthetic)
    #[serde(default)]
    pub notice: String,
    pub sources: Vec<Source>,
    pub files: Vec<FileEntry>,
}

pub const MAX_MANIFEST_BYTES: usize = 1 << 20;
pub const MAX_FILE_BYTES: u64 = 1 << 31;

pub fn safe_path(p: &str) -> bool {
    !p.is_empty()
        && p.len() <= 200
        && !p.starts_with('/')
        && !p.contains('\\')
        && !p.contains(':')
        && !p.chars().any(|c| c.is_control())
        && p.split('/').all(|s| !s.is_empty() && s != "." && s != "..")
}

impl Manifest {
    pub fn parse(b: &[u8]) -> Result<Manifest> {
        if b.len() > MAX_MANIFEST_BYTES {
            return Err(PackError::Invalid("manifest too large".into()));
        }
        let m: Manifest =
            serde_json::from_slice(b).map_err(|e| PackError::Invalid(format!("manifest: {e}")))?;
        if m.format != FORMAT {
            return Err(PackError::BadMagic("skyview pack manifest"));
        }
        if m.format_version == 0 || m.format_version > FORMAT_VERSION {
            return Err(PackError::Unsupported(format!(
                "pack format version {}",
                m.format_version
            )));
        }
        let mut seen = std::collections::HashSet::new();
        for f in &m.files {
            if !safe_path(&f.path) {
                return Err(PackError::Invalid(format!("unsafe path {:?}", f.path)));
            }
            if !seen.insert(&f.path) {
                return Err(PackError::Invalid(format!("duplicate path {}", f.path)));
            }
            if f.sha256.len() != 64 || !f.sha256.bytes().all(|c| c.is_ascii_hexdigit()) {
                return Err(PackError::Invalid(format!("bad sha256 for {}", f.path)));
            }
            if f.bytes > MAX_FILE_BYTES {
                return Err(PackError::Invalid(format!("{} is too large", f.path)));
            }
            for s in &f.sources {
                if !m.sources.iter().any(|x| &x.id == s) {
                    return Err(PackError::Invalid(format!(
                        "{} names an unknown source {s}",
                        f.path
                    )));
                }
            }
        }
        Ok(m)
    }
    /// Deterministic JSON (fields in declaration order, 2-space indent, trailing newline).
    pub fn to_json(&self) -> String {
        let mut s = serde_json::to_string_pretty(self).unwrap_or_default();
        s.push('\n');
        s
    }
}
