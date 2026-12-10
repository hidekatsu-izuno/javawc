//! Double-ended lists backed by linked WasmGC nodes.

mod iterator;
mod reverse;
mod sequential;
mod spliterator;

pub(in crate::wasm::bytecode::collections) use reverse::FIELDS as REVERSED_FIELDS;
pub(in crate::wasm::bytecode::collections) use spliterator::FIELDS as SPLITERATOR_FIELDS;

use super::*;
use crate::wasm::bytecode::arrays::Helper as ArrayHelper;

pub(in crate::wasm::bytecode) const SIZE: u32 = 1;
pub(in crate::wasm::bytecode) const FIRST: u32 = 2;
const LAST: u32 = 3;
pub(in crate::wasm::bytecode) const ITEM: u32 = 0;
pub(in crate::wasm::bytecode) const NEXT: u32 = 1;
const PREVIOUS: u32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    Sequential(sequential::Method),
    EmptyConstructor,
    CollectionConstructor,
    Size,
    End {
        last: bool,
        remove: bool,
        strict: bool,
    },
    EndAdd {
        first: bool,
        returns: bool,
    },
    Alias(&'static str, &'static str, bool),
    Contains,
    Index {
        last: bool,
        remove: bool,
    },
    At(Indexed),
    AddAll(bool),
    Clear,
    ToArray(bool),
    Clone,
    Iterator,
    Descending,
    Traverse(iterator::Traversal),
    Descend(&'static str, &'static str),
    Reverse(reverse::Method),
    Spliterator(spliterator::Method),
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Indexed {
    Get,
    Set,
    Add,
    Remove,
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Deque, "getFirst" | "getLast" | "removeFirst" | "removeLast", ELEMENT) => Self::Abstract,
        (Deque, "peek" | "poll" | "element" | "remove", ELEMENT) => Self::Abstract,
        (Deque, "peekFirst" | "peekLast" | "pollFirst" | "pollLast" | "pop", ELEMENT) => Self::Abstract,
        (Deque, "offer" | "offerFirst" | "offerLast" | "add" | "removeFirstOccurrence" | "removeLastOccurrence", ADD) => Self::Abstract,
        (Deque, "push" | "addFirst" | "addLast", ELEMENT_VOID) => Self::Abstract,
        (Deque, "descendingIterator", ITERATOR) => Self::Abstract,
        (AbstractSequentialList, "<init>", "()V") => Self::Sequential(sequential::Method::Constructor),
        (AbstractSequentialList, "listIterator", LIST_ITERATOR_AT) => Self::Abstract,
        (AbstractSequentialList, "iterator", ITERATOR) => Self::Sequential(sequential::Method::Iterator),
        (AbstractSequentialList, "get", GET) => Self::Sequential(sequential::Method::At(Indexed::Get)),
        (AbstractSequentialList, "set", SET) => Self::Sequential(sequential::Method::At(Indexed::Set)),
        (AbstractSequentialList, "remove", GET) => Self::Sequential(sequential::Method::At(Indexed::Remove)),
        (AbstractSequentialList, "add", ADD_AT) => Self::Sequential(sequential::Method::At(Indexed::Add)),
        (AbstractSequentialList, "addAll", ADD_ALL_AT) => Self::Sequential(sequential::Method::Bulk),
        (LinkedList, "<init>", "()V") => Self::EmptyConstructor,
        (LinkedList, "<init>", CONSTRUCTOR_COLLECTION) => Self::CollectionConstructor,
        (LinkedList, "size", "()I") => Self::Size,
        (LinkedList, "getFirst" | "getLast", ELEMENT) => Self::End { last: name == "getLast", remove: false, strict: true },
        (LinkedList, "removeFirst" | "removeLast", ELEMENT) => Self::End { last: name == "removeLast", remove: true, strict: true },
        (LinkedList, "peek" | "peekFirst" | "peekLast", ELEMENT) => Self::End { last: name == "peekLast", remove: false, strict: false },
        (LinkedList, "poll" | "pollFirst" | "pollLast", ELEMENT) => Self::End { last: name == "pollLast", remove: true, strict: false },
        (LinkedList, "addFirst" | "addLast", ELEMENT_VOID) => Self::EndAdd { first: name == "addFirst", returns: false },
        (LinkedList, "add", ADD) => Self::EndAdd { first: false, returns: true },
        (LinkedList, "element", ELEMENT) => Self::Alias("getFirst", ELEMENT, false),
        (LinkedList, "remove" | "pop", ELEMENT) => Self::Alias("removeFirst", ELEMENT, false),
        (LinkedList, "push", ELEMENT_VOID) => Self::Alias("addFirst", ELEMENT_VOID, false),
        (LinkedList, "offer", ADD) => Self::Alias("add", ADD, false),
        (LinkedList, "offerFirst" | "offerLast", ADD) => Self::Alias(if name == "offerFirst" { "addFirst" } else { "addLast" }, ELEMENT_VOID, true),
        (LinkedList, "contains", ADD) => Self::Contains,
        (LinkedList, "indexOf" | "lastIndexOf", QUERY) => Self::Index { last: name == "lastIndexOf", remove: false },
        (LinkedList, "remove" | "removeLastOccurrence", ADD) => Self::Index { last: name == "removeLastOccurrence", remove: true },
        (LinkedList, "removeFirstOccurrence", ADD) => Self::Alias("remove", ADD, false),
        (LinkedList, "get", GET) => Self::At(Indexed::Get),
        (LinkedList, "set", SET) => Self::At(Indexed::Set),
        (LinkedList, "add", ADD_AT) => Self::At(Indexed::Add),
        (LinkedList, "remove", GET) => Self::At(Indexed::Remove),
        (LinkedList, "addAll", ADD_ALL) => Self::AddAll(false),
        (LinkedList, "addAll", ADD_ALL_AT) => Self::AddAll(true),
        (LinkedList, "clear", "()V") => Self::Clear,
        (LinkedList, "clone", ELEMENT) => Self::Clone,
        (LinkedList, "toArray", TO_ARRAY) => Self::ToArray(false),
        (LinkedList, "toArray", TYPED_ARRAY) => Self::ToArray(true),
        (LinkedList, "listIterator", LIST_ITERATOR_AT) => Self::Iterator,
        (LinkedList, "descendingIterator", ITERATOR) => Self::Descending,
        (LinkedListIterator, "hasNext" | "hasPrevious", "()Z") => Self::Traverse(iterator::Traversal::Has(name == "hasPrevious")),
        (LinkedListIterator, "nextIndex" | "previousIndex", "()I") => Self::Traverse(iterator::Traversal::Index(name == "previousIndex")),
        (LinkedListIterator, "next" | "previous", ELEMENT) => Self::Traverse(iterator::Traversal::Read(name == "previous")),
        (LinkedListIterator, "remove", "()V") => Self::Traverse(iterator::Traversal::Remove),
        (LinkedListIterator, "set", ELEMENT_VOID) => Self::Traverse(iterator::Traversal::Set),
        (LinkedListIterator, "add", ELEMENT_VOID) => Self::Traverse(iterator::Traversal::Add),
        (LinkedListIterator, "forEachRemaining", EACH) => Self::Traverse(iterator::Traversal::ForEach),
        (LinkedListDescendingIterator, "hasNext", "()Z") => Self::Descend("hasPrevious", "()Z"),
        (LinkedListDescendingIterator, "next", ELEMENT) => Self::Descend("previous", ELEMENT),
        (LinkedListDescendingIterator, "remove", "()V") => Self::Descend("remove", "()V"),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| reverse::Method::operation(class, name, descriptor).map(Self::Reverse))
            .or_else(|| {
                spliterator::Method::operation(class, name, descriptor).map(Self::Spliterator)
            })
    }

    pub(super) fn signatures(
        class: Class,
    ) -> impl std::iter::Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(reverse::Method::operation_signatures(class))
            .chain(spliterator::Method::operation_signatures(class))
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Sequential(sequential::Method::Constructor) => PROTECTED,
            Self::Reverse(method) => method.access(),
            _ => PUBLIC,
        }
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::Reverse(_)) {
            21
        } else {
            8
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let layout = Layout::new(linker);
        let locals = match self {
            Self::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::Sequential(method) => return method.emit(linker, code),
            Self::EmptyConstructor => Vec::new(),
            Self::CollectionConstructor => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(call(linker, LinkedList, "addAll", ADD_ALL)?),
                    W::Drop,
                ]);
                Vec::new()
            }
            Self::Size => {
                code.extend(get(layout.list, SIZE, 0));
                Vec::new()
            }
            Self::End {
                last,
                remove,
                strict,
            } => end(layout, last, remove, strict, linker, &mut code),
            Self::EndAdd { first, returns } => {
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                if first {
                    code.extend(get(layout.list, FIRST, 0));
                } else {
                    code.push(W::RefNull(NULL_REF));
                }
                code.push(W::Call(helper(Operation::Link, linker)));
                if returns {
                    code.push(W::I32Const(1));
                }
                Vec::new()
            }
            Self::Alias(name, descriptor, append_true) => {
                code.push(W::LocalGet(0));
                if !descriptor.starts_with("()") {
                    code.push(W::LocalGet(1));
                }
                code.push(W::Call(call(linker, LinkedList, name, descriptor)?));
                if append_true {
                    code.push(W::I32Const(1));
                }
                Vec::new()
            }
            Self::Contains => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(call(linker, LinkedList, "indexOf", QUERY)?),
                    W::I32Const(0),
                    W::I32GeS,
                ]);
                Vec::new()
            }
            Self::Index { last, remove } => index_of(layout, last, remove, linker, &mut code)?,
            Self::At(operation) => at(layout, operation, linker, &mut code),
            Self::AddAll(false) => {
                code.push(W::LocalGet(0));
                code.extend(get(layout.list, SIZE, 0));
                code.extend([
                    W::LocalGet(1),
                    W::Call(call(linker, LinkedList, "addAll", ADD_ALL_AT)?),
                ]);
                Vec::new()
            }
            Self::AddAll(true) => add_all(layout, linker, &mut code)?,
            Self::Clear => clear(layout, &mut code),
            Self::Clone => clone(layout, linker, &mut code)?,
            Self::ToArray(typed) => to_array(layout, typed, linker, &mut code)?,
            Self::Iterator => {
                check(layout, 1, true, linker, &mut code);
                iterator::create(layout, W::LocalGet(1), linker, &mut code);
                Vec::new()
            }
            Self::Descending => {
                let class =
                    linker.builtin_instance(Builtin::Collections(LinkedListDescendingIterator));
                code.extend(get(layout.list, SIZE, 0));
                code.push(W::LocalSet(1));
                iterator::create(layout, W::LocalGet(1), linker, &mut code);
                code.push(W::StructNew(class));
                vec![ValType::I32]
            }
            Self::Traverse(operation) => operation.emit(layout, class, linker, &mut code)?,
            Self::Descend(name, descriptor) => {
                code.extend(get(class, 0, 0));
                code.push(W::Call(call(linker, ListIterator, name, descriptor)?));
                Vec::new()
            }
            Self::Reverse(method) => return method.emit(class, linker, code),
            Self::Spliterator(method) => method.emit(layout, class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

#[derive(Clone, Copy, Eq, PartialEq, Hash)]
pub(in crate::wasm::bytecode) enum Operation {
    Bounds(bool),
    Node,
    Link,
    Unlink,
}

impl Operation {
    pub(super) fn emit<R: Read + Seek>(self, linker: &mut Linker<R>) -> Result<(Signature, Body)> {
        let layout = Layout::new(linker);
        let list = Value::Ref(layout.list);
        let node = Value::Ref(layout.node);
        let object = Value::Ref(0);
        let mut code = Vec::new();
        let (params, result, locals) = match self {
            Self::Bounds(insert) => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    if insert { W::I32GtU } else { W::I32GeU },
                    W::If(BlockType::Empty),
                ]);
                code.push(W::Call(concat::word("Index: ", linker)));
                decimal(0, linker, &mut code)?;
                code.push(W::Call(concat::word(", Size: ", linker)));
                decimal(1, linker, &mut code)?;
                code.push(W::Call(linker.concatenate_strings(4)));
                throw_message(Builtin::IndexOutOfBoundsException, 2, linker, &mut code);
                code.push(W::End);
                (vec![Value::Int, Value::Int], None, vec![PAYLOAD])
            }
            Self::Node => (
                vec![list, Value::Int],
                Some(node),
                node_at(layout, &mut code),
            ),
            Self::Link => (
                vec![list, object, node],
                None,
                link_before(layout, linker, &mut code),
            ),
            Self::Unlink => (vec![list, node], Some(object), unlink(layout, &mut code)),
        };
        code.push(W::End);
        Ok((Signature { params, result }, Body::new(locals, code)))
    }
}

