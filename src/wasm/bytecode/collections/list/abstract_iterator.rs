use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::bytecode::documents::{nonnull, virtual_call};

use super::{
    ADD_AT, AbstractList, AbstractListIterator, AbstractListListIterator, ArrayList,
    ArrayListSubList, Body, Builtin, ELEMENT, GET, Helper, Iterator, Linker, List, MOD_COUNT,
    PAYLOAD, SET, call, cast, consumer, exceptions, get, set, sublist,
};

const OWNER: u32 = 0;
const CURSOR: u32 = 1;
const LAST: u32 = 2;
const EXPECTED: u32 = 3;

pub(super) fn create<R: Read + Seek>(
    class: u32,
    indexed: bool,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    if indexed {
        code.extend([
            W::LocalGet(1),
            W::LocalGet(0),
            W::Call(call(linker, List, "size", "()I")?),
            W::Call(linker.list_helper(Helper::Bounds(true))),
        ]);
    }
    let iterator = linker.builtin_instance(Builtin::Collections(if indexed {
        AbstractListListIterator
    } else {
        AbstractListIterator
    }));
    let cursor = if indexed {
        W::LocalGet(1)
    } else {
        W::I32Const(0)
    };
    code.extend([W::LocalGet(0), cursor, W::I32Const(-1)]);
    code.extend(get(class, MOD_COUNT, 0));
    code.extend([W::StructNew(iterator), W::End]);
    Ok(Body::new([], code))
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    HasNext,
    HasPrevious,
    Index(bool),
    Read(bool),
    Remove,
    Set,
    Add,
    ForEach,
}

impl Operation {
    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        sublist: bool,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let owner = Owner::load(sublist, linker);
        let locals = match self {
            Self::HasNext => {
                code.extend(get(class, CURSOR, 0));
                owner.size(class, linker, &mut code)?;
                code.push(W::I32Ne);
                Vec::new()
            }
            Self::HasPrevious => {
                code.extend(get(class, CURSOR, 0));
                code.extend([W::I32Eqz, W::I32Eqz]);
                Vec::new()
            }
            Self::Index(previous) => {
                cursor(class, previous, &mut code);
                Vec::new()
            }
            Self::Read(previous) => read(class, owner, previous, linker, &mut code)?,
            Self::Remove | Self::Set | Self::Add => self.mutate(class, owner, linker, &mut code)?,
            Self::ForEach => {
                for_each(class, owner, linker, &mut code)?;
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }

    fn mutate<R: Read + Seek>(
        self,
        class: u32,
        owner: Owner,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if !matches!(self, Self::Add) {
            code.extend(get(class, LAST, 0));
            code.extend([W::I32Const(0), W::I32LtS, W::If(BlockType::Empty)]);
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::IllegalStateException),
            ));
            code.push(W::End);
        }
        check_modification(class, owner, linker, code);
        exceptions::open_catch(code);
        code.extend(get(class, OWNER, 0));
        match self {
            Self::Remove => {
                code.extend(get(class, LAST, 0));
                code.extend([W::Call(call(linker, List, "remove", GET)?), W::Drop]);
                code.extend(get(class, LAST, 0));
                code.extend(get(class, CURSOR, 0));
                code.extend([W::I32LtS, W::If(BlockType::Empty)]);
                write(class, CURSOR, code, |code| cursor(class, true, code));
                code.push(W::End);
                write(class, LAST, code, |code| code.push(W::I32Const(-1)));
            }
            Self::Set => {
                code.extend(get(class, LAST, 0));
                code.extend([
                    W::LocalGet(1),
                    W::Call(call(linker, List, "set", SET)?),
                    W::Drop,
                ]);
            }
            Self::Add => {
                const INDEX: u32 = 2;
                code.extend(get(class, CURSOR, 0));
                code.extend([
                    W::LocalTee(INDEX),
                    W::LocalGet(1),
                    W::Call(call(linker, List, "add", ADD_AT)?),
                ]);
                write(class, LAST, code, |code| code.push(W::I32Const(-1)));
                write(class, CURSOR, code, |code| {
                    code.extend([W::LocalGet(INDEX), W::I32Const(1), W::I32Add]);
                });
            }
            _ => unreachable!(),
        }
        write(class, EXPECTED, code, |code| owner.mod_count(class, code));
        code.push(W::Return);
        exceptions::close_catch(code);
        let caught = match self {
            Self::Remove => 1,
            Self::Set => 2,
            Self::Add => 3,
            _ => unreachable!(),
        };
        rethrow_other(caught, linker, code);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ConcurrentModificationException),
        ));
        Ok(if matches!(self, Self::Add) {
            vec![ValType::I32, PAYLOAD]
        } else {
            vec![PAYLOAD]
        })
    }
}

