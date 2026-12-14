//! Iterators retain the bucket array in use when traversal begins.

use super::*;

const BUCKETS: u32 = 0;
const NEXT_NODE: u32 = 1;
const BUCKET: u32 = 2;
const OWNER: u32 = 3;
const RETURNED: u32 = 4;

pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    HasNext,
    Next(Projection),
    Remove,
}

impl Operation {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let node = linker
            .classes
            .load_builtin(Builtin::Collections(ConcurrentNode));
        match self {
            Self::HasNext => {
                read(class, NEXT_NODE, 0, code);
                code.extend([W::RefIsNull, W::I32Eqz]);
                Ok(Vec::new())
            }
            Self::Next(project) => {
                next_node(class, 0, 1, 2, linker, code)?;
                code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::NoSuchElementException),
                ));
                code.push(W::End);
                receiver(class, 0, code);
                code.extend([W::LocalGet(1), set(class, RETURNED)]);
                match project {
                    Projection::Key => read(node, NODE_KEY, 1, code),
                    Projection::Value => read(node, NODE_VALUE, 1, code),
                    Projection::Entry => {
                        let entry = linker.builtin_instance(Builtin::Collections(ConcurrentEntry));
                        read(node, NODE_KEY, 1, code);
                        read(node, NODE_VALUE, 1, code);
                        read(class, OWNER, 0, code);
                        code.push(W::StructNew(entry));
                    }
                }
                Ok(vec![PAYLOAD; 2])
            }
            Self::Remove => {
                read(class, RETURNED, 0, code);
                code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::IllegalStateException),
                ));
                code.push(W::End);
                receiver(class, 0, code);
                code.extend([W::RefNull(NULL_REF), set(class, RETURNED)]);
                read(class, OWNER, 0, code);
                read(node, NODE_KEY, 1, code);
                code.extend([
                    W::Call(linker.map_helper(Helper::Concurrent(ConcurrentOperation::Remove))),
                    W::Drop,
                ]);
                Ok(vec![PAYLOAD])
            }
        }
    }
}

pub(super) fn new<R: Read + Seek>(
    map: u32,
    project: Projection,
    iterator: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<u32> {
    let class = linker.builtin_instance(Builtin::Collections(match project {
        Projection::Key => ConcurrentKeyIterator,
        Projection::Value => ConcurrentValueIterator,
        Projection::Entry => ConcurrentEntryIterator,
    }));
    let owner = linker
        .classes
        .load_builtin(Builtin::Collections(ConcurrentHashMap));
    read(owner, TABLE, map, code);
    code.extend([
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::LocalGet(map),
        W::RefNull(NULL_REF),
        W::StructNew(class),
        W::LocalSet(iterator),
    ]);
    scan(class, iterator, iterator + 1, linker, code)?;
    Ok(class)
}

pub(super) fn next_node<R: Read + Seek>(
    class: u32,
    iterator: u32,
    result: u32,
    buckets: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let node = linker
        .classes
        .load_builtin(Builtin::Collections(ConcurrentNode));
    read(class, NEXT_NODE, iterator, code);
    code.extend([
        W::LocalTee(result),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    receiver(class, iterator, code);
    read(node, NODE_NEXT, result, code);
    code.push(set(class, NEXT_NODE));
    read(class, NEXT_NODE, iterator, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    scan(class, iterator, buckets, linker, code)?;
    code.extend([W::End, W::End]);
    Ok(())
}

fn scan<R: Read + Seek>(
    class: u32,
    iterator: u32,
    buckets: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = table::Shape::Concurrent.array(linker)?;
    read(class, BUCKETS, iterator, code);
    code.extend([
        W::LocalTee(buckets),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    read(class, BUCKET, iterator, code);
    receiver(array, buckets, code);
    code.extend([W::ArrayLen, W::I32GeU, W::BrIf(1)]);
    receiver(class, iterator, code);
    receiver(array, buckets, code);
    read(class, BUCKET, iterator, code);
    code.extend([W::ArrayGet(array), set(class, NEXT_NODE)]);
    increment(class, BUCKET, iterator, code);
    read(class, NEXT_NODE, iterator, code);
    code.extend([W::RefIsNull, W::BrIf(0), W::End, W::End, W::End]);
    Ok(())
}
