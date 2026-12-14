//! Immutable fixed-length sequences and their nested dimensions.
use super::*;
use crate::java::classfile::{BRIDGE, SYNTHETIC, VARARGS};
use crate::wasm::bytecode::concat::word;
use wasm_encoder::HeapType;

const ALIGN: u32 = 0;
const LENGTH: u32 = 1;
const NAME: u32 = 2;
const ELEMENT: u32 = 3;
const COUNT: u32 = 4;
const FACTORY: &str = "(JLjava/lang/foreign/MemoryLayout;)Ljava/lang/foreign/SequenceLayout;";
const WITH_NAME: &str = "(Ljava/lang/String;)Ljava/lang/foreign/SequenceLayout;";
const WITH_ALIGN: &str = "(J)Ljava/lang/foreign/SequenceLayout;";
const VOID_LAYOUT: &str = "()Ljava/lang/foreign/MemoryLayout;";
const LAYOUT: Builtin = Builtin::Foreign(Layout);
const INVALID: Builtin = Builtin::IllegalArgumentException;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Factory,
    Abstract(bool),
    Field(u32),
    Name,
    Named(bool),
    Aligned,
    Resized,
    Flatten,
    Reshape,
    Bridge(bool),
    Equals,
    Hash,
    Text,
}

impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Layout, "sequenceLayout", FACTORY) => Self::Factory,
        (SequenceImpl, "byteSize", "()J") => Self::Field(LENGTH),
        (SequenceImpl, "byteAlignment", "()J") => Self::Field(ALIGN),
        (SequenceImpl, "name", "()Ljava/util/Optional;") => Self::Name,
        (SequenceImpl, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (SequenceImpl, "hashCode", "()I") => Self::Hash,
        (SequenceImpl, "toString", "()Ljava/lang/String;") => Self::Text,
        (Sequence | SequenceImpl, "elementLayout", VOID_LAYOUT) => Self::declared(class, Self::Field(ELEMENT)),
        (Sequence | SequenceImpl, "elementCount", "()J") => Self::declared(class, Self::Field(COUNT)),
        (Sequence | SequenceImpl, "withElementCount", WITH_ALIGN) => Self::declared(class, Self::Resized),
        (Sequence | SequenceImpl, "flatten", "()Ljava/lang/foreign/SequenceLayout;") => Self::declared(class, Self::Flatten),
        (Sequence | SequenceImpl, "reshape", "([J)Ljava/lang/foreign/SequenceLayout;") => Self::declared(class, Self::Reshape),
        (Sequence | SequenceImpl, "withName", WITH_NAME) => Self::declared(class, Self::Named(true)),
        (Sequence | SequenceImpl, "withoutName", VOID_LAYOUT) => Self::declared(class, Self::Named(false)),
        (Sequence | SequenceImpl, "withByteAlignment", WITH_ALIGN) => Self::declared(class, Self::Aligned),
        (Sequence | SequenceImpl, "withName", "(Ljava/lang/String;)Ljava/lang/foreign/MemoryLayout;") => Self::Bridge(true),
        (Sequence | SequenceImpl, "withByteAlignment", "(J)Ljava/lang/foreign/MemoryLayout;") => Self::Bridge(false),
    }
    fn declared(owner: Class, op: Self) -> Self {
        if owner == Sequence {
            Self::Abstract(matches!(op, Self::Reshape))
        } else {
            op
        }
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Factory => STATIC,
                Self::Abstract(args) => ABSTRACT | if args { VARARGS } else { 0 },
                Self::Bridge(_) => BRIDGE | SYNTHETIC,
                Self::Reshape => VARARGS,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let ty = l.builtin_instance(Builtin::Foreign(SequenceImpl));
        let mut locals = vec![];
        match self {
            Self::Abstract(_) => c.push(W::Unreachable),
            Self::Factory | Self::Resized => {
                let factory = matches!(self, Self::Factory);
                let n = if factory { 0 } else { 1 };
                const ELEMENT_SIZE: u32 = 2;
                const ALIGNMENT: u32 = 3;
                locals.extend([ValType::I64; 2]);
                c.extend([W::LocalGet(n), W::I64Const(0), W::I64LtS]);
                reject(INVALID, l, c);
                let size = virtual_call(LAYOUT, "byteSize", "()J", l)?;
                if factory {
                    nonnull(1, l, c);
                    let align = virtual_call(LAYOUT, "byteAlignment", "()J", l)?;
                    c.extend([
                        W::LocalGet(1),
                        W::Call(align),
                        W::LocalSet(ALIGNMENT),
                        W::LocalGet(1),
                        W::Call(size),
                        W::LocalTee(ELEMENT_SIZE),
                        W::LocalGet(ALIGNMENT),
                        W::I64RemU,
                        W::I64Eqz,
                        W::I32Eqz,
                    ]);
                    reject(INVALID, l, c);
                } else {
                    field(ty, ELEMENT, 0, c);
                    c.extend([W::Call(size), W::LocalSet(ELEMENT_SIZE)]);
                    field(ty, ALIGN, 0, c);
                    c.push(W::LocalSet(ALIGNMENT));
                }
                // Avoid division by zero for nested zero-length sequences.
                c.extend([
                    W::LocalGet(ELEMENT_SIZE),
                    W::I64Eqz,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(n),
                    W::I64Const(i64::MAX),
                    W::LocalGet(ELEMENT_SIZE),
                    W::I64DivU,
                    W::I64GtU,
                ]);
                reject(INVALID, l, c);
                c.push(W::End);
                c.extend([
                    W::LocalGet(ALIGNMENT),
                    W::LocalGet(ELEMENT_SIZE),
                    W::LocalGet(n),
                    W::I64Mul,
                ]);
                if factory {
                    c.extend([W::RefNull(NULL_REF), W::LocalGet(1)]);
                } else {
                    field(ty, NAME, 0, c);
                    field(ty, ELEMENT, 0, c);
                }
                c.extend([W::LocalGet(n), W::StructNew(ty)]);
            }
            Self::Field(idx) => field(ty, idx, 0, c),
            Self::Name => {
                field(ty, NAME, 0, c);
                c.push(W::Call(static_call(
                    class,
                    Builtin::Http(super::super::http::Class::Optional),
                    "ofNullable",
                    "(Ljava/lang/Object;)Ljava/util/Optional;",
                    l,
                )?));
            }
            Self::Bridge(named) => {
                let (name, descriptor) = if named {
                    ("withName", WITH_NAME)
                } else {
                    ("withByteAlignment", WITH_ALIGN)
                };
                let call = virtual_call(Builtin::Foreign(Sequence), name, descriptor, l)?;
                c.extend([W::LocalGet(0), W::LocalGet(1), W::Call(call)]);
            }
            Self::Named(_) | Self::Aligned => {
                if matches!(self, Self::Named(true)) {
                    nonnull(1, l, c);
                }
                if matches!(self, Self::Aligned) {
                    c.push(W::LocalGet(1));
                    field(ty, ELEMENT, 0, c);
                    c.extend([
                        W::Call(virtual_call(LAYOUT, "byteAlignment", "()J", l)?),
                        W::I64LtS,
                        W::LocalGet(1),
                        W::I64Popcnt,
                        W::I64Const(1),
                        W::I64Ne,
                        W::I32Or,
                    ]);
                    reject(INVALID, l, c);
                }
                for i in 0..=COUNT {
                    match (self, i) {
                        (Self::Named(true), NAME) | (Self::Aligned, ALIGN) => {
                            c.push(W::LocalGet(1))
                        }
                        (Self::Named(false), NAME) => c.push(W::RefNull(NULL_REF)),
                        _ => field(ty, i, 0, c),
                    }
                }
                c.push(W::StructNew(ty));
            }
            Self::Flatten | Self::Reshape => {
                let reshape = matches!(self, Self::Reshape);
                if reshape {
                    nonnull(1, l, c);
                }
                let count = if reshape { 2 } else { 1 };
                let leaf = count + 1;
                locals.extend([ValType::I64, PAYLOAD]);
                field(ty, COUNT, 0, c);
                c.push(W::LocalSet(count));
                field(ty, ELEMENT, 0, c);
                c.push(W::LocalSet(leaf));
                // The product and innermost element determine the flattened layout.
                // A new shape intentionally drops outer names and extra alignment.
                c.extend([
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(leaf),
                    W::RefTestNonNull(HeapType::Concrete(ty)),
                    W::I32Eqz,
                    W::BrIf(1),
                ]);
                field(ty, COUNT, leaf, c);
                c.extend([W::LocalGet(count), W::I64Mul, W::LocalSet(count)]);
                field(ty, ELEMENT, leaf, c);
                c.extend([W::LocalSet(leaf), W::Br(0), W::End, W::End]);
                let factory = static_call(class, LAYOUT, "sequenceLayout", FACTORY, l)?;
                if reshape {
                    locals.extend(reshape_dims(factory, l, c)?);
                } else {
                    c.extend([W::LocalGet(count), W::LocalGet(leaf), W::Call(factory)]);
                }
            }
            Self::Equals => {
                c.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(ty)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                for i in [ALIGN, LENGTH, COUNT] {
                    field(ty, i, 0, c);
                    field(ty, i, 1, c);
                    c.extend([
                        W::I64Ne,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                }
                field(ty, NAME, 0, c);
                field(ty, NAME, 1, c);
                c.extend([
                    W::Call(static_call(
                        class,
                        Builtin::Objects,
                        "equals",
                        "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                        l,
                    )?),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                field(ty, ELEMENT, 0, c);
                field(ty, ELEMENT, 1, c);
                c.push(W::Call(virtual_call(
                    LAYOUT,
                    "equals",
                    "(Ljava/lang/Object;)Z",
                    l,
                )?));
            }
            Self::Hash => {
                // Objects.hash(Objects.hash(name, size, alignment), count, element).
                c.push(W::I32Const(31));
                field(ty, NAME, 0, c);
                c.extend([
                    W::Call(static_call(
                        class,
                        Builtin::Objects,
                        "hashCode",
                        "(Ljava/lang/Object;)I",
                        l,
                    )?),
                    W::I32Add,
                ]);
                for i in [LENGTH, ALIGN, COUNT] {
                    if i == COUNT {
                        c.extend([W::I32Const(31), W::I32Add]);
                    }
                    c.extend([W::I32Const(31), W::I32Mul]);
                    field(ty, i, 0, c);
                    field(ty, i, 0, c);
                    c.extend([
                        W::I64Const(32),
                        W::I64ShrU,
                        W::I64Xor,
                        W::I32WrapI64,
                        W::I32Add,
                    ]);
                }
                c.extend([W::I32Const(31), W::I32Mul]);
                field(ty, ELEMENT, 0, c);
                c.extend([
                    W::Call(virtual_call(LAYOUT, "hashCode", "()I", l)?),
                    W::I32Add,
                ]);
            }
            Self::Text => {
                let number = static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    "(J)Ljava/lang/String;",
                    l,
                )?;
                field(ty, ALIGN, 0, c);
                field(ty, ELEMENT, 0, c);
                c.extend([
                    W::Call(virtual_call(LAYOUT, "byteAlignment", "()J", l)?),
                    W::I64Eq,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(word("[", l)),
                    W::Else,
                ]);
                field(ty, ALIGN, 0, c);
                c.extend([
                    W::Call(number),
                    W::Call(word("%[", l)),
                    W::Call(l.concatenate_strings(2)),
                    W::End,
                ]);
                field(ty, ELEMENT, 0, c);
                c.extend([
                    W::Call(virtual_call(LAYOUT, "byteSize", "()J", l)?),
                    W::LocalSet(1),
                    W::I64Const(i64::MAX),
                    W::I64Const(1),
                    W::LocalGet(1),
                    W::LocalGet(1),
                    W::I64Eqz,
                    W::Select,
                    W::I64DivU,
                ]);
                field(ty, COUNT, 0, c);
                c.extend([
                    W::I64Eq,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(word("*", l)),
                    W::Else,
                ]);
                field(ty, COUNT, 0, c);
                c.extend([W::Call(number), W::End, W::Call(word(":", l))]);
                field(ty, ELEMENT, 0, c);
                c.push(W::Call(virtual_call(
                    LAYOUT,
                    "toString",
                    "()Ljava/lang/String;",
                    l,
                )?));
                field(ty, NAME, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(word("]", l)),
                    W::Else,
                    W::Call(word("](", l)),
                ]);
                field(ty, NAME, 0, c);
                c.extend([
                    W::Call(word(")", l)),
                    W::Call(l.concatenate_strings(3)),
                    W::End,
                    W::Call(l.concatenate_strings(5)),
                ]);
                locals.push(ValType::I64);
            }
        }
        Ok(locals)
    }
}

// Locals 2 and 3 already hold the flattened count and element, respectively.
fn reshape_dims<R: Read + Seek>(
    factory: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TOTAL: u32 = 2;
    const RESULT: u32 = 3;
    const INDEX: u32 = 4;
    const INFER: u32 = 5;
    const PRODUCT: u32 = 6;
    const DIM: u32 = 7;
    let longs = l.classes.load("[J")?;
    let len = |c: &mut Vec<W<'static>>| c.extend([W::LocalGet(1), cast(longs), W::ArrayLen]);
    let get = |c: &mut Vec<W<'static>>| {
        c.extend([
            W::LocalGet(1),
            cast(longs),
            W::LocalGet(INDEX),
            W::ArrayGet(longs),
        ])
    };
    len(c);
    c.push(W::I32Eqz);
    reject(INVALID, l, c);
    c.extend([
        W::I32Const(-1),
        W::LocalSet(INFER),
        W::I64Const(1),
        W::LocalSet(PRODUCT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
    ]);
    len(c);
    c.extend([W::I32GeU, W::BrIf(1)]);
    get(c);
    c.extend([
        W::LocalTee(DIM),
        W::I64Const(-1),
        W::I64Eq,
        W::If(BlockType::Empty),
        W::LocalGet(INFER),
        W::I32Const(-1),
        W::I32Ne,
    ]);
    reject(INVALID, l, c);
    c.extend([
        W::LocalGet(INDEX),
        W::LocalSet(INFER),
        W::Else,
        W::LocalGet(DIM),
        W::I64Const(0),
        W::I64LeS,
    ]);
    reject(INVALID, l, c);
    c.extend([
        W::LocalGet(DIM),
        W::LocalGet(PRODUCT),
        W::I64Mul,
        W::LocalSet(PRODUCT),
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    // OpenJDK writes the inferred dimension back into the caller's long[].
    c.extend([
        W::LocalGet(INFER),
        W::I32Const(-1),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(PRODUCT),
        W::I64Eqz,
    ]);
    reject(Builtin::ArithmeticException, l, c);
    c.extend([
        W::LocalGet(1),
        cast(longs),
        W::LocalGet(INFER),
        W::LocalGet(TOTAL),
        W::LocalGet(PRODUCT),
        W::I64DivS,
        W::LocalTee(DIM),
        W::ArraySet(longs),
        W::LocalGet(DIM),
        W::LocalGet(PRODUCT),
        W::I64Mul,
        W::LocalSet(PRODUCT),
        W::End,
        W::LocalGet(PRODUCT),
        W::LocalGet(TOTAL),
        W::I64Ne,
    ]);
    reject(INVALID, l, c);
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(INDEX),
    ]);
    get(c);
    c.extend([
        W::LocalGet(RESULT),
        W::Call(factory),
        W::LocalSet(RESULT),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(RESULT),
    ]);
    Ok(vec![ValType::I32, ValType::I32, ValType::I64, ValType::I64])
}
