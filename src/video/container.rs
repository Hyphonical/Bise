// SPDX-License-Identifier: AGPL-3.0-only

use crate::indexer::riff_type;

// ── Functions ────────────────────────────────────────────────────────────────
pub(crate) fn content_type(header: &[u8]) -> Option<&'static str> {
    if riff_type(header) == Some(b"AVI ") {
        return Some("video/x-msvideo");
    }
    match ebml_doc_type(header) {
        Some(b"webm") => return Some("video/webm"),
        Some(b"matroska") => return Some("video/x-matroska"),
        _ => {}
    }
    iso_content_type(header)
}

// ── Helpers ──────────────────────────────────────────────────────────────────
fn iso_content_type(header: &[u8]) -> Option<&'static str> {
    let [a, b, c, d, b'f', b't', b'y', b'p', major @ ..] = header else {
        return None;
    };
    let size = usize::try_from(u32::from_be_bytes([*a, *b, *c, *d])).ok()?;
    if size < 16 || !size.is_multiple_of(4) || major.len() < 8 {
        return None;
    }
    match &major[..4] {
        b"avif" | b"avis" | b"heic" | b"heix" | b"mif1" | b"msf1" | b"M4A " => return None,
        b"qt  " => return Some("video/quicktime"),
        _ => {}
    }

    let (compatible, _) = header[16..size.min(header.len())].as_chunks::<4>();
    let mut brands =
        std::iter::once(&header[8..12]).chain(compatible.iter().map(|brand| &brand[..]));
    brands
        .any(|brand| {
            matches!(
                brand,
                b"isom" | b"iso2" | b"mp41" | b"mp42" | b"avc1" | b"M4V "
            )
        })
        .then_some("video/mp4")
}

fn ebml_doc_type(header: &[u8]) -> Option<&[u8]> {
    let header = header.strip_prefix(&[0x1A, 0x45, 0xDF, 0xA3])?;
    let (size, fields) = ebml_size(header)?;
    let mut fields = &fields[..size.min(fields.len())];
    while let Some(&first) = fields.first() {
        let id_len = usize::try_from(first.leading_zeros() + 1).ok()?;
        if id_len > 4 {
            return None;
        }
        let (id, rest) = fields.split_at_checked(id_len)?;
        let (size, value) = ebml_size(rest)?;
        let (value, rest) = value.split_at_checked(size)?;
        if id == [0x42, 0x82] {
            return Some(value);
        }
        fields = rest;
    }
    None
}

fn ebml_size(bytes: &[u8]) -> Option<(usize, &[u8])> {
    let first = *bytes.first()?;
    let len = usize::try_from(first.leading_zeros()).ok()? + 1;
    if len > 8 {
        return None;
    }
    let (encoded, rest) = bytes.split_at_checked(len)?;
    let mask = 0xFF_u8 >> (len - 1) >> 1;
    let size = encoded[1..]
        .iter()
        .try_fold(usize::from(first & mask), |size, &byte| {
            size.checked_mul(256)?.checked_add(usize::from(byte))
        })?;
    Some((size, rest))
}