fn for_each<R: Read + Seek>(
    class: u32,
    owner: Owner,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, linker, code);
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    code.extend(get(class, CURSOR, 0));
    owner.size(class, linker, code)?;
    code.extend([
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(0),
        W::Call(call(linker, Iterator, "next", ELEMENT)?),
        W::Call(consumer(linker)?),
    ]);
    check_modification(class, owner, linker, code);
    code.extend([W::Br(0), W::End, W::End]);
    Ok(())
}

fn read<R: Read + Seek>(
    class: u32,
    owner: Owner,
    previous: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const INDEX: u32 = 1;
    const VALUE: u32 = 2;
    const CAUGHT: u32 = 3;
    check_modification(class, owner, linker, code);
    exceptions::open_catch(code);
    code.extend(get(class, OWNER, 0));
    cursor(class, previous, code);
    code.extend([
        W::LocalTee(INDEX),
        W::Call(call(linker, List, "get", GET)?),
        W::LocalSet(VALUE),
    ]);
    write(class, LAST, code, |code| code.push(W::LocalGet(INDEX)));
    write(class, CURSOR, code, |code| {
        code.push(W::LocalGet(INDEX));
        if !previous {
            code.extend([W::I32Const(1), W::I32Add]);
        }
    });
    code.extend([W::LocalGet(VALUE), W::Return]);
    exceptions::close_catch(code);
    rethrow_other(CAUGHT, linker, code);
    check_modification(class, owner, linker, code);
    let exhausted = linker.exception(Builtin::NoSuchElementException);
    // The supported releases starting with Java 17 retain the bounds error as the cause.
    if owner.view.is_none() && linker.classes.target_release() >= 17 {
        let to_string = virtual_call(
            Builtin::Throwable,
            "toString",
            "()Ljava/lang/String;",
            linker,
        )?;
        code.extend([W::LocalGet(CAUGHT), W::Call(to_string), W::LocalSet(VALUE)]);
        code.extend(exceptions::new_throwable(
            exhausted,
            W::LocalGet(CAUGHT),
            W::LocalGet(VALUE),
            true,
        ));
        code.push(W::Throw(exceptions::TAG));
    } else {
        code.extend(exceptions::throw_new(exhausted));
    }
    Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
}

fn rethrow_other<R: Read + Seek>(caught: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let bounds = linker.exception(Builtin::IndexOutOfBoundsException);
    code.push(W::LocalTee(caught));
    linker.type_test(bounds, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(caught),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
}

fn cursor(class: u32, previous: bool, code: &mut Vec<W<'static>>) {
    code.extend(get(class, CURSOR, 0));
    if previous {
        code.extend([W::I32Const(1), W::I32Sub]);
    }
}

#[derive(Clone, Copy)]
struct Owner {
    backing: u32,
    view: Option<u32>,
}

impl Owner {
    fn load<R: Read + Seek>(sublist: bool, linker: &mut Linker<R>) -> Self {
        Self {
            backing: linker
                .classes
                .load_builtin(Builtin::Collections(if sublist {
                    ArrayList
                } else {
                    AbstractList
                })),
            view: sublist.then(|| {
                linker
                    .classes
                    .load_builtin(Builtin::Collections(ArrayListSubList))
            }),
        }
    }

    fn mod_count(self, class: u32, code: &mut Vec<W<'static>>) {
        code.extend(get(class, OWNER, 0));
        if let Some(view) = self.view {
            code.extend([
                cast(view),
                W::StructGet {
                    struct_type_index: view,
                    field_index: sublist::ROOT,
                },
            ]);
        }
        code.extend([
            cast(self.backing),
            W::StructGet {
                struct_type_index: self.backing,
                field_index: MOD_COUNT,
            },
        ]);
    }

    fn size<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        code.extend(get(class, OWNER, 0));
        if let Some(view) = self.view {
            code.extend([
                cast(view),
                W::StructGet {
                    struct_type_index: view,
                    field_index: sublist::SIZE,
                },
            ]);
        } else {
            code.push(W::Call(call(linker, List, "size", "()I")?));
        }
        Ok(())
    }
}

fn check_modification<R: Read + Seek>(
    class: u32,
    owner: Owner,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    owner.mod_count(class, code);
    code.extend(get(class, EXPECTED, 0));
    code.extend([W::I32Ne, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ConcurrentModificationException),
    ));
    code.push(W::End);
}

fn write(
    class: u32,
    field: u32,
    code: &mut Vec<W<'static>>,
    value: impl FnOnce(&mut Vec<W<'static>>),
) {
    code.extend([W::LocalGet(0), cast(class)]);
    value(code);
    code.push(set(class, field));
}
