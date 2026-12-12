//! Sets whose membership and traversal are defined by a caller-supplied map.

use super::*;
use crate::java::classfile::{BRIDGE, SYNTHETIC};
use crate::wasm::bytecode::{boxing::Primitive, concat, documents::virtual_call};

const BACKING: u32 = 0;
const KEYS_VIEW: u32 = 1;
const BULK: &str = "(Ljava/util/Collection;)Z";
const STREAM: &str = "()Ljava/util/stream/Stream;";
const SPLIT: &str = "()Ljava/util/Spliterator;";
const EACH: &str = "(Ljava/util/function/Consumer;)V";
const ARRAY: &str = "()[Ljava/lang/Object;";
const TYPED_ARRAY: &str = "([Ljava/lang/Object;)[Ljava/lang/Object;";
const TEXT: &str = "()Ljava/lang/String;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory(bool),
    Reverse,
    LinkedReverse,
    Original,
    ReverseBridge,
    Forward(&'static str, &'static str),
    Map(&'static str, &'static str),
    Keys(Builtin, &'static str, &'static str),
    Update(bool),
    Position(bool),
    Edge(&'static str),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Collections, "newSetFromMap", "(Ljava/util/Map;)Ljava/util/Set;") => Self::Factory(false),
        (Collections, "newSequencedSetFromMap", "(Ljava/util/SequencedMap;)Ljava/util/SequencedSet;") => Self::Factory(true),
        (SetFromMap, "size", "()I") => Self::Map("size", "()I"),
        (SetFromMap, "isEmpty", "()Z") => Self::Map("isEmpty", "()Z"),
        (SetFromMap, "clear", "()V") => Self::Map("clear", "()V"),
        (SetFromMap, "contains", HAS) => Self::Map("containsKey", HAS),
        (SetFromMap, "add" | "remove", HAS) => Self::Update(name == "add"),
        (SetFromMap | ReversedLinkedSet, "iterator", ITERATOR) => Self::Keys(Builtin::Collections(Set), "iterator", ITERATOR),
        (SetFromMap, "equals", HAS) => Self::Keys(Builtin::Object, "equals", HAS),
        (SetFromMap, "hashCode", "()I") => Self::Keys(Builtin::Object, "hashCode", "()I"),
        (SetFromMap, "toString", TEXT) => Self::Keys(Builtin::Object, "toString", TEXT),
        (SetFromMap | ReversedLinkedSet, "toArray", ARRAY) => Self::Keys(Builtin::Collections(Collection), "toArray", ARRAY),
        (SetFromMap | ReversedLinkedSet, "toArray", TYPED_ARRAY) => Self::Keys(Builtin::Collections(Collection), "toArray", TYPED_ARRAY),
        (SetFromMap, "containsAll", BULK) => Self::Keys(Builtin::Collections(Collection), "containsAll", BULK),
        (SetFromMap, "removeAll", BULK) => Self::Keys(Builtin::Collections(Collection), "removeAll", BULK),
        (SetFromMap, "retainAll", BULK) => Self::Keys(Builtin::Collections(Collection), "retainAll", BULK),
        (SetFromMap, "removeIf", "(Ljava/util/function/Predicate;)Z") => Self::Keys(Builtin::Collections(Collection), "removeIf", "(Ljava/util/function/Predicate;)Z"),
        (SetFromMap, "forEach", EACH) => Self::Keys(Builtin::Collections(Iterable), "forEach", EACH),
        (SetFromMap, "spliterator", SPLIT) => Self::Keys(Builtin::Collections(Set), "spliterator", SPLIT),
        (SetFromMap, "stream", STREAM) => Self::Keys(Builtin::Collections(Collection), "stream", STREAM),
        (SetFromMap, "parallelStream", STREAM) => Self::Keys(Builtin::Collections(Collection), "parallelStream", STREAM),
        (SequencedSetFromMap, "reversed", SEQ_SET) => Self::Reverse,
        (LinkedHashSet, "reversed", SEQ_SET) => Self::LinkedReverse,
        (ReversedLinkedSet, "reversed", SEQ_SET) => Self::Original,
        (LinkedHashSet | ReversedLinkedSet | SequencedSetFromMap, "reversed", SEQ_COLLECTION) => Self::ReverseBridge,
        (ReversedLinkedSet, "size", "()I") => Self::Forward("size", "()I"),
        (ReversedLinkedSet, "add", HAS) => Self::Forward("add", HAS),
        (ReversedLinkedSet, "addFirst", "(Ljava/lang/Object;)V") => Self::Forward("addLast", "(Ljava/lang/Object;)V"),
        (ReversedLinkedSet, "addLast", "(Ljava/lang/Object;)V") => Self::Forward("addFirst", "(Ljava/lang/Object;)V"),
        (ReversedLinkedSet, "getFirst", NEXT) => Self::Forward("getLast", NEXT),
        (ReversedLinkedSet, "getLast", NEXT) => Self::Forward("getFirst", NEXT),
        (ReversedLinkedSet, "removeFirst", NEXT) => Self::Forward("removeLast", NEXT),
        (ReversedLinkedSet, "removeLast", NEXT) => Self::Forward("removeFirst", NEXT),
        (SequencedSetFromMap | LinkedHashSet, "addFirst" | "addLast", "(Ljava/lang/Object;)V") => Self::Position(name == "addLast"),
        (SequencedSetFromMap | LinkedHashSet, "getFirst", NEXT) => Self::Edge("firstEntry"),
        (SequencedSetFromMap | LinkedHashSet, "getLast", NEXT) => Self::Edge("lastEntry"),
        (SequencedSetFromMap | LinkedHashSet, "removeFirst", NEXT) => Self::Edge("pollFirstEntry"),
        (SequencedSetFromMap | LinkedHashSet, "removeLast", NEXT) => Self::Edge("pollLastEntry"),
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Factory(_)) {
            PUBLIC | STATIC
        } else if matches!(self, Self::ReverseBridge) {
            PUBLIC | BRIDGE | SYNTHETIC
        } else {
            PUBLIC
        }
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Factory(true)
            | Self::LinkedReverse
            | Self::Original
            | Self::ReverseBridge
            | Self::Forward(..)
            | Self::Reverse
            | Self::Position(_)
            | Self::Edge(_) => 21,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Factory(sequenced) => {
                let empty = virtual_method(class, Map, "isEmpty", "()Z", linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(empty),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                let message = concat::word("Map is non-empty", linker);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IllegalArgumentException),
                    W::Call(message),
                    &mut code,
                );
                code.push(W::End);
                wrap(class, 0, sequenced, linker, &mut code)?;
                vec![]
            }
            Self::ReverseBridge => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_method(
                        class,
                        SequencedSet,
                        "reversed",
                        SEQ_SET,
                        linker,
                    )?),
                ]);
                vec![]
            }
            Self::LinkedReverse => {
                // Keep the original set for reversed() and virtual updates. Iteration
                // uses a live view of the same linked map in the opposite order.
                code.push(W::LocalGet(0));
                read(class, BACKING, 0, &mut code);
                code.extend([
                    W::Call(virtual_method(
                        class,
                        SequencedMap,
                        "sequencedKeySet",
                        SEQ_SET,
                        linker,
                    )?),
                    W::Call(virtual_method(
                        class,
                        SequencedSet,
                        "reversed",
                        SEQ_SET,
                        linker,
                    )?),
                    W::StructNew(linker.builtin_instance(Builtin::Collections(ReversedLinkedSet))),
                ]);
                vec![]
            }
            Self::Original => {
                read(class, BACKING, 0, &mut code);
                vec![]
            }
            Self::Forward(name, descriptor) => {
                delegate(
                    class,
                    BACKING,
                    Builtin::Collections(LinkedHashSet),
                    name,
                    descriptor,
                    linker,
                    &mut code,
                )?;
                vec![]
            }
            Self::Reverse => {
                read(class, BACKING, 0, &mut code);
                code.extend([
                    W::Call(virtual_method(
                        class,
                        SequencedMap,
                        "reversed",
                        SEQ_MAP,
                        linker,
                    )?),
                    W::LocalSet(1),
                ]);
                wrap(class, 1, true, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::Map(name, descriptor) => {
                delegate(
                    class,
                    BACKING,
                    Builtin::Collections(Map),
                    name,
                    descriptor,
                    linker,
                    &mut code,
                )?;
                vec![]
            }
            Self::Keys(owner, name, descriptor) => {
                if name == "equals" {
                    code.extend([
                        W::LocalGet(0),
                        W::LocalGet(1),
                        W::RefEq,
                        W::If(BlockType::Empty),
                        W::I32Const(1),
                        W::Return,
                        W::End,
                    ]);
                }
                delegate(class, KEYS_VIEW, owner, name, descriptor, linker, &mut code)?;
                vec![]
            }
            Self::Update(add) => {
                read(class, BACKING, 0, &mut code);
                code.push(W::LocalGet(1));
                if add {
                    code.extend([
                        W::I32Const(1),
                        W::Call(linker.wrapper_factory(Primitive::Boolean)),
                    ]);
                }
                let (name, descriptor) = if add { ("put", PAIR) } else { ("remove", GET) };
                code.extend([
                    W::Call(virtual_method(class, Map, name, descriptor, linker)?),
                    W::RefIsNull,
                ]);
                if !add {
                    code.push(W::I32Eqz);
                }
                vec![]
            }
            Self::Position(last) => {
                read(class, BACKING, 0, &mut code);
                let position = if last { "putLast" } else { "putFirst" };
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::Call(linker.wrapper_factory(Primitive::Boolean)),
                    W::Call(virtual_method(class, SequencedMap, position, PAIR, linker)?),
                    W::Drop,
                ]);
                vec![]
            }
            Self::Edge(name) => {
                read(class, BACKING, 0, &mut code);
                code.extend([
                    W::Call(virtual_method(class, SequencedMap, name, ENTRY, linker)?),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::NoSuchElementException),
                ));
                code.extend([
                    W::End,
                    W::LocalGet(1),
                    W::Call(virtual_method(class, MapEntry, "getKey", NEXT, linker)?),
                ]);
                vec![PAYLOAD]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn wrap<R: Read + Seek>(
    caller: u32,
    local: u32,
    sequenced: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let view = if sequenced {
        SequencedSetFromMap
    } else {
        SetFromMap
    };
    code.extend([
        W::LocalGet(local),
        W::LocalGet(local),
        W::Call(virtual_method(caller, Map, "keySet", SET_VIEW, linker)?),
        W::StructNew(linker.builtin_instance(Builtin::Collections(view))),
    ]);
    Ok(())
}

fn delegate<R: Read + Seek>(
    class: u32,
    field: u32,
    owner: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    read(class, field, 0, code);
    let count = linker.signature(descriptor)?.params.len() as u32;
    code.extend((1..=count).map(W::LocalGet));
    code.push(W::Call(virtual_call(owner, name, descriptor, linker)?));
    Ok(())
}
