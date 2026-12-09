//! AbstractSequentialList routes indexed operations through its list iterator.

use super::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Constructor,
    Iterator,
    At(Indexed),
    Bulk,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Constructor => Vec::new(),
            Self::Iterator => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(call(linker, List, "listIterator", LIST_ITERATOR)?),
                ]);
                Vec::new()
            }
            Self::At(operation) => indexed(operation, linker, &mut code)?,
            Self::Bulk => bulk(linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn create_iterator<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(call(linker, List, "listIterator", LIST_ITERATOR_AT)?),
    ]);
    Ok(())
}

fn indexed<R: Read + Seek>(
    operation: Indexed,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let first = if matches!(operation, Indexed::Add | Indexed::Set) {
        3
    } else {
        2
    };
    let iterator = first;
    let detail = if matches!(operation, Indexed::Remove | Indexed::Set) {
        first + 1
    } else {
        first
    };
    exceptions::open_catch(code);
    create_iterator(linker, code)?;
    match operation {
        Indexed::Add => code.extend([
            W::LocalGet(2),
            W::Call(call(linker, ListIterator, "add", ELEMENT_VOID)?),
        ]),
        Indexed::Get => code.push(W::Call(call(linker, ListIterator, "next", ELEMENT)?)),
        Indexed::Set | Indexed::Remove => {
            code.extend([
                W::LocalTee(iterator),
                W::Call(call(linker, ListIterator, "next", ELEMENT)?),
                W::LocalGet(iterator),
            ]);
            if matches!(operation, Indexed::Set) {
                code.extend([
                    W::LocalGet(2),
                    W::Call(call(linker, ListIterator, "set", ELEMENT_VOID)?),
                ]);
            } else {
                code.push(W::Call(call(linker, ListIterator, "remove", "()V")?));
            }
        }
    }
    code.push(W::Return);
    rethrow_bounds(detail, linker, code)?;
    Ok(vec![PAYLOAD; (detail - first + 1) as usize])
}

fn bulk<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TARGET: u32 = 3;
    const SOURCE: u32 = 4;
    const CHANGED: u32 = 5;
    const ERROR: u32 = 6;
    exceptions::open_catch(code);
    create_iterator(linker, code)?;
    code.extend([
        W::LocalSet(TARGET),
        W::LocalGet(2),
        W::Call(call(linker, Collection, "iterator", ITERATOR)?),
        W::LocalSet(SOURCE),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(SOURCE),
        W::Call(call(linker, Iterator, "hasNext", "()Z")?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(TARGET),
        W::LocalGet(SOURCE),
        W::Call(call(linker, Iterator, "next", ELEMENT)?),
        W::Call(call(linker, ListIterator, "add", ELEMENT_VOID)?),
        W::I32Const(1),
        W::LocalSet(CHANGED),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(CHANGED),
        W::Return,
    ]);
    rethrow_bounds(ERROR, linker, code)?;
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}

fn rethrow_bounds<R: Read + Seek>(
    error: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    exceptions::close_catch(code);
    let exhausted = linker.exception(Builtin::NoSuchElementException);
    code.extend([
        W::LocalTee(error),
        W::RefTestNonNull(HeapType::Concrete(exhausted)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(error),
        W::Throw(TAG),
        W::End,
        W::Call(concat::word("Index: ", linker)),
    ]);
    decimal(1, linker, code)?;
    code.push(W::Call(linker.concatenate_strings(2)));
    throw_message(Builtin::IndexOutOfBoundsException, error, linker, code);
    Ok(())
}
