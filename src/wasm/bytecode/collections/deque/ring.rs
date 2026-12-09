//! The deque keeps a spare slot between its head and tail.

use super::*;

pub(super) const ELEMENTS: u32 = 0;
pub(super) const HEAD: u32 = 1;
pub(super) const TAIL: u32 = 2;
pub(super) const GENERATION: u32 = 3;
pub(super) const STATE_LOCALS: [ValType; 4] = [PAYLOAD, ValType::I32, ValType::I32, ValType::I32];

const MAX_ARRAY: i32 = i32::MAX - 8;

#[derive(Clone, Copy)]
pub(super) struct Layout {
    pub deque: u32,
    pub array: u32,
    pub storage: u32,
}

impl Layout {
    pub fn load<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        let deque = linker
            .classes
            .load_builtin(Builtin::Collections(ArrayDeque));
        let array = linker.classes.load("[Ljava/lang/Object;")?;
        let storage = linker
            .classes
            .reference_array()
            .expect("Object array storage");
        Ok(Self {
            deque,
            array,
            storage,
        })
    }
}

#[derive(Clone, Copy)]
pub(super) struct State {
    pub array: u32,
    pub head: u32,
    pub tail: u32,
    pub length: u32,
}

impl State {
    pub fn at(array: u32) -> Self {
        Self {
            array,
            head: array + 1,
            tail: array + 2,
            length: array + 3,
        }
    }

    pub fn read(self, layout: Layout, owner: u32, code: &mut Vec<W<'static>>) {
        for (field, local) in [(ELEMENTS, self.array), (HEAD, self.head), (TAIL, self.tail)] {
            read(layout.deque, field, owner, code);
            code.push(W::LocalSet(local));
        }
        self.receiver(layout, code);
        code.extend([W::ArrayLen, W::LocalSet(self.length)]);
    }

    pub fn receiver(self, layout: Layout, code: &mut Vec<W<'static>>) {
        code.extend([W::LocalGet(self.array), cast(layout.storage)]);
    }

    pub fn element(self, layout: Layout, index: u32, code: &mut Vec<W<'static>>) {
        self.receiver(layout, code);
        code.extend([W::LocalGet(index), W::ArrayGet(layout.storage)]);
    }

    pub fn set_element(
        self,
        layout: Layout,
        index: u32,
        value: W<'static>,
        code: &mut Vec<W<'static>>,
    ) {
        self.receiver(layout, code);
        code.extend([W::LocalGet(index), value, W::ArraySet(layout.storage)]);
    }

    pub fn size(self, code: &mut Vec<W<'static>>) {
        distance(self.tail, self.head, self.length, code);
    }

    pub fn offset(self, offset: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(self.head),
            W::LocalGet(offset),
            W::I32Add,
            W::LocalGet(self.length),
            W::I32RemU,
        ]);
    }
}

pub(super) fn distance(to: u32, from: u32, length: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(to),
        W::LocalGet(from),
        W::I32Sub,
        W::LocalGet(length),
        W::I32Add,
        W::LocalGet(length),
        W::I32RemU,
    ]);
}

pub(super) fn step(index: u32, length: u32, previous: bool, code: &mut Vec<W<'static>>) {
    if previous {
        code.extend([
            W::LocalGet(index),
            W::I32Eqz,
            W::If(BlockType::Result(ValType::I32)),
            W::LocalGet(length),
            W::Else,
            W::LocalGet(index),
            W::End,
            W::I32Const(1),
            W::I32Sub,
        ]);
    } else {
        code.extend([
            W::I32Const(0),
            W::LocalGet(index),
            W::I32Const(1),
            W::I32Add,
            W::LocalGet(index),
            W::I32Const(1),
            W::I32Add,
            W::LocalGet(length),
            W::I32Eq,
            W::Select,
        ]);
    }
}

fn minimum(left: u32, right: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(left),
        W::LocalGet(right),
        W::LocalGet(left),
        W::LocalGet(right),
        W::I32LtU,
        W::Select,
    ]);
}

pub(super) fn initial_length(expected: u32, legacy: bool, code: &mut Vec<W<'static>>) {
    // Java 8 rounds up to a power of two. Later releases reserve a single slot.
    if legacy {
        code.extend([
            W::LocalGet(expected),
            W::I32Const(8),
            W::I32LtS,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(8),
            W::Else,
            W::I32Const(1),
            W::I32Const(30),
            W::I32Const(32),
            W::LocalGet(expected),
            W::I32Clz,
            W::I32Sub,
            W::LocalGet(expected),
            W::I32Const(1 << 30),
            W::I32GeU,
            W::Select,
            W::I32Shl,
            W::End,
        ]);
    } else {
        code.extend([
            W::LocalGet(expected),
            W::I32Const(1),
            W::I32LtS,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(1),
            W::Else,
            W::LocalGet(expected),
            W::LocalGet(expected),
            W::I32Const(i32::MAX),
            W::I32Ne,
            W::I32Add,
            W::End,
        ]);
    }
}

