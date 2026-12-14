//! Struct and union members are kept in an immutable List. The natural
//! alignment remains the lower bound even after an explicit override.
use super::*;
use crate::java::classfile::{BRIDGE, SYNTHETIC, VARARGS};

const ALIGN: u32 = 0;
const SIZE_BYTES: u32 = 1;
const NAME: u32 = 2;
const MEMBERS: u32 = 3;
const MIN_ALIGN: u32 = 4;
const LIST: Builtin = Builtin::Collections(super::super::collections::Class::List);
const LAYOUT: Builtin = Builtin::Foreign(Layout);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Factory(Class),
    Abstract,
    Bridge(Class, &'static str, &'static str),
    Field(u32),
    Name,
    Change(u32, bool),
    Object(Class, &'static str),
}

type Entry = (&'static str, &'static str, Op);
macro_rules! changes {
    ($ret:literal) => {
        [
            (
                "withName",
                concat!("(Ljava/lang/String;)Ljava/lang/foreign/", $ret, ";"),
                Op::Change(NAME, true),
            ),
            (
                "withoutName",
                concat!("()Ljava/lang/foreign/", $ret, ";"),
                Op::Change(NAME, false),
            ),
            (
                "withByteAlignment",
                concat!("(J)Ljava/lang/foreign/", $ret, ";"),
                Op::Change(ALIGN, true),
            ),
        ]
    };
}
const STRUCT: [Entry; 3] = changes!("StructLayout");
const UNION: [Entry; 3] = changes!("UnionLayout");
const GROUP: [Entry; 3] = changes!("GroupLayout");
const MEMORY: [Entry; 3] = changes!("MemoryLayout");

pub(super) fn entries(class: Class) -> impl Iterator<Item = Entry> {
    let base: &[Entry] = match class {
        Layout => &[
            (
                "structLayout",
                "([Ljava/lang/foreign/MemoryLayout;)Ljava/lang/foreign/StructLayout;",
                Op::Factory(StructImpl),
            ),
            (
                "unionLayout",
                "([Ljava/lang/foreign/MemoryLayout;)Ljava/lang/foreign/UnionLayout;",
                Op::Factory(UnionImpl),
            ),
        ],
        Group => &[("memberLayouts", "()Ljava/util/List;", Op::Abstract)],
        StructImpl | UnionImpl => &[
            ("memberLayouts", "()Ljava/util/List;", Op::Field(MEMBERS)),
            ("byteSize", "()J", Op::Field(SIZE_BYTES)),
            ("byteAlignment", "()J", Op::Field(ALIGN)),
            ("name", "()Ljava/util/Optional;", Op::Name),
        ],
        _ => &[],
    };
    let (owner, target): (_, &[Entry]) = match class {
        Struct | StructImpl => (Struct, &STRUCT),
        Union | UnionImpl => (Union, &UNION),
        Group => (Group, &GROUP),
        _ => (Layout, &[]),
    };
    let implementation = matches!(class, StructImpl | UnionImpl);
    let bridges = move |methods: &'static [Entry]| {
        methods
            .iter()
            .zip(target)
            .map(move |(&(n, d, _), &(_, result, _))| (n, d, Op::Bridge(owner, n, result)))
    };
    base.iter()
        .copied()
        .chain(
            target
                .iter()
                .map(move |&(n, d, op)| (n, d, if implementation { op } else { Op::Abstract })),
        )
        .chain(bridges(&MEMORY))
        .chain(bridges(if owner == Group { &[] } else { &GROUP }))
        .chain(
            [
                ("equals", "(Ljava/lang/Object;)Z"),
                ("hashCode", "()I"),
                ("toString", "()Ljava/lang/String;"),
            ]
            .into_iter()
            .filter(move |_| implementation)
            .map(move |(n, d)| (n, d, Op::Object(class, n))),
        )
}

