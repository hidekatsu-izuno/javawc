//! Java 17+ leapable xoroshiro128++ and xoshiro256++ generators.
use super::*;
use factory::Seed;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Init(Seed),
    Long,
    Copy,
    Jump(bool),
    Distance(bool),
}

const GOLDEN: i64 = -7046029254386353131;
const SILVER: i64 = 7640891576956012809;

impl Operation {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let words = match linker.classes.builtin(class) {
            Some(Builtin::Collections(Class::Xoroshiro128 | Class::InternalXoroshiro128)) => 2,
            Some(Builtin::Collections(Class::Xoshiro256 | Class::InternalXoshiro256)) => 4,
            _ => unreachable!("leapable generator"),
        };
        let long = ValType::I64;
        Ok(match self {
            Self::Init(Seed::Bytes) => {
                nonnull(1, linker, code);
                lxm64::seed_bytes(class, 0, words, None, linker.classes.load("[B")?, code);
                let mut locals = vec![long; words as usize];
                locals.extend([ValType::I32, long, long]);
                locals
            }
            Self::Init(seed) => {
                let default = matches!(seed, Seed::Default);
                if default {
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
                        W::I64Const(GOLDEN),
                        W::I64Add,
                        W::GlobalSet(state),
                    ]);
                } else {
                    code.push(W::LocalGet(1));
                }
                code.extend([W::I64Const(SILVER), W::I64Xor, W::LocalSet(1)]);
                for i in 0..words {
                    code.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(1),
                        W::I64Const(GOLDEN.wrapping_mul(i64::from(i))),
                        W::I64Add,
                        W::LocalSet(2),
                    ]);
                    split::mix64(2, code);
                    code.push(W::StructSet {
                        struct_type_index: class,
                        field_index: i,
                    });
                }
                vec![long; 1 + usize::from(default)]
            }
            Self::Long => {
                field(class, 0, 0, code);
                field(class, words - 1, 0, code);
                code.extend([
                    W::I64Add,
                    W::I64Const(if words == 2 { 17 } else { 23 }),
                    W::I64Rotl,
                ]);
                field(class, 0, 0, code);
                code.push(W::I64Add);
                advance(class, words, code);
                vec![long; words as usize]
            }
            Self::Copy => {
                for i in 0..words {
                    field(class, i, 0, code);
                }
                code.push(W::StructNew(class));
                vec![]
            }
            Self::Jump(leap) => {
                jump(class, words, leap, code);
                vec![long; (2 * words + 1) as usize]
            }
            Self::Distance(leap) => {
                let exponent = words * if leap { 48 } else { 32 };
                code.push(W::F64Const(2.0_f64.powi(exponent as i32).into()));
                vec![]
            }
        })
    }
}

// Locals 1..=words are scratch space for the state transition.
fn advance(class: u32, words: u32, code: &mut Vec<W<'static>>) {
    if words == 4 {
        lxm64::xoshiro256(class, 0, code);
        return;
    }
    // xoroshiro128++ uses a different rotation triplet from the LXM generators.
    field(class, 0, 0, code);
    code.push(W::LocalTee(1));
    field(class, 1, 0, code);
    code.extend([W::I64Xor, W::LocalSet(2)]);
    store(
        class,
        0,
        [
            W::LocalGet(1),
            W::I64Const(49),
            W::I64Rotl,
            W::LocalGet(2),
            W::I64Xor,
            W::LocalGet(2),
            W::I64Const(21),
            W::I64Shl,
            W::I64Xor,
        ],
        code,
    );
    store(
        class,
        1,
        [W::LocalGet(2), W::I64Const(28), W::I64Rotl],
        code,
    );
}

fn jump(class: u32, words: u32, leap: bool, code: &mut Vec<W<'static>>) {
    // Coefficients for powers of the state transition, least significant bit first.
    let polynomial: &[i64] = match (words, leap) {
        (2, false) => &[3159176899437800924, 689838746718161413],
        (2, true) => &[3895567441539718553, -7174682294107748637],
        (4, false) => &[
            1733541517147835066,
            -3051731464161248980,
            -6244198995065845334,
            4155657270789760540,
        ],
        (4, true) => &[
            8566230491382795199,
            -4251311993797857357,
            8606660816089834049,
            4111957640723818037,
        ],
        _ => unreachable!(),
    };
    let acc = words + 1;
    let mask = acc + words;
    for &coefficient in polynomial {
        code.extend([
            W::I64Const(1),
            W::LocalSet(mask),
            W::Loop(BlockType::Empty),
            W::I64Const(coefficient),
            W::LocalGet(mask),
            W::I64And,
            W::I64Const(0),
            W::I64Ne,
            W::If(BlockType::Empty),
        ]);
        for i in 0..words {
            field(class, i, 0, code);
            code.extend([W::LocalGet(acc + i), W::I64Xor, W::LocalSet(acc + i)]);
        }
        code.push(W::End);
        advance(class, words, code);
        code.extend([
            W::LocalGet(mask),
            W::I64Const(1),
            W::I64Shl,
            W::LocalTee(mask),
            W::I64Const(0),
            W::I64Ne,
            W::BrIf(0),
            W::End,
        ]);
    }
    for i in 0..words {
        store(class, i, [W::LocalGet(acc + i)], code);
    }
}