pub(super) fn size(layout: Layout, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    let state = State::at(1);
    state.read(layout, 0, code);
    state.size(code);
    STATE_LOCALS.to_vec()
}

pub(super) fn access_end<R: Read + Seek>(
    layout: Layout,
    last: bool,
    remove: bool,
    strict: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const INDEX: u32 = 5;
    const ITEM: u32 = 6;
    let state = State::at(1);
    state.read(layout, 0, code);
    code.extend([
        W::LocalGet(state.head),
        W::LocalGet(state.tail),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    if strict {
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::NoSuchElementException),
        ));
    } else {
        code.extend([W::RefNull(NULL_REF), W::Return]);
    }
    code.push(W::End);
    if last {
        step(state.tail, state.length, true, code);
    } else {
        code.push(W::LocalGet(state.head));
    }
    code.push(W::LocalSet(INDEX));
    state.element(layout, INDEX, code);
    if remove {
        code.push(W::LocalSet(ITEM));
        state.set_element(layout, INDEX, W::RefNull(NULL_REF), code);
        if last {
            put(layout.deque, 0, TAIL, W::LocalGet(INDEX), code);
        } else {
            receiver(layout.deque, 0, code);
            step(state.head, state.length, false, code);
            code.push(set(layout.deque, HEAD));
        }
        increment(layout.deque, GENERATION, 0, code);
        code.push(W::LocalGet(ITEM));
    }
    STATE_LOCALS
        .into_iter()
        .chain([ValType::I32, PAYLOAD])
        .collect()
}

pub(super) fn add<R: Read + Seek>(
    layout: Layout,
    first: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const NEXT: u32 = 6;
    nonnull(1, linker, code);
    let state = State::at(2);
    state.read(layout, 0, code);
    step(state.tail, state.length, false, code);
    code.extend([
        W::LocalGet(state.head),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(state.length),
    ]);
    code.push(W::Call(linker.deque_helper(Helper::Reserve)));
    state.read(layout, 0, code);
    code.push(W::End);
    if first {
        step(state.head, state.length, true, code);
        code.push(W::LocalSet(NEXT));
        state.set_element(layout, NEXT, W::LocalGet(1), code);
        put(layout.deque, 0, HEAD, W::LocalGet(NEXT), code);
    } else {
        state.set_element(layout, state.tail, W::LocalGet(1), code);
        receiver(layout.deque, 0, code);
        step(state.tail, state.length, false, code);
        code.push(set(layout.deque, TAIL));
    }
    increment(layout.deque, GENERATION, 0, code);
    STATE_LOCALS.into_iter().chain([ValType::I32]).collect()
}

