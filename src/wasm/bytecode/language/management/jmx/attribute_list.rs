//! AttributeList historically accepted arbitrary objects. Its first asList()
//! switches *the same object* to checked mode, including existing List aliases.
use super::{
    Class::{Attribute, RuntimeOperationsException},
    builtin,
};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        collections::{self, Class as Collection},
        concat::word,
        documents::{cast, field, nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        instant::static_call,
        link::Linker,
    },
};
use W::*;
use anyhow::{Context, Result};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
use crate::wasm::bytecode::Code;
const LIST: Builtin = Builtin::Collections(Collection::ArrayList);
const ITER: Builtin = Builtin::Collections(Collection::Iterator);
const E: BlockType = BlockType::Empty;
// Inherited AbstractList.modCount, ArrayList.elementData and ArrayList.size.
const CHECKED: u32 = 3;
const TAINTED: u32 = 4;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Copy(bool),
    View,
    Add(bool, bool),
    Set(bool),
    Bulk(bool, bool),
}

fn mark(class: u32, slot: u32, c: &mut Code) {
    c.extend([
        LocalGet(0),
        cast(class),
        I32Const(1),
        StructSet {
            struct_type_index: class,
            field_index: slot,
        },
    ]);
}
fn check<R: Read + Seek>(class: u32, item: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let ty = l.classes.load_builtin(builtin(Attribute));
    c.extend([LocalGet(item), RefIsNull, LocalGet(item)]);
    l.type_test(ty, c);
    c.extend([I32Or, I32Eqz, If(E)]);
    field(class, CHECKED, 0, c);
    c.push(If(E));
    exceptions::throw_new_with_detail(
        l.exception(Builtin::IllegalArgumentException),
        [
            Call(word("Not an Attribute: ", l)),
            LocalGet(item),
            Call(static_call(
                class,
                Builtin::String,
                "valueOf",
                "(Ljava/lang/Object;)Ljava/lang/String;",
                l,
            )?),
            Call(l.concatenate_strings(2)),
        ],
        c,
    );
    c.push(End);
    mark(class, TAINTED, c);
    c.push(End);
    Ok(())
}
fn check_all<R: Read + Seek>(class: u32, src: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    nonnull(src, l, c);
    let cursor = src + 1;
    let item = src + 2;
    c.extend([
        LocalGet(src),
        Call(virtual_call(
            Builtin::Collections(Collection::Collection),
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        LocalSet(cursor),
        Block(E),
        Loop(E),
        LocalGet(cursor),
        Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        I32Eqz,
        BrIf(1),
        LocalGet(cursor),
        Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
        LocalSet(item),
    ]);
    check(class, item, l, c)?;
    c.extend([Br(0), End, End]);
    Ok(())
}

impl Op {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        let mut locals = vec![];
        let (name, desc, indexed, typed) = match self {
            Self::View => {
                mark(class, CHECKED, c);
                field(class, TAINTED, 0, c);
                c.push(If(E));
                check_all(class, 0, l, c)?;
                c.extend([End, LocalGet(0)]);
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Copy(legacy) => {
                let parent = l.classes.load_builtin(LIST);
                let desc = if legacy {
                    "(Ljava/util/Collection;)V"
                } else {
                    "()V"
                };
                let ctor = MethodRef {
                    class: LIST.name().into(),
                    name: "<init>".into(),
                    descriptor: desc.into(),
                };
                c.push(LocalGet(0));
                if legacy {
                    c.push(LocalGet(1));
                }
                c.push(Call(
                    l.construct(class, &ctor, parent, class)?
                        .context("ArrayList constructor")?,
                ));
                if legacy {
                    return Ok(locals);
                }
                c.extend([LocalGet(1), RefIsNull, If(E)]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::IllegalArgumentException),
                    Call(word("Null parameter", l)),
                    c,
                );
                c.push(End);
                ("addAll", "(Ljava/util/Collection;)Z", false, false)
            }
            Self::Add(indexed, typed) => (
                "add",
                if indexed {
                    "(ILjava/lang/Object;)V"
                } else {
                    "(Ljava/lang/Object;)Z"
                },
                indexed,
                typed,
            ),
            Self::Set(typed) => (
                "set",
                "(ILjava/lang/Object;)Ljava/lang/Object;",
                true,
                typed,
            ),
            Self::Bulk(indexed, typed) => (
                "addAll",
                if indexed {
                    "(ILjava/util/Collection;)Z"
                } else {
                    "(Ljava/util/Collection;)Z"
                },
                indexed,
                typed,
            ),
        };
        let arg = if indexed { 2 } else { 1 };
        if !typed {
            if name == "addAll" {
                check_all(class, arg, l, c)?;
                locals.extend([PAYLOAD; 2]);
            } else {
                check(class, arg, l, c)?;
            }
        }
        // The original typed overloads wrap index failures. The Collection/List
        // overrides must still propagate IndexOutOfBoundsException directly.
        if typed && indexed {
            c.extend([
                LocalGet(1),
                LocalGet(0),
                Call(virtual_call(LIST, "size", "()I", l)?),
                if name == "set" { I32GeU } else { I32GtU },
                If(E),
            ]);
            let (ty, ctor) = collections::constructor(
                class,
                builtin(RuntimeOperationsException),
                "(Ljava/lang/RuntimeException;Ljava/lang/String;)V",
                l,
            )?;
            c.extend([
                StructNewDefault(ty),
                LocalTee(3),
                StructNewDefault(l.exception(Builtin::IndexOutOfBoundsException)),
                Call(word("The specified index is out of range", l)),
                Call(ctor),
                LocalGet(3),
                Throw(exceptions::TAG),
                End,
            ]);
            locals.push(PAYLOAD);
        }
        let target = MethodRef {
            class: LIST.name().into(),
            name: name.into(),
            descriptor: desc.into(),
        };
        c.extend((0..=arg).map(LocalGet));
        c.push(Call(l.special_call(class, &target, false)?.0));
        if matches!(
            self,
            Self::Copy(false) | Self::Add(false, true) | Self::Set(true)
        ) {
            c.push(Drop);
        }
        Ok(locals)
    }
}
