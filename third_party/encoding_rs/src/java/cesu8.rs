//! OpenJDK CESU-8 encodes each UTF-16 unit separately, including surrogates.
use super::double_byte::Decoded;

pub fn next(data: &[u8]) -> Decoded {
    let Some(&a) = data.first() else {
        return Decoded::Incomplete;
    };
    if a < 128 {
        return Decoded::Unit(a.into(), 1);
    }
    if !(0xc2..=0xef).contains(&a) {
        return Decoded::Malformed(1);
    }
    let Some(&b) = data.get(1) else {
        return Decoded::Incomplete;
    };
    if b & 0xc0 != 0x80 || (a == 0xe0 && b < 0xa0) {
        return Decoded::Malformed(1);
    }
    if a < 0xe0 {
        return Decoded::Unit(((a as u16 & 31) << 6) | (b as u16 & 63), 2);
    }
    let Some(&c) = data.get(2) else {
        return Decoded::Incomplete;
    };
    if c & 0xc0 != 0x80 {
        return Decoded::Malformed(2);
    }
    Decoded::Unit(
        ((a as u16 & 15) << 12) | ((b as u16 & 63) << 6) | (c as u16 & 63),
        3,
    )
}

pub fn write(ch: char, out: &mut [u8; 6]) -> usize {
    if ch.len_utf16() == 1 {
        return ch.encode_utf8(out).len();
    }
    for (bytes, unit) in out.chunks_exact_mut(3).zip(ch.encode_utf16(&mut [0; 2])) {
        bytes[0] = 0xed;
        bytes[1] = 0x80 | ((*unit >> 6) as u8 & 63);
        bytes[2] = 0x80 | (*unit as u8 & 63);
    }
    6
}
