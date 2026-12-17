//! ProcessBuilder redirects. The first five tags match Redirect.Type ordinals.
// DISCARD has a separate tag for the host but reports Type.WRITE.
use super::*;
use crate::wasm::bytecode::{
    concat::word,
    documents::{cast, field, nonnull, virtual_call},
    enums, exceptions,
    instant::static_call,
    link::NULL_REF,
};
use wasm_encoder::{BlockType, HeapType};

const REDIRECT: Builtin = Builtin::Process(Class::Redirect);
const TARGET: Builtin = Builtin::Process(Class::Target);
const KIND: Builtin = Builtin::Process(Class::Kind);
const STRING: &str = "()Ljava/lang/String;";
const OBJECT_EQUALS: &str = "(Ljava/lang/Object;)Z";
const MERGE: u32 = 6;
const DISCARD: i32 = 5;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Action {
    Values,
    ValueOf,
    Create(i32),
    File,
    Type,
    Hash,
    Equals,
    String,
    Get(u32),
    Set(u32, bool),
    Merge(bool),
    Inherit,
}

pub(in crate::wasm::bytecode) fn constant<R: Read + Seek>(
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    if name == "DISCARD" {
        c.extend([
            W::I32Const(DISCARD),
            W::Call(word("/dev/null", l)),
            W::RefNull(NULL_REF),
            W::StructNew(l.builtin_instance(Builtin::File)),
        ]);
    } else {
        c.extend([
            W::I32Const(i32::from(name == "INHERIT")),
            W::RefNull(NULL_REF),
        ]);
    }
    c.push(W::StructNew(l.builtin_instance(TARGET)));
}

fn load<R: Read + Seek>(name: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let global = l.object_constant(REDIRECT, name);
    c.extend([
        W::Call(l.initialize(global.owner)),
        W::GlobalGet(global.index),
    ]);
}

fn kind(ty: u32, obj: u32, c: &mut Vec<W<'static>>) {
    field(ty, 0, obj, c);
    c.extend([
        W::I32Const(DISCARD),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(3),
        W::Else,
    ]);
    field(ty, 0, obj, c);
    c.push(W::End);
}

impl Action {
    pub(super) fn flags(self) -> u16 {
        if matches!(self, Self::Values | Self::ValueOf | Self::Create(_)) {
            crate::java::classfile::STATIC
        } else {
            0
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let ty = l.classes.load_builtin(REDIRECT);
        match self {
            Self::Values => enums::values(KIND, l, c)?,
            Self::ValueOf => enums::value_of(KIND, l, c),
            Self::Create(tag) => {
                nonnull(0, l, c);
                c.extend([
                    W::I32Const(tag),
                    W::LocalGet(0),
                    W::StructNew(l.builtin_instance(TARGET)),
                ]);
            }
            Self::File => field(ty, 1, 0, c),
            Self::Type => {
                let id = l.classes.load_builtin(KIND);
                c.push(W::Call(l.initialize(id)));
                kind(ty, 0, c);
                c.push(W::LocalSet(1));
                for (n, name) in ["PIPE", "INHERIT", "READ", "WRITE", "APPEND"]
                    .iter()
                    .enumerate()
                {
                    c.extend([
                        W::LocalGet(1),
                        W::I32Const(n as i32),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                        W::GlobalGet(l.object_constant(KIND, name).index),
                        W::Return,
                        W::End,
                    ]);
                }
                c.push(W::Unreachable);
                return Ok(vec![ValType::I32]);
            }
            Self::Hash => {
                field(ty, 1, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::LocalGet(0),
                    W::Call(static_call(
                        class,
                        Builtin::System,
                        "identityHashCode",
                        "(Ljava/lang/Object;)I",
                        l,
                    )?),
                    W::Else,
                ]);
                field(ty, 1, 0, c);
                c.extend([
                    W::Call(virtual_call(Builtin::File, "hashCode", INT, l)?),
                    W::End,
                ]);
            }
            Self::Equals => {
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::I32Const(1),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(ty)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                kind(ty, 0, c);
                kind(ty, 1, c);
                c.extend([W::I32Eq, W::If(BlockType::Result(ValType::I32))]);
                field(ty, 1, 0, c);
                field(ty, 1, 1, c);
                c.extend([
                    W::Call(virtual_call(Builtin::File, "equals", OBJECT_EQUALS, l)?),
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
            Self::String => {
                for (tag, text) in [
                    "PIPE",
                    "INHERIT",
                    "redirect to read from file \"",
                    "redirect to write to file \"",
                    "redirect to append to file \"",
                    "WRITE",
                ]
                .iter()
                .enumerate()
                {
                    field(ty, 0, 0, c);
                    c.extend([
                        W::I32Const(tag as i32),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                        W::Call(word(text, l)),
                    ]);
                    if (2..=4).contains(&tag) {
                        field(ty, 1, 0, c);
                        c.extend([
                            W::Call(virtual_call(Builtin::File, "toString", STRING, l)?),
                            W::Call(word("\"", l)),
                            W::Call(l.concatenate_strings(3)),
                        ]);
                    }
                    c.extend([W::Return, W::End]);
                }
                c.push(W::Unreachable);
            }
            Self::Merge(false) => field(class, MERGE, 0, c),
            Self::Merge(true) => {
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: MERGE,
                    },
                    W::LocalGet(0),
                ]);
            }
            Self::Inherit => {
                for slot in 3..6 {
                    c.extend([W::LocalGet(0), cast(class)]);
                    load("INHERIT", l, c);
                    c.push(W::StructSet {
                        struct_type_index: class,
                        field_index: slot,
                    });
                }
                c.push(W::LocalGet(0));
            }
            Self::Get(slot) => {
                field(class, slot, 0, c);
                c.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
                load("PIPE", l, c);
                c.push(W::Else);
                field(class, slot, 0, c);
                c.push(W::End);
            }
            Self::Set(slot, file) => {
                nonnull(1, l, c);
                if file {
                    c.extend([
                        W::I32Const(if slot == 3 { 2 } else { 3 }),
                        W::LocalGet(1),
                        W::StructNew(l.builtin_instance(TARGET)),
                        W::LocalSet(1),
                    ]);
                } else {
                    field(ty, 0, 1, c);
                    c.extend([
                        W::I32Const(2),
                        if slot == 3 { W::I32GtS } else { W::I32Eq },
                        W::If(BlockType::Empty),
                        W::Call(word(
                            if slot == 3 {
                                "Redirect invalid for reading: "
                            } else {
                                "Redirect invalid for writing: "
                            },
                            l,
                        )),
                        W::LocalGet(1),
                        W::Call(virtual_call(Builtin::Object, "toString", STRING, l)?),
                        W::Call(l.concatenate_strings(2)),
                        W::LocalSet(1),
                    ]);
                    exceptions::throw_new_with_message(
                        l.exception(Builtin::IllegalArgumentException),
                        W::LocalGet(1),
                        c,
                    );
                    c.push(W::End);
                }
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: slot,
                    },
                    W::LocalGet(0),
                ]);
            }
        }
        Ok(vec![])
    }
}