impl Op {
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Factory(_) => STATIC | VARARGS,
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
        match self {
            Self::Factory(owner) => return factory(class, owner, l, c),
            Self::Abstract => c.push(W::Unreachable),
            Self::Object(owner, method) => {
                return super::group_text::emit(class, owner, method, l, c);
            }
            Self::Bridge(owner, n, d) => {
                c.push(W::LocalGet(0));
                if n != "withoutName" {
                    c.push(W::LocalGet(1));
                }
                c.push(W::Call(virtual_call(Builtin::Foreign(owner), n, d, l)?));
            }
            Self::Field(i) => field(class, i, 0, c),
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
            Self::Change(index, arg) => {
                if index == ALIGN {
                    c.push(W::LocalGet(1));
                    field(class, MIN_ALIGN, 0, c);
                    c.extend([
                        W::I64LtS,
                        W::LocalGet(1),
                        W::I64Popcnt,
                        W::I64Const(1),
                        W::I64Ne,
                        W::I32Or,
                    ]);
                    reject(Builtin::IllegalArgumentException, l, c);
                } else if arg {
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
                for i in ALIGN..=MIN_ALIGN {
                    if i == index {
                        c.push(if arg {
                            W::LocalGet(1)
                        } else {
                            W::RefNull(NULL_REF)
                        });
                    } else {
                        field(class, i, 0, c);
                    }
                }
                c.push(W::StructNew(class));
            }
        }
        Ok(vec![])
    }
}

fn factory<R: Read + Seek>(
    class: u32,
    owner: Class,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LIST_REF: u32 = 1;
    const INDEX: u32 = 2;
    const MEMBER: u32 = 3;
    const LENGTH: u32 = 4;
    const ALIGNMENT: u32 = 5;
    const MEMBER_SIZE: u32 = 6;
    const MEMBER_ALIGN: u32 = 7;
    // List.of also validates all members before checking alignment constraints.
    c.extend([
        W::LocalGet(0),
        W::Call(static_call(
            class,
            LIST,
            "of",
            "([Ljava/lang/Object;)Ljava/util/List;",
            l,
        )?),
        W::LocalSet(LIST_REF),
        W::I64Const(1),
        W::LocalSet(ALIGNMENT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LIST_REF),
        W::Call(virtual_call(LIST, "size", "()I", l)?),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(LIST_REF),
        W::LocalGet(INDEX),
        W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
        W::LocalTee(MEMBER),
        W::Call(virtual_call(LAYOUT, "byteAlignment", "()J", l)?),
        W::LocalSet(MEMBER_ALIGN),
        W::LocalGet(MEMBER),
        W::Call(virtual_call(LAYOUT, "byteSize", "()J", l)?),
        W::LocalSet(MEMBER_SIZE),
    ]);
    if owner == StructImpl {
        c.extend([
            W::LocalGet(LENGTH),
            W::LocalGet(MEMBER_ALIGN),
            W::I64RemU,
            W::I64Eqz,
            W::I32Eqz,
        ]);
        reject(Builtin::IllegalArgumentException, l, c);
        c.extend([
            W::LocalGet(LENGTH),
            W::LocalGet(MEMBER_SIZE),
            W::I64Add,
            W::LocalTee(LENGTH),
            W::I64Const(0),
            W::I64LtS,
        ]);
        reject(Builtin::IllegalArgumentException, l, c);
    } else {
        maximum(LENGTH, MEMBER_SIZE, c);
    }
    maximum(ALIGNMENT, MEMBER_ALIGN, c);
    c.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(ALIGNMENT),
        W::LocalGet(LENGTH),
        W::RefNull(NULL_REF),
        W::LocalGet(LIST_REF),
        W::LocalGet(ALIGNMENT),
        W::StructNew(l.builtin_instance(Builtin::Foreign(owner))),
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I64,
        ValType::I64,
        ValType::I64,
        ValType::I64,
    ])
}
fn maximum(result: u32, value: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(result),
        W::LocalGet(value),
        W::I64LtU,
        W::If(BlockType::Empty),
        W::LocalGet(value),
        W::LocalSet(result),
        W::End,
    ]);
}
