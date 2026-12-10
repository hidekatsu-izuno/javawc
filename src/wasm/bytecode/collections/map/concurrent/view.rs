//! Live collection projections and write-through ConcurrentHashMap entries.

use super::*;
use crate::wasm::bytecode::boxing::Primitive;

const OWNER: u32 = 0;
const MAPPED_VALUE: u32 = 1;
const ENTRY_KEY: u32 = 0;
const ENTRY_VALUE: u32 = 1;
const ENTRY_MAP: u32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Bulk {
    Add(Projection),
    Contains,
    Remove,
    Retain,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Map,
    MappedValue,
    Size,
    Empty,
    Clear,
    Iterator(Projection),
    ToArray(bool),
    Contains(Projection),
    Remove(Projection),
    Add(Projection),
    Bulk(Bulk),
    Equals,
    Hash,
}

impl Operation {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Map | Self::MappedValue => {
                read(
                    class,
                    if matches!(self, Self::Map) {
                        OWNER
                    } else {
                        MAPPED_VALUE
                    },
                    0,
                    code,
                );
                Ok(Vec::new())
            }
            Self::Size | Self::Empty | Self::Clear => {
                let (name, descriptor) = match self {
                    Self::Size => ("size", "()I"),
                    Self::Empty => ("isEmpty", "()Z"),
                    _ => ("clear", "()V"),
                };
                read(class, OWNER, 0, code);
                code.push(W::Call(virtual_method(
                    class,
                    ConcurrentHashMap,
                    name,
                    descriptor,
                    linker,
                )?));
                Ok(Vec::new())
            }
            Self::Iterator(project) => {
                read(class, OWNER, 0, code);
                code.push(W::LocalSet(1));
                traverser::new(1, project, 2, linker, code)?;
                code.push(W::LocalGet(2));
                Ok(vec![PAYLOAD; 3])
            }
            Self::ToArray(typed) => {
                super::super::super::list::abstract_methods::array::to_array(typed, linker, code)
            }
            Self::Contains(project) => member(class, project, false, linker, code),
            Self::Remove(project) => member(class, project, true, linker, code),
            Self::Add(project) => add(class, project, linker, code),
            Self::Bulk(operation) => bulk(class, operation, linker, code),
            Self::Equals => equals(class, linker, code),
            Self::Hash => hash(class, linker, code),
        }
    }
}

pub(super) fn cached<R: Read + Seek>(
    class: u32,
    project: Projection,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let field = project.field();
    let view = linker.builtin_instance(Builtin::Collections(match project {
        Projection::Key => ConcurrentKeySet,
        Projection::Value => ConcurrentValues,
        Projection::Entry => ConcurrentEntries,
    }));
    read(class, field, 0, code);
    code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
    receiver(class, 0, code);
    code.push(W::LocalGet(0));
    if project == Projection::Key {
        code.push(W::RefNull(NULL_REF));
    }
    code.extend([
        W::StructNew(view),
        W::LocalTee(1),
        set(class, field),
        W::End,
        W::LocalGet(1),
    ]);
    vec![PAYLOAD]
}

pub(super) fn new_key_set<R: Read + Seek>(
    map: u32,
    value: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let view = linker.builtin_instance(Builtin::Collections(ConcurrentKeySet));
    code.extend([W::LocalGet(map), value, W::StructNew(view)]);
}

pub(super) fn factory<R: Read + Seek>(
    class: u32,
    capacity: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let map_local = u32::from(capacity);
    let map = linker.builtin_instance(Builtin::Collections(ConcurrentHashMap));
    let ctor = MethodRef {
        class: ConcurrentHashMap.name().into(),
        name: "<init>".into(),
        descriptor: if capacity { "(I)V" } else { "()V" }.into(),
    };
    let constructor = linker
        .construct(class, &ctor, map, map)?
        .expect("ConcurrentHashMap constructor");
    code.extend([W::StructNewDefault(map), W::LocalTee(map_local)]);
    if capacity {
        code.push(W::LocalGet(0));
    }
    code.extend([
        W::Call(constructor),
        W::LocalGet(map_local),
        W::I32Const(1),
        W::Call(linker.wrapper_factory(Primitive::Boolean)),
    ]);
    code.push(W::StructNew(
        linker.builtin_instance(Builtin::Collections(ConcurrentKeySet)),
    ));
    Ok(vec![PAYLOAD])
}

pub(super) fn value_search<R: Read + Seek>(
    class: u32,
    map: u32,
    iterator: u32,
    remove: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    traverser::new(map, Projection::Value, iterator, linker, code)?;
    let (has_next, next) = iterator_calls(class, linker)?;
    let equal = objects_equal(class, linker)?;
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(iterator),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(iterator),
        W::Call(next),
        W::Call(equal),
        W::If(BlockType::Empty),
    ]);
    if remove {
        code.extend([
            W::LocalGet(iterator),
            W::Call(virtual_method(class, Iterator, "remove", "()V", linker)?),
        ]);
    }
    code.extend([
        W::I32Const(1),
        W::Return,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(0),
    ]);
    Ok(())
}

