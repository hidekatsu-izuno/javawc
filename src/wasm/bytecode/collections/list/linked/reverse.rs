//! The covariant LinkedList reverse view delegates List and Deque operations.

use crate::{
    java::classfile::{BRIDGE, SYNTHETIC},
    wasm::bytecode::documents::virtual_call,
};

use super::*;

const LINKED: &str = "()Ljava/util/LinkedList;";
const LIST: &str = "()Ljava/util/List;";
const DEQUE: &str = "()Ljava/util/Deque;";
const SEQUENCED: &str = "()Ljava/util/SequencedCollection;";
const SPLIT: &str = "()Ljava/util/Spliterator;";
const STREAM: &str = "()Ljava/util/stream/Stream;";
const GENERATED: &str = "(Ljava/util/function/IntFunction;)[Ljava/lang/Object;";

const BASE: u32 = 4;
const LIST_VIEW: u32 = 5;
const DEQUE_VIEW: u32 = 6;

pub(in crate::wasm::bytecode::collections) const FIELDS: &[ValType] = &[PAYLOAD; 3];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create,
    Bridge,
    Base,
    Delegate(Class, &'static str, &'static str, u32),
    Object(&'static str, &'static str, u32),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (LinkedList, "reversed", LINKED) => Self::Create,
        (ReversedLinkedList, "reversed", LINKED) => Self::Base,
        (LinkedList | ReversedLinkedList, "reversed", LIST | DEQUE | SEQUENCED) => Self::Bridge,
        (ReversedLinkedList, "get", GET) => Self::Delegate(List, "get", GET, 1),
        (ReversedLinkedList, "set", SET) => Self::Delegate(List, "set", SET, 2),
        (ReversedLinkedList, "add", ADD_AT) => Self::Delegate(List, "add", ADD_AT, 2),
        (ReversedLinkedList, "add", ADD) => Self::Delegate(List, "add", ADD, 1),
        (ReversedLinkedList, "remove", GET) => Self::Delegate(List, "remove", GET, 1),
        (ReversedLinkedList, "remove", ADD) => Self::Delegate(List, "remove", ADD, 1),
        (ReversedLinkedList, "size", "()I") => Self::Delegate(List, "size", "()I", 0),
        (ReversedLinkedList, "isEmpty", "()Z") => Self::Delegate(List, "isEmpty", "()Z", 0),
        (ReversedLinkedList, "clear", "()V") => Self::Delegate(List, "clear", "()V", 0),
        (ReversedLinkedList, "contains", ADD) => Self::Delegate(List, "contains", ADD, 1),
        (ReversedLinkedList, "containsAll", ADD_ALL) => Self::Delegate(List, "containsAll", ADD_ALL, 1),
        (ReversedLinkedList, "addAll", ADD_ALL) => Self::Delegate(List, "addAll", ADD_ALL, 1),
        (ReversedLinkedList, "addAll", ADD_ALL_AT) => Self::Delegate(List, "addAll", ADD_ALL_AT, 2),
        (ReversedLinkedList, "removeAll", ADD_ALL) => Self::Delegate(List, "removeAll", ADD_ALL, 1),
        (ReversedLinkedList, "retainAll", ADD_ALL) => Self::Delegate(List, "retainAll", ADD_ALL, 1),
        (ReversedLinkedList, "removeIf", REMOVE_IF) => Self::Delegate(List, "removeIf", REMOVE_IF, 1),
        (ReversedLinkedList, "replaceAll", REPLACE_ALL) => Self::Delegate(List, "replaceAll", REPLACE_ALL, 1),
        (ReversedLinkedList, "sort", SORT) => Self::Delegate(List, "sort", SORT, 1),
        (ReversedLinkedList, "indexOf", QUERY) => Self::Delegate(List, "indexOf", QUERY, 1),
        (ReversedLinkedList, "lastIndexOf", QUERY) => Self::Delegate(List, "lastIndexOf", QUERY, 1),
        (ReversedLinkedList, "subList", SUB_LIST) => Self::Delegate(List, "subList", SUB_LIST, 2),
        (ReversedLinkedList, "iterator", ITERATOR) => Self::Delegate(List, "iterator", ITERATOR, 0),
        (ReversedLinkedList, "listIterator", LIST_ITERATOR) => Self::Delegate(List, "listIterator", LIST_ITERATOR, 0),
        (ReversedLinkedList, "listIterator", LIST_ITERATOR_AT) => Self::Delegate(List, "listIterator", LIST_ITERATOR_AT, 1),
        (ReversedLinkedList, "forEach", EACH) => Self::Delegate(List, "forEach", EACH, 1),
        (ReversedLinkedList, "spliterator", SPLIT) => Self::Delegate(List, "spliterator", SPLIT, 0),
        (ReversedLinkedList, "stream", STREAM) => Self::Delegate(List, "stream", STREAM, 0),
        (ReversedLinkedList, "parallelStream", STREAM) => Self::Delegate(List, "parallelStream", STREAM, 0),
        (ReversedLinkedList, "toArray", TO_ARRAY) => Self::Delegate(List, "toArray", TO_ARRAY, 0),
        (ReversedLinkedList, "toArray", TYPED_ARRAY) => Self::Delegate(List, "toArray", TYPED_ARRAY, 1),
        (ReversedLinkedList, "toArray", GENERATED) => Self::Delegate(List, "toArray", GENERATED, 1),
        (ReversedLinkedList, "equals", ADD) => Self::Object("equals", ADD, 1),
        (ReversedLinkedList, "hashCode", "()I") => Self::Object("hashCode", "()I", 0),
        (ReversedLinkedList, "toString", "()Ljava/lang/String;") => Self::Object("toString", "()Ljava/lang/String;", 0),
        (ReversedLinkedList, "descendingIterator", ITERATOR) => Self::Delegate(Deque, "descendingIterator", ITERATOR, 0),
        (ReversedLinkedList, "removeLastOccurrence", ADD) => Self::Delegate(Deque, "removeLastOccurrence", ADD, 1),
        (ReversedLinkedList, "removeFirstOccurrence", ADD) => Self::Delegate(Deque, "removeFirstOccurrence", ADD, 1),
        (ReversedLinkedList, "pop", ELEMENT) => Self::Delegate(Deque, "pop", ELEMENT, 0),
        (ReversedLinkedList, "push", ELEMENT_VOID) => Self::Delegate(Deque, "push", ELEMENT_VOID, 1),
        (ReversedLinkedList, "pollLast", ELEMENT) => Self::Delegate(Deque, "pollLast", ELEMENT, 0),
        (ReversedLinkedList, "pollFirst", ELEMENT) => Self::Delegate(Deque, "pollFirst", ELEMENT, 0),
        (ReversedLinkedList, "peekLast", ELEMENT) => Self::Delegate(Deque, "peekLast", ELEMENT, 0),
        (ReversedLinkedList, "peekFirst", ELEMENT) => Self::Delegate(Deque, "peekFirst", ELEMENT, 0),
        (ReversedLinkedList, "offerLast", ADD) => Self::Delegate(Deque, "offerLast", ADD, 1),
        (ReversedLinkedList, "offerFirst", ADD) => Self::Delegate(Deque, "offerFirst", ADD, 1),
        (ReversedLinkedList, "offer", ADD) => Self::Delegate(Deque, "offer", ADD, 1),
        (ReversedLinkedList, "remove", ELEMENT) => Self::Delegate(Deque, "remove", ELEMENT, 0),
        (ReversedLinkedList, "poll", ELEMENT) => Self::Delegate(Deque, "poll", ELEMENT, 0),
        (ReversedLinkedList, "element", ELEMENT) => Self::Delegate(Deque, "element", ELEMENT, 0),
        (ReversedLinkedList, "peek", ELEMENT) => Self::Delegate(Deque, "peek", ELEMENT, 0),
        (ReversedLinkedList, "addLast", ELEMENT_VOID) => Self::Delegate(Deque, "addLast", ELEMENT_VOID, 1),
        (ReversedLinkedList, "addFirst", ELEMENT_VOID) => Self::Delegate(Deque, "addFirst", ELEMENT_VOID, 1),
        (ReversedLinkedList, "removeLast", ELEMENT) => Self::Delegate(Deque, "removeLast", ELEMENT, 0),
        (ReversedLinkedList, "removeFirst", ELEMENT) => Self::Delegate(Deque, "removeFirst", ELEMENT, 0),
        (ReversedLinkedList, "getLast", ELEMENT) => Self::Delegate(Deque, "getLast", ELEMENT, 0),
        (ReversedLinkedList, "getFirst", ELEMENT) => Self::Delegate(Deque, "getFirst", ELEMENT, 0),
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Bridge) {
            PUBLIC | BRIDGE | SYNTHETIC
        } else {
            PUBLIC
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        match self {
            Self::Create => {
                code.extend([
                    W::I32Const(0),
                    W::I32Const(0),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::LocalGet(0),
                ]);
                super::super::reverse::emit_create(true, linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::StructNew(linker.builtin_instance(Builtin::Collections(ReversedDeque))),
                    W::StructNew(linker.builtin_instance(Builtin::Collections(ReversedLinkedList))),
                ]);
            }
            Self::Bridge => code.extend([
                W::LocalGet(0),
                W::Call(call(linker, LinkedList, "reversed", LINKED)?),
            ]),
            Self::Base => code.extend(get(class, BASE, 0)),
            Self::Delegate(owner, name, descriptor, arguments) => {
                let view = if owner == Deque {
                    DEQUE_VIEW
                } else {
                    LIST_VIEW
                };
                code.extend(get(class, view, 0));
                code.extend((1..=arguments).map(W::LocalGet));
                code.push(W::Call(call(linker, owner, name, descriptor)?));
            }
            Self::Object(name, descriptor, arguments) => {
                code.extend(get(class, LIST_VIEW, 0));
                code.extend((1..=arguments).map(W::LocalGet));
                code.push(W::Call(virtual_call(
                    Builtin::Object,
                    name,
                    descriptor,
                    linker,
                )?));
            }
        }
        code.push(W::End);
        Ok(Body::new([], code))
    }
}
