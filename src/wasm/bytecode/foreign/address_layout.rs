//! Immutable address metadata for the runtime's 64-bit guest addresses.
use super::*;
use crate::java::classfile::{BRIDGE, SYNTHETIC};
use crate::wasm::bytecode::{concat::word, exceptions::throw_new_with_message};
use wasm_encoder::HeapType;

const ALIGN: u32 = 0;
const LITTLE: u32 = 1;
const NAME: u32 = 2;
pub(super) const TARGET: u32 = 3;
const WITH_NAME: &str = "(Ljava/lang/String;)Ljava/lang/foreign/AddressLayout;";
const ADDRESS_RESULT: &str = "()Ljava/lang/foreign/AddressLayout;";
const ALIGNMENT: &str = "(J)Ljava/lang/foreign/AddressLayout;";
const ORDER: &str = "(Ljava/nio/ByteOrder;)Ljava/lang/foreign/AddressLayout;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Abstract,
    Size,
    Alignment,
    Order,
    Carrier,
    Optional(u32),
    Copy(u32, bool),
    Bridge(&'static str, &'static str),
    Equals,
    Hash,
    Text,
}

impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (AddressImpl, "byteSize", "()J") => Self::Size,
        (AddressImpl, "byteAlignment", "()J") => Self::Alignment,
        (AddressImpl, "order", "()Ljava/nio/ByteOrder;") => Self::Order,
        (AddressImpl, "carrier", "()Ljava/lang/Class;") => Self::Carrier,
        (AddressImpl, "name", "()Ljava/util/Optional;") => Self::Optional(NAME),
        (AddressImpl, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (AddressImpl, "hashCode", "()I") => Self::Hash,
        (AddressImpl, "toString", "()Ljava/lang/String;") => Self::Text,
        (Address | AddressImpl, "targetLayout", "()Ljava/util/Optional;") => Self::declared(class, Self::Optional(TARGET)),
        (Address | AddressImpl, "withTargetLayout", "(Ljava/lang/foreign/MemoryLayout;)Ljava/lang/foreign/AddressLayout;") => Self::declared(class, Self::Copy(TARGET, true)),
        (Address | AddressImpl, "withoutTargetLayout", ADDRESS_RESULT) => Self::declared(class, Self::Copy(TARGET, false)),
        (Address | AddressImpl, "withName", WITH_NAME) => Self::declared(class, Self::Copy(NAME, true)),
        (Address | AddressImpl, "withoutName", ADDRESS_RESULT) => Self::declared(class, Self::Copy(NAME, false)),
        (Address | AddressImpl, "withByteAlignment", ALIGNMENT) => Self::declared(class, Self::Copy(ALIGN, true)),
        (Address | AddressImpl, "withOrder", ORDER) => Self::declared(class, Self::Copy(LITTLE, true)),
        (Address | AddressImpl, "withName", "(Ljava/lang/String;)Ljava/lang/foreign/ValueLayout;") => Self::Bridge("withName", WITH_NAME),
        (Address | AddressImpl, "withoutName", "()Ljava/lang/foreign/ValueLayout;") => Self::Bridge("withoutName", ADDRESS_RESULT),
        (Address | AddressImpl, "withByteAlignment", "(J)Ljava/lang/foreign/ValueLayout;") => Self::Bridge("withByteAlignment", ALIGNMENT),
        (Address | AddressImpl, "withOrder", "(Ljava/nio/ByteOrder;)Ljava/lang/foreign/ValueLayout;") => Self::Bridge("withOrder", ORDER),
        (Address | AddressImpl, "withName", "(Ljava/lang/String;)Ljava/lang/foreign/MemoryLayout;") => Self::Bridge("withName", WITH_NAME),
        (Address | AddressImpl, "withoutName", "()Ljava/lang/foreign/MemoryLayout;") => Self::Bridge("withoutName", ADDRESS_RESULT),
        (Address | AddressImpl, "withByteAlignment", "(J)Ljava/lang/foreign/MemoryLayout;") => Self::Bridge("withByteAlignment", ALIGNMENT),
    }
    fn declared(owner: Class, op: Self) -> Self {
        if owner == Address { Self::Abstract } else { op }
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::Bridge(..) => BRIDGE | SYNTHETIC,
                _ => 0,
            }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let ty = l.builtin_instance(Builtin::Foreign(AddressImpl));
        let mut locals = vec![];
        let order = Builtin::Nio(super::super::nio::Class::ByteOrder);
        if matches!(self, Self::Order | Self::Copy(LITTLE, _)) {
            let id = l.classes.load_builtin(order);
            c.push(W::Call(l.initialize(id)));
        }
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::Bridge(name, desc) => {
                c.push(W::LocalGet(0));
                if desc != ADDRESS_RESULT {
                    c.push(W::LocalGet(1));
                }
                c.push(W::Call(virtual_call(
                    Builtin::Foreign(Address),
                    name,
                    desc,
                    l,
                )?));
            }
            Self::Size => c.push(W::I64Const(8)),
            Self::Alignment => field(ty, ALIGN, 0, c),
            Self::Carrier => {
                let segment = l.classes.load_builtin(Builtin::Foreign(Segment));
                c.push(W::Call(l.class_mirror(segment).1));
            }
            Self::Order => {
                field(ty, LITTLE, 0, c);
                c.extend([
                    W::If(BlockType::Result(PAYLOAD)),
                    W::GlobalGet(l.object_constant(order, "LITTLE_ENDIAN").index),
                    W::Else,
                    W::GlobalGet(l.object_constant(order, "BIG_ENDIAN").index),
                    W::End,
                ]);
            }
            Self::Optional(i) => {
                field(ty, i, 0, c);
                c.push(W::Call(static_call(
                    class,
                    Builtin::Http(super::super::http::Class::Optional),
                    "ofNullable",
                    "(Ljava/lang/Object;)Ljava/util/Optional;",
                    l,
                )?));
            }
            Self::Copy(slot, present) => {
                if slot == ALIGN {
                    locals.push(PAYLOAD);
                    c.extend([
                        W::LocalGet(1),
                        W::I64Const(0),
                        W::I64LeS,
                        W::LocalGet(1),
                        W::I64Popcnt,
                        W::I64Const(1),
                        W::I64Ne,
                        W::I32Or,
                        W::If(BlockType::Empty),
                        W::Call(word("Invalid alignment: ", l)),
                        W::LocalGet(1),
                        W::Call(decimal(class, l)?),
                        W::Call(l.concatenate_strings(2)),
                        W::LocalSet(2),
                    ]);
                    throw_new_with_message(
                        l.exception(Builtin::IllegalArgumentException),
                        W::LocalGet(2),
                        c,
                    );
                    c.push(W::End);
                } else if present {
                    nonnull(1, l, c);
                } else if slot == NAME {
                    field(ty, NAME, 0, c);
                    c.extend([
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        W::Return,
                        W::End,
                    ]);
                }
                for i in ALIGN..=TARGET {
                    if i != slot {
                        field(ty, i, 0, c);
                    } else if !present {
                        c.push(W::RefNull(NULL_REF));
                    } else {
                        c.push(W::LocalGet(1));
                        if i == LITTLE {
                            c.extend([
                                W::GlobalGet(l.object_constant(order, "LITTLE_ENDIAN").index),
                                W::RefEq,
                            ]);
                        }
                    }
                }
                c.push(W::StructNew(ty));
            }
            Self::Equals => {
                c.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(ty)),
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                for i in ALIGN..=TARGET {
                    field(ty, i, 0, c);
                    field(ty, i, 1, c);
                    c.push(match i {
                        ALIGN => W::I64Eq,
                        LITTLE => W::I32Eq,
                        _ => W::Call(static_call(
                            class,
                            Builtin::Objects,
                            "equals",
                            "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                            l,
                        )?),
                    });
                    if i != ALIGN {
                        c.push(W::I32And);
                    }
                }
                c.extend([W::Else, W::I32Const(0), W::End]);
            }
            Self::Hash => {
                c.push(W::I32Const(b'A' as i32));
                for i in ALIGN..=TARGET {
                    c.extend([W::I32Const(31), W::I32Mul]);
                    field(ty, i, 0, c);
                    if i == ALIGN {
                        field(ty, i, 0, c);
                        c.extend([W::I64Const(32), W::I64ShrU, W::I64Xor, W::I32WrapI64]);
                    } else if i >= NAME {
                        c.push(W::Call(static_call(
                            class,
                            Builtin::Objects,
                            "hashCode",
                            "(Ljava/lang/Object;)I",
                            l,
                        )?));
                    }
                    c.push(W::I32Add);
                }
            }
            Self::Text => {
                field(ty, ALIGN, 0, c);
                c.extend([
                    W::I64Const(8),
                    W::I64Eq,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(word("", l)),
                    W::Else,
                ]);
                field(ty, ALIGN, 0, c);
                c.extend([
                    W::Call(decimal(class, l)?),
                    W::Call(word("%", l)),
                    W::Call(l.concatenate_strings(2)),
                    W::End,
                ]);
                field(ty, LITTLE, 0, c);
                c.extend([
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(word("a8", l)),
                    W::Else,
                    W::Call(word("A8", l)),
                    W::End,
                ]);
                field(ty, NAME, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(word("", l)),
                    W::Else,
                    W::Call(word("(", l)),
                ]);
                field(ty, NAME, 0, c);
                c.extend([
                    W::Call(word(")", l)),
                    W::Call(l.concatenate_strings(3)),
                    W::End,
                ]);
                field(ty, TARGET, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(word("", l)),
                    W::Else,
                    W::Call(word(":", l)),
                ]);
                field(ty, TARGET, 0, c);
                c.extend([
                    W::Call(virtual_call(
                        Builtin::Foreign(Layout),
                        "toString",
                        "()Ljava/lang/String;",
                        l,
                    )?),
                    W::Call(l.concatenate_strings(2)),
                    W::End,
                    W::Call(l.concatenate_strings(4)),
                ]);
            }
        }
        Ok(locals)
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
