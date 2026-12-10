//! Indexed and iterator paths for Collections list mutation algorithms.

use super::{
    BlockType, Body, Builtin, Class, ITERATOR_SET, LIST_ITERATOR, LIST_SET, Linker, MethodRef,
    NEXT, OBJECT_TEST, PAYLOAD, Read, Result, Seek, ValType, W, interface_call, nullable_equals,
};
use crate::wasm::bytecode::{concat::word, exceptions::throw_new_with_message};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::wasm::bytecode) enum Edit {
    Fill,
    Copy,
    ReplaceAll,
}

impl Edit {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let copy = self == Self::Copy;
        let replace = self == Self::ReplaceAll;
        let threshold = match self {
            Self::Fill => 25,
            Self::Copy => 10,
            Self::ReplaceAll => 11,
        };
        let length = 2 + u32::from(replace);
        let index = length + 1;
        let destination = length + 2;
        let scratch = length + 3;
        let changed = length + 4;

        let list = Class::List.name();
        let iterator = Class::ListIterator.name();
        let size = interface_call(class, list, "size", "()I", linker)?;
        let start = interface_call(class, list, "listIterator", LIST_ITERATOR, linker)?;
        let set_at = interface_call(class, list, "set", LIST_SET, linker)?;
        let set_next = interface_call(class, iterator, "set", ITERATOR_SET, linker)?;
        let next = interface_call(class, Class::Iterator.name(), "next", NEXT, linker)?;
        let get = (copy || replace)
            .then(|| interface_call(class, list, "get", "(I)Ljava/lang/Object;", linker))
            .transpose()?;
        let equals = replace
            .then(|| {
                linker.virtual_call(
                    class,
                    &MethodRef {
                        class: "java/lang/Object".into(),
                        name: "equals".into(),
                        descriptor: OBJECT_TEST.into(),
                    },
                    false,
                )
            })
            .transpose()?
            .map(|(function, _)| function);

        code.extend([
            W::LocalGet(u32::from(copy)),
            W::Call(size),
            W::LocalSet(length),
        ]);
        if copy {
            code.extend([
                W::LocalGet(length),
                W::LocalGet(0),
                W::Call(size),
                W::I32GtS,
                W::If(BlockType::Empty),
            ]);
            let message = word("Source does not fit in dest", linker);
            throw_new_with_message(
                linker.exception(Builtin::IndexOutOfBoundsException),
                W::Call(message),
                &mut code,
            );
            code.push(W::End);
        }

        let random_access = linker.classes.load(Class::RandomAccess.name())?;
        code.extend([
            W::LocalGet(length),
            W::I32Const(threshold),
            W::I32LtS,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(1),
            W::Else,
            W::LocalGet(0),
        ]);
        linker.type_test(random_access, &mut code);
        if copy {
            code.push(W::LocalGet(1));
            linker.type_test(random_access, &mut code);
            code.push(W::I32And);
        }
        code.extend([W::End, W::If(BlockType::Empty)]);

        for sequential in [false, true] {
            if sequential {
                code.extend([
                    W::Else,
                    W::LocalGet(0),
                    W::Call(start),
                    W::LocalSet(destination),
                ]);
                if copy {
                    code.extend([W::LocalGet(1), W::Call(start), W::LocalSet(scratch)]);
                }
            }
            code.extend([
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(index),
                W::LocalGet(length),
                W::I32GeS,
                W::BrIf(1),
            ]);

            if replace {
                if sequential {
                    code.extend([W::LocalGet(destination), W::Call(next)]);
                } else {
                    code.extend([
                        W::LocalGet(0),
                        W::LocalGet(index),
                        W::Call(get.expect("indexed replacement reads the current element")),
                    ]);
                }
                code.push(W::LocalSet(scratch));
                nullable_equals(
                    1,
                    scratch,
                    equals.expect("replacement compares values"),
                    &mut code,
                );
                code.push(W::If(BlockType::Empty));
            } else if sequential {
                code.extend([W::LocalGet(destination), W::Call(next), W::Drop]);
            }

            if sequential {
                code.push(W::LocalGet(destination));
            } else {
                code.extend([W::LocalGet(0), W::LocalGet(index)]);
            }
            match self {
                Self::Fill => code.push(W::LocalGet(1)),
                Self::Copy if sequential => code.extend([W::LocalGet(scratch), W::Call(next)]),
                Self::Copy => code.extend([
                    W::LocalGet(1),
                    W::LocalGet(index),
                    W::Call(get.expect("indexed copy reads the source")),
                ]),
                Self::ReplaceAll => code.push(W::LocalGet(2)),
            }
            if sequential {
                code.push(W::Call(set_next));
            } else {
                code.extend([W::Call(set_at), W::Drop]);
            }
            if replace {
                code.extend([W::I32Const(1), W::LocalSet(changed), W::End]);
            }
            code.extend([
                W::LocalGet(index),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(index),
                W::Br(0),
                W::End,
                W::End,
            ]);
        }
        code.push(W::End);
        let mut locals = vec![ValType::I32, ValType::I32, PAYLOAD];
        if copy || replace {
            locals.push(PAYLOAD);
        }
        if replace {
            locals.push(ValType::I32);
            code.push(W::LocalGet(changed));
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
