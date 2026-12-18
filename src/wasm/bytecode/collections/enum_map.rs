//! Enum maps with one WasmGC slot per enum ordinal.

mod comparison;
mod views;
pub(in crate::wasm::bytecode) mod wire;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{BRIDGE, PUBLIC, SYNTHETIC};
use crate::wasm::bytecode::{
    Body,
    arrays::Helper as ArrayHelper,
    concat,
    documents::{nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD, TAG},
    link::{Linker, NULL_REF},
};

use super::{
    Class,
    Class::*,
    HAS_NEXT, ITERATOR, NEXT,
    list::{cast, get, set},
    map::{objects_equal, virtual_method},
};

const KEY_CLASS: u32 = 0;
const UNIVERSE: u32 = 1;
const VALUES: u32 = 2;
const SIZE: u32 = 3;
const KEY_VIEW: u32 = 4;
const CLASS: &str = "(Ljava/lang/Class;)V";
const MAP: &str = "(Ljava/util/Map;)V";
const ENUM_MAP: &str = "(Ljava/util/EnumMap;)V";
const LOOKUP: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const QUERY: &str = "(Ljava/lang/Object;)Z";
const PUT: &str = "(Ljava/lang/Enum;Ljava/lang/Object;)Ljava/lang/Object;";
const BRIDGE_PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const SET_VIEW: &str = "()Ljava/util/Set;";
const COLLECTION_VIEW: &str = "()Ljava/util/Collection;";
const CLASS_RESULT: &str = "()Ljava/lang/Class;";
const STRING_RESULT: &str = "()Ljava/lang/String;";

pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
];
pub(super) const ITERATOR_FIELDS: &[ValType] = &[PAYLOAD, ValType::I32, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Projection {
    Key,
    Value,
    Entry,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Lookup {
    Get,
    Contains,
    Put,
    Remove,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    ClassInit,
    CopyInit(bool),
    Clone(bool),
    Size,
    Lookup(Lookup),
    BridgePut,
    ValuesContains,
    Equals,
    Hash,
    Clear,
    PutAll,
    View(Projection),
    ViewMethod(Projection, &'static str),
    Iterate(views::Traversal),
    Entry(&'static str),
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (EnumMap, "<init>", CLASS) => Self::ClassInit,
        (EnumMap, "<init>", ENUM_MAP | MAP) => Self::CopyInit(descriptor == MAP),
        (EnumMap, "clone", "()Ljava/util/EnumMap;") => Self::Clone(false),
        (EnumMap, "clone", NEXT) => Self::Clone(true),
        (EnumMap, "equals", QUERY) => Self::Equals,
        (EnumMap, "hashCode", "()I") => Self::Hash,
        (EnumMap, "size", "()I") => Self::Size,
        (EnumMap, "get", LOOKUP) => Self::Lookup(Lookup::Get),
        (EnumMap, "containsKey", QUERY) => Self::Lookup(Lookup::Contains),
        (EnumMap, "put", PUT) => Self::Lookup(Lookup::Put),
        (EnumMap, "put", BRIDGE_PUT) => Self::BridgePut,
        (EnumMap, "remove", LOOKUP) => Self::Lookup(Lookup::Remove),
        (EnumMap, "containsValue", QUERY) => Self::ValuesContains,
        (EnumMap, "clear", "()V") => Self::Clear,
        (EnumMap, "putAll", MAP) => Self::PutAll,
        (EnumMap, "keySet", SET_VIEW) => Self::View(Projection::Key),
        (EnumMap, "values", COLLECTION_VIEW) => Self::View(Projection::Value),
        (EnumMap, "entrySet", SET_VIEW) => Self::View(Projection::Entry),
        (EnumMapKeys | EnumMapValues | EnumMapEntries, "size", "()I") => Self::ViewMethod(projection(class), "size"),
        (EnumMapKeys | EnumMapValues | EnumMapEntries, "clear", "()V") => Self::ViewMethod(projection(class), "clear"),
        (EnumMapKeys | EnumMapValues | EnumMapEntries, "contains" | "remove", QUERY) => Self::ViewMethod(projection(class), if name == "contains" { "contains" } else { "remove" }),
        (EnumMapKeys | EnumMapValues | EnumMapEntries, "iterator", ITERATOR) => Self::ViewMethod(projection(class), "iterator"),
        (EnumMapIterator, "hasNext", HAS_NEXT) => Self::Iterate(views::Traversal::HasNext),
        (EnumMapKeyIterator, "next", "()Ljava/lang/Enum;" | NEXT) => Self::Iterate(views::Traversal::Next(Projection::Key, descriptor == NEXT)),
        (EnumMapValueIterator, "next", NEXT) => Self::Iterate(views::Traversal::Next(Projection::Value, false)),
        (EnumMapEntryIterator, "next", "()Ljava/util/Map$Entry;" | NEXT) => Self::Iterate(views::Traversal::Next(Projection::Entry, descriptor == NEXT)),
        (EnumMapIterator | EnumMapEntryIterator, "remove", "()V") => Self::Iterate(views::Traversal::Remove(class == EnumMapEntryIterator)),
        (EnumMapEntry, "getKey" | "getValue", NEXT) => Self::Entry(if name == "getKey" { "getKey" } else { "getValue" }),
        (EnumMapEntry, "setValue", LOOKUP) => Self::Entry("setValue"),
        (EnumMapEntry, "equals", QUERY) => Self::Entry("equals"),
        (EnumMapEntry, "hashCode", "()I") => Self::Entry("hashCode"),
        (EnumMapEntry, "toString", STRING_RESULT) => Self::Entry("toString"),
    }

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | if matches!(
                self,
                Self::BridgePut
                    | Self::Clone(true)
                    | Self::Iterate(views::Traversal::Next(_, true))
            ) {
                BRIDGE | SYNTHETIC
            } else {
                0
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let layout = Layout::new(linker)?;
        let locals = match self {
            Self::ClassInit => {
                layout.initialize(0, 1, 2, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::CopyInit(generic) => layout.copy_init(generic, linker, &mut code)?,
            Self::Clone(bridge) => {
                if bridge {
                    code.extend([
                        W::LocalGet(0),
                        W::Call(virtual_method(
                            layout.map,
                            EnumMap,
                            "clone",
                            "()Ljava/util/EnumMap;",
                            linker,
                        )?),
                    ]);
                    Vec::new()
                } else {
                    layout.clone_map(linker, &mut code)
                }
            }
            Self::Size => {
                code.extend(get(layout.map, SIZE, 0));
                Vec::new()
            }
            Self::Lookup(op) => layout.lookup(op, linker, &mut code)?,
            Self::BridgePut => layout.bridge_put(linker, &mut code)?,
            Self::Equals => comparison::equals(layout, linker, &mut code)?,
            Self::Hash => comparison::hash(layout, linker, &mut code)?,
            Self::ValuesContains => layout.find_value(0, 1, 2, false, linker, &mut code)?,
            Self::Clear => {
                layout.clear(0, &mut code);
                Vec::new()
            }
            Self::PutAll => layout.put_all(linker, &mut code)?,
            Self::View(project) => views::view(layout, project, linker, &mut code),
            Self::ViewMethod(project, operation) => {
                views::view_operation(layout, class, project, operation, linker, &mut code)?
            }
            Self::Iterate(operation) => {
                views::iterator_operation(layout, class, operation, linker, &mut code)?
            }
            Self::Entry(operation) => {
                views::entry_operation(layout, class, operation, linker, &mut code)?
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn projection(class: Class) -> Projection {
    match class {
        EnumMapKeys => Projection::Key,
        EnumMapValues => Projection::Value,
        EnumMapEntries => Projection::Entry,
        _ => unreachable!("EnumMap view class"),
    }
}

#[derive(Clone, Copy)]
struct Layout {
    map: u32,
    enum_class: u32,
    array: u32,
    refs: u32,
}

impl Layout {
    fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        let array = linker.classes.load("[Ljava/lang/Object;")?;
        Ok(Self {
            map: linker.builtin_instance(Builtin::Collections(EnumMap)),
            enum_class: linker.builtin_instance(Builtin::Enum),
            array,
            refs: linker
                .classes
                .reference_array()
                .expect("reference array storage"),
        })
    }

    fn initialize<R: Read + Seek>(
        self,
        owner: u32,
        key_type: u32,
        universe: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let constants = virtual_call(
            Builtin::Class,
            "getEnumConstants",
            "()[Ljava/lang/Object;",
            linker,
        )?;
        code.extend([
            W::LocalGet(key_type),
            W::Call(constants),
            W::LocalSet(universe),
        ]);
        nonnull(universe, linker, code);
        code.extend([
            W::LocalGet(owner),
            cast(self.map),
            W::LocalGet(key_type),
            set(self.map, KEY_CLASS),
            W::LocalGet(owner),
            cast(self.map),
            W::LocalGet(universe),
            set(self.map, UNIVERSE),
            W::LocalGet(owner),
            cast(self.map),
            W::LocalGet(universe),
            cast(self.refs),
            W::ArrayLen,
            W::ArrayNewDefault(self.array),
            set(self.map, VALUES),
        ]);
        Ok(())
    }

    fn clone_map<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Vec<ValType> {
        code.extend([
            W::LocalGet(0),
            W::Call(linker.object_clone()),
            W::LocalTee(1),
            cast(self.map),
        ]);
        code.extend(get(self.map, VALUES, 0));
        code.extend([
            W::Call(linker.array_helper(ArrayHelper::Clone)),
            set(self.map, VALUES),
        ]);
        for view in KEY_VIEW..KEY_VIEW + 3 {
            code.extend([
                W::LocalGet(1),
                cast(self.map),
                W::RefNull(NULL_REF),
                set(self.map, view),
            ]);
        }
        code.push(W::LocalGet(1));
        vec![PAYLOAD]
    }

    fn copy_init<R: Read + Seek>(
        self,
        generic: bool,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        nonnull(1, linker, code);
        if generic {
            code.extend([
                W::LocalGet(1),
                W::RefTestNonNull(HeapType::Concrete(self.map)),
                W::If(BlockType::Empty),
            ]);
        }
        for field in [KEY_CLASS, UNIVERSE, VALUES, SIZE] {
            code.extend([W::LocalGet(0), cast(self.map)]);
            code.extend(get(self.map, field, 1));
            if field == VALUES {
                code.push(W::Call(linker.array_helper(ArrayHelper::Clone)));
            }
            code.push(set(self.map, field));
        }
        if !generic {
            return Ok(Vec::new());
        }
        code.extend([
            W::Return,
            W::End,
            W::LocalGet(1),
            W::Call(virtual_method(self.map, Map, "isEmpty", "()Z", linker)?),
            W::If(BlockType::Empty),
        ]);
        code.push(W::Call(concat::word("Specified map is empty", linker)));
        throw_text(Builtin::IllegalArgumentException, 2, linker, code);
        code.extend([
            W::End,
            W::LocalGet(1),
            W::Call(virtual_method(self.map, Map, "keySet", SET_VIEW, linker)?),
            W::Call(virtual_method(self.map, Set, "iterator", ITERATOR, linker)?),
            W::Call(virtual_method(self.map, Iterator, "next", NEXT, linker)?),
            W::LocalSet(2),
        ]);
        self.check_enum(2, linker, code);
        code.extend([
            W::LocalGet(2),
            W::Call(virtual_call(
                Builtin::Enum,
                "getDeclaringClass",
                CLASS_RESULT,
                linker,
            )?),
            W::LocalSet(2),
        ]);
        self.initialize(0, 2, 3, linker, code)?;
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_method(self.map, EnumMap, "putAll", MAP, linker)?),
        ]);
        Ok(vec![PAYLOAD; 2])
    }

    fn array(self, map: u32, field: u32, code: &mut Vec<W<'static>>) {
        code.extend(get(self.map, field, map));
        code.push(cast(self.refs));
    }

    fn element(self, map: u32, field: u32, index: u32, code: &mut Vec<W<'static>>) {
        self.array(map, field, code);
        code.extend([W::LocalGet(index), W::ArrayGet(self.refs)]);
    }

    fn length(self, map: u32, code: &mut Vec<W<'static>>) {
        self.array(map, VALUES, code);
        code.push(W::ArrayLen);
    }

    fn check_enum<R: Read + Seek>(
        self,
        key: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        code.extend([
            W::LocalGet(key),
            W::RefTestNonNull(HeapType::Concrete(self.enum_class)),
            W::LocalGet(key),
            W::RefIsNull,
            W::I32Or,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::ClassCastException),
        ));
        code.push(W::End);
    }

    fn bridge_put<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        self.check_enum(1, linker, code);
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(virtual_method(self.map, EnumMap, "put", PUT, linker)?),
        ]);
        Ok(Vec::new())
    }

    fn valid_key(self, map: u32, key: u32, index: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(key),
            W::RefTestNonNull(HeapType::Concrete(self.enum_class)),
            W::If(BlockType::Result(ValType::I32)),
        ]);
        code.extend(get(self.enum_class, 1, key));
        code.push(W::LocalTee(index));
        self.length(map, code);
        code.extend([
            W::I32LtU,
            W::If(BlockType::Result(ValType::I32)),
            W::LocalGet(key),
        ]);
        self.element(map, UNIVERSE, index, code);
        code.extend([
            W::RefEq,
            W::Else,
            W::I32Const(0),
            W::End,
            W::Else,
            W::I32Const(0),
            W::End,
        ]);
    }

    fn lookup<R: Read + Seek>(
        self,
        op: Lookup,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let put = matches!(op, Lookup::Put);
        let index = if put { 3 } else { 2 };
        let old = index + 1;
        self.valid_key(0, 1, index, code);
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        match op {
            Lookup::Put => {
                nonnull(1, linker, code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::Object,
                        "getClass",
                        CLASS_RESULT,
                        linker,
                    )?),
                ]);
                code.extend(get(self.map, KEY_CLASS, 0));
                type_mismatch(old + 1, old, linker, code)?;
            }
            Lookup::Contains => code.extend([W::I32Const(0), W::Return]),
            _ => code.extend([W::RefNull(NULL_REF), W::Return]),
        }
        code.push(W::End);
        self.element(0, VALUES, index, code);
        if matches!(op, Lookup::Contains) {
            code.extend([W::RefIsNull, W::I32Eqz]);
            return Ok(vec![ValType::I32]);
        }
        code.push(W::LocalSet(old));
        if put {
            self.insert(0, index, old, 2, linker, code);
        } else if matches!(op, Lookup::Remove) {
            self.remove(0, index, old, code);
        }
        unmask(old, linker, code);
        let mut locals = vec![ValType::I32, PAYLOAD];
        if put {
            locals.push(PAYLOAD);
        }
        Ok(locals)
    }

    fn set_slot(
        self,
        map: u32,
        index: u32,
        value: impl IntoIterator<Item = W<'static>>,
        code: &mut Vec<W<'static>>,
    ) {
        self.array(map, VALUES, code);
        code.push(W::LocalGet(index));
        code.extend(value);
        code.push(W::ArraySet(self.refs));
    }

    fn insert<R: Read + Seek>(
        self,
        map: u32,
        index: u32,
        old: u32,
        value: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        code.extend([W::LocalGet(old), W::RefIsNull, W::If(BlockType::Empty)]);
        self.add_size(map, 1, code);
        code.push(W::End);
        self.array(map, VALUES, code);
        code.push(W::LocalGet(index));
        mask(value, linker, code);
        code.push(W::ArraySet(self.refs));
    }

    fn remove(self, map: u32, index: u32, old: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(old),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        self.set_slot(map, index, [W::RefNull(NULL_REF)], code);
        self.add_size(map, -1, code);
        code.push(W::End);
    }

    fn add_size(self, map: u32, amount: i32, code: &mut Vec<W<'static>>) {
        code.extend([W::LocalGet(map), cast(self.map)]);
        code.extend(get(self.map, SIZE, map));
        code.extend([W::I32Const(amount), W::I32Add, set(self.map, SIZE)]);
    }

    fn clear(self, map: u32, code: &mut Vec<W<'static>>) {
        self.array(map, VALUES, code);
        code.extend([W::I32Const(0), W::RefNull(NULL_REF)]);
        self.length(map, code);
        code.extend([
            W::ArrayFill(self.refs),
            W::LocalGet(map),
            cast(self.map),
            W::I32Const(0),
            set(self.map, SIZE),
        ]);
    }

    fn find_value<R: Read + Seek>(
        self,
        map: u32,
        query: u32,
        index: u32,
        remove: bool,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        mask(query, linker, code);
        code.push(W::LocalSet(query));
        code.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(index),
        ]);
        self.length(map, code);
        code.extend([W::I32GeU, W::BrIf(1), W::LocalGet(query)]);
        self.element(map, VALUES, index, code);
        code.extend([
            W::Call(objects_equal(self.map, linker)?),
            W::If(BlockType::Empty),
        ]);
        if remove {
            self.set_slot(map, index, [W::RefNull(NULL_REF)], code);
            self.add_size(map, -1, code);
        }
        code.extend([W::I32Const(1), W::Return, W::End]);
        advance(index, code);
        code.extend([W::Br(0), W::End, W::End, W::I32Const(0)]);
        Ok(vec![ValType::I32])
    }

    fn put_all<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let (index, slot, scratch) = (2, 3, 4);
        code.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(self.map)),
            W::If(BlockType::Empty),
        ]);
        code.extend(get(self.map, KEY_CLASS, 1));
        code.extend(get(self.map, KEY_CLASS, 0));
        code.extend([
            W::RefEq,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::Call(virtual_method(self.map, EnumMap, "isEmpty", "()Z", linker)?),
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
        code.extend(get(self.map, KEY_CLASS, 1));
        code.extend(get(self.map, KEY_CLASS, 0));
        type_mismatch(scratch, slot, linker, code)?;
        code.extend([
            W::End,
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(index),
        ]);
        self.length(0, code);
        code.extend([W::I32GeU, W::BrIf(1)]);
        self.element(1, VALUES, index, code);
        code.extend([
            W::LocalTee(slot),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        self.element(0, VALUES, index, code);
        code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
        self.add_size(0, 1, code);
        code.push(W::End);
        self.set_slot(0, index, [W::LocalGet(slot)], code);
        code.push(W::End);
        advance(index, code);
        code.extend([W::Br(0), W::End, W::End, W::Return, W::End]);
        code.extend([
            W::LocalGet(1),
            W::Call(virtual_method(self.map, Map, "entrySet", SET_VIEW, linker)?),
            W::Call(virtual_method(self.map, Set, "iterator", ITERATOR, linker)?),
            W::LocalSet(scratch),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(scratch),
            W::Call(virtual_method(
                self.map, Iterator, "hasNext", HAS_NEXT, linker,
            )?),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(0),
            W::LocalGet(scratch),
            W::Call(virtual_method(self.map, Iterator, "next", NEXT, linker)?),
            W::LocalTee(slot),
            W::Call(virtual_method(self.map, MapEntry, "getKey", NEXT, linker)?),
            W::LocalGet(slot),
            W::Call(virtual_method(
                self.map, MapEntry, "getValue", NEXT, linker,
            )?),
            W::Call(virtual_method(self.map, Map, "put", BRIDGE_PUT, linker)?),
            W::Drop,
            W::Br(0),
            W::End,
            W::End,
        ]);
        Ok(vec![ValType::I32, PAYLOAD, PAYLOAD])
    }
}

fn advance(local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(local),
    ]);
}

fn mask<R: Read + Seek>(value: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(value),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(linker.enum_map_null()),
        W::Else,
        W::LocalGet(value),
        W::End,
    ]);
}

fn unmask<R: Read + Seek>(value: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::RefNull(NULL_REF),
        W::LocalGet(value),
        W::LocalGet(value),
        W::Call(linker.enum_map_null()),
        W::RefEq,
        W::TypedSelect(PAYLOAD),
    ]);
}

fn type_mismatch<R: Read + Seek>(
    expected: u32,
    message: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = virtual_call(Builtin::Class, "toString", STRING_RESULT, linker)?;
    code.extend([
        W::LocalSet(expected),
        W::Call(string),
        W::Call(concat::word(" != ", linker)),
        W::LocalGet(expected),
        W::Call(string),
        W::Call(linker.concatenate_strings(3)),
    ]);
    throw_text(Builtin::ClassCastException, message, linker, code);
    Ok(())
}

fn throw_text<R: Read + Seek>(
    exception: Builtin,
    message: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalSet(message));
    code.extend(exceptions::new_throwable(
        linker.exception(exception),
        W::RefNull(NULL_REF),
        W::LocalGet(message),
        true,
    ));
    code.push(W::Throw(TAG));
}
