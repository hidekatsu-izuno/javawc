//! ISCII91 state follows the OpenJDK decoder. A pending context can
//! survive more than one byte, including an ordinary ASCII byte.
include!("../../data/iscii.rs");

const HALANT: u16 = 0x094d;
const NUKTA: u16 = 0x093c;
const INVALID: u16 = 0xffff;
const EXT: u16 = 0xfffd;
pub const PENDING: i32 = 1 << 16;

fn with_nukta(ch: u16) -> Option<u16> {
    Some(match ch {
        0x0901 => 0x0950,
        0x0907 => 0x090c,
        0x0908 => 0x0961,
        0x090b => 0x0960,
        0x093f => 0x0962,
        0x0940 => 0x0963,
        0x0943 => 0x0944,
        0x0964 => 0x093d,
        _ => return None,
    })
}

#[derive(Default, Copy, Clone, Debug, PartialEq, Eq)]
pub struct State(pub i32);

impl State {
    pub fn deferred(self) -> Option<u16> {
        (self.0 & PENDING != 0).then_some(self.0 as u16)
    }

    // Return the new state only after the caller can commit the output.
    // None signals an unmappable byte, preserving the prior context.
    pub fn step(self, byte: u8) -> Option<(Self, Option<u16>)> {
        let prev = self.0 as u16;
        let ch = if byte < 128 {
            byte.into()
        } else {
            DECODE[(byte - 128) as usize]
        };
        if prev == EXT {
            return Some((Self(0), Some(EXT)));
        }
        if ch == NUKTA
            && let Some(combined) = with_nukta(prev)
        {
            return Some((Self(NUKTA.into()), Some(combined)));
        }
        if self.deferred().is_some() || with_nukta(ch).is_some() {
            return Some((Self(PENDING | i32::from(ch)), self.deferred()));
        }
        if ch == INVALID {
            return None;
        }
        let out = match (prev, ch) {
            (HALANT, HALANT) => 0x200c,
            (HALANT, NUKTA) => 0x200d,
            _ => ch,
        };
        Some((Self(ch.into()), Some(out)))
    }
}

pub fn write(ch: char, dst: &mut [u8; 4]) -> Option<usize> {
    let code = match ch as u32 {
        0..=127 => ch as u16,
        0x0900..=0x097f => ENCODE[ch as usize - 0x900],
        0x200c => ENCODE[usize::from(HALANT - 0x900)],
        0x200d => ENCODE[usize::from(NUKTA - 0x900)],
        _ => return None,
    };
    if code == INVALID {
        return None;
    }
    let size = if code > 255 { 2 } else { 1 };
    dst[..size].copy_from_slice(&code.to_be_bytes()[2 - size..]);
    Some(size)
}
