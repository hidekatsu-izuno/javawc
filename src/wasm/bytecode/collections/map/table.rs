use super::*;
use crate::wasm::bytecode::{Signature, Value, classes::OBJECT};

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Helper {
    Hash,
    Lookup,
    Insert { evict: bool, prepend: bool },
    Put(bool),
    Resize,
    Unlink,
    Access(bool),
    Attach,
    Detach,
    Evict,
    Concurrent(ConcurrentOperation),
    Identity(TableOperation),
    IdentityInsertForRead,
    Hashtable(TableOperation),
    Weak(weak::Operation),
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum TableOperation {
    Hash,
    Lookup,
    Put,
    Insert,
    Resize,
    Unlink,
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum ConcurrentOperation {
    Lookup,
    Put,
    PutIfAbsent,
    Remove,
    Insert,
    Resize,
    Unlink,
}

impl Helper {
    pub fn emit<R: Read + Seek>(self, linker: &mut Linker<R>) -> Result<(Signature, Body)> {
        if let Self::Weak(operation) = self {
            return operation.emit(linker);
        }
        let (shape, map_class) = match self {
            Self::Concurrent(_) => (Shape::Concurrent, ConcurrentHashMap),
            Self::Identity(_) | Self::IdentityInsertForRead => (Shape::Identity, IdentityHashMap),
            Self::Hashtable(_) => (Shape::Hashtable, Hashtable),
            _ => (Shape::Hash, HashMap),
        };
        let map = linker.classes.load_builtin(Builtin::Collections(map_class));
        let node = linker
            .classes
            .load_builtin(Builtin::Collections(shape.node()));
        let object = Value::Ref(OBJECT);
        let map_value = Value::Ref(map);
        let node_value = Value::Ref(node);
        let mut code = Vec::new();
        let (params, result, locals) = match self {
            Self::Hashtable(TableOperation::Hash) => {
                raw_hash(0, linker, &mut code)?;
                (vec![object], Some(Value::Int), vec![])
            }
            Self::Hash | Self::Identity(TableOperation::Hash) => {
                if shape == Shape::Identity {
                    code.extend([W::LocalGet(0), W::Call(identity_hash(linker)?)]);
                } else {
                    raw_hash(0, linker, &mut code)?;
                }
                code.extend([
                    W::LocalTee(1),
                    W::LocalGet(1),
                    W::I32Const(16),
                    W::I32ShrU,
                    W::I32Xor,
                ]);
                (vec![object], Some(Value::Int), vec![ValType::I32])
            }
            Self::Lookup
            | Self::Concurrent(ConcurrentOperation::Lookup)
            | Self::Identity(TableOperation::Lookup)
            | Self::Hashtable(TableOperation::Lookup) => (
                vec![map_value, object, Value::Int],
                Some(node_value),
                lookup(map, node, shape, linker, &mut code)?,
            ),
            Self::Put(_)
            | Self::Concurrent(ConcurrentOperation::Put)
            | Self::Identity(TableOperation::Put)
            | Self::Hashtable(TableOperation::Put) => (
                vec![map_value, object, object],
                Some(object),
                apply(
                    map,
                    Key::Put,
                    match self {
                        Self::Put(evict) => Storage::Hash { evict },
                        Self::Identity(_) => Storage::Identity,
                        Self::Hashtable(_) => Storage::Hashtable,
                        _ => Storage::Concurrent,
                    },
                    linker,
                    &mut code,
                )?,
            ),
            Self::Concurrent(ConcurrentOperation::Remove) => (
                vec![map_value, object],
                Some(object),
                apply(map, Key::Remove, Storage::Concurrent, linker, &mut code)?,
            ),
            Self::Concurrent(ConcurrentOperation::PutIfAbsent) => (
                vec![map_value, object, object],
                Some(object),
                apply(
                    map,
                    Key::PutIfAbsent,
                    Storage::Concurrent,
                    linker,
                    &mut code,
                )?,
            ),
            Self::Insert { .. }
            | Self::Concurrent(ConcurrentOperation::Insert)
            | Self::Identity(TableOperation::Insert)
            | Self::IdentityInsertForRead
            | Self::Hashtable(TableOperation::Insert) => (
                vec![map_value, object, object, Value::Int],
                None,
                insert(map, node, shape, self, linker, &mut code)?,
            ),
            Self::Resize
            | Self::Concurrent(ConcurrentOperation::Resize)
            | Self::Identity(TableOperation::Resize)
            | Self::Hashtable(TableOperation::Resize) => (
                vec![map_value],
                None,
                resize(map, node, shape, linker, &mut code)?,
            ),
            Self::Unlink
            | Self::Concurrent(ConcurrentOperation::Unlink)
            | Self::Identity(TableOperation::Unlink)
            | Self::Hashtable(TableOperation::Unlink) => (
                vec![map_value, node_value],
                None,
                unlink(map, node, shape, false, linker, &mut code)?,
            ),
            Self::Access(read_only) => {
                linked::access(linked::map_type(linker), read_only, linker, &mut code);
                (vec![map_value, node_value], None, Vec::new())
            }
            Self::Attach | Self::Detach => {
                let map_type = linked::map_type(linker);
                let entry = linked::entry_type(linker);
                let locals = if self == Self::Attach {
                    linked::attach(map_type, entry, &mut code)
                } else {
                    linked::detach(map_type, entry, &mut code)
                };
                (vec![map_value, node_value], None, locals)
            }
            Self::Evict => (
                vec![map_value],
                None,
                linked::evict(linked::map_type(linker), node, linker, &mut code)?,
            ),
            Self::Weak(_) => unreachable!(),
        };
        code.push(W::End);
        Ok((Signature { params, result }, Body::new(locals, code)))
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Shape {
    Hash,
    Identity,
    Hashtable,
    Concurrent,
    Weak,
}

pub(super) fn identity_hash<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    linker.call(
        OBJECT,
        &MethodRef {
            class: Builtin::System.name().into(),
            name: "identityHashCode".into(),
            descriptor: "(Ljava/lang/Object;)I".into(),
        },
        false,
    )
}

impl Shape {
    pub(super) fn node(self) -> Class {
        match self {
            Self::Weak => WeakEntry,
            Self::Hashtable => HashtableEntry,
            Self::Concurrent => ConcurrentNode,
            _ => HashNode,
        }
    }

    fn index_hash(self, code: &mut Vec<W<'static>>) {
        if self == Self::Hashtable {
            code.extend([W::I32Const(i32::MAX), W::I32And]);
        }
    }

    fn index_capacity(self, code: &mut Vec<W<'static>>) {
        if self == Self::Hashtable {
            code.push(W::I32RemU);
        } else {
            code.extend([W::I32Const(1), W::I32Sub, W::I32And]);
        }
    }

    fn hash(self) -> u32 {
        if self == Self::Weak {
            weak::HASH
        } else {
            NODE_HASH
        }
    }

    fn next(self) -> u32 {
        if self == Self::Weak {
            weak::NEXT_ENTRY
        } else {
            NODE_NEXT
        }
    }

    pub(super) fn array<R: Read + Seek>(self, linker: &mut Linker<R>) -> Result<u32> {
        match self {
            Self::Weak => weak::nodes(linker),
            Self::Concurrent => linker
                .classes
                .load("[Ljava/util/concurrent/ConcurrentHashMap$Node;"),
            Self::Hashtable => linker.classes.load("[Ljava/util/Hashtable$Entry;"),
            _ => nodes(linker),
        }
    }
}

pub(in crate::wasm::bytecode) fn raw_hash<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let method = MethodRef {
        class: Builtin::Object.name().into(),
        name: "hashCode".into(),
        descriptor: "()I".into(),
    };
    let (hash, _) = linker.virtual_call(OBJECT, &method, false)?;
    code.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(local),
        W::Call(hash),
        W::End,
    ]);
    Ok(())
}

