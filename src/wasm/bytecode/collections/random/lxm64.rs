//! L64 and L128 generators pair a 64-bit or 128-bit linear congruential state with xoroshiro128, xoshiro256 or xoroshiro1024.
use super::*;

const A: u32 = 0;
const S: u32 = 1;
const GOLDEN: i64 = -7046029254386353131;
const SILVER: i64 = 7640891576956012809;

pub(super) fn owner(release: u16) -> Builtin {
    Builtin::Collections(if release >= 25 {
        Class::InternalL64X128
    } else {
        Class::L64X128
    })
}

pub(super) fn star_owner(release: u16) -> Builtin {
    Builtin::Collections(if release >= 25 {
        Class::InternalL64X128StarStar
    } else {
        Class::L64X128StarStar
    })
}

pub(super) fn x256_owner(release: u16) -> Builtin {
    Builtin::Collections(if release >= 25 {
        Class::InternalL64X256
    } else {
        Class::L64X256
    })
}

pub(super) fn x1024_owner(release: u16) -> Builtin {
    Builtin::Collections(if release >= 25 {
        Class::InternalL64X1024
    } else {
        Class::L64X1024
    })
}

pub(super) fn l128_owner(release: u16) -> Builtin {
    Builtin::Collections(if release >= 25 {
        Class::InternalL128X128
    } else {
        Class::L128X128
    })
}

pub(super) fn l128x256_owner(release: u16) -> Builtin {
    Builtin::Collections(if release >= 25 {
        Class::InternalL128X256
    } else {
        Class::L128X256
    })
}

pub(super) fn l128x1024_owner(release: u16) -> Builtin {
    Builtin::Collections(if release >= 25 {
        Class::InternalL128X1024
    } else {
        Class::L128X1024
    })
}

// Number of longs in each of the LCG state and its increment.
pub(super) fn state_words(owner: Builtin) -> u32 {
    match owner {
        Builtin::Collections(
            Class::L128X128
            | Class::InternalL128X128
            | Class::L128X256
            | Class::InternalL128X256
            | Class::L128X1024
            | Class::InternalL128X1024,
        ) => 2,
        _ => 1,
    }
}

// Number of xor-based state words, excluding the LCG increment and state.
pub(super) fn words(owner: Builtin) -> u32 {
    match owner {
        Builtin::Collections(
            Class::L64X256 | Class::InternalL64X256 | Class::L128X256 | Class::InternalL128X256,
        ) => 4,
        Builtin::Collections(
            Class::L64X1024 | Class::InternalL64X1024 | Class::L128X1024 | Class::InternalL128X1024,
        ) => 16,
        _ => 2,
    }
}

pub(super) fn seed_long(
    class: u32,
    state_words: u32,
    words: u32,
    ring: Option<u32>,
    code: &mut Vec<W<'static>>,
) {
    let (seed, tmp) = (1, 2);
    let base = state_words * 2;
    code.extend([W::I64Const(SILVER), W::I64Xor, W::LocalSet(seed)]);
    if state_words == 2 {
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(seed),
            W::LocalSet(tmp),
        ]);
        split::murmur64(tmp, code);
        code.extend([
            W::StructSet {
                struct_type_index: class,
                field_index: 0,
            },
            W::LocalGet(seed),
            W::I64Const(GOLDEN),
            W::I64Add,
            W::LocalSet(seed),
        ]);
        store(class, 2, [W::I64Const(0)], code);
    }
    let low = state_words - 1;
    for slot in std::iter::once(low).chain(base..base + words) {
        // The 1024-bit generator stores its 16 xor words together in a ring.
        if ring.is_none() || slot <= base {
            code.extend([W::LocalGet(0), cast(class)]);
        }
        code.push(W::LocalGet(seed));
        if slot > base {
            code.extend([
                W::I64Const(GOLDEN.wrapping_mul(i64::from(slot - base))),
                W::I64Add,
            ]);
        }
        code.push(W::LocalSet(tmp));
        if slot == low {
            split::murmur64(tmp, code);
            code.extend([W::I64Const(1), W::I64Or]);
        } else {
            split::mix64(tmp, code);
        }
        if let Some(array) = ring
            && slot >= base
        {
            if slot == base + words - 1 {
                code.extend([
                    ring_array(array),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: base,
                    },
                ]);
                store(class, base + 1, [W::I32Const(15)], code);
            }
            continue;
        }
        code.push(W::StructSet {
            struct_type_index: class,
            field_index: slot,
        });
    }
    store(class, base - 1, [W::I64Const(1)], code);
}

