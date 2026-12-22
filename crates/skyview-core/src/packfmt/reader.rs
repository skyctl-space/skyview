//! The reader interface the host feeds. The core never fetches: the host (the wasm page, a native test, a server) fetches the
//! manifest, hands its bytes to `feed_manifest`, fetches the files it is told about and hands each to `feed_file`. Every file is
//! checked against the manifest's size and sha256 before it is parsed. A file that fails is an `Err` and changes nothing.
use super::images::ImageRec;
use super::lines::Constellation;
use super::manifest::Manifest;
use super::objects::ObjectRec;
use super::stars::RawStar;
use super::*;
use crate::pack::{Pack, StarRec};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRequest {
    pub path: String,
    pub role: String,
    pub bytes: u64,
    pub optional: bool,
}

/// Everything loaded so far.
#[derive(Clone, Debug, Default)]
pub struct SkyData {
    pub stars: Vec<RawStar>,
    pub names: HashMap<u32, String>,
    pub objects: Vec<ObjectRec>,
    pub constellations: Vec<Constellation>,
    pub images: Vec<ImageRec>,
    /// the offline all-sky picture: one or more tile files
    pub tiles: Vec<super::tiles::TileFile>,
}

impl Pack for SkyData {
    fn stars(&self) -> Vec<StarRec> {
        self.stars
            .iter()
            .map(|s| StarRec {
                id: s.id,
                ra: s.ra_deg.to_radians(),
                dec: s.dec_deg.to_radians(),
                mag: s.mag,
                class: class_from_bv(s.bv),
                name: self.names.get(&s.id).cloned(),
            })
            .collect()
    }
    fn segments(&self) -> Vec<(u32, u32)> {
        Vec::new()
    }
}

const ROLES: [&str; 6] = ["stars", "objects", "names", "lines", "images", "tiles"];

#[derive(Default)]
pub struct PackReader {
    manifest: Option<Manifest>,
    loaded: HashSet<String>,
    data: SkyData,
}

impl PackReader {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn manifest(&self) -> Option<&Manifest> {
        self.manifest.as_ref()
    }
    pub fn sky(&self) -> &SkyData {
        &self.data
    }
    pub fn is_loaded(&self, path: &str) -> bool {
        self.loaded.contains(path)
    }

    /// Accept the manifest; returns the files to fetch, base files first (in manifest order), optional layers after.
    pub fn feed_manifest(&mut self, bytes: &[u8]) -> Result<Vec<FileRequest>> {
        let m = Manifest::parse(bytes)?;
        let mut req: Vec<FileRequest> = m
            .files
            .iter()
            .filter(|f| ROLES.contains(&f.role.as_str()))
            .map(|f| FileRequest {
                path: f.path.clone(),
                role: f.role.clone(),
                bytes: f.bytes,
                optional: f.optional,
            })
            .collect();
        req.sort_by_key(|r| r.optional); // stable: manifest order inside each group
        self.manifest = Some(m);
        self.loaded.clear();
        self.data = SkyData::default();
        Ok(req)
    }

    /// Accept a second manifest (an optional add-on pack, for example the deep star pack) next to the one already fed, and return its
    /// files. Nothing already loaded is dropped. Its files are added to the manifest, so `feed_file` and `missing` treat them like
    /// any other; a path that the first manifest already has is refused unless it is the same file (size and sha256), which is then kept once; a source id it already has keeps the base's entry.
    pub fn feed_manifest_add(&mut self, bytes: &[u8]) -> Result<Vec<FileRequest>> {
        let add = Manifest::parse(bytes)?;
        let base = self
            .manifest
            .as_mut()
            .ok_or_else(|| PackError::Invalid("no base manifest yet".into()))?;
        // a path the base already has must be the very same file (the licence text both packs carry): it is kept once; a different
        // file under a known path is refused, an add-on never replaces a file
        for f in &add.files {
            if let Some(b) = base.files.iter().find(|b| b.path == f.path) {
                if b.sha256 != f.sha256 || b.bytes != f.bytes {
                    return Err(PackError::Invalid(format!(
                        "{} is already in the pack",
                        f.path
                    )));
                }
            }
        }
        let add_files: Vec<_> = add
            .files
            .into_iter()
            .filter(|f| !base.files.iter().any(|b| b.path == f.path))
            .collect();
        let req = add_files
            .iter()
            .filter(|f| ROLES.contains(&f.role.as_str()))
            .map(|f| FileRequest {
                path: f.path.clone(),
                role: f.role.clone(),
                bytes: f.bytes,
                optional: f.optional,
            })
            .collect();
        // a source the base already lists (the deep pack shares the ESA ones) is kept as the base has it
        for s in add.sources {
            if !base.sources.iter().any(|b| b.id == s.id) {
                base.sources.push(s);
            }
        }
        base.files.extend(add_files);
        Ok(req)
    }

    /// Accept one file's bytes. Checks the size and sha256 in the manifest first.
    pub fn feed_file(&mut self, path: &str, bytes: &[u8]) -> Result<()> {
        let m = self
            .manifest
            .as_ref()
            .ok_or_else(|| PackError::Invalid("no manifest yet".into()))?;
        let f = m
            .files
            .iter()
            .find(|f| f.path == path)
            .ok_or_else(|| PackError::Invalid(format!("{path} is not in the manifest")))?;
        if f.bytes != bytes.len() as u64 || !f.sha256.eq_ignore_ascii_case(&sha256_hex(bytes)) {
            return Err(PackError::Checksum(path.to_string()));
        }
        match f.role.as_str() {
            "stars" => {
                let sf = stars::parse(bytes)?;
                self.data.stars.extend(sf.stars);
            }
            "names" => {
                for n in names::parse(bytes)? {
                    if n.kind == 0 || !self.data.names.contains_key(&n.star_id) {
                        self.data.names.insert(n.star_id, n.name);
                    }
                }
            }
            "objects" => self.data.objects.extend(objects::parse(bytes)?),
            "lines" => self.data.constellations = lines::parse(bytes)?,
            "images" => self.data.images.extend(images::parse(bytes)?),
            "tiles" => self.data.tiles.push(super::tiles::parse(bytes)?),
            _ => return Ok(()),
        }
        self.loaded.insert(path.to_string());
        Ok(())
    }

    /// Files of the manifest not loaded yet.
    pub fn missing(&self) -> Vec<FileRequest> {
        self.manifest.as_ref().map_or_else(Vec::new, |m| {
            m.files
                .iter()
                .filter(|f| ROLES.contains(&f.role.as_str()) && !self.loaded.contains(&f.path))
                .map(|f| FileRequest {
                    path: f.path.clone(),
                    role: f.role.clone(),
                    bytes: f.bytes,
                    optional: f.optional,
                })
                .collect()
        })
    }

    /// Native helper (tests, tools): load a whole pack through a synchronous fetch function.
    pub fn load_with(
        fetch: &dyn Fn(&str) -> Result<Vec<u8>>,
        include_optional: bool,
    ) -> Result<PackReader> {
        let mut r = PackReader::new();
        let req = r.feed_manifest(&fetch("manifest.json")?)?;
        for q in req.iter().filter(|q| include_optional || !q.optional) {
            r.feed_file(&q.path, &fetch(&q.path)?)?;
        }
        Ok(r)
    }
}
