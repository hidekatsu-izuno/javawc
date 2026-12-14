//! Immutable Java 25 padding layouts. Alignment participates in equality,
//! but a padding layout is always naturally aligned for its display string.
use super::*;
use crate::java::classfile::{BRIDGE, SYNTHETIC};
use crate::wasm::bytecode::exceptions::throw_new_with_message;

const ALIGNMENT: u32 = 0;
const LENGTH: u32 = 1;
const NAME: u32 = 2;
const ADD_NAME: &str = "(Ljava/lang/String;)Ljava/lang/foreign/PaddingLayout;";
const REMOVE_NAME: &str = "()Ljava/lang/foreign/PaddingLayout;";
const ALIGN: &str = "(J)Ljava/lang/foreign/PaddingLayout;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Factory,
    Abstract,
    Bridge(&'static str, &'static str),
    Get(u32),
    Name,
    WithName,
    WithoutName,
    WithAlignment,
    Text,
    Equal,
    Hash,
}

impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Layout, "paddingLayout", ALIGN) => Self::Factory,
        (Padding, "withName", ADD_NAME) => Self::Abstract,
        (Padding, "withoutName", REMOVE_NAME) => Self::Abstract,
        (Padding, "withByteAlignment", ALIGN) => Self::Abstract,
        (Padding | PaddingImpl, "withName", "(Ljava/lang/String;)Ljava/lang/foreign/MemoryLayout;") => Self::Bridge("withName", ADD_NAME),
        (Padding | PaddingImpl, "withoutName", "()Ljava/lang/foreign/MemoryLayout;") => Self::Bridge("withoutName", REMOVE_NAME),
        (Padding | PaddingImpl, "withByteAlignment", "(J)Ljava/lang/foreign/MemoryLayout;") => Self::Bridge("withByteAlignment", ALIGN),
        (PaddingImpl, "byteSize", "()J") => Self::Get(LENGTH),
        (PaddingImpl, "byteAlignment", "()J") => Self::Get(ALIGNMENT),
        (PaddingImpl, "name", "()Ljava/util/Optional;") => Self::Name,
        (PaddingImpl, "withName", ADD_NAME) => Self::WithName,
        (PaddingImpl, "withoutName", REMOVE_NAME) => Self::WithoutName,
        (PaddingImpl, "withByteAlignment", ALIGN) => Self::WithAlignment,
        (PaddingImpl, "toString", "()Ljava/lang/String;") => Self::Text,
        (PaddingImpl, "equals", "(Ljava/lang/Object;)Z") => Self::Equal,
        (PaddingImpl, "hashCode", "()I") => Self::Hash,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Factory => PUBLIC | STATIC,
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Bridge(..) => PUBLIC | BRIDGE | SYNTHETIC,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::Bridge(name, target) => {
                c.push(W::LocalGet(0));
                if target != REMOVE_NAME {
                    c.push(W::LocalGet(1));
                }
                c.push(W::Call(virtual_call(
                    Builtin::Foreign(Padding),
                    name,
                    target,
                    l,
                )?));
            }
            Self::Factory => {
                c.extend([W::LocalGet(0), W::I64Const(0), W::I64LeS]);
                invalid(class, 0, "Invalid byte size: ", l, c)?;
                c.extend([
                    W::I64Const(1),
                    W::LocalGet(0),
                    W::RefNull(NULL_REF),
                    W::StructNew(l.builtin_instance(Builtin::Foreign(PaddingImpl))),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Get(index) => field(class, index, 0, c),
            Self::Name => {
                field(class, NAME, 0, c);
                c.push(W::Call(static_call(
                    class,
                    Builtin::Http(super::super::http::Class::Optional),
                    "ofNullable",
                    "(Ljava/lang/Object;)Ljava/util/Optional;",
                    l,
                )?));
            }
            Self::WithName | Self::WithoutName => {
                if matches!(self, Self::WithName) {
                    nonnull(1, l, c);
                } else {
                    field(class, NAME, 0, c);
                    c.extend([
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        W::Return,
                        W::End,
                    ]);
                }
                field(class, ALIGNMENT, 0, c);
                field(class, LENGTH, 0, c);
                c.push(if matches!(self, Self::WithName) {
                    W::LocalGet(1)
                } else {
                    W::RefNull(NULL_REF)
                });
                c.push(W::StructNew(class));
            }
            Self::WithAlignment => {
                c.extend([
                    W::LocalGet(1),
                    W::I64Const(0),
                    W::I64LeS,
                    W::LocalGet(1),
                    W::I64Popcnt,
                    W::I64Const(1),
                    W::I64Ne,
                    W::I32Or,
                ]);
                invalid(class, 1, "Invalid alignment: ", l, c)?;
                c.push(W::LocalGet(1));
                field(class, LENGTH, 0, c);
                field(class, NAME, 0, c);
                c.push(W::StructNew(class));
                return Ok(vec![PAYLOAD]);
            }
            Self::Text => {
                c.push(literal("x", l));
                field(class, LENGTH, 0, c);
                c.push(W::Call(decimal(class, l)?));
                c.push(W::Call(l.concatenate_strings(2)));
                c.push(W::LocalSet(1));
                field(class, NAME, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(1),
                    W::Else,
                    W::LocalGet(1),
                    literal("(", l),
                ]);
                field(class, NAME, 0, c);
                c.extend([literal(")", l), W::Call(l.concatenate_strings(4)), W::End]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Equal => {
                c.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(wasm_encoder::HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                for index in [LENGTH, ALIGNMENT] {
                    field(class, index, 0, c);
                    field(class, index, 1, c);
                    c.push(W::I64Eq);
                }
                c.push(W::I32And);
                field(class, NAME, 0, c);
                c.extend([W::RefIsNull, W::If(BlockType::Result(ValType::I32))]);
                field(class, NAME, 1, c);
                c.extend([W::RefIsNull, W::Else]);
                field(class, NAME, 0, c);
                field(class, NAME, 1, c);
                c.extend([
                    W::Call(l.string_equals()),
                    W::End,
                    W::I32And,
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
            Self::Hash => {
                // Objects.hash(Objects.hash(name, size, alignment), size).
                field(class, NAME, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(0),
                    W::Else,
                ]);
                field(class, NAME, 0, c);
                c.extend([
                    W::Call(virtual_call(Builtin::String, "hashCode", "()I", l)?),
                    W::End,
                    W::I32Const(31),
                    W::I32Add,
                ]);
                for index in [LENGTH, ALIGNMENT] {
                    c.extend([W::I32Const(31), W::I32Mul]);
                    field(class, index, 0, c);
                    field(class, index, 0, c);
                    c.extend([W::I64Const(32), W::I64ShrU, W::I64Xor, W::I32WrapI64]);
                    if index == LENGTH {
                        c.push(W::LocalTee(1));
                    }
                    c.push(W::I32Add);
                }
                c.extend([
                    W::I32Const(31),
                    W::I32Add,
                    W::I32Const(31),
                    W::I32Mul,
                    W::LocalGet(1),
                    W::I32Add,
                ]);
                return Ok(vec![ValType::I32]);
            }
        }
        Ok(vec![])
    }
}

fn decimal<R: Read + Seek>(class: u32, l: &mut Linker<R>) -> Result<u32> {
    static_call(
        class,
        Builtin::String,
        "valueOf",
        "(J)Ljava/lang/String;",
        l,
    )
}

fn literal<R: Read + Seek>(text: &str, l: &mut Linker<R>) -> W<'static> {
    W::Call(l.string_literal(&text.encode_utf16().collect::<Vec<_>>()).1)
}

fn invalid<R: Read + Seek>(
    class: u32,
    value: u32,
    prefix: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::If(BlockType::Empty),
        literal(prefix, l),
        W::LocalGet(value),
        W::Call(decimal(class, l)?),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(value + 1),
    ]);
    throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::LocalGet(value + 1),
        c,
    );
    c.push(W::End);
    Ok(())
}
