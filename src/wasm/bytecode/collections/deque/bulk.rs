use super::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Each,
    Predicate,
    Contains(bool),
}

impl Operation {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ArrayDeque, "forEach", EACH) => Self::Each,
        (ArrayDeque, "removeIf", REMOVE_IF) => Self::Predicate,
        (ArrayDeque, "removeAll" | "retainAll", COLLECTION) => Self::Contains(name == "retainAll"),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        layout: Layout,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        nonnull(1, linker, code);
        match self {
            Self::Each => each(layout, linker, code),
            Self::Predicate => {
                let predicate = MethodRef {
                    class: "java/util/function/Predicate".into(),
                    name: "test".into(),
                    descriptor: ADD.into(),
                };
                let test = linker.virtual_call(layout.deque, &predicate, true)?.0;
                remove(layout, test, false, linker, code)
            }
            Self::Contains(retain) => {
                let test = virtual_method(layout.deque, Collection, "contains", ADD, linker)?;
                remove(layout, test, retain, linker, code)
            }
        }
    }
}

const STATE: u32 = 2;
const INDEX: u32 = 6;
const EXPECTED: u32 = 7;

fn each<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let state = State::at(STATE);
    let accept = iteration::consumer(linker)?;
    snapshot(layout, state, code);
    open_loop(state, code);
    code.push(W::LocalGet(1));
    state.element(layout, INDEX, code);
    code.push(W::Call(accept));
    version(layout, 0, EXPECTED, linker, code);
    close_loop(state, code);
    Ok(STATE_LOCALS.into_iter().chain([ValType::I32; 2]).collect())
}

fn remove<R: Read + Seek>(
    layout: Layout,
    test: u32,
    invert: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SIZE: u32 = 8;
    const OFFSET: u32 = 9;
    const MARKS: u32 = 10;
    const WRITE: u32 = 11;
    let state = State::at(STATE);
    let marks = linker.classes.load("[Z")?;
    snapshot(layout, state, code);
    state.size(code);
    code.push(W::LocalSet(SIZE));

    // Evaluate all callbacks before modifying the deque.
    open_loop(state, code);
    code.push(W::LocalGet(1));
    state.element(layout, INDEX, code);
    code.push(W::Call(test));
    version(layout, 0, EXPECTED, linker, code);
    if invert {
        code.push(W::I32Eqz);
    }
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(MARKS),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(SIZE),
        W::ArrayNewDefault(marks),
        W::LocalSet(MARKS),
        W::End,
        W::LocalGet(MARKS),
        cast(marks),
        W::LocalGet(OFFSET),
        W::I32Const(1),
        W::ArraySet(marks),
        W::End,
    ]);
    advance_offset(OFFSET, code);
    close_loop(state, code);
    code.extend([
        W::LocalGet(MARKS),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::I32Const(0),
        W::LocalSet(OFFSET),
        W::LocalGet(state.head),
        W::LocalSet(WRITE),
    ]);

    open_loop(state, code);
    code.extend([
        W::LocalGet(MARKS),
        cast(marks),
        W::LocalGet(OFFSET),
        W::ArrayGetU(marks),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    state.receiver(layout, code);
    code.push(W::LocalGet(WRITE));
    state.element(layout, INDEX, code);
    code.push(W::ArraySet(layout.storage));
    step(WRITE, state.length, false, code);
    code.extend([W::LocalSet(WRITE), W::End]);
    advance_offset(OFFSET, code);
    close_loop(state, code);
    ring::clear_range(layout, state, WRITE, state.tail, code);
    put(layout.deque, 0, TAIL, W::LocalGet(WRITE), code);
    increment(layout.deque, GENERATION, 0, code);
    code.push(W::I32Const(1));
    Ok(STATE_LOCALS
        .into_iter()
        .chain([ValType::I32; 4])
        .chain([PAYLOAD, ValType::I32])
        .collect())
}

fn snapshot(layout: Layout, state: State, code: &mut Vec<W<'static>>) {
    state.read(layout, 0, code);
    read(layout.deque, GENERATION, 0, code);
    code.push(W::LocalSet(EXPECTED));
}

fn open_loop(state: State, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(state.head),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(state.tail),
        W::I32Eq,
        W::BrIf(1),
    ]);
}

fn close_loop(state: State, code: &mut Vec<W<'static>>) {
    step(INDEX, state.length, false, code);
    code.extend([W::LocalSet(INDEX), W::Br(0), W::End, W::End]);
}

fn advance_offset(local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(local),
    ]);
}