pub(super) fn reserve<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const NEW: u32 = 6;
    const SIZE: u32 = 7;
    const FIRST: u32 = 8;
    const REQUIRED: u32 = 9;
    const GROWN: u32 = 10;
    let state = State::at(2);
    state.read(layout, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(state.length),
        W::I32LtU,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    code.extend([
        W::LocalGet(1),
        W::I64ExtendI32U,
        W::I64Const(1),
        W::I64Add,
        W::LocalTee(REQUIRED),
        W::I64Const(i64::from(i32::MAX)),
        W::I64GtU,
        W::If(BlockType::Empty),
    ]);
    code.push(W::Call(concat::word("Sorry, deque too big", linker)));
    code.push(W::LocalSet(NEW));
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IllegalStateException),
        W::RefNull(NULL_REF),
        W::LocalGet(NEW),
        false,
    ));
    code.extend([W::Throw(TAG), W::End]);
    code.push(W::LocalGet(state.length));
    if linker.classes.target_release() == 8 {
        code.extend([W::LocalGet(state.length), W::I64ExtendI32U]);
    } else {
        code.extend([
            W::LocalGet(state.length),
            W::I32Const(64),
            W::I32LtU,
            W::If(BlockType::Result(ValType::I64)),
            W::LocalGet(state.length),
            W::I64ExtendI32U,
            W::I64Const(2),
            W::I64Add,
            W::Else,
            W::LocalGet(state.length),
            W::I64ExtendI32U,
            W::I64Const(1),
            W::I64ShrU,
            W::End,
        ]);
    }
    code.extend([
        W::LocalSet(GROWN),
        W::I64ExtendI32U,
        W::LocalGet(GROWN),
        W::I64Add,
        W::LocalSet(GROWN),
    ]);
    code.extend([
        W::LocalGet(REQUIRED),
        W::I64Const(i64::from(MAX_ARRAY)),
        W::I64GtU,
        W::If(BlockType::Result(ValType::I64)),
        W::I64Const(i64::from(i32::MAX)),
        W::Else,
        W::LocalGet(GROWN),
        W::I64Const(i64::from(MAX_ARRAY)),
        W::LocalGet(GROWN),
        W::I64Const(i64::from(MAX_ARRAY)),
        W::I64LeU,
        W::Select,
        W::LocalSet(GROWN),
        W::LocalGet(REQUIRED),
        W::LocalGet(GROWN),
        W::LocalGet(REQUIRED),
        W::LocalGet(GROWN),
        W::I64GtU,
        W::Select,
        W::End,
        W::I32WrapI64,
        W::ArrayNewDefault(layout.array),
        W::LocalSet(NEW),
    ]);
    state.size(code);
    code.push(W::LocalSet(SIZE));
    copy(layout, state, NEW, SIZE, FIRST, None, code);
    put(layout.deque, 0, ELEMENTS, W::LocalGet(NEW), code);
    put(layout.deque, 0, HEAD, W::I32Const(0), code);
    put(layout.deque, 0, TAIL, W::LocalGet(SIZE), code);
    increment(layout.deque, GENERATION, 0, code);
    Ok(STATE_LOCALS
        .into_iter()
        .chain([
            PAYLOAD,
            ValType::I32,
            ValType::I32,
            ValType::I64,
            ValType::I64,
        ])
        .collect())
}

pub(super) fn copy(
    layout: Layout,
    state: State,
    output: u32,
    size: u32,
    first: u32,
    java_copy: Option<u32>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(state.length),
        W::LocalGet(state.head),
        W::I32Sub,
        W::LocalSet(first),
    ]);
    minimum(first, size, code);
    code.push(W::LocalSet(first));
    for second in [false, true] {
        let destination = if second {
            W::LocalGet(first)
        } else {
            W::I32Const(0)
        };
        let start = if second {
            W::I32Const(0)
        } else {
            W::LocalGet(state.head)
        };
        let count = if second { size } else { first };
        if second {
            code.extend([
                W::LocalGet(size),
                W::LocalGet(first),
                W::I32Ne,
                W::If(BlockType::Empty),
            ]);
        }
        if let Some(copy) = java_copy {
            code.extend([
                W::LocalGet(state.array),
                start,
                W::LocalGet(output),
                destination,
                W::LocalGet(count),
            ]);
            if second {
                code.extend([W::LocalGet(first), W::I32Sub]);
            }
            code.push(W::Call(copy));
        } else {
            code.extend([
                W::LocalGet(output),
                cast(layout.storage),
                destination,
                W::LocalGet(state.array),
                cast(layout.storage),
                start,
                W::LocalGet(count),
            ]);
            if second {
                code.extend([W::LocalGet(first), W::I32Sub]);
            }
            code.push(array_copy(layout));
        }
        if second {
            code.push(W::End);
        }
    }
}

fn array_copy(layout: Layout) -> W<'static> {
    W::ArrayCopy {
        array_type_index_dst: layout.storage,
        array_type_index_src: layout.storage,
    }
}