fn ring_array(array: u32) -> W<'static> {
    W::ArrayNewFixed {
        array_type_index: array,
        array_size: 16,
    }
}

// An all-zero xor-based state cannot advance. Seed bytes and split children
// use different replacement sequences in the Java implementation.
fn repair(state: u32, x: u32, words: u32, bytes: bool, tmp: u32, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(x));
    for i in 1..words {
        code.extend([W::LocalGet(x + i), W::I64Or]);
    }
    code.extend([W::I64Eqz, W::If(BlockType::Empty)]);
    let step = if bytes { SILVER } else { GOLDEN };
    for i in 0..words {
        code.extend([
            W::LocalGet(state),
            W::I64Const(step.wrapping_mul(i64::from(i + 1))),
            W::I64Add,
            W::LocalSet(tmp),
        ]);
        if bytes {
            split::murmur64(tmp, code);
        } else {
            split::mix64(tmp, code);
        }
        code.push(W::LocalSet(x + i));
    }
    code.push(W::End);
}

pub(super) fn seed_bytes(
    class: u32,
    state_words: u32,
    words: u32,
    ring: Option<u32>,
    bytes: u32,
    code: &mut Vec<W<'static>>,
) {
    let xor_start = 2 * state_words;
    let count = xor_start + words;
    let (length, fill, tmp) = (2 + count, 3 + count, 4 + count);
    code.extend([
        W::LocalGet(1),
        cast(bytes),
        W::ArrayLen,
        W::LocalSet(length),
    ]);
    for slot in 0..count {
        let local = slot + 2;
        lxm::pack_word(bytes, length, slot, local, true, code);
        if slot == 0 {
            code.extend([W::LocalGet(local), W::LocalSet(fill)]);
        }
        code.extend([
            W::LocalGet(length),
            W::I32Const((8 * slot) as i32),
            W::I32LeU,
            W::If(BlockType::Empty),
            W::LocalGet(fill),
            W::I64Const(SILVER),
            W::I64Add,
            W::LocalTee(fill),
            W::LocalSet(tmp),
        ]);
        split::murmur64(tmp, code);
        code.extend([W::LocalSet(local), W::End]);
    }
    code.extend([
        W::LocalGet(2),
        W::I64Const(-2),
        W::I64And,
        W::LocalSet(fill),
    ]);
    repair(fill, 2 + xor_start, words, true, tmp, code);
    // A pure xor generator has no LCG prefix and must preserve every seed bit.
    let slots = if ring.is_some() { xor_start } else { count };
    for slot in 0..slots {
        if slot + 1 == state_words {
            store(
                class,
                slot,
                [W::LocalGet(slot + 2), W::I64Const(1), W::I64Or],
                code,
            );
        } else {
            store(class, slot, [W::LocalGet(slot + 2)], code);
        }
    }
    if let Some(array) = ring {
        store(
            class,
            xor_start,
            (2 + xor_start..2 + count)
                .map(W::LocalGet)
                .chain([ring_array(array)]),
            code,
        );
        store(class, xor_start + 1, [W::I32Const(15)], code);
    }
}

