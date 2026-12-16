//! JIS X 0213 double-byte mappings with two UTF-16 code units.
//! Windows-932 overrides some decoded pairs but both encoders use all entries.
use super::{Decoded, View};

pub const FIRST: i32 = 527;
pub const LAST: i32 = 528;
pub const MARKER: u16 = 0xd801;
const PAIRS: &[[u16; 3]] = &include!("../../data/jis0213.rs");
const COMPOSITES: usize = 25;

pub fn decode(marker: u16) -> Decoded {
    let [_, a, b] = PAIRS[usize::from(marker - MARKER)];
    if (0xd800..=0xdbff).contains(&a) {
        Decoded::Supplementary(0x10000 + ((u32::from(a) - 0xd800) << 10) + u32::from(b) - 0xdc00)
    } else {
        Decoded::Composite([a, b])
    }
}

fn lookup(a: u16, b: u16) -> Option<u16> {
    let idx = PAIRS
        .binary_search_by_key(&(a, b), |&[_, u, v]| (u, v))
        .ok()?;
    Some(PAIRS[idx][0])
}

pub fn supplementary(ch: char) -> Option<u16> {
    let mut units = [0; 2];
    ch.encode_utf16(&mut units);
    lookup(units[0], units[1])
}

// Store the encoded base in the streaming state. A flush can then write
// the pair directly, even if the next window has no input.
impl View<'_> {
    pub fn is_0213(&self) -> bool {
        (FIRST..=LAST).contains(&self.kind)
    }
    pub fn pending_base(&self, ch: char) -> Option<u16> {
        if !self.is_0213() || ch as u32 > 0x31f7 || ch.is_ascii() {
            return None;
        }
        let base = ch as u16;
        PAIRS[..COMPOSITES]
            .binary_search_by_key(&base, |p| p[1])
            .ok()?;
        self.encode(ch)
    }
    pub fn combine(&self, pending: u16, next: u16) -> Option<u16> {
        // Stay on the encoder side: do not initialize a decoder to
        // recover the Unicode base from its pending output bytes.
        if !matches!(next, 0x309a | 0x0300 | 0x0301 | 0x02e5 | 0x02e9) {
            return None;
        }
        PAIRS[..COMPOSITES].iter().find_map(|&[pair, base, mark]| {
            (mark == next && self.get(base) == pending).then_some(pair)
        })
    }
}
