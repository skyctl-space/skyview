//! The pack index: the list of pack versions a host trusts (ADR 0017, Option A). A downloadable pack is trusted only if the sha256 of
//! its `manifest.json` is in an index the host already holds (shipped inside the host's own package); the reader then checks every
//! file against the manifest as before. The index never comes from the same place as the pack it vouches for.
//!
//! ```json
//! { "format": "skyview-pack-index", "format_version": 1,
//!   "packs": [ { "pack_version": "2026.12.1", "pack_format_version": 1, "manifest_sha256": "<64 hex>",
//!                "total_bytes": 123, "max_file_bytes": 45 } ] }
//! ```
//! Option B (a signed, downloaded index) uses the same entries in a newer `format_version` that adds the signature fields, so a reader
//! of version 1 refuses it rather than ignoring a signature it cannot check.
use super::manifest::Manifest;
use super::*;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

pub const INDEX_FORMAT: &str = "skyview-pack-index";
pub const INDEX_FORMAT_VERSION: u16 = 1;
pub const MAX_INDEX_BYTES: usize = 256 << 10;
pub const MAX_INDEX_PACKS: usize = 1000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IndexEntry {
    /// `YYYY.M.N`, compared as three numbers (see [`PackVersion`])
    pub pack_version: String,
    /// the `format_version` of the pack's manifest
    pub pack_format_version: u16,
    /// sha256 of the bytes of `manifest.json`
    pub manifest_sha256: String,
    /// the sum of the files' sizes: what the host reserves before the first byte, and the most the manifest may add up to
    pub total_bytes: u64,
    /// the largest single file: the cap for each layer (the manifest may not name a bigger one)
    pub max_file_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackIndex {
    pub format: String,
    pub format_version: u16,
    pub packs: Vec<IndexEntry>,
}

/// A pack version `YYYY.M.N` as three numbers (`2026.12.1` is newer than `2026.2.9`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PackVersion(pub u32, pub u32, pub u32);
impl PackVersion {
    pub fn parse(s: &str) -> Result<PackVersion> {
        let bad = || PackError::Invalid(format!("pack_version {s:?} is not YYYY.M.N"));
        let mut it = s.split('.');
        let mut n = || -> Result<u32> {
            let p = it.next().ok_or_else(bad)?;
            if p.is_empty() || p.len() > 6 || !p.bytes().all(|c| c.is_ascii_digit()) {
                return Err(bad());
            }
            p.parse().map_err(|_| bad())
        };
        let v = PackVersion(n()?, n()?, n()?);
        if it.next().is_some() {
            return Err(bad());
        }
        Ok(v)
    }
}

fn hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit())
}

impl IndexEntry {
    /// The entry that describes this manifest (what `skyview-packer index-add` writes).
    pub fn for_manifest(bytes: &[u8]) -> Result<IndexEntry> {
        let m = Manifest::parse(bytes)?;
        PackVersion::parse(&m.pack_version)?;
        Ok(IndexEntry {
            pack_version: m.pack_version.clone(),
            pack_format_version: m.format_version,
            manifest_sha256: sha256_hex(bytes),
            total_bytes: m.files.iter().map(|f| f.bytes).sum(),
            max_file_bytes: m.files.iter().map(|f| f.bytes).max().unwrap_or(0),
        })
    }
}

impl PackIndex {
    pub fn new(packs: Vec<IndexEntry>) -> PackIndex {
        PackIndex {
            format: INDEX_FORMAT.into(),
            format_version: INDEX_FORMAT_VERSION,
            packs,
        }
    }

