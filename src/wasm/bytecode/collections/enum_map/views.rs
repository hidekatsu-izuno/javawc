//! Live EnumMap views and ordinal-order iterators.

use super::super::map::raw_hash;
use super::*;
use crate::java::classfile::MethodRef;

const OWNER: u32 = 0;
const CURSOR: u32 = 1;
const LAST: u32 = 2;
const LAST_ENTRY: u32 = 3;
const ORDINAL: u32 = 1;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Traversal {
    HasNext,
    Next(Projection, bool),
    Remove(bool),
}

impl Projection {
    fn view_type(self) -> Class {
        match self {
            Self::Key => EnumMapKeys,
            Self::Value => EnumMapValues,
            Self::Entry => EnumMapEntries,
        }
    }

    fn view_field(self) -> u32 {
        match self {
            Self::Key => KEY_VIEW,
            Self::Value => KEY_VIEW + 1,
            Self::Entry => KEY_VIEW + 2,
        }
    }

    fn iterator_type(self) -> Class {
        match self {
            Self::Key => EnumMapKeyIterator,
            Self::Value => EnumMapValueIterator,
            Self::Entry => EnumMapEntryIterator,
        }
    }
}

pub(super) fn view<R: Read + Seek>(
    layout: Layout,
    project: Projection,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let class = linker.builtin_instance(Builtin::Collections(project.view_type()));
    let field = project.view_field();
    code.extend(get(layout.map, field, 0));
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(layout.map),
        W::LocalGet(0),
        W::StructNew(class),
        W::LocalTee(1),
        set(layout.map, field),
        W::End,
        W::LocalGet(1),
    ]);
    vec![PAYLOAD]
}

pub(super) fn view_operation<R: Read + Seek>(
    layout: Layout,
    class: u32,
    project: Projection,
    operation: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    match operation {
        "iterator" => {
            let iterator = linker.builtin_instance(Builtin::Collections(project.iterator_type()));
            code.extend(get(class, OWNER, 0));
            code.extend([W::I32Const(0), W::I32Const(-1)]);
            if matches!(project, Projection::Entry) {
                code.push(W::RefNull(NULL_REF));
            }
            code.push(W::StructNew(iterator));
            return Ok(Vec::new());
        }
        "size" | "clear" => {
            code.extend(get(class, OWNER, 0));
            let descriptor = if operation == "size" { "()I" } else { "()V" };
            code.push(W::Call(virtual_method(
                class, EnumMap, operation, descriptor, linker,
            )?));
            return Ok(Vec::new());
        }
        _ => {}
    }
    let remove = operation == "remove";
    match (project, remove) {
        (Projection::Key, false) | (Projection::Value, false) => {
            let contains = if matches!(project, Projection::Key) {
                "containsKey"
            } else {
                "containsValue"
            };
            code.extend(get(class, OWNER, 0));
            code.extend([
                W::LocalGet(1),
                W::Call(virtual_method(class, EnumMap, contains, QUERY, linker)?),
            ]);
            Ok(Vec::new())
        }
        (Projection::Key, true) => {
            code.extend(get(class, OWNER, 0));
            code.push(W::LocalSet(2));
            code.extend(get(layout.map, SIZE, 2));
            code.extend([
                W::LocalGet(2),
                W::LocalGet(1),
                W::Call(virtual_method(class, EnumMap, "remove", LOOKUP, linker)?),
                W::Drop,
            ]);
            code.extend(get(layout.map, SIZE, 2));
            code.push(W::I32Ne);
            Ok(vec![PAYLOAD])
        }
        (Projection::Value, true) => {
            code.extend(get(class, OWNER, 0));
            code.push(W::LocalSet(2));
            layout.find_value(2, 1, 3, true, linker, code)?;
            Ok(vec![PAYLOAD, ValType::I32])
        }
        (Projection::Entry, _) => entry_match(layout, class, remove, linker, code),
    }
}