#[derive(Clone, Copy)]
struct Layout {
    list: u32,
    node: u32,
}

impl Layout {
    fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Self {
        Self {
            list: linker
                .classes
                .load_builtin(Builtin::Collections(LinkedList)),
            node: linker
                .classes
                .load_builtin(Builtin::Collections(LinkedListNode)),
        }
    }
}

fn helper<R: Read + Seek>(operation: Operation, linker: &mut Linker<R>) -> u32 {
    linker.list_helper(Helper::Linked(operation))
}

fn check<R: Read + Seek>(
    layout: Layout,
    index: u32,
    insert: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalGet(index));
    code.extend(get(layout.list, SIZE, 0));
    code.push(W::Call(helper(Operation::Bounds(insert), linker)));
}

fn successor<R: Read + Seek>(
    layout: Layout,
    index: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(index.clone());
    code.extend(get(layout.list, SIZE, 0));
    code.extend([
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(0),
        index,
        W::Call(helper(Operation::Node, linker)),
        W::End,
    ]);
}

fn put(class: u32, receiver: u32, field: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(receiver), cast(class), value, set(class, field)]);
}

fn node_at(layout: Layout, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    code.extend(get(layout.list, SIZE, 0));
    code.extend([
        W::LocalSet(2),
        W::LocalGet(1),
        W::LocalGet(2),
        W::I32Const(1),
        W::I32ShrU,
        W::I32LtU,
    ]);
    code.push(W::If(BlockType::Empty));
    code.extend(get(layout.list, FIRST, 0));
    code.push(W::LocalSet(3));
    walk(layout.node, NEXT, 3, 1, code);
    code.push(W::Else);
    code.extend(get(layout.list, LAST, 0));
    code.extend([
        W::LocalSet(3),
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Sub,
        W::LocalGet(1),
        W::I32Sub,
        W::LocalSet(1),
    ]);
    walk(layout.node, PREVIOUS, 3, 1, code);
    code.extend([W::End, W::LocalGet(3)]);
    vec![ValType::I32, PAYLOAD]
}

