//! Collection views that share their owner's Java monitor.

use super::*;
use crate::wasm::bytecode::documents::{nonnull, virtual_call};

const DELEGATE: u32 = 0;
pub(super) const MUTEX: u32 = 1;
const BULK: &str = "(Ljava/util/Collection;)Z";
const ARRAY: &str = "()[Ljava/lang/Object;";
const TYPED_ARRAY: &str = "([Ljava/lang/Object;)[Ljava/lang/Object;";
const GENERATED_ARRAY: &str = "(Ljava/util/function/IntFunction;)[Ljava/lang/Object;";
const TEXT: &str = "()Ljava/lang/String;";
const EACH: &str = "(Ljava/util/function/Consumer;)V";
const FILTER: &str = "(Ljava/util/function/Predicate;)Z";
const SPLIT: &str = "()Ljava/util/Spliterator;";
const STREAM: &str = "()Ljava/util/stream/Stream;";

const COLLECTION: Builtin = Builtin::Collections(Collection);
const ITERABLE: Builtin = Builtin::Collections(Iterable);

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory(bool),
    Delegate(Builtin, &'static str, &'static str, bool),
    Reject,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Collections, "synchronizedCollection", "(Ljava/util/Collection;)Ljava/util/Collection;") => Self::Factory(false),
        (Collections, "synchronizedSet", "(Ljava/util/Set;)Ljava/util/Set;") => Self::Factory(true),
        (SynchronizedCollection | PropertiesEntries, "size", "()I") => Self::Delegate(COLLECTION, "size", "()I", class == SynchronizedCollection),
        (SynchronizedCollection | PropertiesEntries, "isEmpty", "()Z") => Self::Delegate(COLLECTION, "isEmpty", "()Z", class == SynchronizedCollection),
        (SynchronizedCollection | PropertiesEntries, "contains", HAS) => Self::Delegate(COLLECTION, "contains", HAS, class == SynchronizedCollection),
        (SynchronizedCollection | PropertiesEntries, "clear", "()V") => Self::Delegate(COLLECTION, "clear", "()V", class == SynchronizedCollection),
        (SynchronizedCollection | PropertiesEntries, "remove", HAS) => Self::Delegate(COLLECTION, "remove", HAS, class == SynchronizedCollection),
        (SynchronizedCollection, "add", HAS) => Self::Delegate(COLLECTION, "add", HAS, true),
        (SynchronizedCollection, "addAll", BULK) => Self::Delegate(COLLECTION, "addAll", BULK, true),
        (PropertiesEntries, "add", HAS | "(Ljava/util/Map$Entry;)Z") => Self::Reject,
        (PropertiesEntries, "addAll", BULK) => Self::Reject,
        (SynchronizedCollection | PropertiesEntries, "containsAll", BULK) => Self::Delegate(COLLECTION, "containsAll", BULK, class == SynchronizedCollection),
        (SynchronizedCollection | PropertiesEntries, "removeAll", BULK) => Self::Delegate(COLLECTION, "removeAll", BULK, class == SynchronizedCollection),
        (SynchronizedCollection | PropertiesEntries, "retainAll", BULK) => Self::Delegate(COLLECTION, "retainAll", BULK, class == SynchronizedCollection),
        (SynchronizedCollection | PropertiesEntries, "toArray", ARRAY) => Self::Delegate(COLLECTION, "toArray", ARRAY, class == SynchronizedCollection),
        (SynchronizedCollection | PropertiesEntries, "toArray", TYPED_ARRAY) => Self::Delegate(COLLECTION, "toArray", TYPED_ARRAY, class == SynchronizedCollection),
        (SynchronizedCollection, "toArray", GENERATED_ARRAY) => Self::Delegate(COLLECTION, "toArray", GENERATED_ARRAY, true),
        (SynchronizedCollection | PropertiesEntries, "toString", TEXT) => Self::Delegate(Builtin::Object, "toString", TEXT, class == SynchronizedCollection),
        (SynchronizedCollection, "forEach", EACH) => Self::Delegate(ITERABLE, "forEach", EACH, true),
        (SynchronizedCollection, "removeIf", FILTER) => Self::Delegate(COLLECTION, "removeIf", FILTER, true),
        (SynchronizedCollection | PropertiesEntries, "iterator", ITERATOR) => Self::Delegate(COLLECTION, "iterator", ITERATOR, false),
        (SynchronizedCollection, "spliterator", SPLIT) => Self::Delegate(COLLECTION, "spliterator", SPLIT, false),
        (SynchronizedCollection, "stream", STREAM) => Self::Delegate(COLLECTION, "stream", STREAM, false),
        (SynchronizedCollection, "parallelStream", STREAM) => Self::Delegate(COLLECTION, "parallelStream", STREAM, false),
        (SynchronizedSet | PropertiesEntries, "equals", HAS) => Self::Delegate(Builtin::Object, "equals", HAS, class == SynchronizedSet),
        (SynchronizedSet | PropertiesEntries, "hashCode", "()I") => Self::Delegate(Builtin::Object, "hashCode", "()I", class == SynchronizedSet),
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Delegate(_, _, GENERATED_ARRAY, _) => 11,
            _ => 8,
        }
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Factory(_)) {
            PUBLIC | STATIC
        } else {
            PUBLIC
        }
    }

    pub(super) fn backing_monitor(self) -> Option<u32> {
        matches!(self, Self::Delegate(_, _, _, true)).then_some(MUTEX)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Factory(is_set) => {
                nonnull(0, linker, &mut code);
                let view = wrapper(is_set, linker);
                code.extend([
                    W::LocalGet(0),
                    W::RefNull(NULL_REF),
                    W::StructNew(view),
                    W::LocalTee(1),
                    W::RefCastNonNull(HeapType::Concrete(view)),
                    W::LocalGet(1),
                    set(view, MUTEX),
                    W::LocalGet(1),
                ]);
                vec![PAYLOAD]
            }
            Self::Delegate(owner, name, descriptor, _) => {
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
                read(class, DELEGATE, 0, &mut code);
                let count = linker.signature(descriptor)?.params.len() as u32;
                code.extend((1..=count).map(W::LocalGet));
                code.push(W::Call(virtual_call(owner, name, descriptor, linker)?));
                vec![]
            }
            Self::Reject => {
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::UnsupportedOperationException),
                ));
                vec![]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn wrapper<R: Read + Seek>(set: bool, linker: &mut Linker<R>) -> u32 {
    let view = if set {
        SynchronizedSet
    } else {
        SynchronizedCollection
    };
    linker.builtin_instance(Builtin::Collections(view))
}
