//! ArrayList bulk operations use its backing array and observe reentrant Java callbacks.

pub(super) mod membership;
pub(super) mod remove_if;

use super::*;
use crate::wasm::bytecode::{documents::nonnull, streams};

#[derive(Clone, Copy, Eq, PartialEq, Hash)]
pub(in crate::wasm::bytecode) enum Operation {
    ForEach,
    ReplaceAll,
    Sort,
}

impl Operation {
    pub(super) fn emit_root<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        code.extend([W::LocalGet(0), W::LocalGet(1), W::I32Const(0)]);
        code.extend(get(class, SIZE, 0));
        code.push(W::Call(linker.list_helper(Helper::Range(self))));
        if self != Self::ForEach {
            increment(class, MOD_COUNT, 0, &mut code);
        }
        code.push(W::End);
        Ok(Body::new([], code))
    }

    pub(super) fn emit_range<R: Read + Seek>(
        self,
        layout: Layout,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        const ROOT: u32 = 0;
        const CALLBACK: u32 = 1;
        const START: u32 = 2;
        const END: u32 = 3;
        const EXPECTED: u32 = 4;
        const STORAGE: u32 = 5;
        const CAPACITY: u32 = 6;
        let Layout { class, array } = layout;
        if self != Self::Sort {
            nonnull(CALLBACK, linker, code);
        }
        code.extend(get(class, MOD_COUNT, ROOT));
        code.push(W::LocalSet(EXPECTED));
        code.extend(get(class, ELEMENTS, ROOT));
        if self == Self::Sort {
            code.extend([
                W::LocalGet(START),
                W::LocalGet(END),
                W::LocalGet(CALLBACK),
                W::Call(linker.stream_helper(streams::Helper::Sort)),
            ]);
            check_modification(class, ROOT, EXPECTED, linker, code);
            return Ok(vec![ValType::I32]);
        }
        code.push(W::LocalSet(STORAGE));
        capacity(array, STORAGE, 0, code);
        code.extend([
            W::LocalSet(CAPACITY),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(START),
            W::LocalGet(END),
            W::I32GeS,
            W::BrIf(1),
        ]);
        code.extend(get(class, MOD_COUNT, ROOT));
        code.extend([W::LocalGet(EXPECTED), W::I32Ne, W::BrIf(1)]);
        // OpenJDK 11+ lets a sublist's replaceAll reach beyond the root's logical size
        // after invalidation. An index past the physical array still throws in Java.
        code.extend([
            W::LocalGet(START),
            W::LocalGet(CAPACITY),
            W::I32GeU,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ArrayIndexOutOfBoundsException),
        ));
        code.push(W::End);

        let callback = if self == Self::ReplaceAll {
            code.extend([W::LocalGet(STORAGE), cast(array), W::LocalGet(START)]);
            invoke(
                linker,
                "java/util/function/UnaryOperator",
                "apply",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                true,
            )?
        } else {
            consumer(linker)?
        };
        code.extend([
            W::LocalGet(CALLBACK),
            W::LocalGet(STORAGE),
            cast(array),
            W::LocalGet(START),
            W::ArrayGet(array),
            W::Call(callback),
        ]);
        if self == Self::ReplaceAll {
            code.push(W::ArraySet(array));
        }
        code.extend([
            W::LocalGet(START),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(START),
            W::Br(0),
            W::End,
            W::End,
        ]);
        check_modification(class, ROOT, EXPECTED, linker, code);
        Ok(vec![ValType::I32, PAYLOAD, ValType::I32])
    }
}

pub(super) fn emit_removal_root<R: Read + Seek>(
    class: u32,
    operation: Helper,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    code.extend([W::LocalGet(0), W::LocalGet(1), W::I32Const(0)]);
    code.extend(get(class, SIZE, 0));
    code.extend([
        W::Call(linker.list_helper(operation)),
        W::I32Eqz,
        W::I32Eqz,
        W::End,
    ]);
    Ok(Body::new([], code))
}

/// Move the tail over a gap and release the now-unused references.
pub(super) fn close_gap<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const ROOT: u32 = 0;
    const STORAGE: u32 = 1;
    const START: u32 = 2;
    const END: u32 = 3;
    const OLD_SIZE: u32 = 4;
    const NEW_SIZE: u32 = 5;
    let Layout { class, array } = layout;
    code.extend([
        W::LocalGet(START),
        W::LocalGet(END),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    code.extend(get(class, SIZE, ROOT));
    code.push(W::LocalSet(OLD_SIZE));
    // A virtual contains call can resize the list before a membership-based removal.
    code.extend([W::LocalGet(END), W::LocalGet(OLD_SIZE), W::I32GtU]);
    code.push(W::LocalGet(OLD_SIZE));
    capacity(array, STORAGE, 0, code);
    code.extend([W::I32GtU, W::I32Or, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ArrayIndexOutOfBoundsException),
    ));
    code.push(W::End);
    code.extend([
        W::LocalGet(OLD_SIZE),
        W::LocalGet(END),
        W::I32Sub,
        W::LocalGet(START),
        W::I32Add,
        W::LocalSet(NEW_SIZE),
        W::LocalGet(STORAGE),
        cast(array),
        W::LocalGet(START),
        W::LocalGet(STORAGE),
        cast(array),
        W::LocalGet(END),
        W::LocalGet(OLD_SIZE),
        W::LocalGet(END),
        W::I32Sub,
        array_copy(array),
        W::LocalGet(STORAGE),
        cast(array),
        W::LocalGet(NEW_SIZE),
        W::RefNull(NULL_REF),
        W::LocalGet(END),
        W::LocalGet(START),
        W::I32Sub,
        W::ArrayFill(array),
        W::LocalGet(ROOT),
        cast(class),
        W::LocalGet(NEW_SIZE),
        set(class, SIZE),
    ]);
    vec![ValType::I32; 2]
}

fn check_modification<R: Read + Seek>(
    class: u32,
    root: u32,
    expected: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(get(class, MOD_COUNT, root));
    code.extend([W::LocalGet(expected), W::I32Ne, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ConcurrentModificationException),
    ));
    code.push(W::End);
}
