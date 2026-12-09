//! Bridges a Spliterator to the stream pipeline without eagerly consuming it.

use super::*;

const SOURCE: u32 = 0;
const VALUE: u32 = 1;
const READY: u32 = 2;
const SPLITERATOR: &str = "java/util/Spliterator";
const SORTED: i32 = 4;

pub(super) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Stream,
    HasNext,
    Next,
    Accept,
}

impl Method {
    pub fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let cursor = instance(SpliteratorCursor, linker);
        let locals = match self {
            Self::Stream => {
                nonnull(0, linker, code);
                let characteristics = call(SPLITERATOR, "characteristics", "()I", linker)?;
                let comparator = call(
                    SPLITERATOR,
                    "getComparator",
                    "()Ljava/util/Comparator;",
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(characteristics),
                    W::I32Const(SORTED),
                    W::I32And,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Call(comparator),
                    W::Drop,
                    W::End,
                    W::LocalGet(0),
                    W::RefNull(NULL_REF),
                    W::I32Const(0),
                    W::StructNew(cursor),
                    W::LocalSet(2),
                ]);
                pipeline::iterator_stream(2, linker, code);
                code.push(W::LocalTee(2));
                pipeline::set_parallel(2, W::LocalGet(1), linker, code);
                vec![PAYLOAD]
            }
            Self::HasNext => {
                let advance = call(
                    SPLITERATOR,
                    "tryAdvance",
                    "(Ljava/util/function/Consumer;)Z",
                    linker,
                )?;
                code.extend(field(cursor, 0, READY));
                code.extend([W::If(BlockType::Empty), W::I32Const(1), W::Return, W::End]);
                code.extend(field(cursor, 0, SOURCE));
                code.extend([W::LocalGet(0), W::Call(advance), W::LocalSet(1)]);
                code.extend(write(cursor, 0, READY, W::LocalGet(1)));
                code.push(W::LocalGet(1));
                vec![ValType::I32]
            }
            Self::Next => {
                let has_next = call(ITER, "hasNext", "()Z", linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(has_next),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::NoSuchElementException),
                ));
                code.push(W::End);
                code.extend(field(cursor, 0, VALUE));
                code.extend(write(cursor, 0, VALUE, W::RefNull(NULL_REF)));
                code.extend(write(cursor, 0, READY, W::I32Const(0)));
                Vec::new()
            }
            Self::Accept => {
                code.extend(write(cursor, 0, VALUE, W::LocalGet(1)));
                Vec::new()
            }
        };
        Ok(locals)
    }
}
