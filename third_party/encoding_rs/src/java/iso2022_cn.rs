//! All three Chinese decoders accept GB2312 and CNS 11643 planes 1–3.
//! Bit 0 tracks SO, bit 1 selects CNS rather than GB for shifted pairs.
use super::{CN_GB, Decoded, Decoder, Item, OnceLock, double_byte};

fn gb(encode: bool) -> double_byte::View<'static> {
    static VIEWS: [OnceLock<double_byte::View<'static>>; 2] = [const { OnceLock::new() }; 2];
    *VIEWS[encode as usize].get_or_init(|| {
        let c = double_byte::CODECS
            .iter()
            .find(|c| c.name == "GB2312")
            .unwrap();
        if encode { c.encoder() } else { c.decoder() }
    })
}

fn cns() -> &'static double_byte::Codec {
    static CODEC: OnceLock<&'static double_byte::Codec> = OnceLock::new();
    CODEC.get_or_init(|| double_byte::codec(double_byte::EUC_TW).unwrap())
}

pub(super) fn next(state: Decoder, bytes: &[u8]) -> Item {
    use Item::*;
    let shifted = state.0 & 1;
    match bytes {
        [14, ..] => Shift(Decoder(state.0 | 1), 1),
        [15, ..] => Shift(Decoder(state.0 & !1), 1),
        // Even an incomplete ESC resets the SO designation. Retry this
        // byte once with GB selected, preserving the locking shift.
        [27, ..] if state.0 != shifted => Shift(Decoder(shifted), 0),
        [27, b'$', b'A', ..] => Shift(state, 3),
        [27, b'$', b')', b'G', ..] => Shift(Decoder(shifted | 2), 4),
        [27, b'$', b')', b'A', ..] | [27, b'$', b'*', b'H', ..] | [27, b'$', b'+', b'I', ..] => {
            Shift(state, 4)
        }
        [27, b'$', b')' | b'*' | b'+', _, ..] => Malformed(4),
        [27, b'$', b')' | b'*' | b'+'] => Incomplete,
        [27, b'$', _, ..] => Malformed(3),
        [27, b'N' | b'O', a, b, ..] => {
            let p = if bytes[1] == b'N' { 0xa2 } else { 0xa3 };
            match cns().decoder().next(&[0x8e, p, a | 128, b | 128]) {
                Decoded::Unit(u, _) => Unit(u, 4),
                _ => Unmappable(4),
            }
        }
        [27] | [27, b'$'] | [27, b'N' | b'O', ..] => Incomplete,
        [27, _, ..] => Malformed(2),
        [a, ..] if shifted == 0 => Unit(u16::from(*a), 1),
        [a, b, ..] => {
            let table = if state.0 & 2 == 0 {
                gb(false)
            } else {
                cns().decoder()
            };
            match table.next(&[a | 128, b | 128]) {
                Decoded::Unit(u, 2) => Unit(u, 2),
                _ => Unmappable(2),
            }
        }
        _ => Incomplete,
    }
}

// Two high bits tag CNS single shifts. Each 7-bit row and column fits
// in the remaining bits. The common encoder emits the designation atomically.
pub(super) fn mapped(k: i32, ch: char) -> Option<u16> {
    if ch.is_ascii() {
        return Some(ch as u16);
    }
    if ch as u32 > 65535 {
        return None;
    }
    if k == CN_GB {
        return gb(true).encode(ch);
    }
    let mut bytes = [0; 4];
    let n = cns().encoder().write(ch, &mut bytes)?;
    match (n, bytes) {
        (2, [a, b, ..]) => Some(u16::from_be_bytes([a, b])),
        (4, [0x8e, 0xa2, a, b]) => Some(u16::from_be_bytes([a & 127, b])),
        (4, [0x8e, 0xa3, a, b]) => Some(u16::from_be_bytes([a, b & 127])),
        _ => None,
    }
}