    pub fn parse(b: &[u8]) -> Result<PackIndex> {
        if b.len() > MAX_INDEX_BYTES {
            return Err(PackError::Invalid("pack index too large".into()));
        }
        let ix: PackIndex = serde_json::from_slice(b)
            .map_err(|e| PackError::Invalid(format!("pack index: {e}")))?;
        if ix.format != INDEX_FORMAT {
            return Err(PackError::BadMagic("skyview pack index"));
        }
        if ix.format_version == 0 || ix.format_version > INDEX_FORMAT_VERSION {
            return Err(PackError::Unsupported(format!(
                "pack index format version {}",
                ix.format_version
            )));
        }
        if ix.packs.len() > MAX_INDEX_PACKS {
            return Err(PackError::Invalid("pack index has too many packs".into()));
        }
        let mut seen = std::collections::HashSet::new();
        for e in &ix.packs {
            PackVersion::parse(&e.pack_version)?;
            if !hex64(&e.manifest_sha256) {
                return Err(PackError::Invalid(format!(
                    "pack index: bad manifest_sha256 for {}",
                    e.pack_version
                )));
            }
            if e.max_file_bytes > e.total_bytes || e.max_file_bytes > manifest::MAX_FILE_BYTES {
                return Err(PackError::Invalid(format!(
                    "pack index: inconsistent sizes for {}",
                    e.pack_version
                )));
            }
            if !seen.insert((
                e.pack_version.as_str(),
                e.manifest_sha256.to_ascii_lowercase(),
            )) {
                return Err(PackError::Invalid(format!(
                    "pack index: {} listed twice",
                    e.pack_version
                )));
            }
        }
        Ok(ix)
    }

    /// Deterministic JSON (2-space indent, trailing newline), entries sorted by version.
    pub fn to_json(&self) -> String {
        let mut c = self.clone();
        c.packs.sort_by(|a, b| {
            PackVersion::parse(&a.pack_version)
                .ok()
                .cmp(&PackVersion::parse(&b.pack_version).ok())
                .then(a.manifest_sha256.cmp(&b.manifest_sha256))
        });
        let mut s = serde_json::to_string_pretty(&c).unwrap_or_default();
        s.push('\n');
        s
    }

    /// Adds (or keeps) the entry of this manifest.
    pub fn add(&mut self, e: IndexEntry) {
        if !self.packs.contains(&e) {
            self.packs.push(e);
        }
    }

    /// Is this manifest one the index vouches for, and may it be used now? `installed` is the version already on the box;
    /// a lower version is refused unless `allow_older` (the person asked for it by name). Returns the entry: the host reserves
    /// `total_bytes` before the first download and caps each file at `max_file_bytes`.
    ///
    /// Checked, in this order: the sha256 of the exact bytes is in the index; the manifest parses; its `pack_version` and
    /// `format_version` are the entry's; the files add up to no more than `total_bytes` and none is larger than `max_file_bytes`;
    /// the version is not older than the installed one.
    pub fn verify_manifest(
        &self,
        manifest_bytes: &[u8],
        installed: Option<&str>,
        allow_older: bool,
    ) -> Result<&IndexEntry> {
        let h = sha256_hex(manifest_bytes);
        let e = self
            .packs
            .iter()
            .find(|e| e.manifest_sha256.eq_ignore_ascii_case(&h))
            .ok_or_else(|| PackError::Checksum("manifest.json is not in the pack index".into()))?;
        let m = Manifest::parse(manifest_bytes)?;
        if m.pack_version != e.pack_version || m.format_version != e.pack_format_version {
            return Err(PackError::Invalid(
                "the manifest does not say what the index says".into(),
            ));
        }
        let total = m
            .files
            .iter()
            .try_fold(0u64, |a, f| a.checked_add(f.bytes))
            .ok_or_else(|| PackError::Invalid("pack size overflows".into()))?;
        if total > e.total_bytes || m.files.iter().any(|f| f.bytes > e.max_file_bytes) {
            return Err(PackError::Invalid(
                "the manifest is larger than the index allows".into(),
            ));
        }
        if let Some(inst) = installed {
            if !allow_older
                && PackVersion::parse(&e.pack_version)?.cmp(&PackVersion::parse(inst)?)
                    == Ordering::Less
            {
                return Err(PackError::Invalid(format!(
                    "pack {} is older than the installed {inst}",
                    e.pack_version
                )));
            }
        }
        Ok(e)
    }
}

impl super::reader::PackReader {
    /// Like `feed_manifest`, but only for a manifest the pack index vouches for (ADR 0017): not in the index, changed by one byte,
    /// larger than the index allows, or older than `installed` (unless `allow_older`) is an `Err` and nothing is loaded.
    /// (Lives in this file, not in `reader.rs`, so the reader's own code is untouched.)
    pub fn feed_manifest_checked(
        &mut self,
        bytes: &[u8],
        index: &PackIndex,
        installed: Option<&str>,
        allow_older: bool,
    ) -> Result<Vec<super::reader::FileRequest>> {
        index.verify_manifest(bytes, installed, allow_older)?;
        self.feed_manifest(bytes)
    }
}
