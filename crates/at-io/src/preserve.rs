//! Container-level metadata preservation.
//!
//! The ICC profile and the EXIF block are copied **verbatim** between files of
//! the same format. We do not re-encode or re-interpret them here (docs/03
//! §F5, docs/10). TIFF metadata copying is not implemented yet (P1-7).

use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::error::IoError;

/// A preserved JPEG APP segment: `(marker number 1..=15, payload after the
/// length field)`. The payload of APP1 includes the `Exif\0\0` prefix.
pub type JpegSegment = (u8, Vec<u8>);

/// Collect APP1 (EXIF/XMP) and APP2 (ICC) payloads from a JPEG file.
pub fn jpeg_preserved_segments(path: &Path) -> Result<Vec<JpegSegment>, IoError> {
    let mut data = Vec::new();
    File::open(path)
        .map_err(|e| IoError::Io(e.to_string()))?
        .read_to_end(&mut data)
        .map_err(|e| IoError::Io(e.to_string()))?;
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return Err(IoError::Corrupt("not a JPEG".to_owned()));
    }
    let mut segments = Vec::new();
    let mut i = 2;
    while i + 4 <= data.len() {
        if data[i] != 0xFF {
            break;
        }
        let marker = data[i + 1];
        // SOS: image data follows; D9 ends the file.
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        let len = u16::from_be_bytes([data[i + 2], data[i + 3]]) as usize;
        if len < 2 || i + 2 + len > data.len() {
            return Err(IoError::Corrupt("JPEG segment length".to_owned()));
        }
        // APP0 is JFIF/JFXX, which the encoder writes itself; keep EXIF/XMP
        // (APP1) and ICC (APP2) only.
        if marker == 0xE1 || marker == 0xE2 {
            segments.push((marker & 0x0F, data[i + 4..i + 2 + len].to_vec()));
        }
        i += 2 + len;
    }
    Ok(segments)
}

/// True when a PNG has an `iCCP` chunk.
pub fn png_has_icc(path: &Path) -> Result<bool, IoError> {
    Ok(png_chunks(path)?.iter().any(|(kind, _)| kind == b"iCCP"))
}

/// PNG ancillary chunks worth keeping: `iCCP` (ICC) and `eXIf` (EXIF).
pub fn png_preserved_chunks(path: &Path) -> Result<Vec<(png::chunk::ChunkType, Vec<u8>)>, IoError> {
    let mut kept = Vec::new();
    for (kind, data) in png_chunks(path)? {
        if &kind == b"iCCP" || &kind == b"eXIf" {
            kept.push((png::chunk::ChunkType(kind), data));
        }
    }
    Ok(kept)
}

/// A raw PNG chunk: four-byte type and body.
type RawChunk = ([u8; 4], Vec<u8>);

/// Minimal PNG chunk walker. Stops at IEND.
fn png_chunks(path: &Path) -> Result<Vec<RawChunk>, IoError> {
    let mut data = Vec::new();
    File::open(path)
        .map_err(|e| IoError::Io(e.to_string()))?
        .read_to_end(&mut data)
        .map_err(|e| IoError::Io(e.to_string()))?;
    if data.len() < 8 || &data[..8] != b"\x89PNG\r\n\x1a\n" {
        return Err(IoError::Corrupt("not a PNG".to_owned()));
    }
    let mut out = Vec::new();
    let mut i = 8;
    while i + 12 <= data.len() {
        let len = u32::from_be_bytes([data[i], data[i + 1], data[i + 2], data[i + 3]]) as usize;
        if i + 12 + len > data.len() {
            return Err(IoError::Corrupt("PNG chunk length".to_owned()));
        }
        let kind: [u8; 4] = data[i + 4..i + 8].try_into().unwrap_or(*b"????");
        out.push((kind, data[i + 8..i + 8 + len].to_vec()));
        i += 12 + len;
        if &kind == b"IEND" {
            break;
        }
    }
    Ok(out)
}