fn entry_match<R: Read + Seek>(
    layout: Layout,
    class: u32,
    remove: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const MAP: u32 = 2;
    const KEY: u32 = 3;
    const INDEX: u32 = 4;
    const VALUE: u32 = 5;
    let entry = linker.classes.load_builtin(Builtin::Collections(MapEntry));
    code.extend([
        W::LocalGet(1),
        W::Call(linker.array_helper(ArrayHelper::Test(entry))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    code.extend(get(class, OWNER, 0));
    code.extend([
        W::LocalSet(MAP),
        W::LocalGet(1),
        W::Call(virtual_method(class, MapEntry, "getKey", NEXT, linker)?),
        W::LocalSet(KEY),
    ]);
    layout.valid_key(MAP, KEY, INDEX, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Call(virtual_method(class, MapEntry, "getValue", NEXT, linker)?),
        W::LocalSet(VALUE),
    ]);
    mask(VALUE, linker, code);
    layout.element(MAP, VALUES, INDEX, code);
    code.push(W::Call(objects_equal(class, linker)?));
    if remove {
        code.extend([W::If(BlockType::Result(ValType::I32))]);
        layout.set_slot(MAP, INDEX, [W::RefNull(NULL_REF)], code);
        layout.add_size(MAP, -1, code);
        code.extend([W::I32Const(1), W::Else, W::I32Const(0), W::End]);
    }
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}

pub(super) fn iterator_operation<R: Read + Seek>(
    layout: Layout,
    class: u32,
    operation: Traversal,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const MAP: u32 = 1;
    const INDEX: u32 = 2;
    const VALUE: u32 = 3;
    code.extend(get(class, OWNER, 0));
    code.push(W::LocalSet(MAP));
    if let Traversal::Remove(entry_iterator) = operation {
        code.extend(get(class, LAST, 0));
        code.extend([
            W::LocalTee(INDEX),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalStateException),
        ));
        code.push(W::End);
        layout.element(MAP, VALUES, INDEX, code);
        code.push(W::LocalSet(VALUE));
        layout.remove(MAP, INDEX, VALUE, code);
        if entry_iterator {
            let entry = linker.builtin_instance(Builtin::Collections(EnumMapEntry));
            code.extend(get(class, LAST_ENTRY, 0));
            code.extend([
                cast(entry),
                W::I32Const(-1),
                set(entry, ORDINAL),
                W::LocalGet(0),
                cast(class),
                W::RefNull(NULL_REF),
                set(class, LAST_ENTRY),
            ]);
        }
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::I32Const(-1),
            set(class, LAST),
        ]);
        return Ok(vec![PAYLOAD, ValType::I32, PAYLOAD]);
    }

    code.extend(get(class, CURSOR, 0));
    code.extend([
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
    ]);
    layout.length(MAP, code);
    code.extend([W::I32GeU, W::BrIf(1)]);
    layout.element(MAP, VALUES, INDEX, code);
    code.extend([W::LocalTee(VALUE), W::RefIsNull, W::I32Eqz, W::BrIf(1)]);
    advance(INDEX, code);
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        cast(class),
        W::LocalGet(INDEX),
        set(class, CURSOR),
        W::LocalGet(INDEX),
    ]);
    layout.length(MAP, code);
    if let Traversal::Next(project, _) = operation {
        code.extend([W::I32GeU, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::NoSuchElementException),
        ));
        code.extend([
            W::End,
            W::LocalGet(0),
            cast(class),
            W::LocalGet(INDEX),
            set(class, LAST),
            W::LocalGet(0),
            cast(class),
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            set(class, CURSOR),
        ]);
        match project {
            Projection::Key => layout.element(MAP, UNIVERSE, INDEX, code),
            Projection::Value => unmask(VALUE, linker, code),
            Projection::Entry => {
                let entry = linker.builtin_instance(Builtin::Collections(EnumMapEntry));
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(MAP),
                    W::LocalGet(INDEX),
                    W::StructNew(entry),
                    W::LocalTee(VALUE),
                    set(class, LAST_ENTRY),
                    W::LocalGet(VALUE),
                ]);
            }
        }
    } else {
        code.push(W::I32LtU);
    }
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}

pub(super) fn entry_operation<R: Read + Seek>(
    layout: Layout,
    class: u32,
    operation: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let map = if matches!(operation, "setValue" | "equals") {
        2
    } else {
        1
    };
    let (index, value, key) = (map + 1, map + 2, map + 3);
    code.extend(get(class, ORDINAL, 0));
    code.extend([
        W::LocalTee(index),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    match operation {
        "equals" => code.extend([W::LocalGet(0), W::LocalGet(1), W::RefEq, W::Return]),
        "hashCode" | "toString" => {
            let descriptor = if operation == "hashCode" {
                "()I"
            } else {
                STRING_RESULT
            };
            let target = MethodRef {
                class: Builtin::Object.name().into(),
                name: operation.into(),
                descriptor: descriptor.into(),
            };
            code.extend([
                W::LocalGet(0),
                W::Call(linker.special_call(class, &target, false)?.0),
                W::Return,
            ]);
        }
        _ => {
            code.push(W::Call(concat::word("Entry was removed", linker)));
            throw_text(Builtin::IllegalStateException, value, linker, code);
        }
    }
    code.push(W::End);
    code.extend(get(class, OWNER, 0));
    code.push(W::LocalSet(map));
    if operation == "getKey" {
        layout.element(map, UNIVERSE, index, code);
        return Ok(vec![PAYLOAD, ValType::I32, PAYLOAD]);
    }
    layout.element(map, VALUES, index, code);
    code.push(W::LocalSet(value));
    unmask(value, linker, code);
    if operation == "setValue" {
        layout.array(map, VALUES, code);
        code.push(W::LocalGet(index));
        mask(1, linker, code);
        code.push(W::ArraySet(layout.refs));
    }
    if matches!(operation, "getValue" | "setValue") {
        return Ok(vec![PAYLOAD, ValType::I32, PAYLOAD]);
    }
    code.push(W::LocalSet(value));
    layout.element(map, UNIVERSE, index, code);
    code.push(W::LocalSet(key));
    match operation {
        "equals" => {
            let entry = linker.classes.load_builtin(Builtin::Collections(MapEntry));
            code.extend([
                W::LocalGet(1),
                W::Call(linker.array_helper(ArrayHelper::Test(entry))),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
                W::LocalGet(1),
                W::Call(virtual_method(class, MapEntry, "getValue", NEXT, linker)?),
                W::LocalSet(map),
                W::LocalGet(1),
                W::Call(virtual_method(class, MapEntry, "getKey", NEXT, linker)?),
                W::LocalGet(key),
                W::RefEq,
                W::If(BlockType::Result(ValType::I32)),
                W::LocalGet(value),
                W::LocalGet(map),
                W::Call(objects_equal(class, linker)?),
                W::Else,
                W::I32Const(0),
                W::End,
            ]);
        }
        "hashCode" => {
            raw_hash(key, linker, code)?;
            raw_hash(value, linker, code)?;
            code.push(W::I32Xor);
        }
        "toString" => {
            concat::object_string(key, linker, code)?;
            code.push(W::Call(concat::word("=", linker)));
            concat::object_string(value, linker, code)?;
            code.push(W::Call(linker.concatenate_strings(3)));
        }
        _ => unreachable!("EnumMap entry operation"),
    }
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD])
}
