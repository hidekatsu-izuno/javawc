//! Ordering contracts and read-only views for Java sorted sets.

pub(super) mod reverse;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W};

use crate::{
    java::classfile::{ABSTRACT, BRIDGE, PUBLIC, STATIC, SYNTHETIC},
    wasm::bytecode::{
        Body,
        documents::virtual_call,
        exceptions::{self, Builtin, PAYLOAD},
        link::Linker,
    },
};

use super::{Class, Class::*, ITERATOR, NEXT, list};

pub(super) const COMPARATOR: &str = "()Ljava/util/Comparator;";
const ELEMENT: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const END_ADD: &str = "(Ljava/lang/Object;)V";
const REMOVE: &str = "(Ljava/lang/Object;)Z";
const SORTED: &str = "()Ljava/util/SortedSet;";
const NAVIGABLE: &str = "()Ljava/util/NavigableSet;";
const SEQUENCED_SET: &str = "()Ljava/util/SequencedSet;";
const SEQUENCED_COLLECTION: &str = "()Ljava/util/SequencedCollection;";
const SORTED_ONE: &str = "(Ljava/lang/Object;)Ljava/util/SortedSet;";
const SORTED_TWO: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/SortedSet;";
const NAVIGABLE_ONE: &str = "(Ljava/lang/Object;Z)Ljava/util/NavigableSet;";
const NAVIGABLE_TWO: &str = "(Ljava/lang/Object;ZLjava/lang/Object;Z)Ljava/util/NavigableSet;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    End {
        last: bool,
        remove: bool,
    },
    PollEnd(bool),
    RejectPosition,
    RejectPoll,
    Descending(bool),
    Reverse(reverse::Method),
    Factory(Class),
    View {
        owner: Class,
        name: &'static str,
        descriptor: &'static str,
        wrapper: Option<Class>,
        arguments: u32,
    },
    ReadOnlyDescendingIterator,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (SortedSet, "comparator", COMPARATOR) => Self::Abstract,
        (SortedSet | NavigableSet, "headSet" | "tailSet", SORTED_ONE) => Self::Abstract,
        (SortedSet | NavigableSet, "subSet", SORTED_TWO) => Self::Abstract,
        (SortedSet, "first" | "last", NEXT) => Self::Abstract,
        (SortedSet, "addFirst" | "addLast", END_ADD) => Self::RejectPosition,
        (SortedSet, "getFirst" | "getLast" | "removeFirst" | "removeLast", NEXT) => Self::End {
            last: matches!(name, "getLast" | "removeLast"),
            remove: matches!(name, "removeFirst" | "removeLast"),
        },
        (NavigableSet, "lower" | "floor" | "ceiling" | "higher", ELEMENT) => Self::Abstract,
        (NavigableSet, "pollFirst" | "pollLast", NEXT) => Self::Abstract,
        (NavigableSet, "descendingIterator", ITERATOR) => Self::Abstract,
        (NavigableSet, "descendingSet", NAVIGABLE) => Self::Abstract,
        (NavigableSet, "headSet" | "tailSet", NAVIGABLE_ONE) => Self::Abstract,
        (NavigableSet, "subSet", NAVIGABLE_TWO) => Self::Abstract,
        (NavigableSet, "removeFirst" | "removeLast", NEXT) => Self::PollEnd(name == "removeLast"),
        (NavigableSet, "reversed", NAVIGABLE | SORTED | SEQUENCED_SET | SEQUENCED_COLLECTION) => Self::Descending(descriptor != NAVIGABLE),
        (Collections, "unmodifiableSortedSet", "(Ljava/util/SortedSet;)Ljava/util/SortedSet;") => Self::Factory(UnmodifiableSortedSet),
        (Collections, "unmodifiableNavigableSet", "(Ljava/util/NavigableSet;)Ljava/util/NavigableSet;") => Self::Factory(UnmodifiableNavigableSet),
        (UnmodifiableSortedSet, "comparator", COMPARATOR) => Self::View {
            owner: SortedSet, name: "comparator", descriptor: COMPARATOR, wrapper: None, arguments: 0,
        },
        (UnmodifiableSortedSet, "first", NEXT) => Self::View {
            owner: SortedSet, name: "first", descriptor: NEXT, wrapper: None, arguments: 0,
        },
        (UnmodifiableSortedSet, "last", NEXT) => Self::View {
            owner: SortedSet, name: "last", descriptor: NEXT, wrapper: None, arguments: 0,
        },
        (UnmodifiableSortedSet, "headSet", SORTED_ONE) => wrap(SortedSet, "headSet", SORTED_ONE, 1),
        (UnmodifiableSortedSet, "tailSet", SORTED_ONE) => wrap(SortedSet, "tailSet", SORTED_ONE, 1),
        (UnmodifiableSortedSet, "subSet", SORTED_TWO) => wrap(SortedSet, "subSet", SORTED_TWO, 2),
        (UnmodifiableNavigableSet, "lower", ELEMENT) => query("lower"),
        (UnmodifiableNavigableSet, "floor", ELEMENT) => query("floor"),
        (UnmodifiableNavigableSet, "ceiling", ELEMENT) => query("ceiling"),
        (UnmodifiableNavigableSet, "higher", ELEMENT) => query("higher"),
        (UnmodifiableNavigableSet, "pollFirst" | "pollLast", NEXT) => Self::RejectPoll,
        (UnmodifiableNavigableSet, "descendingSet", NAVIGABLE) => wrap(NavigableSet, "descendingSet", NAVIGABLE, 0),
        (UnmodifiableNavigableSet, "descendingIterator", ITERATOR) => Self::ReadOnlyDescendingIterator,
        (UnmodifiableNavigableSet, "headSet", NAVIGABLE_ONE) => wrap(NavigableSet, "headSet", NAVIGABLE_ONE, 2),
        (UnmodifiableNavigableSet, "tailSet", NAVIGABLE_ONE) => wrap(NavigableSet, "tailSet", NAVIGABLE_ONE, 2),
        (UnmodifiableNavigableSet, "subSet", NAVIGABLE_TWO) => wrap(NavigableSet, "subSet", NAVIGABLE_TWO, 4),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| reverse::Method::operation(class, name, descriptor).map(Self::Reverse))
    }

    pub(super) fn signatures(
        class: Class,
    ) -> impl std::iter::Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class).chain(reverse::Method::operation_signatures(class))
    }

    pub(super) fn access(self) -> u16 {
        if let Self::Reverse(method) = self {
            return method.access();
        }
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::Factory(_) => STATIC,
                Self::Descending(true) => BRIDGE | SYNTHETIC,
                _ => 0,
            }
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::End { .. }
            | Self::PollEnd(_)
            | Self::RejectPosition
            | Self::Descending(_)
            | Self::Reverse(_) => 21,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        match self {
            Self::Abstract => unreachable!("abstract sorted set method"),
            Self::Reverse(method) => return method.emit(class, linker, code),
            Self::End { last, remove } => {
                let method = if last { "last" } else { "first" };
                code.extend([
                    W::LocalGet(0),
                    W::Call(invoke(SortedSet, method, NEXT, linker)?),
                ]);
                if remove {
                    code.extend([
                        W::LocalSet(1),
                        W::LocalGet(0),
                        W::LocalGet(1),
                        W::Call(invoke(Set, "remove", REMOVE, linker)?),
                        W::Drop,
                        W::LocalGet(1),
                    ]);
                    locals.push(PAYLOAD);
                }
            }
            Self::PollEnd(last) => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(invoke(Collection, "isEmpty", "()Z", linker)?),
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::NoSuchElementException),
                ));
                let method = if last { "pollLast" } else { "pollFirst" };
                code.extend([
                    W::End,
                    W::LocalGet(0),
                    W::Call(invoke(NavigableSet, method, NEXT, linker)?),
                ]);
            }
            Self::RejectPosition | Self::RejectPoll => {
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::UnsupportedOperationException),
                ));
            }
            Self::Factory(wrapper) => {
                super::unmodifiable::wrap_exact(wrapper, linker, &mut code)?;
            }
            Self::Descending(bridge) => {
                let name = if bridge { "reversed" } else { "descendingSet" };
                code.extend([
                    W::LocalGet(0),
                    W::Call(invoke(NavigableSet, name, NAVIGABLE, linker)?),
                ]);
            }
            Self::View {
                owner,
                name,
                descriptor,
                wrapper,
                arguments,
            } => {
                code.extend(list::get(class, 0, 0));
                code.extend((1..=arguments).map(W::LocalGet));
                code.push(W::Call(invoke(owner, name, descriptor, linker)?));
                if let Some(wrapper) = wrapper {
                    code.push(W::StructNew(
                        linker.builtin_instance(Builtin::Collections(wrapper)),
                    ));
                }
            }
            Self::ReadOnlyDescendingIterator => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(invoke(NavigableSet, "descendingSet", NAVIGABLE, linker)?),
                    W::Call(invoke(Collection, "iterator", ITERATOR, linker)?),
                ]);
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn wrap(owner: Class, name: &'static str, descriptor: &'static str, arguments: u32) -> Method {
    let wrapper = if owner == SortedSet {
        UnmodifiableSortedSet
    } else {
        UnmodifiableNavigableSet
    };
    Method::View {
        owner,
        name,
        descriptor,
        wrapper: Some(wrapper),
        arguments,
    }
}

fn query(name: &'static str) -> Method {
    Method::View {
        owner: NavigableSet,
        name,
        descriptor: ELEMENT,
        wrapper: None,
        arguments: 1,
    }
}

pub(super) fn invoke<R: Read + Seek>(
    owner: Class,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    virtual_call(Builtin::Collections(owner), name, descriptor, linker)
}