fn member<R: Read + Seek>(
    class: u32,
    project: Projection,
    remove: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match project {
        Projection::Entry => return find_entry(class, remove, linker, code),
        Projection::Value if remove => {
            false_if_null(1, code);
            read(class, OWNER, 0, code);
            code.push(W::LocalSet(2));
            value_search(class, 2, 3, true, linker, code)?;
            return Ok(vec![PAYLOAD; 3]);
        }
        _ => {}
    }
    let (name, descriptor) = match (project, remove) {
        (Projection::Key, true) => ("remove", GET),
        (Projection::Key, false) => ("containsKey", HAS),
        _ => ("containsValue", HAS),
    };
    read(class, OWNER, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_method(
            class,
            ConcurrentHashMap,
            name,
            descriptor,
            linker,
        )?),
    ]);
    if remove {
        code.extend([W::RefIsNull, W::I32Eqz]);
    }
    Ok(Vec::new())
}

fn find_entry<R: Read + Seek>(
    class: u32,
    remove: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const KEY: u32 = 2;
    const CURRENT: u32 = 3;
    const VALUE: u32 = 4;
    let entry = linker.classes.load_builtin(Builtin::Collections(MapEntry));
    code.push(W::LocalGet(1));
    linker.type_test(entry, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_method(class, MapEntry, "getKey", NEXT, linker)?),
        W::LocalSet(KEY),
    ]);
    false_if_null(KEY, code);
    if !remove {
        read(class, OWNER, 0, code);
        code.extend([
            W::LocalGet(KEY),
            W::Call(virtual_method(
                class,
                ConcurrentHashMap,
                "get",
                GET,
                linker,
            )?),
            W::LocalSet(CURRENT),
        ]);
        false_if_null(CURRENT, code);
    }
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_method(class, MapEntry, "getValue", NEXT, linker)?),
        W::LocalSet(VALUE),
    ]);
    false_if_null(VALUE, code);
    if remove {
        read(class, OWNER, 0, code);
        code.extend([
            W::LocalGet(KEY),
            W::LocalGet(VALUE),
            W::Call(virtual_method(
                class,
                ConcurrentHashMap,
                "remove",
                MATCH,
                linker,
            )?),
        ]);
    } else {
        code.extend([
            W::LocalGet(VALUE),
            W::LocalGet(CURRENT),
            W::Call(objects_equal(class, linker)?),
        ]);
    }
    Ok(vec![PAYLOAD; 3])
}

fn false_if_null(local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
}

fn check_add<R: Read + Seek>(
    class: u32,
    project: Projection,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if project == Projection::Entry {
        return;
    }
    if project == Projection::Key {
        read(class, MAPPED_VALUE, 0, code);
        code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    }
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::UnsupportedOperationException),
    ));
    if project == Projection::Key {
        code.push(W::End);
    }
}

fn add<R: Read + Seek>(
    class: u32,
    project: Projection,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    check_add(class, project, linker, code);
    match project {
        Projection::Key => {
            read(class, OWNER, 0, code);
            code.push(W::LocalGet(1));
            read(class, MAPPED_VALUE, 0, code);
            code.push(W::Call(
                linker.map_helper(Helper::Concurrent(ConcurrentOperation::PutIfAbsent)),
            ));
        }
        Projection::Entry => {
            let entry = linker.classes.load_builtin(Builtin::Collections(MapEntry));
            nonnull(1, linker, code);
            code.push(W::LocalGet(1));
            linker.type_test(entry, code);
            code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::ClassCastException),
            ));
            code.push(W::End);
            read(class, OWNER, 0, code);
            code.extend([
                W::LocalGet(1),
                W::Call(virtual_method(class, MapEntry, "getKey", NEXT, linker)?),
                W::LocalGet(1),
                W::Call(virtual_method(class, MapEntry, "getValue", NEXT, linker)?),
                W::Call(linker.map_helper(Helper::Concurrent(ConcurrentOperation::Put))),
            ]);
        }
        Projection::Value => return Ok(Vec::new()),
    }
    code.push(W::RefIsNull);
    Ok(Vec::new())
}

fn iterator_calls<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<(u32, u32)> {
    Ok((
        virtual_method(class, Iterator, "hasNext", HAS_NEXT, linker)?,
        virtual_method(class, Iterator, "next", NEXT, linker)?,
    ))
}

