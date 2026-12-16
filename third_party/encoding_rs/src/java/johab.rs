//! Johab uses a 5-bit field for each Jamo. Generate the 11,172
//! precomposed syllables instead of storing a second Hangul index.
pub fn syllable(i: u16) -> u16 {
    let initial = 2 + i / 588;
    let vowel = (i / 28) % 21;
    let medial = 3 + vowel + 2 * ((vowel + 1) / 6);
    let tail = i % 28;
    let final_part = 1 + tail + u16::from(tail >= 17);
    0x8000 | (initial << 10) | (medial << 5) | final_part
}

// Two KS X 1001 rows per lead byte, with a hole between 7e and 91.
pub fn euc_kr_position(code: u16) -> u16 {
    let lead = code >> 8;
    let row = match lead {
        0xd9..=0xde => 0xa1 + 2 * (lead - 0xd9),
        0xe0..=0xf9 => 0xca + 2 * (lead - 0xe0),
        _ => return code,
    };
    let col = match code & 255 {
        c @ 0x31..=0x7e => c - 0x31,
        c @ 0x91..=0xfe => c - 0x91 + 78,
        _ => return code,
    };
    ((row + col / 94) << 8) | (0xa1 + col % 94)
}
