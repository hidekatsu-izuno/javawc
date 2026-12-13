//! Weak keys share ReferenceQueue processing with WeakReference.

mod spliterator;
mod view;

use super::super::empty::TYPED_ARRAY;
use super::*;
use crate::wasm::bytecode::{
    Signature, Value,
    boxing::Primitive,
    classes::OBJECT,
    concat,
    documents::{nonnull, virtual_call},
    exceptions::TAG,
    references,
};
use table::Shape;

const QUEUE: u32 = 8;
const ENTRY_BASE: u32 = references::REFERENCE_FIELDS.len() as u32;
pub(super) const HASH: u32 = ENTRY_BASE;
pub(super) const VALUE: u32 = ENTRY_BASE + 1;
pub(super) const NEXT_ENTRY: u32 = ENTRY_BASE + 2;
const NULL_KEY: u32 = ENTRY_BASE + 3;

pub(in crate::wasm::bytecode::collections) const FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::F32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
];
pub(in crate::wasm::bytecode::collections) const ENTRY_FIELDS: &[ValType] =
    &[ValType::I32, PAYLOAD, PAYLOAD, ValType::I32];
pub(in crate::wasm::bytecode::collections) use spliterator::FIELDS as SPLITERATOR_FIELDS;
pub(in crate::wasm::bytecode::collections) use view::ITERATOR_FIELDS;