pub(super) fn delete<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const INDEX: u32 = 1;
    const FRONT: u32 = 6;
    const BACK: u32 = 7;
    const END: u32 = 8;
    let state = State::at(2);
    state.read(layout, 0, code);
    distance(INDEX, state.head, state.length, code);
    code.push(W::LocalTee(FRONT));
    state.size(code);
    code.extend([W::I32GeU, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ConcurrentModificationException),
    ));
    code.push(W::End);
    distance(state.tail, INDEX, state.length, code);
    code.extend([W::I32Const(1), W::I32Sub, W::LocalSet(BACK)]);
    code.extend([
        W::LocalGet(FRONT),
        W::LocalGet(BACK),
        W::I32LtU,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    code.extend([
        W::LocalGet(state.head),
        W::LocalGet(INDEX),
        W::I32LeU,
        W::If(BlockType::Empty),
    ]);
    slide(
        layout,
        state,
        &[W::LocalGet(state.head), W::I32Const(1), W::I32Add],
        &[W::LocalGet(state.head)],
        &[W::LocalGet(FRONT)],
        code,
    );
    code.push(W::Else);
    slide(
        layout,
        state,
        &[W::I32Const(1)],
        &[W::I32Const(0)],
        &[W::LocalGet(INDEX)],
        code,
    );
    state.receiver(layout, code);
    code.push(W::I32Const(0));
    state.receiver(layout, code);
    code.extend([
        W::LocalGet(state.length),
        W::I32Const(1),
        W::I32Sub,
        W::ArrayGet(layout.storage),
        W::ArraySet(layout.storage),
    ]);
    slide(
        layout,
        state,
        &[W::LocalGet(state.head), W::I32Const(1), W::I32Add],
        &[W::LocalGet(state.head)],
        &[
            W::LocalGet(state.length),
            W::LocalGet(state.head),
            W::I32Sub,
            W::I32Const(1),
            W::I32Sub,
        ],
        code,
    );
    code.push(W::End);
    state.set_element(layout, state.head, W::RefNull(NULL_REF), code);
    receiver(layout.deque, 0, code);
    step(state.head, state.length, false, code);
    code.extend([set(layout.deque, HEAD), W::I32Const(0), W::Else]);
    step(state.tail, state.length, true, code);
    code.push(W::LocalSet(END));
    code.extend([
        W::LocalGet(INDEX),
        W::LocalGet(END),
        W::I32LeU,
        W::If(BlockType::Empty),
    ]);
    slide(
        layout,
        state,
        &[W::LocalGet(INDEX)],
        &[W::LocalGet(INDEX), W::I32Const(1), W::I32Add],
        &[W::LocalGet(BACK)],
        code,
    );
    code.push(W::Else);
    slide(
        layout,
        state,
        &[W::LocalGet(INDEX)],
        &[W::LocalGet(INDEX), W::I32Const(1), W::I32Add],
        &[
            W::LocalGet(state.length),
            W::LocalGet(INDEX),
            W::I32Sub,
            W::I32Const(1),
            W::I32Sub,
        ],
        code,
    );
    state.receiver(layout, code);
    code.extend([W::LocalGet(state.length), W::I32Const(1), W::I32Sub]);
    state.receiver(layout, code);
    code.extend([
        W::I32Const(0),
        W::ArrayGet(layout.storage),
        W::ArraySet(layout.storage),
    ]);
    slide(
        layout,
        state,
        &[W::I32Const(0)],
        &[W::I32Const(1)],
        &[W::LocalGet(END)],
        code,
    );
    code.push(W::End);
    state.set_element(layout, END, W::RefNull(NULL_REF), code);
    put(layout.deque, 0, TAIL, W::LocalGet(END), code);
    code.extend([W::I32Const(1), W::End]);
    increment(layout.deque, GENERATION, 0, code);
    STATE_LOCALS.into_iter().chain([ValType::I32; 3]).collect()
}

fn slide(
    layout: Layout,
    state: State,
    destination: &[W<'static>],
    start: &[W<'static>],
    count: &[W<'static>],
    code: &mut Vec<W<'static>>,
) {
    state.receiver(layout, code);
    code.extend_from_slice(destination);
    state.receiver(layout, code);
    code.extend_from_slice(start);
    code.extend_from_slice(count);
    code.push(array_copy(layout));
}

pub(super) fn clear(layout: Layout, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    let state = State::at(1);
    state.read(layout, 0, code);
    code.extend([
        W::LocalGet(state.head),
        W::LocalGet(state.tail),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    clear_range(layout, state, state.head, state.tail, code);
    put(layout.deque, 0, HEAD, W::I32Const(0), code);
    put(layout.deque, 0, TAIL, W::I32Const(0), code);
    increment(layout.deque, GENERATION, 0, code);
    STATE_LOCALS.to_vec()
}

pub(super) fn clear_range(
    layout: Layout,
    state: State,
    start: u32,
    end: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(start),
        W::LocalGet(end),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    state.receiver(layout, code);
    code.extend([
        W::LocalGet(start),
        W::RefNull(NULL_REF),
        W::LocalGet(state.length),
        W::LocalGet(start),
        W::I32Sub,
        W::ArrayFill(layout.storage),
    ]);
    state.receiver(layout, code);
    code.extend([
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::LocalGet(end),
        W::ArrayFill(layout.storage),
    ]);
    code.push(W::Else);
    state.receiver(layout, code);
    code.extend([
        W::LocalGet(start),
        W::RefNull(NULL_REF),
        W::LocalGet(end),
        W::LocalGet(start),
        W::I32Sub,
        W::ArrayFill(layout.storage),
        W::End,
    ]);
}
