use super::*;

const ADVANCE: &str = "(Ljava/util/function/Consumer;)Z";
const FLAGS: i32 = 0x10 | 0x40 | 0x100 | 0x4000;
const SIZED: i32 = 0x40;

const OWNER: u32 = 0;
const CURSOR: u32 = 1;
const LIMIT: u32 = 2;
const EXPECTED: u32 = 3;

pub(in crate::wasm::bytecode::collections) const FIELDS: &[ValType] =
    &[PAYLOAD, ValType::I32, ValType::I32, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Create,
    Advance,
    Split,
    Estimate,
    Characteristics,
    Each,
    Exact,
    HasFlags,
    Comparator,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ArrayDeque, "spliterator", SPLIT) => Self::Create,
        (Spliterator, "tryAdvance", ADVANCE) => Self::Abstract,
        (Spliterator, "trySplit", SPLIT) => Self::Abstract,
        (Spliterator, "estimateSize", "()J") => Self::Abstract,
        (Spliterator, "characteristics", "()I") => Self::Abstract,
        (Spliterator, "forEachRemaining", EACH) => Self::Each,
        (Spliterator, "getExactSizeIfKnown", "()J") => Self::Exact,
        (Spliterator, "hasCharacteristics", "(I)Z") => Self::HasFlags,
        (Spliterator, "getComparator", "()Ljava/util/Comparator;") => Self::Comparator,
        (ArrayDequeSpliterator, "tryAdvance", ADVANCE) => Self::Advance,
        (ArrayDequeSpliterator, "trySplit", SPLIT) => Self::Split,
        (ArrayDequeSpliterator, "estimateSize", "()J") => Self::Estimate,
        (ArrayDequeSpliterator, "characteristics", "()I") => Self::Characteristics,
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Abstract) {
            PUBLIC | ABSTRACT
        } else {
            PUBLIC
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        layout: Layout,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => unreachable!("abstract spliterator method"),
            Self::Create => {
                let iterator = linker.builtin_instance(Builtin::Collections(ArrayDequeSpliterator));
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(0),
                    W::I32Const(-1),
                    W::I32Const(0),
                    W::StructNew(iterator),
                ]);
            }
            Self::Characteristics => code.push(W::I32Const(FLAGS)),
            Self::Comparator => code.extend(exceptions::throw_new(
                linker.exception(Builtin::IllegalStateException),
            )),
            Self::Estimate => {
                bind(layout, class, 1, code);
                read(class, LIMIT, 0, code);
                read(class, CURSOR, 0, code);
                code.extend([W::I32Sub, W::I64ExtendI32U]);
                return Ok(binding_locals());
            }
            Self::Advance => return advance(layout, class, linker, code),
            Self::Split => return split(layout, class, linker, code),
            Self::Each => {
                nonnull(1, linker, code);
                let advance = virtual_method(class, Spliterator, "tryAdvance", ADVANCE, linker)?;
                code.extend([
                    W::Loop(BlockType::Empty),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(advance),
                    W::BrIf(0),
                    W::End,
                ]);
            }
            Self::Exact => {
                let flags = virtual_method(class, Spliterator, "characteristics", "()I", linker)?;
                let size = virtual_method(class, Spliterator, "estimateSize", "()J", linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(flags),
                    W::I32Const(SIZED),
                    W::I32And,
                    W::If(BlockType::Result(ValType::I64)),
                    W::LocalGet(0),
                    W::Call(size),
                    W::Else,
                    W::I64Const(-1),
                    W::End,
                ]);
            }
            Self::HasFlags => {
                let flags = virtual_method(class, Spliterator, "characteristics", "()I", linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(flags),
                    W::LocalGet(1),
                    W::I32And,
                    W::LocalGet(1),
                    W::I32Eq,
                ]);
            }
        }
        Ok(Vec::new())
    }
}

fn bind(layout: Layout, class: u32, owner: u32, code: &mut Vec<W<'static>>) {
    read(class, OWNER, 0, code);
    code.push(W::LocalSet(owner));
    read(class, LIMIT, 0, code);
    code.extend([W::I32Const(-1), W::I32Eq, W::If(BlockType::Empty)]);
    let state = State::at(owner + 1);
    state.read(layout, owner, code);
    receiver(class, 0, code);
    state.size(code);
    code.push(set(class, LIMIT));
    receiver(class, 0, code);
    read(layout.deque, GENERATION, owner, code);
    code.extend([set(class, EXPECTED), W::End]);
}

fn binding_locals() -> Vec<ValType> {
    [PAYLOAD].into_iter().chain(STATE_LOCALS).collect()
}

fn advance<R: Read + Seek>(
    layout: Layout,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OWNER_LOCAL: u32 = 2;
    const CURSOR_LOCAL: u32 = 7;
    const INDEX: u32 = 8;
    const VERSION: u32 = 9;
    nonnull(1, linker, code);
    bind(layout, class, OWNER_LOCAL, code);
    read(class, CURSOR, 0, code);
    code.push(W::LocalTee(CURSOR_LOCAL));
    read(class, LIMIT, 0, code);
    code.extend([
        W::I32GeU,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    read(class, EXPECTED, 0, code);
    code.push(W::LocalSet(VERSION));
    version(layout, OWNER_LOCAL, VERSION, linker, code);
    let state = State::at(OWNER_LOCAL + 1);
    state.read(layout, OWNER_LOCAL, code);
    state.offset(CURSOR_LOCAL, code);
    code.push(W::LocalSet(INDEX));
    increment(class, CURSOR, 0, code);
    code.push(W::LocalGet(1));
    state.element(layout, INDEX, code);
    code.push(W::Call(iteration::consumer(linker)?));
    version(layout, OWNER_LOCAL, VERSION, linker, code);
    code.push(W::I32Const(1));
    Ok(binding_locals()
        .into_iter()
        .chain([ValType::I32; 3])
        .collect())
}

fn split<R: Read + Seek>(
    layout: Layout,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OWNER_LOCAL: u32 = 1;
    const LOW: u32 = 6;
    const MIDDLE: u32 = 7;
    const VERSION: u32 = 8;
    bind(layout, class, OWNER_LOCAL, code);
    read(class, LIMIT, 0, code);
    read(class, CURSOR, 0, code);
    code.extend([
        W::LocalTee(LOW),
        W::I32Add,
        W::I32Const(1),
        W::I32ShrU,
        W::LocalTee(MIDDLE),
        W::LocalGet(LOW),
        W::I32LeU,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    read(class, EXPECTED, 0, code);
    code.push(W::LocalSet(VERSION));
    version(layout, OWNER_LOCAL, VERSION, linker, code);
    put(class, 0, CURSOR, W::LocalGet(MIDDLE), code);
    code.extend([
        W::LocalGet(OWNER_LOCAL),
        W::LocalGet(LOW),
        W::LocalGet(MIDDLE),
        W::LocalGet(VERSION),
        W::StructNew(class),
    ]);
    Ok(binding_locals()
        .into_iter()
        .chain([ValType::I32; 3])
        .collect())
}