// Round to the least power of two no smaller than the requested capacity.
pub(super) fn capacity(local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(1),
        W::I32LeU,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(local),
        W::I32Const(MAX_CAPACITY),
        W::I32GeU,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(MAX_CAPACITY),
        W::Else,
        W::I32Const(1),
        W::I32Const(32),
        W::LocalGet(local),
        W::I32Const(1),
        W::I32Sub,
        W::I32Clz,
        W::I32Sub,
        W::I32Shl,
        W::End,
        W::End,
    ]);
}

pub(super) fn bucket(shape: Shape, table: u32, array: u32, hash: u32, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(hash));
    shape.index_hash(code);
    receiver(array, table, code);
    code.push(W::ArrayLen);
    shape.index_capacity(code);
}

pub(super) fn lookup<R: Read + Seek>(
    map: u32,
    node: u32,
    shape: Shape,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = shape.array(linker)?;
    let (table, cursor) = (3, 4);
    read(map, TABLE, 0, code);
    code.extend([
        W::LocalTee(table),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    receiver(array, table, code);
    bucket(shape, table, array, 2, code);
    code.extend([
        W::ArrayGet(array),
        W::LocalSet(cursor),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(cursor),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    read(node, shape.hash(), cursor, code);
    code.extend([W::LocalGet(2), W::I32Eq, W::If(BlockType::Empty)]);
    if shape == Shape::Weak {
        weak::matches_key(node, cursor, 1, linker, code)?;
    } else if shape == Shape::Hashtable {
        read(node, NODE_KEY, cursor, code);
        code.extend([
            W::LocalGet(1),
            W::Call(super::hashtable::object_equals(linker)?),
        ]);
    } else {
        code.push(W::LocalGet(1));
        read(node, NODE_KEY, cursor, code);
        code.push(if shape == Shape::Identity {
            W::RefEq
        } else {
            W::Call(objects_equal(map, linker)?)
        });
    }
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(cursor),
        W::Return,
        W::End,
        W::End,
    ]);
    read(node, shape.next(), cursor, code);
    code.extend([
        W::LocalSet(cursor),
        W::Br(0),
        W::End,
        W::End,
        W::RefNull(NULL_REF),
    ]);
    Ok(vec![PAYLOAD; if shape == Shape::Weak { 3 } else { 2 }])
}

fn insert<R: Read + Seek>(
    map: u32,
    node: u32,
    shape: Shape,
    operation: Helper,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    linker.builtin_instance(Builtin::Collections(shape.node()));
    let linked = matches!(operation, Helper::Insert { .. }).then(|| {
        (
            linked::map_type(linker),
            linker.builtin_instance(Builtin::Collections(LinkedHashEntry)),
        )
    });
    let array = shape.array(linker)?;
    let resize = linker.map_helper(match operation {
        Helper::Insert { .. } => Helper::Resize,
        Helper::Identity(_) | Helper::IdentityInsertForRead => {
            Helper::Identity(TableOperation::Resize)
        }
        Helper::Hashtable(_) => Helper::Hashtable(TableOperation::Resize),
        _ => Helper::Concurrent(ConcurrentOperation::Resize),
    });
    let (table, index, ordered, entry) = (4, 5, 6, 7);
    read(map, TABLE, 0, code);
    code.extend([
        W::LocalTee(table),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(resize),
    ]);
    read(map, TABLE, 0, code);
    code.extend([W::LocalSet(table), W::End]);
    if let Some((map, _)) = linked {
        linked::test(map, 0, code);
        code.push(W::LocalSet(ordered));
    }
    if shape == Shape::Hashtable {
        read(map, SIZE, 0, code);
        read(map, THRESHOLD, 0, code);
        code.extend([
            W::I32GeU,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(virtual_method(map, Hashtable, "rehash", "()V", linker)?),
            W::LocalGet(1),
            W::Call(linker.map_helper(Helper::Hashtable(TableOperation::Hash))),
            W::LocalSet(3),
        ]);
        read(map, TABLE, 0, code);
        code.extend([W::LocalSet(table), W::End]);
    }
    let append = matches!(operation, Helper::Insert { prepend: false, .. });
    const TAIL: u32 = 8;
    const NEXT: u32 = 9;
    bucket(shape, table, array, 3, code);
    code.push(W::LocalSet(index));
    let mut fields = vec![W::LocalGet(3), W::LocalGet(1), W::LocalGet(2)];
    if append {
        fields.push(W::RefNull(NULL_REF));
    } else {
        receiver(array, table, &mut fields);
        fields.extend([W::LocalGet(index), W::ArrayGet(array)]);
    }
    if let Some((_, entry)) = linked {
        code.extend([W::LocalGet(ordered), W::If(BlockType::Result(PAYLOAD))]);
        code.extend(fields.clone());
        code.extend([
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::StructNew(entry),
            W::Else,
        ]);
    }
    code.extend(fields);
    code.push(W::StructNew(node));
    if linked.is_some() {
        code.push(W::End);
    }
    code.push(W::LocalSet(entry));
    // Ordinary put appends to a collision chain. compute and merge instead
    // insert at the head, as do the non-HashMap tables handled here.
    if append {
        receiver(array, table, code);
        code.extend([
            W::LocalGet(index),
            W::ArrayGet(array),
            W::LocalTee(TAIL),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
    }
    receiver(array, table, code);
    code.extend([W::LocalGet(index), W::LocalGet(entry), W::ArraySet(array)]);
    if append {
        code.extend([
            W::Else,
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
        ]);
        read(node, NODE_NEXT, TAIL, code);
        code.extend([
            W::LocalTee(NEXT),
            W::RefIsNull,
            W::BrIf(1),
            W::LocalGet(NEXT),
            W::LocalSet(TAIL),
            W::Br(0),
            W::End,
            W::End,
        ]);
        receiver(node, TAIL, code);
        code.extend([W::LocalGet(entry), set(node, NODE_NEXT), W::End]);
    }
    if operation == Helper::IdentityInsertForRead {
        // The stream establishes size before any entries are read.
        return Ok(vec![PAYLOAD, ValType::I32, ValType::I32, PAYLOAD]);
    }
    increment(map, MOD_COUNT, 0, code);
    increment(map, SIZE, 0, code);
    if shape != Shape::Hashtable {
        read(map, SIZE, 0, code);
        read(map, THRESHOLD, 0, code);
        code.extend([
            W::I32GtU,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(resize),
            W::End,
        ]);
    }
    if let Helper::Insert { evict, .. } = operation {
        code.extend([
            W::LocalGet(ordered),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(entry),
            W::Call(linker.map_helper(Helper::Attach)),
        ]);
        if evict {
            code.extend([W::LocalGet(0), W::Call(linker.map_helper(Helper::Evict))]);
        }
        code.push(W::End);
    }
    let mut locals = vec![PAYLOAD, ValType::I32, ValType::I32, PAYLOAD];
    if append {
        locals.extend([PAYLOAD; 2]);
    }
    Ok(locals)
}

pub(super) fn resize<R: Read + Seek>(
    map: u32,
    node: u32,
    shape: Shape,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = shape.array(linker)?;
    let (old, fresh, capacity, bucket_index, current, next, destination) = (1, 2, 3, 4, 5, 6, 7);
    read(map, TABLE, 0, code);
    code.extend([
        W::LocalTee(old),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    read(map, THRESHOLD, 0, code);
    code.extend([
        W::LocalTee(capacity),
        W::I32Eqz,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(if shape == Shape::Hashtable { 11 } else { 16 }),
        W::Else,
        W::LocalGet(capacity),
        W::End,
        W::Else,
    ]);
    receiver(array, old, code);
    code.extend([
        W::ArrayLen,
        W::LocalTee(capacity),
        W::I32Const(MAX_CAPACITY),
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    receiver(map, 0, code);
    code.extend([
        W::I32Const(i32::MAX),
        set(map, THRESHOLD),
        W::Return,
        W::End,
        W::LocalGet(capacity),
        W::I32Const(1),
        W::I32Shl,
    ]);
    if shape == Shape::Hashtable {
        code.extend([W::I32Const(1), W::I32Add]);
        increment(map, MOD_COUNT, 0, code);
    }
    code.push(W::End);
    code.extend([
        W::LocalTee(capacity),
        W::ArrayNewDefault(array),
        W::LocalSet(fresh),
    ]);

    code.extend([
        W::LocalGet(old),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    code.push(W::LocalGet(bucket_index));
    receiver(array, old, code);
    code.extend([W::ArrayLen, W::I32GeU, W::BrIf(1)]);
    receiver(array, old, code);
    code.extend([
        W::LocalGet(bucket_index),
        W::ArrayGet(array),
        W::LocalSet(current),
    ]);
    // Each old HashMap bucket splits into two distinct destinations. Reverse
    // it once before prepending so both resulting chains keep encounter order.
    if shape == Shape::Hash {
        const REVERSED: u32 = 8;
        receiver(array, old, code);
        code.extend([
            W::LocalGet(bucket_index),
            W::RefNull(NULL_REF),
            W::ArraySet(array),
            W::RefNull(NULL_REF),
            W::LocalSet(REVERSED),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(current),
            W::RefIsNull,
            W::BrIf(1),
        ]);
        read(node, NODE_NEXT, current, code);
        code.push(W::LocalSet(next));
        receiver(node, current, code);
        code.extend([
            W::LocalGet(REVERSED),
            set(node, NODE_NEXT),
            W::LocalGet(current),
            W::LocalSet(REVERSED),
            W::LocalGet(next),
            W::LocalSet(current),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(REVERSED),
            W::LocalSet(current),
        ]);
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(current),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    read(node, shape.next(), current, code);
    code.push(W::LocalSet(next));
    read(node, shape.hash(), current, code);
    shape.index_hash(code);
    code.push(W::LocalGet(capacity));
    shape.index_capacity(code);
    code.push(W::LocalSet(destination));
    if shape != Shape::Concurrent {
        receiver(node, current, code);
        receiver(array, fresh, code);
        code.extend([
            W::LocalGet(destination),
            W::ArrayGet(array),
            set(node, shape.next()),
        ]);
    }
    receiver(array, fresh, code);
    code.push(W::LocalGet(destination));
    if shape == Shape::Concurrent {
        // Iterators can still traverse the old table after this resize.
        for field in [NODE_HASH, NODE_KEY, NODE_VALUE] {
            read(node, field, current, code);
        }
        receiver(array, fresh, code);
        code.extend([
            W::LocalGet(destination),
            W::ArrayGet(array),
            W::StructNew(node),
        ]);
    } else {
        code.push(W::LocalGet(current));
    }
    code.extend([
        W::ArraySet(array),
        W::LocalGet(next),
        W::LocalSet(current),
        W::Br(0),
        W::End,
        W::End,
    ]);
    code.extend([
        W::LocalGet(bucket_index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(bucket_index),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);

    receiver(map, 0, code);
    code.extend([W::LocalGet(fresh), set(map, TABLE)]);
    receiver(map, 0, code);
    code.extend([W::LocalGet(capacity), W::F32ConvertI32U]);
    read(map, LOAD_FACTOR, 0, code);
    code.extend([W::F32Mul, W::I32TruncSatF32S, set(map, THRESHOLD)]);
    let mut locals = vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ];
    if shape == Shape::Hash {
        locals.push(PAYLOAD);
    }
    Ok(locals)
}

pub(super) fn unlink<R: Read + Seek>(
    map: u32,
    node: u32,
    shape: Shape,
    stale: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = shape.array(linker)?;
    let (table, index, previous, current) = (2, 3, 4, 5);
    read(map, TABLE, 0, code);
    code.push(W::LocalSet(table));
    receiver(array, table, code);
    read(node, shape.hash(), 1, code);
    shape.index_hash(code);
    receiver(array, table, code);
    code.push(W::ArrayLen);
    shape.index_capacity(code);
    code.extend([W::LocalTee(index), W::ArrayGet(array), W::LocalSet(current)]);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(current),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    code.extend([
        W::LocalGet(current),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(previous),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    receiver(array, table, code);
    code.push(W::LocalGet(index));
    read(node, shape.next(), current, code);
    code.extend([W::ArraySet(array), W::Else]);
    receiver(node, previous, code);
    read(node, shape.next(), current, code);
    code.extend([set(node, shape.next()), W::End]);
    if shape == Shape::Hash {
        linked::test(linked::map_type(linker), 0, code);
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(linker.map_helper(Helper::Detach)),
            W::End,
        ]);
    }
    if stale {
        receiver(node, current, code);
        code.extend([W::RefNull(NULL_REF), set(node, weak::VALUE)]);
    } else {
        increment(map, MOD_COUNT, 0, code);
    }
    receiver(map, 0, code);
    read(map, SIZE, 0, code);
    code.extend([
        W::I32Const(1),
        W::I32Sub,
        set(map, SIZE),
        W::Return,
        W::End,
        W::LocalGet(current),
        W::LocalSet(previous),
    ]);
    read(node, shape.next(), current, code);
    code.extend([W::LocalSet(current), W::Br(0), W::End, W::End]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD])
}
