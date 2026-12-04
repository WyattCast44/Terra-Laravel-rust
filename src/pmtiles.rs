//! Validation of PMTiles v3 archives.
//!
//! The import reads only the fixed 127-byte header and checks that it
//! describes a well-formed archive inside the uploaded file. Tiles are never
//! decoded on the server; the browser reads them with HTTP range requests.
//! Spec: <https://github.com/protomaps/PMTiles/blob/main/spec/v3/spec.md>

use std::fmt;
use std::io::Read;
use std::path::Path;

/// The size of a PMTiles v3 header, in bytes.
pub const HEADER_LEN: usize = 127;

/// The kind of tiles an archive holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileType {
    Mvt,
    Png,
    Jpeg,
    Webp,
    Avif,
}

impl TileType {
    fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            1 => Some(Self::Mvt),
            2 => Some(Self::Png),
            3 => Some(Self::Jpeg),
            4 => Some(Self::Webp),
            5 => Some(Self::Avif),
            _ => None,
        }
    }

    /// The name stored in the database and sent to the map page.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mvt => "mvt",
            Self::Png => "png",
            Self::Jpeg => "jpeg",
            Self::Webp => "webp",
            Self::Avif => "avif",
        }
    }

    /// Whether the archive holds vector tiles, which need a style.
    pub fn is_vector(self) -> bool {
        self == Self::Mvt
    }
}

/// What the import keeps from a valid header.
#[derive(Clone, Debug, PartialEq)]
pub struct Header {
    pub tile_type: TileType,
    pub min_zoom: u8,
    pub max_zoom: u8,
    /// West, south, east, north, in degrees.
    pub bounds: [f64; 4],
    /// Longitude, latitude, zoom.
    pub center: (f64, f64, u8),
}

/// Why an archive was rejected. Each message is shown to the user as is.
#[derive(Debug, PartialEq, Eq)]
pub enum Invalid {
    TooSmall,
    NotPmtiles,
    UnsupportedVersion(u8),
    SectionOutOfBounds(&'static str),
    EmptyDirectory,
    UnknownTileType(u8),
    BadZoom,
    BadBounds,
}

impl fmt::Display for Invalid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooSmall => write!(f, "The file is too small to be a PMTiles archive."),
            Self::NotPmtiles => write!(f, "The file isn't a PMTiles archive."),
            Self::UnsupportedVersion(v) => {
                write!(
                    f,
                    "PMTiles version {v} isn't supported. Use a version 3 archive."
                )
            }
            Self::SectionOutOfBounds(section) => {
                write!(
                    f,
                    "The archive is damaged: its {section} runs past the end of the file."
                )
            }
            Self::EmptyDirectory => write!(f, "The archive is damaged: it has no tile directory."),
            Self::UnknownTileType(t) => {
                write!(f, "The archive's tile type ({t}) isn't supported.")
            }
            Self::BadZoom => write!(f, "The archive's zoom levels are invalid."),
            Self::BadBounds => write!(f, "The archive's bounds are invalid."),
        }
    }
}

fn u64_at(bytes: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(bytes[at..at + 8].try_into().expect("8 bytes"))
}

fn degrees_at(bytes: &[u8], at: usize) -> f64 {
    f64::from(i32::from_le_bytes(
        bytes[at..at + 4].try_into().expect("4 bytes"),
    )) / 1e7
}

