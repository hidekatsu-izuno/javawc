//! Modified Ziggurat sampling for RandomGenerator. Each step consumes exactly
//! one Java nextLong(). All continuation state lives in Wasm locals, so a
//! custom generator can throw or recursively sample without host-side roots.
const DATA: &[u8; 12800] = include_bytes!("../../../runtime_data/random-layers.bin");
const SCALE: f64 = (1u64 << 63) as f64;
const NORMAL_EDGE: f64 = 3.63600662550094578;
const EXP_EDGE: f64 = 7.56927469414806264;

struct Layers(&'static [u8]);
impl Layers {
    fn bits(&self, i: usize) -> u64 {
        u64::from_be_bytes(self.0[8 * i..8 * i + 8].try_into().unwrap())
    }
    fn value(&self, i: usize) -> f64 {
        f64::from_bits(self.bits(i))
    }
    fn alias(&self, word: i64) -> usize {
        let i = word as u8 as usize;
        if word >= self.bits(512 + i) as i64 {
            self.0[6144 + i] as usize
        } else {
            i
        }
    }
    fn point(&self, i: usize, u: i64, fused: bool) -> f64 {
        let base = self.value(i);
        let delta = self.value(i - 1) - base;
        if fused {
            delta.mul_add(u as f64, base * SCALE)
        } else {
            base * SCALE + delta * u as f64
        }
    }
}

// Low byte holds the distribution, sign and step. Higher bits hold the
// overhang index. On completion the last result slot contains the sample.
const NORMAL: i32 = 1;
const TAIL_X: i32 = 3;
const TAIL_TEST: i32 = 4;
const NEG: i32 = 8;
const ALIAS: i32 = 16;
const RETRY: i32 = 32;
const SECOND: i32 = 48;
type State = (i32, i64, i64, f64);

pub(super) fn step(state: i32, first: i64, extra: i64, tail: f64, word: i64) -> State {
    let mode = state & 7;
    let sign = state & NEG;
    let normal = mode == NORMAL;
    let layers = Layers(if normal { &DATA[..6400] } else { &DATA[6400..] });
    let half = ((word as u64) >> 1) as i64;
    let limit = if mode == TAIL_TEST {
        0.5 * tail * tail
    } else {
        SCALE * EXP_EDGE
    };
    let finish = |value: f64| {
        let signed = |v: f64| if sign == 0 { v } else { -v };
        if normal {
            return (0, 0, 0, signed(value));
        }
        let value = (extra as f64).mul_add(EXP_EDGE, value);
        match mode {
            TAIL_X => (TAIL_TEST | sign, 0, 0, (1.0 / NORMAL_EDGE) * value),
            TAIL_TEST if value < limit => (TAIL_X | sign, 0, 0, 0.0),
            TAIL_TEST => (0, 0, 0, signed(NORMAL_EDGE + tail)),
            _ => (0, 0, 0, value),
        }
    };
    let index = ((state as u32 >> 8) & 255) as usize;
    match state & 0xf0 {
        0 => {
            let i = word as u8 as usize;
            if i < if normal { 253 } else { 252 } {
                return finish(layers.value(i) * if normal { word } else { half } as f64);
            }
            if limit <= 0.0 {
                return finish(0.0);
            }
            if normal {
                let sign = if word < 0 { NEG } else { 0 };
                (NORMAL | sign | ALIAS, word & i64::MAX, 0, tail)
            } else {
                (state | ALIAS, half, extra, tail)
            }
        }
        ALIAS => {
            let j = layers.alias(word);
            if j != 0 {
                (mode | sign | SECOND | ((j as i32) << 8), first, extra, tail)
            } else if normal {
                (TAIL_X | sign, 0, 0, 0.0)
            } else if extra >= (limit / EXP_EDGE) as i64 {
                finish(limit)
            } else {
                (mode | sign, 0, extra + 1, tail)
            }
        }
        RETRY => (state | SECOND, half, extra, tail),
        SECOND if index > 0 && index <= if normal { 253 } else { 252 } => {
            let convex = !normal || index < 204;
            let fused = normal && index == 204;
            let (u, v) = if convex && first > half {
                (half, first)
            } else {
                (first, half)
            };
            let distance = v.saturating_sub(u);
            let x = layers.point(index, u, fused);
            let margin = if !normal {
                853965788476313645
            } else if index > 204 {
                0
            } else {
                760463704284035183
            };
            if distance >= margin
                || (distance > -2269182951627976012
                    && layers.point(256 + index, v, fused)
                        <= if normal {
                            (-0.5 * x * x).exp()
                        } else {
                            (-x).exp()
                        })
            {
                finish(x)
            } else {
                ((state & !SECOND) | RETRY, 0, extra, tail)
            }
        }
        _ => (0, 0, 0, f64::NAN),
    }
}

// Normalize the step by 2^52 so even the smallest subnormal becomes a
// normal power of two. Its high word fits in the supplier's mode field.
// A zero mode indicates an empty or invalid interval.
pub(super) fn grid(
    left: f64,
    right: f64,
    include_left: i32,
    include_right: i32,
) -> (i32, i64, i64) {
    let first = if include_left != 0 {
        left
    } else {
        left.next_up()
    };
    let last = if include_right != 0 {
        right
    } else {
        right.next_down()
    };
    if !left.is_finite() || !right.is_finite() || first > last {
        return (0, 0, 0);
    }
    let step = if left <= -right {
        left.next_up() - left
    } else {
        right - right.next_down()
    };
    let quotient = |v: f64| {
        let q = v / step;
        if q == 0.0 && v != 0.0 {
            f64::from_bits(1).copysign(v)
        } else {
            q
        }
    };
    let low = if include_left != 0 {
        quotient(left).ceil() as i64
    } else {
        quotient(left).floor() as i64 + 1
    };
    let high = if include_right != 0 {
        quotient(right).floor() as i64 + 1
    } else {
        quotient(right).ceil() as i64
    };
    let mode = ((step * (1u64 << 52) as f64).to_bits() >> 32) as i32;
    (mode, low, high - low)
}
