//! PMTiles archives found in folders on this computer (a desktop feature).
//!
//! The map reads them in place: nothing is copied. Each archive gets an id
//! from its resolved path, so the id is the same on every launch and the
//! map can reopen on it. Clients only ever send ids; paths come from the
//! scan, so a request can't name a file of its own choosing.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use serde::Serialize;

use crate::pmtiles;

/// How deep to look below a folder: `Tiles/region/country/city/x.pmtiles`.
pub const MAX_DEPTH: usize = 4;

/// The most archives listed from one folder.
pub const MAX_ARCHIVES: usize = 200;

/// An archive found in a folder.
#[derive(Clone, Debug, Serialize)]
pub struct FolderArchive {
    /// `tiles:<id>`, the value the basemap selector uses.
    pub source: String,
    pub id: String,
    pub name: String,
    /// Where it is inside the folder, for display: `europe/firenze.pmtiles`.
    pub relative_path: String,
    pub size: u64,
    pub tile_type: &'static str,
    pub vector: bool,
    pub min_zoom: u8,
    pub max_zoom: u8,
    pub bounds: [f64; 4],
}

/// A `.pmtiles` file that was found but can't be shown, and why.
#[derive(Clone, Debug, Serialize)]
pub struct Skipped {
    pub relative_path: String,
    pub reason: String,
}

/// What a folder holds.
#[derive(Clone, Debug, Default, Serialize)]
pub struct FolderScan {
    /// Set when the folder itself can't be read, e.g. a disconnected drive.
    pub problem: Option<String>,
    pub archives: Vec<FolderArchive>,
    pub skipped: Vec<Skipped>,
    /// More than [`MAX_ARCHIVES`] archives; the rest aren't listed.
    pub truncated: bool,
}

/// Where an archive found by a scan is served from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Located {
    /// The scanned folder, resolved, so a request can be checked against the
    /// folders its user may read.
    pub folder: PathBuf,
    /// The archive's directory and file name, resolved. Links are followed
    /// here, so an archive linked in from another drive is served too.
    pub dir: PathBuf,
    pub file_name: String,
}

/// Archives seen by any scan since the server started, by id.
fn index() -> &'static Mutex<HashMap<String, Located>> {
    static INDEX: OnceLock<Mutex<HashMap<String, Located>>> = OnceLock::new();
    INDEX.get_or_init(Default::default)
}

/// Where the archive with this id is, if a scan has seen it.
pub fn locate(id: &str) -> Option<Located> {
    index().lock().unwrap().get(id).cloned()
}

/// A folder's resolved path, for comparing folders and checking requests.
pub fn resolve(folder: &Path) -> PathBuf {
    fs::canonicalize(folder)
        .map(plain)
        .unwrap_or_else(|_| folder.to_path_buf())
}

/// On Windows, `canonicalize` returns extended-length paths such as
/// `\\?\C:\Maps` and `\\?\UNC\server\share`. Turn them back into the
/// ordinary `C:\Maps` and `\\server\share` that people recognise.
pub fn plain(path: PathBuf) -> PathBuf {
    let Some(text) = path.to_str() else {
        return path;
    };
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }
    match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => path,
    }
}

/// Find the PMTiles archives in a folder and its subfolders, read their
/// headers, and remember where each one is.
///
/// Hidden files and folders are skipped, and linked folders aren't
/// followed, so a link loop can't trap the scan. Linked files are read.
pub fn scan(folder: &Path) -> FolderScan {
    let mut scan = FolderScan::default();

    match fs::metadata(folder) {
        Ok(meta) if meta.is_dir() => {}
        Ok(_) => {
            scan.problem = Some("This isn't a folder.".to_owned());
            return scan;
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            scan.problem = Some(
                "The folder isn't there. If it's on a drive that isn't connected, connect it and reload."
                    .to_owned(),
            );
            return scan;
        }
        Err(error) => {
            scan.problem = Some(format!("The folder can't be read: {error}."));
            return scan;
        }
    }

    let root = resolve(folder);
    let mut found = Vec::new();
    walk(&root, &root, "", 0, &mut found, &mut scan);

    found.sort_by_key(|(archive, _)| archive.relative_path.to_lowercase());
    scan.skipped
        .sort_by_key(|skipped| skipped.relative_path.to_lowercase());

    let mut index = index().lock().unwrap();
    for (archive, located) in found {
        index.insert(archive.id.clone(), located);
        scan.archives.push(archive);
    }

    scan
}