fn walk(class: u32, direction: u32, node: u32, distance: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(distance),
        W::I32Eqz,
        W::BrIf(1),
    ]);
    code.extend(get(class, direction, node));
    code.extend([
        W::LocalSet(node),
        W::LocalGet(distance),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(distance),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

fn neighbors(layout: Layout, next: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(next),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    code.extend(get(layout.list, LAST, 0));
    code.push(W::Else);
    code.extend(get(layout.node, PREVIOUS, next));
    code.push(W::End);
}

fn splice(
    layout: Layout,
    previous: u32,
    next: u32,
    first: u32,
    last: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(previous), W::RefIsNull, W::If(BlockType::Empty)]);
    put(layout.list, 0, FIRST, W::LocalGet(first), code);
    code.push(W::Else);
    put(layout.node, previous, NEXT, W::LocalGet(first), code);
    code.extend([
        W::End,
        W::LocalGet(next),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    put(layout.list, 0, LAST, W::LocalGet(last), code);
    code.push(W::Else);
    put(layout.node, next, PREVIOUS, W::LocalGet(last), code);
    code.push(W::End);
}

fn link_before<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    linker.builtin_instance(Builtin::Collections(LinkedListNode));
    neighbors(layout, 2, code);
    code.extend([
        W::LocalSet(3),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::StructNew(layout.node),
        W::LocalSet(4),
    ]);
    splice(layout, 3, 2, 4, 4, code);
    increment(layout.list, SIZE, 0, code);
    increment(layout.list, MOD_COUNT, 0, code);
    vec![PAYLOAD; 2]
}

fn unlink(layout: Layout, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    code.extend(get(layout.node, PREVIOUS, 1));
    code.push(W::LocalSet(2));
    code.extend(get(layout.node, NEXT, 1));
    code.push(W::LocalSet(3));
    splice(layout, 2, 3, 3, 2, code);
    code.extend(get(layout.node, ITEM, 1));
    for field in [ITEM, NEXT, PREVIOUS] {
        put(layout.node, 1, field, W::RefNull(NULL_REF), code);
    }
    code.extend([W::LocalGet(0), cast(layout.list)]);
    code.extend(get(layout.list, SIZE, 0));
    code.extend([W::I32Const(1), W::I32Sub, set(layout.list, SIZE)]);
    increment(layout.list, MOD_COUNT, 0, code);
    vec![PAYLOAD; 2]
}

fn end<R: Read + Seek>(
    layout: Layout,
    last: bool,
    remove: bool,
    strict: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    code.extend(get(layout.list, if last { LAST } else { FIRST }, 0));
    code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
    if strict {
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::NoSuchElementException),
        ));
    } else {
        code.extend([W::RefNull(NULL_REF), W::Return]);
    }
    code.push(W::End);
    if remove {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(helper(Operation::Unlink, linker)),
        ]);
    } else {
        code.extend(get(layout.node, ITEM, 1));
    }
    vec![PAYLOAD]
}

