// Inspect the actual payload, not its extension. For example a .gz
// download can be a text error page. Never alter the bytes seen by Java.
pub(super) fn compressed_media(bytes: &[u8]) -> bool {
    let prefix = bytes
        .get(..4)
        .and_then(|b| <[u8; 4]>::try_from(b).ok())
        .map(u32::from_le_bytes);
    matches!(bytes, [b'B', b'Z', b'h', b'1'..=b'9', ..])
        || matches!(prefix, Some(
            0xfd2fb528 // Zstandard
            | 0xfd2fb522..=0xfd2fb527 // legacy Zstandard
            | 0x184d2a50..=0x184d2a5f // skippable Zstandard / LZ4 frames
            | 0x184d2204 | 0x184c2102 // LZ4 frame and legacy
        ))
        || bytes.starts_with(b"7z\xbc\xaf\x27\x1c")
        || bytes.starts_with(b"Rar!\x1a\x07")
        || bytes.starts_with(b"LZIP")
        || bytes.starts_with(b"wOFF")
        || bytes.starts_with(b"\xff\x06\0\0sNaPpY")
        || bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(b"\xff\xd8\xff")
        || bytes.starts_with(b"GIF87a")
        || bytes.starts_with(b"GIF89a")
        || bytes.starts_with(b"\x1f\x8b\x08")
        || bytes.starts_with(b"\xfd7zXZ\0")
        || bytes.starts_with(b"wOF2")
        || bytes.starts_with(b"OggS")
        || bytes.starts_with(b"fLaC")
        || (bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP"))
}

// Recover at least 5% of the block before paying the decode cost.
// The comparison is exact at the boundary and does not multiply sizes.
pub(super) fn worthwhile(original: usize, encoded: usize) -> bool {
    original != 0 && encoded <= original - original.div_ceil(20)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguish_frame_headers_and_truncation() {
        for header in [
            &b"BZh1"[..],
            b"BZh9",
            b"\x28\xb5\x2f\xfd",
            b"\x50\x2a\x4d\x18",
            b"\x04\x22\x4d\x18",
            b"\xfd7zXZ\0",
            b"\x89PNG\r\n\x1a\n",
            b"RIFF0000WEBP",
            b"7z\xbc\xaf\x27\x1c",
        ] {
            assert!(compressed_media(header), "{header:?}");
            assert!(!compressed_media(&header[..header.len() - 1]));
        }
        assert!(!compressed_media(b"BZh0"));
        assert!(!compressed_media(b"RIFF0000WAVE"));
    }

    #[test]
    fn five_percent_minimum() {
        assert!(worthwhile(100, 95));
        assert!(!worthwhile(100, 96));
        assert!(!worthwhile(101, 96));
        assert!(worthwhile(101, 95));
        assert!(!worthwhile(20, 21));
    }
}