fn bulk<R: Read + Seek>(
    class: u32,
    operation: Bulk,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITER: u32 = 2;
    const CHANGED: u32 = 3;
    if let Bulk::Add(project) = operation {
        check_add(class, project, linker, code);
        if project == Projection::Value {
            return Ok(Vec::new());
        }
    }
    nonnull(1, linker, code);
    let (source, target) = if matches!(operation, Bulk::Remove | Bulk::Retain) {
        (0, 1)
    } else {
        (1, 0)
    };
    let (has_next, next) = iterator_calls(class, linker)?;
    code.extend([
        W::LocalGet(source),
        W::Call(virtual_method(
            class, Collection, "iterator", ITERATOR, linker,
        )?),
        W::LocalSet(ITER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(target),
        W::LocalGet(ITER),
        W::Call(next),
    ]);
    if matches!(operation, Bulk::Add(_)) {
        code.extend([
            W::Call(virtual_method(class, Collection, "add", HAS, linker)?),
            W::LocalGet(CHANGED),
            W::I32Or,
            W::LocalSet(CHANGED),
        ]);
    } else {
        code.push(W::Call(virtual_method(
            class, Collection, "contains", HAS, linker,
        )?));
        match operation {
            Bulk::Contains => code.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]),
            Bulk::Remove | Bulk::Retain => {
                if matches!(operation, Bulk::Retain) {
                    code.push(W::I32Eqz);
                }
                code.extend([
                    W::If(BlockType::Empty),
                    W::LocalGet(ITER),
                    W::Call(virtual_method(class, Iterator, "remove", "()V", linker)?),
                    W::I32Const(1),
                    W::LocalSet(CHANGED),
                    W::End,
                ]);
            }
            Bulk::Add(_) => unreachable!(),
        }
    }
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        if matches!(operation, Bulk::Contains) {
            W::I32Const(1)
        } else {
            W::LocalGet(CHANGED)
        },
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}

fn equals<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let set_class = linker.classes.load_builtin(Builtin::Collections(Set));
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::LocalGet(1),
    ]);
    linker.type_test(set_class, code);
    let contains_all = virtual_method(class, Collection, "containsAll", COLLECTION_ARG, linker)?;
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(contains_all),
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(0),
        W::Call(contains_all),
        W::Return,
        W::End,
        W::End,
        W::I32Const(0),
    ]);
    Ok(Vec::new())
}

fn hash<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (has_next, next) = iterator_calls(class, linker)?;
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_method(
            class, Collection, "iterator", ITERATOR, linker,
        )?),
        W::LocalSet(1),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::Call(has_next),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(1),
        W::Call(next),
        W::LocalSet(2),
    ]);
    raw_hash(2, linker, code)?;
    code.extend([
        W::LocalGet(3),
        W::I32Add,
        W::LocalSet(3),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(3),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

pub(super) fn entry<R: Read + Seek>(
    class: u32,
    operation: EntryOperation,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match operation {
        EntryOperation::Hash => views::entry_hash(class, [ENTRY_KEY, ENTRY_VALUE], linker, code),
        EntryOperation::Key | EntryOperation::Value => {
            read(
                class,
                if matches!(operation, EntryOperation::Key) {
                    ENTRY_KEY
                } else {
                    ENTRY_VALUE
                },
                0,
                code,
            );
            Ok(Vec::new())
        }
        EntryOperation::Set => {
            nonnull(1, linker, code);
            read(class, ENTRY_VALUE, 0, code);
            receiver(class, 0, code);
            code.extend([W::LocalGet(1), set(class, ENTRY_VALUE)]);
            read(class, ENTRY_MAP, 0, code);
            read(class, ENTRY_KEY, 0, code);
            code.extend([
                W::LocalGet(1),
                W::Call(virtual_method(
                    class,
                    ConcurrentHashMap,
                    "put",
                    PAIR,
                    linker,
                )?),
                W::Drop,
            ]);
            Ok(Vec::new())
        }
        EntryOperation::Equals => {
            let entry = linker.classes.load_builtin(Builtin::Collections(MapEntry));
            code.push(W::LocalGet(1));
            linker.type_test(entry, code);
            code.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
            for (field, name, local) in [(ENTRY_KEY, "getKey", 2), (ENTRY_VALUE, "getValue", 3)] {
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_method(class, MapEntry, name, NEXT, linker)?),
                    W::LocalSet(local),
                ]);
                false_if_null(local, code);
                code.push(W::LocalGet(local));
                read(class, field, 0, code);
                code.extend([
                    W::Call(objects_equal(class, linker)?),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
            }
            code.push(W::I32Const(1));
            Ok(vec![PAYLOAD; 2])
        }
        EntryOperation::Text => {
            read(class, ENTRY_KEY, 0, code);
            code.push(W::LocalSet(1));
            read(class, ENTRY_VALUE, 0, code);
            code.push(W::LocalSet(2));
            concat::object_string(1, linker, code)?;
            code.push(W::Call(concat::word("=", linker)));
            concat::object_string(2, linker, code)?;
            code.push(W::Call(linker.concatenate_strings(3)));
            Ok(vec![PAYLOAD; 2])
        }
    }
}
