//! Java 17 splittable generator interfaces and lazy split streams.
use super::*;
use crate::wasm::bytecode::{link::NULL_REF, sam, streams};

const GENERATOR: Builtin = Builtin::Collections(Class::SplittableGenerator);
const WITH_SOURCE: &str =
    "(Ljava/util/random/RandomGenerator$SplittableGenerator;)Ljava/util/SplittableRandom;";
const UNSIZED: &str = "()Ljava/util/stream/Stream;";
const SIZED: &str = "(J)Ljava/util/stream/Stream;";
const FACTORY: u32 = 0;
const SOURCE: u32 = 1;
const REMAINING: u32 = 2;
const INDEX: u32 = 3;
const SALT: u32 = 4;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    FromSource,
    Bridge(bool),
    Stream {
        sized: bool,
        explicit: bool,
        salted: bool,
    },
    DefaultSplits,
    Rngs(bool),
    Limited,
    Advance(bool),
    Bisect,
    Estimate,
    Flags,
}

impl Operation {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if matches!(self, Self::Stream { sized: true, .. } | Self::Limited) {
            code.extend([W::LocalGet(1), W::I64Const(0), W::I64GeS]);
            range::require("size must be non-negative", linker, code);
        }
        match self {
            Self::FromSource => {
                nonnull(1, linker, code);
                let next = virtual_call(
                    Builtin::Collections(Class::RandomGenerator),
                    "nextLong",
                    "()J",
                    linker,
                )?;
                // The second word is already mixed by the source, unlike split().
                code.extend([
                    W::LocalGet(1),
                    W::Call(next),
                    W::LocalGet(1),
                    W::Call(next),
                    W::LocalSet(2),
                ]);
                split::gamma(2, code);
                code.push(W::StructNew(class));
                return Ok(vec![ValType::I64]);
            }
            Self::Bridge(explicit) => {
                code.push(W::LocalGet(0));
                let desc = if explicit {
                    code.push(W::LocalGet(1));
                    WITH_SOURCE
                } else {
                    "()Ljava/util/SplittableRandom;"
                };
                code.push(W::Call(virtual_call(
                    split::OWNER_SPLIT,
                    "split",
                    desc,
                    linker,
                )?));
            }
            Self::DefaultSplits => {
                let splits = virtual_call(
                    GENERATOR,
                    "splits",
                    "(Ljava/util/random/RandomGenerator$SplittableGenerator;)Ljava/util/stream/Stream;",
                    linker,
                )?;
                code.extend([W::LocalGet(0), W::LocalGet(0), W::Call(splits)]);
            }
            Self::Limited => {
                let rngs = virtual_call(
                    Builtin::Collections(Class::StreamableGenerator),
                    "rngs",
                    UNSIZED,
                    linker,
                )?;
                let limit = virtual_call(
                    Builtin::Streams(streams::Class::Stream),
                    "limit",
                    SIZED,
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(rngs),
                    W::LocalGet(1),
                    W::Call(limit),
                ]);
            }
            Self::Rngs(sized) => {
                code.push(W::LocalGet(0));
                if sized {
                    code.push(W::LocalGet(1));
                }
                code.push(W::Call(virtual_call(
                    GENERATOR,
                    "splits",
                    if sized { SIZED } else { UNSIZED },
                    linker,
                )?));
            }
            Self::Stream {
                sized,
                explicit,
                salted,
            } => {
                let source = if explicit { 1 + u32::from(sized) } else { 0 };
                if explicit {
                    code.extend([W::LocalGet(source), W::RefIsNull, W::If(BlockType::Empty)]);
                    throw_new_with_message(
                        linker.exception(Builtin::NullPointerException),
                        W::Call(word("source should be non-null", linker)),
                        code,
                    );
                    code.push(W::End);
                }
                let cursor =
                    linker.builtin_instance(Builtin::Collections(Class::GeneratorSpliterator));
                let stream = static_call(
                    class,
                    Builtin::Streams(streams::Class::StreamSupport),
                    "stream",
                    "(Ljava/util/Spliterator;Z)Ljava/util/stream/Stream;",
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(source),
                    if sized {
                        W::LocalGet(1)
                    } else {
                        W::I64Const(i64::MAX)
                    },
                    W::I64Const(0),
                ]);
                if salted {
                    let tmp = 1 + u32::from(sized) + u32::from(explicit);
                    let next = virtual_call(
                        Builtin::Collections(Class::RandomGenerator),
                        "nextLong",
                        "()J",
                        linker,
                    )?;
                    salt(tmp, next, linker.classes.target_release() == 17, code);
                } else {
                    code.push(W::I64Const(0));
                }
                code.extend([W::StructNew(cursor), W::I32Const(0), W::Call(stream)]);
                if salted {
                    return Ok(vec![ValType::I64; 2]);
                }
            }
            Self::Estimate => field(class, REMAINING, 0, code),
            Self::Flags => code.push(W::I32Const(17728)), // SIZED | SUBSIZED | IMMUTABLE | NONNULL
            Self::Bisect => {
                let fork = virtual_call(
                    GENERATOR,
                    "split",
                    "()Ljava/util/random/RandomGenerator$SplittableGenerator;",
                    linker,
                )?;
                field(class, REMAINING, 0, code);
                code.extend([
                    W::LocalTee(1),
                    W::I64Const(1),
                    W::I64ShrU,
                    W::LocalTee(2),
                    W::I64Eqz,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                ]);
                store(
                    class,
                    REMAINING,
                    [W::LocalGet(1), W::LocalGet(2), W::I64Sub],
                    code,
                );
                field(class, FACTORY, 0, code);
                field(class, SOURCE, 0, code);
                code.extend([W::Call(fork), W::LocalGet(2)]);
                field(class, INDEX, 0, code);
                field(class, SALT, 0, code);
                code.push(W::StructNew(class));
                advance_index(class, W::LocalGet(2), 3, code);
                return Ok(vec![ValType::I64; 4]);
            }
            Self::Advance(all) => {
                let split = virtual_call(split::OWNER_SPLIT, "split", WITH_SOURCE, linker)?;
                let accept = virtual_call(
                    Builtin::Sam(sam::CONSUMER),
                    "accept",
                    "(Ljava/lang/Object;)V",
                    linker,
                )?;
                nonnull(1, linker, code);
                field(class, REMAINING, 0, code);
                code.extend([W::LocalTee(2), W::I64Eqz, W::If(BlockType::Empty)]);
                if !all {
                    code.push(W::I32Const(0));
                }
                code.extend([W::Return, W::End]);
                if all {
                    store(class, REMAINING, [W::I64Const(0)], code);
                    code.push(W::Loop(BlockType::Empty));
                }
                let release = linker.classes.target_release();
                code.push(W::LocalGet(1));
                field(class, SOURCE, 0, code);
                code.push(W::LocalSet(5));
                let owners = [
                    (lxm::owner(release), false),
                    (lxm64::owner(release), true),
                    (lxm64::star_owner(release), true),
                    (lxm64::x256_owner(release), true),
                    (lxm64::x1024_owner(release), true),
                    (lxm64::l128_owner(release), true),
                    (lxm64::l128x256_owner(release), true),
                    (lxm64::l128x1024_owner(release), true),
                ];
                for (owner, wide) in owners {
                    let generator = linker.classes.load_builtin(owner);
                    field(class, FACTORY, 0, code);
                    code.extend([
                        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(generator)),
                        W::If(BlockType::Result(
                            crate::wasm::bytecode::exceptions::PAYLOAD,
                        )),
                    ]);
                    field(class, INDEX, 0, code);
                    field(class, SALT, 0, code);
                    code.push(W::I64Or);
                    if wide {
                        lxm64::child(generator, 5, 10, linker, code)?;
                    } else {
                        lxm::child(generator, 5, 6, linker, code)?;
                    }
                    code.push(W::Else);
                }
                field(class, FACTORY, 0, code);
                code.extend([W::LocalGet(5), W::Call(split)]);
                code.extend(owners.map(|_| W::End));
                code.push(W::Call(accept));
                advance_index(class, W::I64Const(1), 3, code);
                if all {
                    code.extend([
                        W::LocalGet(2),
                        W::I64Const(1),
                        W::I64Sub,
                        W::LocalTee(2),
                        W::I64Eqz,
                        W::I32Eqz,
                        W::BrIf(0),
                        W::End,
                    ]);
                } else {
                    store(
                        class,
                        REMAINING,
                        [W::LocalGet(2), W::I64Const(1), W::I64Sub],
                        code,
                    );
                    code.push(W::I32Const(1));
                }
                let mut locals = vec![ValType::I64; 3];
                locals.push(crate::wasm::bytecode::exceptions::PAYLOAD);
                locals.extend([ValType::I32; 4]); // L32 child state and mixing temporary
                let max_locals = owners
                    .into_iter()
                    .map(|(owner, _)| lxm64::words(owner) + lxm64::state_words(owner) + 1)
                    .max()
                    .unwrap();
                locals.extend(std::iter::repeat_n(ValType::I64, max_locals as usize));
                return Ok(locals);
            }
        }
        Ok(vec![])
    }
}

