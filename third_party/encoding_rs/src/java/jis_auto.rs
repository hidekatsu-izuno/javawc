//! JISAutoDetect uses the first non-ASCII input window as its sample.
//! Keep only positions and kana counts. The low six bits retain JP shifts.
use super::{
    Decoder, Item, JP, OnceLock,
    double_byte::{self, Decoded, View},
};
pub const AUTO: i32 = 243;
pub const ISO: u8 = 64;
pub const EUC: u8 = 128;
pub const SJIS: u8 = 192;
pub const WINDOWS: u8 = 193;

fn euc() -> View<'static> {
    static VIEW: OnceLock<View<'static>> = OnceLock::new();
    *VIEW.get_or_init(|| double_byte::codec(double_byte::EUC_JP).unwrap().decoder())
}
fn sjis() -> View<'static> {
    static VIEW: OnceLock<View<'static>> = OnceLock::new();
    *VIEW.get_or_init(|| {
        let name = if cfg!(windows) {
            "windows-31j"
        } else {
            "Shift_JIS"
        };
        double_byte::CODECS
            .iter()
            .find(|c| c.name == name)
            .unwrap()
            .decoder()
    })
}

fn accepts_iso(mut bytes: &[u8]) -> bool {
    let mut state = Decoder::default();
    while !bytes.is_empty() {
        match state.next(JP, bytes) {
            Item::Shift(next, len) => {
                state = next;
                bytes = &bytes[len..];
            }
            Item::Unit(_, len) => bytes = &bytes[len..],
            Item::Incomplete => break,
            _ => return false,
        }
    }
    true
}

fn scan(view: View<'_>, bytes: &[u8]) -> Option<(usize, bool)> {
    let (mut pos, mut hira, mut half) = (0, 0usize, 0usize);
    while pos < bytes.len() {
        match view.next(&bytes[pos..]) {
            Decoded::Unit(unit, len) => {
                match unit {
                    0x3040..=0x309f => hira += 1,
                    0xff65..=0xff9f => half += 1,
                    _ => {}
                }
                pos += len
            }
            Decoded::Incomplete => break,
            _ => return None,
        }
    }
    Some((pos, hira > 1 || half > 1))
}

pub(super) fn detect(bytes: &[u8]) -> u8 {
    if accepts_iso(bytes) {
        return ISO;
    }
    let shift = if cfg!(windows) { WINDOWS } else { SJIS };
    let Some((jp, kana)) = scan(euc(), bytes) else {
        return shift;
    };
    let Some((sj, _)) = scan(sjis(), bytes) else {
        return EUC;
    };
    if jp > sj || jp == sj && kana {
        EUC
    } else if jp == 0 && sj == 0 {
        0
    } else {
        shift
    }
}

pub(super) fn next(state: Decoder, bytes: &[u8]) -> Item {
    let Some(&first) = bytes.first() else {
        return Item::Incomplete;
    };
    if state.0 == 0 {
        if first < 128 && first != 27 {
            return Item::Unit(first.into(), 1);
        }
        return match detect(bytes) {
            0 => Item::Incomplete,
            tag => Item::Shift(Decoder(tag), 0),
        };
    }
    if state.0 < EUC {
        return match Decoder(state.0 & 63).next(JP, bytes) {
            Item::Shift(new, n) => Item::Shift(Decoder(ISO | new.0), n),
            item => item,
        };
    }
    let view = if state.0 == EUC { euc() } else { sjis() };
    match view.next(bytes) {
        Decoded::Unit(u, n) => Item::Unit(u, n),
        Decoded::Malformed(n) => Item::Malformed(n),
        Decoded::Unmappable(n) => Item::Unmappable(n),
        Decoded::Incomplete => Item::Incomplete,
        _ => unreachable!("Japanese codecs return BMP units"),
    }
}