const POLL: &str = "()Ljava/lang/ref/Reference;";
const REFERENCE_INIT: &str = "(Ljava/lang/Object;Ljava/lang/ref/ReferenceQueue;)V";
const ARRAY: &str = "()[Ljava/lang/Object;";
const SPLIT: &str = "()Ljava/util/Spliterator;";
const ADVANCE: &str = "(Ljava/util/function/Consumer;)Z";
const EACH: &str = "(Ljava/util/function/Consumer;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(Init),
    Factory,
    Size(bool),
    Apply(Key),
    PutAll,
    ContainsValue,
    Clear,
    Traverse(bool),
    View(Projection),
    ViewDelegate(&'static str, &'static str),
    Iterate(Projection),
    Spliterator(spliterator::Method),
    ViewMember(Projection, bool),
    ToArray(Projection, bool),
    HasNext,
    Next,
    Remove,
    GetKey,
    GetValue,
    SetValue,
    EntryEquals,
    EntryHash,
    EntryText,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Init {
    Default,
    Capacity,
    Factor,
    Copy,
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (WeakHashMap, "<init>", "()V") => Self::Init(Init::Default),
        (WeakHashMap, "<init>", "(I)V") => Self::Init(Init::Capacity),
        (WeakHashMap, "<init>", "(IF)V") => Self::Init(Init::Factor),
        (WeakHashMap, "<init>", MAP) => Self::Init(Init::Copy),
        (WeakHashMap, "newWeakHashMap", "(I)Ljava/util/WeakHashMap;") => Self::Factory,
        (WeakHashMap, "size", "()I") => Self::Size(false),
        (WeakHashMap, "isEmpty", "()Z") => Self::Size(true),
        (WeakHashMap, "get", GET) => Self::Apply(Key::Get),
        (WeakHashMap, "containsKey", HAS) => Self::Apply(Key::Contains),
        (WeakHashMap, "containsValue", HAS) => Self::ContainsValue,
        (WeakHashMap, "put", PAIR) => Self::Apply(Key::Put),
        (WeakHashMap, "putAll", MAP) => Self::PutAll,
        (WeakHashMap, "remove", GET) => Self::Apply(Key::Remove),
        (WeakHashMap, "clear", "()V") => Self::Clear,
        (WeakHashMap, "forEach", FOR_EACH) => Self::Traverse(false),
        (WeakHashMap, "replaceAll", REPLACE_ALL) => Self::Traverse(true),
        (WeakHashMap, "keySet", SET_VIEW) => Self::View(Projection::Key),
        (WeakHashMap, "values", COLLECTION_VIEW) => Self::View(Projection::Value),
        (WeakHashMap, "entrySet", SET_VIEW) => Self::View(Projection::Entry),
        (WeakKeys | WeakValues | WeakEntries, "size", "()I") => Self::ViewDelegate("size", "()I"),
        (WeakKeys | WeakValues | WeakEntries, "isEmpty", "()Z") => Self::ViewDelegate("isEmpty", "()Z"),
        (WeakKeys | WeakValues | WeakEntries, "clear", "()V") => Self::ViewDelegate("clear", "()V"),
        (WeakKeys | WeakValues | WeakEntries, "iterator", ITERATOR) => Self::Iterate(projection(class)),
        (WeakKeys | WeakValues | WeakEntries, "spliterator", SPLIT) => Self::Spliterator(spliterator::Method::Create(projection(class))),
        (WeakSpliterator, "estimateSize", "()J") => Self::Spliterator(spliterator::Method::Estimate),
        (WeakKeySpliterator | WeakValueSpliterator | WeakEntrySpliterator, "characteristics", "()I") => Self::Spliterator(spliterator::Method::Characteristics(projection(class))),
        (WeakKeySpliterator | WeakValueSpliterator | WeakEntrySpliterator, "tryAdvance", ADVANCE) => Self::Spliterator(spliterator::Method::Walk(projection(class), false)),
        (WeakKeySpliterator | WeakValueSpliterator | WeakEntrySpliterator, "forEachRemaining", EACH) => Self::Spliterator(spliterator::Method::Walk(projection(class), true)),
        (WeakKeySpliterator | WeakValueSpliterator | WeakEntrySpliterator, "trySplit", SPLIT) => Self::Spliterator(spliterator::Method::Split(true)),
        (WeakKeySpliterator, "trySplit", "()Ljava/util/WeakHashMap$KeySpliterator;") => Self::Spliterator(spliterator::Method::Split(false)),
        (WeakValueSpliterator, "trySplit", "()Ljava/util/WeakHashMap$ValueSpliterator;") => Self::Spliterator(spliterator::Method::Split(false)),
        (WeakEntrySpliterator, "trySplit", "()Ljava/util/WeakHashMap$EntrySpliterator;") => Self::Spliterator(spliterator::Method::Split(false)),
        (WeakKeys | WeakValues | WeakEntries, "contains" | "remove", HAS) => Self::ViewMember(projection(class), name == "remove"),
        (WeakKeys | WeakValues | WeakEntries, "toArray", ARRAY | TYPED_ARRAY) => Self::ToArray(projection(class), descriptor == TYPED_ARRAY),
        (WeakIterator, "hasNext", HAS_NEXT) => Self::HasNext,
        (WeakIterator, "next", NEXT) => Self::Next,
        (WeakIterator, "remove", "()V") => Self::Remove,
        (WeakEntry, "getKey", NEXT) => Self::GetKey,
        (WeakEntry, "getValue", NEXT) => Self::GetValue,
        (WeakEntry, "setValue", GET) => Self::SetValue,
        (WeakEntry, "equals", HAS) => Self::EntryEquals,
        (WeakEntry, "hashCode", "()I") => Self::EntryHash,
        (WeakEntry, "toString", "()Ljava/lang/String;") => Self::EntryText,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub(super) fn signatures(
        class: Class,
    ) -> impl std::iter::Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Factory => PUBLIC | STATIC,
            Self::Spliterator(spliterator::Method::Split(true)) => {
                PUBLIC | crate::java::classfile::BRIDGE | crate::java::classfile::SYNTHETIC
            }
            Self::Spliterator(spliterator::Method::Estimate) => PUBLIC | FINAL,
            _ => PUBLIC,
        }
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::Factory) { 19 } else { 8 }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Init(init) => initialize(class, init, linker, &mut code)?,
            Self::Factory => factory(class, linker, &mut code)?,
            Self::Size(empty) => {
                if empty {
                    code.extend([
                        W::LocalGet(0),
                        W::Call(virtual_method(class, Map, "size", "()I", linker)?),
                        W::I32Eqz,
                    ]);
                } else {
                    read(class, SIZE, 0, &mut code);
                    code.push(W::If(BlockType::Empty));
                    expunge(0, linker, &mut code);
                    code.push(W::End);
                    read(class, SIZE, 0, &mut code);
                }
                Vec::new()
            }
            Self::Apply(key) => apply(class, key, Storage::Weak, linker, &mut code)?,
            Self::PutAll => {
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_method(class, Map, "size", "()I", linker)?),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                let put = virtual_method(class, Map, "put", PAIR, linker)?;
                put_mappings(class, put, linker, &mut code)?
            }
            Self::Clear => {
                expunge(0, linker, &mut code);
                clear(class, Shape::Weak, linker, &mut code)?;
                Vec::new()
            }
            Self::ContainsValue => {
                view::create_iterator(0, Projection::Value, linker, &mut code)?;
                code.push(W::LocalSet(2));
                view::search_value(class, 2, false, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::View(project) => view::create(class, project, linker, &mut code),
            Self::Traverse(replace) => view::traverse(class, replace, linker, &mut code)?,
            Self::ViewDelegate(name, descriptor) => {
                read(class, view::OWNER, 0, &mut code);
                code.push(W::Call(virtual_method(
                    class, Map, name, descriptor, linker,
                )?));
                Vec::new()
            }
            Self::Iterate(project) => {
                read(class, view::OWNER, 0, &mut code);
                code.push(W::LocalSet(1));
                view::create_iterator(1, project, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::Spliterator(method) => method.emit(class, linker, &mut code)?,
            Self::ViewMember(project, remove) => {
                view::member(class, project, remove, linker, &mut code)?
            }
            Self::ToArray(project, typed) => {
                view::to_array(class, project, typed, linker, &mut code)?
            }
            Self::HasNext => view::has_next(class, linker, &mut code)?,
            Self::Next => view::next(class, linker, &mut code)?,
            Self::Remove => view::remove(class, linker, &mut code)?,
            Self::GetKey => {
                references::referent(class, 0, linker, &mut code);
                Vec::new()
            }
            Self::GetValue => {
                read(class, VALUE, 0, &mut code);
                Vec::new()
            }
            Self::SetValue => {
                exchange_value(class, VALUE, 0, 1, &mut code);
                Vec::new()
            }
            Self::EntryEquals => view::entry_equals(class, linker, &mut code)?,
            Self::EntryHash => view::entry_hash(class, linker, &mut code)?,
            Self::EntryText => view::entry_text(class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn projection(class: Class) -> Projection {
    match class {
        WeakKeys | WeakKeySpliterator => Projection::Key,
        WeakValues | WeakValueSpliterator => Projection::Value,
        _ => Projection::Entry,
    }
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Operation {
    Hash,
    Lookup,
    Insert,
    Resize,
    Unlink(bool),
    Expunge,
}

impl Operation {
    pub(super) fn emit<R: Read + Seek>(self, linker: &mut Linker<R>) -> Result<(Signature, Body)> {
        let map = linker
            .classes
            .load_builtin(Builtin::Collections(WeakHashMap));
        let entry = linker.classes.load_builtin(Builtin::Collections(WeakEntry));
        let object = Value::Ref(OBJECT);
        let map_ref = Value::Ref(map);
        let entry_ref = Value::Ref(entry);
        let mut code = Vec::new();
        let (params, result, locals) = match self {
            Self::Hash => (vec![object], Some(Value::Int), hash(linker, &mut code)?),
            Self::Lookup => {
                expunge(0, linker, &mut code);
                (
                    vec![map_ref, object, Value::Int],
                    Some(entry_ref),
                    table::lookup(map, entry, Shape::Weak, linker, &mut code)?,
                )
            }
            Self::Insert => (
                vec![map_ref, object, object, Value::Int],
                None,
                insert(map, entry, linker, &mut code)?,
            ),
            Self::Resize => (
                vec![map_ref],
                None,
                table::resize(map, entry, Shape::Weak, linker, &mut code)?,
            ),
            Self::Unlink(stale) => (
                vec![map_ref, entry_ref],
                None,
                table::unlink(map, entry, Shape::Weak, stale, linker, &mut code)?,
            ),
            Self::Expunge => (vec![map_ref], None, expunge_loop(map, linker, &mut code)?),
        };
        code.push(W::End);
        Ok((Signature { params, result }, Body::new(locals, code)))
    }
}

fn helper(operation: Operation) -> Helper {
    Helper::Weak(operation)
}

pub(super) fn nodes<R: Read + Seek>(linker: &mut Linker<R>) -> Result<u32> {
    linker.classes.load("[Ljava/util/WeakHashMap$Entry;")
}

fn hash<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    table::raw_hash(0, linker, code)?;
    code.push(W::LocalSet(1));
    for (first, second) in [(20, 12), (7, 4)] {
        code.extend([
            W::LocalGet(1),
            W::LocalGet(1),
            W::I32Const(first),
            W::I32ShrU,
            W::I32Xor,
            W::LocalGet(1),
            W::I32Const(second),
            W::I32ShrU,
            W::I32Xor,
            W::LocalSet(1),
        ]);
    }
    code.push(W::LocalGet(1));
    Ok(vec![ValType::I32])
}

pub(super) fn matches_key<R: Read + Seek>(
    entry: u32,
    cursor: u32,
    key: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(key),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    read(entry, NULL_KEY, cursor, code);
    code.push(W::Else);
    read(entry, NULL_KEY, cursor, code);
    code.extend([
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
    ]);
    // A collected key is distinct from the null key and from an equal live key.
    references::referent(entry, cursor, linker, code);
    code.extend([
        W::LocalTee(cursor + 1),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(key),
        W::LocalGet(cursor + 1),
        W::Call(objects_equal(entry, linker)?),
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}

fn new_queue<R: Read + Seek>(
    class: u32,
    map: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let reference = references::Class::Queue;
    let queue = linker.builtin_instance(Builtin::Reference(reference));
    let constructor = linker
        .construct(
            class,
            &MethodRef {
                class: reference.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            queue,
            queue,
        )?
        .expect("ReferenceQueue constructor");
    code.extend([
        W::StructNewDefault(queue),
        W::LocalTee(local),
        W::Call(constructor),
    ]);
    receiver(class, map, code);
    code.extend([W::LocalGet(local), set(class, QUEUE)]);
    Ok(())
}

fn initialize<R: Read + Seek>(
    class: u32,
    init: Init,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let capacity = match init {
        Init::Default => 1,
        Init::Capacity | Init::Copy => 2,
        Init::Factor => 3,
    };
    let temporary = capacity + 1;
    let factor = if init == Init::Factor {
        W::LocalGet(2)
    } else {
        W::F32Const(DEFAULT_LOAD.into())
    };
    if matches!(init, Init::Capacity | Init::Factor) {
        code.extend([
            W::LocalGet(1),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        invalid_number(
            "Illegal Initial Capacity: ",
            Primitive::Int,
            1,
            temporary,
            linker,
            code,
        )?;
        code.push(W::End);
    }
    if init == Init::Factor {
        code.extend([
            W::LocalGet(2),
            W::F32Const(0.0.into()),
            W::F32Gt,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        invalid_number(
            "Illegal Load factor: ",
            Primitive::Float,
            2,
            temporary,
            linker,
            code,
        )?;
        code.push(W::End);
    }
    match init {
        Init::Default => code.push(W::I32Const(16)),
        Init::Capacity | Init::Factor => table::capacity(1, code),
        Init::Copy => {
            nonnull(1, linker, code);
            code.extend([
                W::LocalGet(1),
                W::Call(virtual_method(class, Map, "size", "()I", linker)?),
                W::F64ConvertI32U,
                W::F64Const(f64::from(DEFAULT_LOAD).into()),
                W::F64Div,
                W::F64Const(1.0.into()),
                W::F64Add,
                W::F64Const(16.0.into()),
                W::F64Max,
                W::I32TruncSatF64S,
                W::LocalSet(capacity),
            ]);
            table::capacity(capacity, code);
        }
    }
    code.push(W::LocalSet(capacity));
    allocate_table(class, 0, capacity, factor, linker, code)?;
    new_queue(class, 0, temporary, linker, code)?;
    if init == Init::Copy {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_method(class, Map, "putAll", MAP, linker)?),
        ]);
    }
    Ok(vec![ValType::I32, PAYLOAD])
}

fn allocate_table<R: Read + Seek>(
    class: u32,
    owner: u32,
    capacity: u32,
    factor: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = nodes(linker)?;
    receiver(class, owner, code);
    code.extend([
        W::LocalGet(capacity),
        W::ArrayNewDefault(array),
        set(class, TABLE),
    ]);
    receiver(class, owner, code);
    code.extend([factor.clone(), set(class, LOAD_FACTOR)]);
    receiver(class, owner, code);
    code.extend([
        W::LocalGet(capacity),
        W::F32ConvertI32U,
        factor,
        W::F32Mul,
        W::I32TruncSatF32S,
        set(class, THRESHOLD),
    ]);
    Ok(())
}

fn factory<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let map = linker.builtin_instance(Builtin::Collections(WeakHashMap));
    code.extend([
        W::LocalGet(0),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    invalid_number(
        "Negative number of mappings: ",
        Primitive::Int,
        0,
        1,
        linker,
        code,
    )?;
    code.extend([
        W::End,
        W::LocalGet(0),
        W::F64ConvertI32U,
        W::F64Const(f64::from(DEFAULT_LOAD).into()),
        W::F64Div,
        W::F64Ceil,
        W::I32TruncSatF64S,
        W::LocalSet(0),
    ]);
    table::capacity(0, code);
    code.extend([W::LocalSet(0), W::StructNewDefault(map), W::LocalSet(1)]);
    allocate_table(class, 1, 0, W::F32Const(DEFAULT_LOAD.into()), linker, code)?;
    new_queue(class, 1, 2, linker, code)?;
    code.push(W::LocalGet(1));
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn invalid_number<R: Read + Seek>(
    prefix: &str,
    number: Primitive,
    local: u32,
    message: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.push(W::Call(concat::word(prefix, linker)));
    concat::argument_chars(
        concat::Argument::Primitive(number),
        local,
        string,
        chars,
        linker,
        code,
    )?;
    code.extend([
        cast(chars),
        W::StructNew(string),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(message),
    ]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IllegalArgumentException),
        W::RefNull(NULL_REF),
        W::LocalGet(message),
        false,
    ));
    code.push(W::Throw(TAG));
    Ok(())
}

fn insert<R: Read + Seek>(
    map: u32,
    entry_type: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ENTRY: u32 = 4;
    const TABLE_LOCAL: u32 = 5;
    const BUCKET: u32 = 6;
    linker.builtin_instance(Builtin::Collections(WeakEntry));
    let reference = references::Class::Weak;
    let parent = linker.classes.load_builtin(Builtin::Reference(reference));
    let constructor = linker
        .construct(
            entry_type,
            &MethodRef {
                class: reference.name().into(),
                name: "<init>".into(),
                descriptor: REFERENCE_INIT.into(),
            },
            parent,
            entry_type,
        )?
        .expect("WeakReference constructor");
    code.extend([
        W::StructNewDefault(entry_type),
        W::LocalTee(ENTRY),
        W::LocalGet(1),
    ]);
    read(map, QUEUE, 0, code);
    code.push(W::Call(constructor));
    for (field, value) in [(HASH, 3), (VALUE, 2)] {
        receiver(entry_type, ENTRY, code);
        code.extend([W::LocalGet(value), set(entry_type, field)]);
    }
    receiver(entry_type, ENTRY, code);
    code.extend([W::LocalGet(1), W::RefIsNull, set(entry_type, NULL_KEY)]);
    let array = nodes(linker)?;
    read(map, TABLE, 0, code);
    code.push(W::LocalSet(TABLE_LOCAL));
    table::bucket(table::Shape::Weak, TABLE_LOCAL, array, 3, code);
    code.push(W::LocalSet(BUCKET));
    receiver(entry_type, ENTRY, code);
    receiver(array, TABLE_LOCAL, code);
    code.extend([
        W::LocalGet(BUCKET),
        W::ArrayGet(array),
        set(entry_type, NEXT_ENTRY),
    ]);
    receiver(array, TABLE_LOCAL, code);
    code.extend([W::LocalGet(BUCKET), W::LocalGet(ENTRY), W::ArraySet(array)]);
    increment(map, SIZE, 0, code);
    increment(map, MOD_COUNT, 0, code);
    read(map, SIZE, 0, code);
    read(map, THRESHOLD, 0, code);
    code.extend([W::I32GeS, W::If(BlockType::Empty)]);
    expunge(0, linker, code);
    read(map, SIZE, 0, code);
    read(map, THRESHOLD, 0, code);
    code.extend([
        W::I32GeS,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(linker.map_helper(helper(Operation::Resize))),
        W::End,
        W::End,
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

fn expunge<R: Read + Seek>(map: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(map),
        W::Call(linker.map_helper(helper(Operation::Expunge))),
    ]);
}

fn expunge_loop<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // A transferred map can be queried without running its constructor
    // in this image. Its private queue is always a plain ReferenceQueue.
    let queue = Builtin::Reference(references::Class::Queue);
    linker.builtin_instance(queue);
    let poll = virtual_call(queue, "poll", POLL, linker)?;
    let unlink = linker.map_helper(helper(Operation::Unlink(true)));
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    read(class, QUEUE, 0, code);
    code.extend([
        W::Call(poll),
        W::LocalTee(1),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(unlink),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}