fn at<R: Read + Seek>(
    layout: Layout,
    operation: Indexed,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    check(layout, 1, matches!(operation, Indexed::Add), linker, code);
    if matches!(operation, Indexed::Add) {
        code.extend([W::LocalGet(0), W::LocalGet(2)]);
        successor(layout, W::LocalGet(1), linker, code);
        code.push(W::Call(helper(Operation::Link, linker)));
        return Vec::new();
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(helper(Operation::Node, linker)),
    ]);
    match operation {
        Indexed::Get => {
            code.extend([
                cast(layout.node),
                W::StructGet {
                    struct_type_index: layout.node,
                    field_index: ITEM,
                },
            ]);
            Vec::new()
        }
        Indexed::Set => {
            code.push(W::LocalSet(3));
            code.extend(get(layout.node, ITEM, 3));
            put(layout.node, 3, ITEM, W::LocalGet(2), code);
            vec![PAYLOAD]
        }
        Indexed::Remove => {
            code.extend([
                W::LocalSet(2),
                W::LocalGet(0),
                W::LocalGet(2),
                W::Call(helper(Operation::Unlink, linker)),
            ]);
            vec![PAYLOAD]
        }
        Indexed::Add => unreachable!(),
    }
}

fn index_of<R: Read + Seek>(
    layout: Layout,
    last: bool,
    remove: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend(get(layout.list, if last { LAST } else { FIRST }, 0));
    code.push(W::LocalSet(2));
    if last && !remove {
        code.extend(get(layout.list, SIZE, 0));
        code.extend([W::I32Const(1), W::I32Sub, W::LocalSet(3)]);
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    code.extend(get(layout.node, ITEM, 2));
    code.extend([W::RefIsNull, W::Else, W::LocalGet(1)]);
    code.extend(get(layout.node, ITEM, 2));
    code.extend([
        W::Call(object_equals(linker)?),
        W::End,
        W::If(BlockType::Empty),
    ]);
    if remove {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(2),
            W::Call(helper(Operation::Unlink, linker)),
            W::Drop,
            W::I32Const(1),
        ]);
    } else {
        code.push(W::LocalGet(3));
    }
    code.extend([W::Return, W::End]);
    code.extend(get(layout.node, if last { PREVIOUS } else { NEXT }, 2));
    code.push(W::LocalSet(2));
    if !remove {
        code.extend([
            W::LocalGet(3),
            W::I32Const(if last { -1 } else { 1 }),
            W::I32Add,
            W::LocalSet(3),
        ]);
    }
    code.extend([
        W::Br(0),
        W::End,
        W::End,
        W::I32Const(if remove { 0 } else { -1 }),
    ]);
    Ok(if remove {
        vec![PAYLOAD]
    } else {
        vec![PAYLOAD, ValType::I32]
    })
}