pub(super) fn child<R: Read + Seek>(
    class: u32,
    source: u32,
    tmp: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let next = virtual_call(
        Builtin::Collections(Class::RandomGenerator),
        "nextLong",
        "()J",
        linker,
    )?;
    code.extend([W::I64Const(1), W::I64Shl, W::I64Const(1), W::I64Or]);
    let owner = linker.classes.builtin(class).expect("LXM generator");
    let state = state_words(owner);
    if state == 2 {
        // The stream brine supplies the low half of a 128-bit increment.
        code.extend([
            W::LocalSet(tmp),
            W::LocalGet(source),
            W::Call(next),
            W::LocalGet(tmp),
        ]);
    }
    let count = state + words(owner);
    for local in tmp..tmp + count {
        code.extend([W::LocalGet(source), W::Call(next), W::LocalSet(local)]);
    }
    repair(tmp, tmp + state, words(owner), false, tmp + count, code);
    code.extend((tmp..tmp + count).map(W::LocalGet));
    if words(owner) == 16 {
        code.extend([ring_array(linker.classes.load("[J")?), W::I32Const(15)]);
    }
    code.push(W::StructNew(class));
    Ok(())
}

pub(super) fn next<R: Read + Seek>(
    class: u32,
    state_words: u32,
    words: u32,
    ring: Option<u32>,
    star_star: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let base = state_words * 2;
    // The output function operates on the sum before either state advances.
    field(class, state_words, 0, code);
    let (x0, x1, state, q, p) = (2, 3, 4, 5, 6);
    if let Some(array) = ring {
        // The final fields hold the array and its cursor. Start at x[0] with x[15] as predecessor.
        field(class, base + 1, 0, code);
        code.extend([
            W::LocalTee(q),
            W::I32Const(1),
            W::I32Add,
            W::I32Const(15),
            W::I32And,
            W::LocalSet(p),
        ]);
        store(class, base + 1, [W::LocalGet(p)], code);
        field(class, base, 0, code);
        code.extend([
            W::LocalTee(state),
            cast(array),
            W::LocalGet(p),
            W::ArrayGet(array),
            W::LocalTee(x0),
        ]);
    } else {
        field(class, base, 0, code);
    }
    code.push(W::I64Add);
    if star_star {
        code.extend([
            W::I64Const(5),
            W::I64Mul,
            W::I64Const(7),
            W::I64Rotl,
            W::I64Const(9),
            W::I64Mul,
        ]);
    } else {
        mix_lea64(code);
    }
    if state_words == 2 {
        advance128(class, linker, code)?;
    } else {
        code.extend([W::LocalGet(0), cast(class)]);
        field(class, S, 0, code);
        code.extend([W::I64Const(-3372029247567499371), W::I64Mul]);
        field(class, A, 0, code);
        code.extend([
            W::I64Add,
            W::StructSet {
                struct_type_index: class,
                field_index: S,
            },
        ]);
    }
    if let Some(array) = ring {
        code.extend([
            W::LocalGet(state),
            cast(array),
            W::LocalGet(q),
            W::ArrayGet(array),
            W::LocalGet(x0),
            W::I64Xor,
            W::LocalSet(x1),
            W::LocalGet(state),
            cast(array),
            W::LocalGet(q),
            W::LocalGet(x0),
            W::I64Const(25),
            W::I64Rotl,
            W::LocalGet(x1),
            W::I64Xor,
            W::LocalGet(x1),
            W::I64Const(27),
            W::I64Shl,
            W::I64Xor,
            W::ArraySet(array),
            W::LocalGet(state),
            cast(array),
            W::LocalGet(p),
            W::LocalGet(x1),
            W::I64Const(36),
            W::I64Rotl,
            W::ArraySet(array),
        ]);
        return Ok(());
    }
    if words == 4 {
        xoshiro256(class, base, code);
        return Ok(());
    }
    xoroshiro128(class, base, code);
    Ok(())
}

fn mix_lea64(code: &mut Vec<W<'static>>) {
    for _ in 0..2 {
        xor_halves(code);
        code.extend([W::I64Const(-2685821657736338717), W::I64Mul]);
    }
    xor_halves(code);
}

