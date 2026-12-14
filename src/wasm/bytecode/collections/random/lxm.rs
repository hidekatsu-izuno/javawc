//! L32X64MixRandom combines a 32-bit linear congruential generator and xoroshiro64.
use super::*;
use crate::wasm::bytecode::exceptions::PAYLOAD;
use factory::Seed;

const A: u32 = 0;
const S: u32 = 1;
const X0: u32 = 2;
const X1: u32 = 3;
const GOLDEN: i32 = -1640531527;
const SILVER: i32 = 1779033703;
const GENERATOR: Builtin = Builtin::Collections(Class::RandomGenerator);

pub(super) fn owner(release: u16) -> Builtin {
    Builtin::Collections(if release >= 25 {
        Class::InternalL32X64
    } else {
        Class::L32X64
    })
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Init(Seed),
    Int,
    Long,
    Split(bool),
}

// Both mixers consume the operand at the top of the stack and leave the mixed word.
fn mix(murmur: bool, tmp: u32, code: &mut Vec<W<'static>>) {
    let stages = if murmur {
        [(16, -2048144789), (13, -1028477387)]
    } else {
        [(16, -747796405); 2]
    };
    for (shift, multiplier) in stages {
        code.extend([
            W::LocalTee(tmp),
            W::LocalGet(tmp),
            W::I32Const(shift),
            W::I32ShrU,
            W::I32Xor,
            W::I32Const(multiplier),
            W::I32Mul,
        ]);
    }
    code.extend([
        W::LocalTee(tmp),
        W::LocalGet(tmp),
        W::I32Const(16),
        W::I32ShrU,
        W::I32Xor,
    ]);
}

fn seed_long(class: u32, seed: u32, tmp: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::I64Const(7640891576956012809),
        W::I64Xor,
        W::LocalSet(seed),
    ]);
    for slot in [A, X0, X1] {
        code.extend([W::LocalGet(0), cast(class), W::LocalGet(seed)]);
        if slot == A {
            code.extend([W::I64Const(32), W::I64ShrU]);
        }
        code.push(W::I32WrapI64);
        if slot == X1 {
            code.extend([W::I32Const(GOLDEN), W::I32Add]);
        }
        mix(slot == A, tmp, code);
        if slot == A {
            code.extend([W::I32Const(1), W::I32Or]);
        }
        code.push(W::StructSet {
            struct_type_index: class,
            field_index: slot,
        });
    }
    store(class, S, [W::I32Const(1)], code);
}

fn repair(state: u32, x: u32, y: u32, step: i32, tmp: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(x),
        W::LocalGet(y),
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    for (i, slot) in [x, y].into_iter().enumerate() {
        code.extend([
            W::LocalGet(state),
            W::I32Const(step.wrapping_mul(1 + i as i32)),
            W::I32Add,
        ]);
        mix(true, tmp, code);
        code.push(W::LocalSet(slot));
    }
    code.push(W::End);
}

// A partial final word is packed into its low bytes, without trailing padding.
pub(super) fn pack_word(
    bytes: u32,
    length: u32,
    slot: u32,
    local: u32,
    wide: bool,
    code: &mut Vec<W<'static>>,
) {
    let width = if wide { 8 } else { 4 };
    code.push(W::Block(BlockType::Empty));
    for i in width * slot..width * (slot + 1) {
        code.extend([
            W::LocalGet(length),
            W::I32Const(i as i32),
            W::I32LeU,
            W::BrIf(0),
            W::LocalGet(local),
        ]);
        if wide {
            code.extend([W::I64Const(8), W::I64Shl]);
        } else {
            code.extend([W::I32Const(8), W::I32Shl]);
        }
        code.extend([
            W::LocalGet(1),
            cast(bytes),
            W::I32Const(i as i32),
            W::ArrayGetU(bytes),
        ]);
        if wide {
            code.extend([W::I64ExtendI32U, W::I64Or]);
        } else {
            code.push(W::I32Or);
        }
        code.push(W::LocalSet(local));
    }
    code.push(W::End);
}

fn seed_bytes(class: u32, bytes: u32, code: &mut Vec<W<'static>>) {
    let (length, fill, tmp) = (6, 7, 8);
    code.extend([
        W::LocalGet(1),
        cast(bytes),
        W::ArrayLen,
        W::LocalSet(length),
    ]);
    for slot in 0..4 {
        let local = slot + 2;
        pack_word(bytes, length, slot, local, false, code);
        if slot == 0 {
            code.extend([W::LocalGet(local), W::LocalSet(fill)]);
        }
        code.extend([
            W::LocalGet(length),
            W::I32Const((4 * slot) as i32),
            W::I32LeU,
            W::If(BlockType::Empty),
            W::LocalGet(fill),
            W::I32Const(SILVER),
            W::I32Add,
            W::LocalTee(fill),
        ]);
        mix(true, tmp, code);
        code.extend([W::LocalSet(local), W::End]);
    }
    code.extend([
        W::LocalGet(2),
        W::I32Const(-2),
        W::I32And,
        W::LocalSet(fill),
    ]);
    repair(fill, 4, 5, SILVER, tmp, code);
    store(class, A, [W::LocalGet(2), W::I32Const(1), W::I32Or], code);
    for slot in 1..4 {
        store(class, slot, [W::LocalGet(slot + 2)], code);
    }
}