fn walk(
    root: &Path,
    dir: &Path,
    prefix: &str,
    depth: usize,
    found: &mut Vec<(FolderArchive, Located)>,
    scan: &mut FolderScan,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        if depth > 0 {
            scan.skipped.push(Skipped {
                relative_path: format!("{prefix}/"),
                reason: "This folder can't be read.".to_owned(),
            });
        }
        return;
    };

    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }

        let relative = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        let Ok(kind) = entry.file_type() else {
            continue;
        };

        if kind.is_dir() {
            if depth + 1 < MAX_DEPTH {
                walk(root, &entry.path(), &relative, depth + 1, found, scan);
            }
            continue;
        }

        let is_pmtiles = Path::new(&name)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("pmtiles"));
        if !is_pmtiles {
            continue;
        }

        if found.len() >= MAX_ARCHIVES {
            scan.truncated = true;
            return;
        }

        match read(root, &entry.path(), &name, &relative) {
            Ok(archive) => found.push(archive),
            Err(reason) => scan.skipped.push(Skipped {
                relative_path: relative,
                reason,
            }),
        }
    }
}

fn read(
    root: &Path,
    path: &Path,
    name: &str,
    relative: &str,
) -> Result<(FolderArchive, Located), String> {
    let resolved = fs::canonicalize(path)
        .map(plain)
        .map_err(|_| "This link points nowhere.".to_owned())?;
    let meta = fs::metadata(&resolved).map_err(|e| format!("It can't be read: {e}."))?;
    if !meta.is_file() {
        return Err("This isn't a file.".to_owned());
    }

    let header = match pmtiles::read(&resolved) {
        Ok(Ok(header)) => header,
        Ok(Err(invalid)) => return Err(invalid.to_string()),
        Err(error) => return Err(format!("It can't be read: {error}.")),
    };

    let (Some(dir), Some(file_name)) = (
        resolved.parent(),
        resolved.file_name().and_then(|n| n.to_str()),
    ) else {
        return Err("It can't be read.".to_owned());
    };

    let id = id_for(&resolved);
    let archive = FolderArchive {
        source: format!("tiles:{id}"),
        id,
        name: name.to_owned(),
        relative_path: relative.to_owned(),
        size: meta.len(),
        tile_type: header.tile_type.as_str(),
        vector: header.tile_type.is_vector(),
        min_zoom: header.min_zoom,
        max_zoom: header.max_zoom,
        bounds: header.bounds,
    };
    let located = Located {
        folder: root.to_path_buf(),
        dir: dir.to_path_buf(),
        file_name: file_name.to_owned(),
    };

    Ok((archive, located))
}

/// A short id that stays the same for a path across launches and builds
/// (64-bit FNV-1a, in hex).
pub fn id_for(path: &Path) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in path.as_os_str().as_encoded_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_stable_and_distinct() {
        let a = id_for(Path::new("/Users/demo/Tiles/firenze.pmtiles"));
        assert_eq!(a, id_for(Path::new("/Users/demo/Tiles/firenze.pmtiles")));
        assert_ne!(a, id_for(Path::new("/Users/demo/Tiles/roma.pmtiles")));
        assert_eq!(a.len(), 16);
    }

    #[test]
    fn extended_length_windows_paths_are_made_plain() {
        assert_eq!(
            plain(PathBuf::from(r"\\?\C:\Users\demo\Maps")),
            PathBuf::from(r"C:\Users\demo\Maps")
        );
        assert_eq!(
            plain(PathBuf::from(r"\\?\UNC\nas\tiles")),
            PathBuf::from(r"\\nas\tiles")
        );
        assert_eq!(
            plain(PathBuf::from("/Users/demo/Maps")),
            PathBuf::from("/Users/demo/Maps")
        );
    }

    #[test]
    fn a_missing_folder_is_reported() {
        let scan = scan(Path::new("/definitely/not/here/terra-tiles"));
        assert!(scan.problem.unwrap().contains("isn't there"));
        assert!(scan.archives.is_empty());
    }
}
