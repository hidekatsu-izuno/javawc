//! Translate the two large IBM948 ideograph blocks to Big5 positions.
//! The generator keeps only positions that match OpenJDK exactly.
pub fn big5_position(code: u16) -> u16 {
    let (start, row) = match code {
        0x8c40..=0xa8c9 => (0x8c, 0xa4),
        0xa940..=0xd1c4 => (0xa9, 0xc9),
        _ => return code,
    };
    let trail = code & 0xff;
    if !(0x40..=0xfc).contains(&trail) || trail == 0x7f {
        return code;
    }
    // IBM948 skips 7f, Big5 skips 7f..a0.
    let offset = ((code >> 8) - start) * 188 + trail - 0x40 - u16::from(trail > 0x7f);
    let column = offset % 157;
    ((row + offset / 157) << 8) | (column + if column < 63 { 0x40 } else { 0x62 })
}