fn xoroshiro128(class: u32, base: u32, code: &mut Vec<W<'static>>) {
    field(class, base, 0, code);
    code.push(W::LocalTee(1));
    field(class, base + 1, 0, code);
    code.extend([W::I64Xor, W::LocalSet(2)]);
    store(
        class,
        base,
        [
            W::LocalGet(1),
            W::I64Const(24),
            W::I64Rotl,
            W::LocalGet(2),
            W::I64Xor,
            W::LocalGet(2),
            W::I64Const(16),
            W::I64Shl,
            W::I64Xor,
        ],
        code,
    );
    store(
        class,
        base + 1,
        [W::LocalGet(2), W::I64Const(37), W::I64Rotl],
        code,
    );
}

pub(super) fn xoshiro256(class: u32, base: u32, code: &mut Vec<W<'static>>) {
    // Compute every new word from a snapshot, keeping x1 for the shift.
    let (x0, x1, x2, x3) = (1, 2, 3, 4);
    for i in 0..4 {
        field(class, base + i, 0, code);
        code.push(W::LocalSet(x0 + i));
    }
    code.extend([
        W::LocalGet(x2),
        W::LocalGet(x0),
        W::I64Xor,
        W::LocalSet(x2),
        W::LocalGet(x3),
        W::LocalGet(x1),
        W::I64Xor,
        W::LocalSet(x3),
    ]);
    store(
        class,
        base,
        [W::LocalGet(x0), W::LocalGet(x3), W::I64Xor],
        code,
    );
    store(
        class,
        base + 1,
        [W::LocalGet(x1), W::LocalGet(x2), W::I64Xor],
        code,
    );
    store(
        class,
        base + 2,
        [
            W::LocalGet(x2),
            W::LocalGet(x1),
            W::I64Const(17),
            W::I64Shl,
            W::I64Xor,
        ],
        code,
    );
    store(
        class,
        base + 3,
        [W::LocalGet(x3), W::I64Const(45), W::I64Rotl],
        code,
    );
}

fn xor_halves(code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalTee(1),
        W::LocalGet(1),
        W::I64Const(32),
        W::I64ShrU,
        W::I64Xor,
    ]);
}

// Multiply the two-word state by (2^64 + ML), then add the two-word increment.
// Only the low 128 bits survive. Local 1 is available after the output mixer.
fn advance128<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const ML: i64 = -3024805186288043011;
    let (ah, al, sh, sl) = (0, 1, 2, 3);
    let signed = linker.classes.target_release() == 17;
    let math = Builtin::Language(crate::wasm::bytecode::language::Class::Math);
    let high = static_call(
        class,
        math,
        if signed {
            "multiplyHigh"
        } else {
            "unsignedMultiplyHigh"
        },
        "(JJ)J",
        linker,
    )?;
    field(class, sl, 0, code);
    code.extend([W::I64Const(ML), W::I64Mul]);
    field(class, al, 0, code);
    code.extend([W::I64Add, W::LocalSet(1), W::LocalGet(0), cast(class)]);
    field(class, sh, 0, code);
    code.extend([W::I64Const(ML), W::I64Mul, W::I64Const(ML)]);
    field(class, sl, 0, code);
    code.push(W::Call(high));
    if signed {
        // ML is negative as a signed long. Undo the sign adjustments in Math.multiplyHigh.
        field(class, sl, 0, code);
        code.push(W::I64Add);
        field(class, sl, 0, code);
        code.extend([
            W::I64Const(63),
            W::I64ShrS,
            W::I64Const(ML),
            W::I64And,
            W::I64Add,
        ]);
    }
    code.push(W::I64Add);
    field(class, sl, 0, code);
    code.push(W::I64Add);
    field(class, ah, 0, code);
    code.extend([W::I64Add, W::LocalGet(1)]);
    field(class, al, 0, code);
    code.extend([
        W::I64LtU,
        W::I64ExtendI32U,
        W::I64Add,
        W::StructSet {
            struct_type_index: class,
            field_index: sh,
        },
    ]);
    store(class, sl, [W::LocalGet(1)], code);
    Ok(())
}
