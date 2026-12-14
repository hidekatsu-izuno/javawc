mod step;
pub use step::compile_array_list_step;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use super::{
    ADD_AT, Body, Builtin, Class, ELEMENTS, GET, Layout, Linker, MOD_COUNT, PAYLOAD, SET, SIZE,
    arrays, call, cast, consumer, exceptions, get, set,
};

const LIST: u32 = 0;
const CURSOR: u32 = 1;
const LAST: u32 = 2;
const EXPECTED: u32 = 3;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    HasNext,
    Next,
    Remove,
    ForEach,
    HasPrevious,
    Previous,
    NextIndex,
    PreviousIndex,
    Set,
    Add,
}

impl Operation {
    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        backing: Class,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let layout = Layout {
            class: linker.classes.load_builtin(Builtin::Collections(backing)),
            array: arrays(linker)?,
        };
        let locals = match self {
            Self::HasNext => {
                code.extend(get(class, CURSOR, 0));
                list_field(class, layout, SIZE, &mut code);
                code.push(W::I32Ne);
                Vec::new()
            }
            Self::HasPrevious | Self::NextIndex | Self::PreviousIndex => {
                code.extend(get(class, CURSOR, 0));
                match self {
                    Self::HasPrevious => code.extend([W::I32Eqz, W::I32Eqz]),
                    Self::PreviousIndex => code.extend([W::I32Const(1), W::I32Sub]),
                    _ => {}
                }
                Vec::new()
            }
            Self::Next | Self::Previous => {
                const INDEX: u32 = 1;
                let previous = matches!(self, Self::Previous);
                check_modification(class, layout, linker, &mut code);
                code.extend(get(class, CURSOR, 0));
                if previous {
                    code.extend([W::I32Const(1), W::I32Sub]);
                }
                code.push(W::LocalTee(INDEX));
                list_field(class, layout, SIZE, &mut code);
                code.extend([W::I32GeU, W::If(BlockType::Empty)]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::NoSuchElementException),
                ));
                code.push(W::End);
                write(class, CURSOR, &mut code, |code| {
                    code.push(W::LocalGet(INDEX));
                    if !previous {
                        code.extend([W::I32Const(1), W::I32Add]);
                    }
                });
                write(class, LAST, &mut code, |code| code.push(W::LocalGet(INDEX)));
                list_field(class, layout, ELEMENTS, &mut code);
                code.extend([
                    cast(layout.array),
                    W::LocalGet(INDEX),
                    W::ArrayGet(layout.array),
                ]);
                vec![ValType::I32]
            }
            Self::Remove | Self::Set | Self::Add => {
                let add = matches!(self, Self::Add);
                let remove = matches!(self, Self::Remove);
                if !add {
                    code.extend(get(class, LAST, 0));
                    code.extend([W::I32Const(0), W::I32LtS, W::If(BlockType::Empty)]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::IllegalStateException),
                    ));
                    code.push(W::End);
                }
                check_modification(class, layout, linker, &mut code);
                code.extend(get(class, LIST, 0));
                code.extend(get(class, if add { CURSOR } else { LAST }, 0));
                if !remove {
                    code.push(W::LocalGet(1));
                }
                let (name, descriptor) = match self {
                    Self::Remove => ("remove", GET),
                    Self::Set => ("set", SET),
                    Self::Add => ("add", ADD_AT),
                    _ => unreachable!(),
                };
                code.push(W::Call(call(linker, backing, name, descriptor)?));
                if !add {
                    code.push(W::Drop);
                }
                if add || remove {
                    write(class, CURSOR, &mut code, |code| {
                        code.extend(get(class, if add { CURSOR } else { LAST }, 0));
                        if add {
                            code.extend([W::I32Const(1), W::I32Add]);
                        }
                    });
                    write(class, LAST, &mut code, |code| code.push(W::I32Const(-1)));
                    write(class, EXPECTED, &mut code, |code| {
                        list_field(class, layout, MOD_COUNT, code)
                    });
                }
                Vec::new()
            }
            Self::ForEach => {
                for_each(class, layout, linker, &mut code)?;
                vec![ValType::I32, ValType::I32, PAYLOAD]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn for_each<R: Read + Seek>(
    class: u32,
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const ACTION: u32 = 1;
    const INDEX: u32 = 2;
    const COUNT: u32 = 3;
    const STORAGE: u32 = 4;

    code.extend([W::LocalGet(ACTION), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NullPointerException),
    ));
    code.push(W::End);
    code.extend(get(class, CURSOR, 0));
    code.push(W::LocalTee(INDEX));
    list_field(class, layout, SIZE, code);
    code.extend([W::LocalTee(COUNT), W::I32LtU, W::If(BlockType::Empty)]);
    list_field(class, layout, ELEMENTS, code);
    code.extend([
        W::LocalSet(STORAGE),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
    ]);
    modified(class, layout, code);
    code.extend([
        W::BrIf(1),
        W::LocalGet(ACTION),
        W::LocalGet(STORAGE),
        cast(layout.array),
        W::LocalGet(INDEX),
        W::ArrayGet(layout.array),
        W::Call(consumer(linker)?),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    write(class, CURSOR, code, |code| code.push(W::LocalGet(INDEX)));
    write(class, LAST, code, |code| {
        code.extend([W::LocalGet(INDEX), W::I32Const(1), W::I32Sub]);
    });
    check_modification(class, layout, linker, code);
    code.push(W::End);
    Ok(())
}

fn list_field(class: u32, layout: Layout, field: u32, code: &mut Vec<W<'static>>) {
    code.extend(get(class, LIST, 0));
    code.extend([
        cast(layout.class),
        W::StructGet {
            struct_type_index: layout.class,
            field_index: field,
        },
    ]);
}

fn modified(class: u32, layout: Layout, code: &mut Vec<W<'static>>) {
    list_field(class, layout, MOD_COUNT, code);
    code.extend(get(class, EXPECTED, 0));
    code.push(W::I32Ne);
}

fn check_modification<R: Read + Seek>(
    class: u32,
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    modified(class, layout, code);
    code.push(W::If(BlockType::Empty));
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