pub(super) fn child<R: Read + Seek>(
    class: u32,
    source: u32,
    tmp: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let next = virtual_call(GENERATOR, "nextInt", "()I", linker)?;
    code.extend([
        W::I32WrapI64,
        W::I32Const(1),
        W::I32Shl,
        W::I32Const(1),
        W::I32Or,
    ]);
    for local in tmp..tmp + 3 {
        code.extend([W::LocalGet(source), W::Call(next), W::LocalSet(local)]);
    }
    repair(tmp, tmp + 1, tmp + 2, GOLDEN, tmp + 3, code);
    code.extend([
        W::LocalGet(tmp),
        W::LocalGet(tmp + 1),
        W::LocalGet(tmp + 2),
        W::StructNew(class),
    ]);
    Ok(())
}

impl Operation {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let generator = linker.classes.builtin(class).expect("LXM generator");
        let wide = !matches!(
            generator,
            Builtin::Collections(Class::L32X64 | Class::InternalL32X64)
        );
        let star_star = matches!(
            generator,
            Builtin::Collections(Class::L64X128StarStar | Class::InternalL64X128StarStar)
        );
        let words = lxm64::words(generator);
        let state_words = lxm64::state_words(generator);
        let ring = if words == 16 {
            Some(linker.classes.load("[J")?)
        } else {
            None
        };
        let word = if wide { ValType::I64 } else { ValType::I32 };
        Ok(match self {
            Self::Init(Seed::Bytes) if wide => {
                nonnull(1, linker, code);
                lxm64::seed_bytes(
                    class,
                    state_words,
                    words,
                    ring,
                    linker.classes.load("[B")?,
                    code,
                );
                let mut locals = vec![word; (2 * state_words + words) as usize];
                locals.extend([ValType::I32, word, word]);
                locals
            }
            Self::Init(Seed::Bytes) => {
                nonnull(1, linker, code);
                seed_bytes(class, linker.classes.load("[B")?, code);
                vec![ValType::I32; 7]
            }
            Self::Init(Seed::Long) => {
                code.push(W::LocalGet(1));
                if wide {
                    lxm64::seed_long(class, state_words, words, ring, code)
                } else {
                    seed_long(class, 1, 2, code)
                }
                vec![word]
            }
            Self::Init(Seed::Default) => {
                let state = linker.global(Value::Long);
                let now = static_call(class, Builtin::System, "nanoTime", "()J", linker)?;
                code.extend([
                    W::GlobalGet(state),
                    W::I64Eqz,
                    W::If(BlockType::Empty),
                    W::Call(now),
                    W::GlobalSet(state),
                    W::End,
                    W::GlobalGet(state),
                    W::GlobalGet(state),
                    W::I64Const(-7046029254386353131),
                    W::I64Add,
                    W::GlobalSet(state),
                ]);
                if wide {
                    lxm64::seed_long(class, state_words, words, ring, code)
                } else {
                    seed_long(class, 1, 2, code)
                }
                vec![ValType::I64, word]
            }
            Self::Int => {
                field(class, S, 0, code);
                field(class, X0, 0, code);
                code.push(W::I32Add);
                mix(false, 1, code);
                code.extend([W::LocalGet(0), cast(class)]);
                field(class, S, 0, code);
                code.extend([W::I32Const(-1380669139), W::I32Mul]);
                field(class, A, 0, code);
                code.extend([
                    W::I32Add,
                    W::StructSet {
                        struct_type_index: class,
                        field_index: S,
                    },
                ]);
                field(class, X0, 0, code);
                code.push(W::LocalTee(1));
                field(class, X1, 0, code);
                code.extend([W::I32Xor, W::LocalSet(2)]);
                store(
                    class,
                    X0,
                    [
                        W::LocalGet(1),
                        W::I32Const(26),
                        W::I32Rotl,
                        W::LocalGet(2),
                        W::I32Xor,
                        W::LocalGet(2),
                        W::I32Const(9),
                        W::I32Shl,
                        W::I32Xor,
                    ],
                    code,
                );
                store(
                    class,
                    X1,
                    [W::LocalGet(2), W::I32Const(13), W::I32Rotl],
                    code,
                );
                vec![ValType::I32; 2]
            }
            Self::Long if wide => {
                lxm64::next(class, state_words, words, ring, star_star, linker, code)?;
                if ring.is_some() {
                    vec![word, word, word, PAYLOAD, ValType::I32, ValType::I32]
                } else {
                    vec![word; words as usize]
                }
            }
            Self::Long => {
                let next = virtual_call(
                    owner(linker.classes.target_release()),
                    "nextInt",
                    "()I",
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(next),
                    W::I64ExtendI32S,
                    W::I64Const(32),
                    W::I64Shl,
                    W::LocalGet(0),
                    W::Call(next),
                    W::I64ExtendI32S,
                    W::I64Xor,
                ]);
                vec![]
            }
            Self::Split(explicit) => {
                let source = u32::from(explicit);
                if explicit {
                    nonnull(source, linker, code);
                }
                code.extend([
                    W::LocalGet(source),
                    W::Call(virtual_call(GENERATOR, "nextLong", "()J", linker)?),
                ]);
                if wide {
                    lxm64::child(class, source, source + 1, linker, code)?
                } else {
                    child(class, source, source + 1, linker, code)?
                }
                vec![word; (1 + state_words + words) as usize]
            }
        })
    }
}