fn add_all<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const DATA: u32 = 3;
    const LENGTH: u32 = 4;
    const INDEX: u32 = 5;
    const NEXT_NODE: u32 = 6;
    const PREV_NODE: u32 = 7;
    const FIRST_ADDED: u32 = 8;
    const LAST_ADDED: u32 = 9;
    const NEW: u32 = 10;
    let array = arrays(linker)?;
    linker.builtin_instance(Builtin::Collections(LinkedListNode));
    check(layout, 1, true, linker, code);
    code.extend([
        W::LocalGet(2),
        W::Call(call(linker, Collection, "toArray", TO_ARRAY)?),
        W::LocalTee(DATA),
        cast(array),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    successor(layout, W::LocalGet(1), linker, code);
    code.push(W::LocalSet(NEXT_NODE));
    neighbors(layout, NEXT_NODE, code);
    code.push(W::LocalSet(PREV_NODE));
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
    ]);
    code.extend([
        W::LocalGet(DATA),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::RefNull(NULL_REF),
        W::LocalGet(LAST_ADDED),
        W::StructNew(layout.node),
        W::LocalSet(NEW),
        W::LocalGet(LAST_ADDED),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(NEW),
        W::LocalSet(FIRST_ADDED),
        W::Else,
    ]);
    put(layout.node, LAST_ADDED, NEXT, W::LocalGet(NEW), code);
    code.extend([
        W::End,
        W::LocalGet(NEW),
        W::LocalSet(LAST_ADDED),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    put(
        layout.node,
        FIRST_ADDED,
        PREVIOUS,
        W::LocalGet(PREV_NODE),
        code,
    );
    put(layout.node, LAST_ADDED, NEXT, W::LocalGet(NEXT_NODE), code);
    splice(layout, PREV_NODE, NEXT_NODE, FIRST_ADDED, LAST_ADDED, code);
    code.extend([W::LocalGet(0), cast(layout.list)]);
    code.extend(get(layout.list, SIZE, 0));
    code.extend([W::LocalGet(LENGTH), W::I32Add, set(layout.list, SIZE)]);
    increment(layout.list, MOD_COUNT, 0, code);
    code.push(W::I32Const(1));
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn clear(layout: Layout, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    code.extend(get(layout.list, FIRST, 0));
    code.extend([
        W::LocalSet(1),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    code.extend(get(layout.node, NEXT, 1));
    code.push(W::LocalSet(2));
    for field in [ITEM, NEXT, PREVIOUS] {
        put(layout.node, 1, field, W::RefNull(NULL_REF), code);
    }
    code.extend([W::LocalGet(2), W::LocalSet(1), W::Br(0), W::End, W::End]);
    for field in [FIRST, LAST] {
        put(layout.list, 0, field, W::RefNull(NULL_REF), code);
    }
    put(layout.list, 0, SIZE, W::I32Const(0), code);
    increment(layout.list, MOD_COUNT, 0, code);
    vec![PAYLOAD; 2]
}

fn clone<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([
        W::LocalGet(0),
        W::Call(linker.object_clone()),
        W::LocalSet(1),
    ]);
    for field in [FIRST, LAST] {
        put(layout.list, 1, field, W::RefNull(NULL_REF), code);
    }
    for field in [SIZE, MOD_COUNT] {
        put(layout.list, 1, field, W::I32Const(0), code);
    }
    code.extend(get(layout.list, FIRST, 0));
    code.extend([
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(1),
    ]);
    code.extend(get(layout.node, ITEM, 2));
    code.extend([W::Call(call(linker, LinkedList, "add", ADD)?), W::Drop]);
    code.extend(get(layout.node, NEXT, 2));
    code.extend([W::LocalSet(2), W::Br(0), W::End, W::End, W::LocalGet(1)]);
    Ok(vec![PAYLOAD; 2])
}

fn to_array<R: Read + Seek>(
    layout: Layout,
    typed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let output = if typed { 1 } else { 4 };
    let (node, index, value, detail) = (2, 3, 4, 5);
    let array = arrays(linker)?;
    if typed {
        crate::wasm::bytecode::documents::nonnull(output, linker, code);
        code.extend([W::LocalGet(output), cast(array), W::ArrayLen]);
        code.extend(get(layout.list, SIZE, 0));
        code.extend([W::I32LtU, W::If(BlockType::Empty), W::LocalGet(output)]);
        code.extend(get(layout.list, SIZE, 0));
        code.extend([
            W::Call(linker.array_helper(ArrayHelper::NewLike)),
            W::LocalSet(output),
            W::End,
        ]);
    } else {
        let object_array = linker.classes.load("[Ljava/lang/Object;")?;
        code.extend(get(layout.list, SIZE, 0));
        code.extend([W::ArrayNewDefault(object_array), W::LocalSet(output)]);
    }
    code.extend(get(layout.list, FIRST, 0));
    code.extend([
        W::LocalSet(node),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(node),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    if typed {
        code.extend(get(layout.node, ITEM, node));
        code.push(W::LocalSet(value));
        check_store(output, value, detail, linker, code)?;
    }
    code.extend([W::LocalGet(output), cast(array), W::LocalGet(index)]);
    if typed {
        code.push(W::LocalGet(value));
    } else {
        code.extend(get(layout.node, ITEM, node));
    }
    code.extend([
        W::ArraySet(array),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
    ]);
    code.extend(get(layout.node, NEXT, node));
    code.extend([W::LocalSet(node), W::Br(0), W::End, W::End]);
    if typed {
        code.extend([
            W::LocalGet(index),
            W::LocalGet(output),
            cast(array),
            W::ArrayLen,
            W::I32LtU,
            W::If(BlockType::Empty),
            W::LocalGet(output),
            cast(array),
            W::LocalGet(index),
            W::RefNull(NULL_REF),
            W::ArraySet(array),
            W::End,
        ]);
    }
    code.push(W::LocalGet(output));
    Ok(if typed {
        vec![PAYLOAD, ValType::I32, PAYLOAD, PAYLOAD]
    } else {
        vec![PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD]
    })
}

fn check_store<R: Read + Seek>(
    output: u32,
    value: u32,
    detail: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(output),
        W::LocalGet(value),
        W::Call(linker.array_helper(ArrayHelper::StoreFits)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(value),
    ]);
    code.push(W::Call(invoke(
        linker,
        "java/lang/Object",
        "getClass",
        "()Ljava/lang/Class;",
        false,
    )?));
    code.push(W::Call(invoke(
        linker,
        "java/lang/Class",
        "getName",
        "()Ljava/lang/String;",
        false,
    )?));
    throw_message(Builtin::ArrayStoreException, detail, linker, code);
    code.push(W::End);
    Ok(())
}