/// Parse and check a header, given the archive's total size in bytes.
pub fn parse(bytes: &[u8], file_len: u64) -> Result<Header, Invalid> {
    if bytes.len() < HEADER_LEN || file_len < HEADER_LEN as u64 {
        return Err(Invalid::TooSmall);
    }
    if &bytes[0..7] != b"PMTiles" {
        return Err(Invalid::NotPmtiles);
    }
    if bytes[7] != 3 {
        return Err(Invalid::UnsupportedVersion(bytes[7]));
    }

    let sections = [
        ("root directory", 8),
        ("metadata", 24),
        ("leaf directories", 40),
        ("tile data", 56),
    ];
    for (name, at) in sections {
        let offset = u64_at(bytes, at);
        let length = u64_at(bytes, at + 8);
        match offset.checked_add(length) {
            Some(end) if end <= file_len => {}
            _ => return Err(Invalid::SectionOutOfBounds(name)),
        }
    }
    if u64_at(bytes, 16) == 0 {
        return Err(Invalid::EmptyDirectory);
    }

    let tile_type = TileType::from_byte(bytes[99]).ok_or(Invalid::UnknownTileType(bytes[99]))?;

    let (min_zoom, max_zoom) = (bytes[100], bytes[101]);
    if min_zoom > max_zoom || max_zoom > 30 {
        return Err(Invalid::BadZoom);
    }

    let bounds = [
        degrees_at(bytes, 102),
        degrees_at(bytes, 106),
        degrees_at(bytes, 110),
        degrees_at(bytes, 114),
    ];
    let [west, south, east, north] = bounds;
    let lon_ok = |v: f64| (-180.0..=180.0).contains(&v);
    let lat_ok = |v: f64| (-90.0..=90.0).contains(&v);
    if !(lon_ok(west) && lon_ok(east) && lat_ok(south) && lat_ok(north)) || south > north {
        return Err(Invalid::BadBounds);
    }

    let center = (degrees_at(bytes, 119), degrees_at(bytes, 123), bytes[118]);

    Ok(Header {
        tile_type,
        min_zoom,
        max_zoom,
        bounds,
        center,
    })
}

/// Read and check the header of an archive on disk.
pub fn read(path: &Path) -> std::io::Result<Result<Header, Invalid>> {
    let mut file = std::fs::File::open(path)?;
    let len = file.metadata()?.len();
    let mut bytes = Vec::with_capacity(HEADER_LEN);
    file.by_ref()
        .take(HEADER_LEN as u64)
        .read_to_end(&mut bytes)?;
    Ok(parse(&bytes, len))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal valid header for a vector archive of `len` bytes.
    fn header(len: u64) -> Vec<u8> {
        let mut b = vec![0u8; HEADER_LEN];
        b[0..7].copy_from_slice(b"PMTiles");
        b[7] = 3;
        let mut put = |at: usize, v: u64| b[at..at + 8].copy_from_slice(&v.to_le_bytes());
        put(8, 127); // root offset
        put(16, 10); // root length
        put(24, 137); // metadata offset
        put(32, 2);
        put(40, 139); // leaves
        put(48, 0);
        put(56, 139); // tile data
        put(64, len - 139);
        b[99] = 1;
        b[100] = 0;
        b[101] = 14;
        let mut deg =
            |at: usize, v: f64| b[at..at + 4].copy_from_slice(&((v * 1e7) as i32).to_le_bytes());
        deg(102, 11.2);
        deg(106, 43.7);
        deg(110, 11.3);
        deg(114, 43.8);
        deg(119, 11.25);
        deg(123, 43.75);
        b
    }

    #[test]
    fn accepts_a_valid_header() {
        let h = parse(&header(1000), 1000).unwrap();
        assert_eq!(h.tile_type, TileType::Mvt);
        assert_eq!((h.min_zoom, h.max_zoom), (0, 14));
        assert!((h.bounds[0] - 11.2).abs() < 1e-6);
    }

    #[test]
    fn rejects_other_files() {
        assert_eq!(parse(b"hello", 5), Err(Invalid::TooSmall));
        let mut b = header(1000);
        b[0] = b'X';
        assert_eq!(parse(&b, 1000), Err(Invalid::NotPmtiles));
    }

    #[test]
    fn rejects_other_versions() {
        let mut b = header(1000);
        b[7] = 2;
        assert_eq!(parse(&b, 1000), Err(Invalid::UnsupportedVersion(2)));
    }

    #[test]
    fn rejects_truncated_archives() {
        assert_eq!(
            parse(&header(1000), 500),
            Err(Invalid::SectionOutOfBounds("tile data"))
        );
    }

    #[test]
    fn rejects_unknown_tile_types_and_zooms() {
        let mut b = header(1000);
        b[99] = 9;
        assert_eq!(parse(&b, 1000), Err(Invalid::UnknownTileType(9)));
        let mut b = header(1000);
        b[100] = 15;
        assert_eq!(parse(&b, 1000), Err(Invalid::BadZoom));
    }
}