// Expand the generator word into 15 digits and a low sentinel nibble.
// Java 17 used Math.multiplyHigh(seed, 15), later profiles use unsignedMultiplyHigh.
// Only the upper limb needs sign extension for the signed product.
fn salt(seed: u32, next: u32, signed: bool, code: &mut Vec<W<'static>>) {
    let salt = seed + 1;
    code.extend([
        W::LocalGet(0),
        W::Call(next),
        W::LocalSet(seed),
        W::I64Const(15 << 60),
        W::LocalSet(salt),
        W::Loop(BlockType::Empty),
        W::LocalGet(salt),
        W::I64Const(4),
        W::I64ShrU,
        W::LocalGet(seed),
        W::I64Const(32),
        if signed { W::I64ShrS } else { W::I64ShrU },
        W::I64Const(15),
        W::I64Mul,
        W::LocalGet(seed),
        W::I64Const(0xffffffff),
        W::I64And,
        W::I64Const(15),
        W::I64Mul,
        W::I64Const(32),
        W::I64ShrU,
        W::I64Add,
        W::I64Const(32),
        if signed { W::I64ShrS } else { W::I64ShrU },
        W::I64Const(60),
        W::I64Shl,
        W::I64Or,
        W::LocalSet(salt),
        W::LocalGet(seed),
        W::I64Const(15),
        W::I64Mul,
        W::LocalSet(seed),
        W::LocalGet(salt),
        W::I64Const(15),
        W::I64And,
        W::I64Eqz,
        W::BrIf(0),
        W::End,
        W::LocalGet(salt),
    ]);
}

fn advance_index(class: u32, offset: W<'static>, index: u32, code: &mut Vec<W<'static>>) {
    let salt = index + 1;
    field(class, INDEX, 0, code);
    code.extend([offset, W::I64Add, W::LocalSet(index)]);
    store(class, INDEX, [W::LocalGet(index)], code);
    field(class, SALT, 0, code);
    code.extend([
        W::LocalSet(salt),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(salt),
        W::I64Eqz,
        W::BrIf(1),
        W::LocalGet(salt),
        W::I64Const(0),
        W::LocalGet(salt),
        W::I64Sub,
        W::I64And,
        W::LocalGet(index),
        W::I64GtU,
        W::BrIf(1),
        W::LocalGet(salt),
        W::I64Const(4),
        W::I64Shl,
        W::LocalSet(salt),
        W::Br(0),
        W::End,
        W::End,
    ]);
    store(class, SALT, [W::LocalGet(salt)], code);
}
