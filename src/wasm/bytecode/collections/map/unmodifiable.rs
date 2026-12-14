//! Live read-only map views, including wrappers for exposed entries.

use super::*;
use crate::wasm::bytecode::documents::{nonnull, virtual_call};

const DELEGATE: u32 = 0;
const MAP_FACTORY: &str = "(Ljava/util/Map;)Ljava/util/Map;";
const SORTED_FACTORY: &str = "(Ljava/util/SortedMap;)Ljava/util/SortedMap;";
const SORTED_BOUND: &str = "(Ljava/lang/Object;)Ljava/util/SortedMap;";
const SORTED_RANGE: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/SortedMap;";
const NAV_FACTORY: &str = "(Ljava/util/NavigableMap;)Ljava/util/NavigableMap;";
const NAV_KEYS: &str = "()Ljava/util/NavigableSet;";
const NAV_MAP: &str = "()Ljava/util/NavigableMap;";
const NAV_BOUND: &str = "(Ljava/lang/Object;Z)Ljava/util/NavigableMap;";
const NAV_RANGE: &str = "(Ljava/lang/Object;ZLjava/lang/Object;Z)Ljava/util/NavigableMap;";
const ENTRY_QUERY: &str = "(Ljava/lang/Object;)Ljava/util/Map$Entry;";
const COMPARATOR: &str = "()Ljava/util/Comparator;";
const SET_BULK: &str = "(Ljava/util/Collection;)Z";
const TEXT: &str = "()Ljava/lang/String;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory(Class),
    Reversed,
    Range(Class, &'static str, &'static str),
    Entry(&'static str, &'static str),
    KeyView(&'static str),
    Delegate(Builtin, &'static str, &'static str),
    View(Projection),
    ContainsEntry,
    Iterator,
    Next,
    EntryEquals,
    Reject,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Collections, "unmodifiableMap", MAP_FACTORY) => Self::Factory(UnmodifiableMap),
        (Collections, "unmodifiableSequencedMap", "(Ljava/util/SequencedMap;)Ljava/util/SequencedMap;") => Self::Factory(UnmodifiableSequencedMap),
        (UnmodifiableSequencedMap, "reversed", SEQ_MAP) => Self::Reversed,
        (UnmodifiableSequencedMap, "putFirst" | "putLast", PAIR) => Self::Reject,
        (UnmodifiableSequencedMap, "pollFirstEntry" | "pollLastEntry", ENTRY) => Self::Reject,
        (Collections, "unmodifiableNavigableMap", NAV_FACTORY) => Self::Factory(UnmodifiableNavigableMap),
        (UnmodifiableNavigableMap, "headMap", NAV_BOUND) => Self::Range(NavigableMap, "headMap", NAV_BOUND),
        (UnmodifiableNavigableMap, "tailMap", NAV_BOUND) => Self::Range(NavigableMap, "tailMap", NAV_BOUND),
        (UnmodifiableNavigableMap, "subMap", NAV_RANGE) => Self::Range(NavigableMap, "subMap", NAV_RANGE),
        (UnmodifiableNavigableMap, "descendingMap", NAV_MAP) => Self::Range(NavigableMap, "descendingMap", NAV_MAP),
        (UnmodifiableNavigableMap, "navigableKeySet", NAV_KEYS) => Self::KeyView("navigableKeySet"),
        (UnmodifiableNavigableMap, "descendingKeySet", NAV_KEYS) => Self::KeyView("descendingKeySet"),
        (UnmodifiableNavigableMap, "lowerKey", GET) => Self::Delegate(Builtin::Collections(NavigableMap), "lowerKey", GET),
        (UnmodifiableNavigableMap, "floorKey", GET) => Self::Delegate(Builtin::Collections(NavigableMap), "floorKey", GET),
        (UnmodifiableNavigableMap, "ceilingKey", GET) => Self::Delegate(Builtin::Collections(NavigableMap), "ceilingKey", GET),
        (UnmodifiableNavigableMap, "higherKey", GET) => Self::Delegate(Builtin::Collections(NavigableMap), "higherKey", GET),
        (UnmodifiableNavigableMap, "firstEntry", ENTRY) => Self::Entry("firstEntry", ENTRY),
        (UnmodifiableNavigableMap, "lastEntry", ENTRY) => Self::Entry("lastEntry", ENTRY),
        (UnmodifiableNavigableMap, "lowerEntry", ENTRY_QUERY) => Self::Entry("lowerEntry", ENTRY_QUERY),
        (UnmodifiableNavigableMap, "floorEntry", ENTRY_QUERY) => Self::Entry("floorEntry", ENTRY_QUERY),
        (UnmodifiableNavigableMap, "ceilingEntry", ENTRY_QUERY) => Self::Entry("ceilingEntry", ENTRY_QUERY),
        (UnmodifiableNavigableMap, "higherEntry", ENTRY_QUERY) => Self::Entry("higherEntry", ENTRY_QUERY),
        (UnmodifiableNavigableMap, "pollFirstEntry" | "pollLastEntry", ENTRY) => Self::Reject,
        (Collections, "unmodifiableSortedMap", SORTED_FACTORY) => Self::Factory(UnmodifiableSortedMap),
        (UnmodifiableSortedMap, "comparator", COMPARATOR) => Self::Delegate(Builtin::Collections(SortedMap), "comparator", COMPARATOR),
        (UnmodifiableSortedMap, "firstKey", NEXT) => Self::Delegate(Builtin::Collections(SortedMap), "firstKey", NEXT),
        (UnmodifiableSortedMap, "lastKey", NEXT) => Self::Delegate(Builtin::Collections(SortedMap), "lastKey", NEXT),
        (UnmodifiableSortedMap, "headMap", SORTED_BOUND) => Self::Range(SortedMap, "headMap", SORTED_BOUND),
        (UnmodifiableSortedMap, "tailMap", SORTED_BOUND) => Self::Range(SortedMap, "tailMap", SORTED_BOUND),
        (UnmodifiableSortedMap, "subMap", SORTED_RANGE) => Self::Range(SortedMap, "subMap", SORTED_RANGE),
        (UnmodifiableMap, "size", "()I") => Self::Delegate(Builtin::Collections(Map), "size", "()I"),
        (UnmodifiableMap, "isEmpty", "()Z") => Self::Delegate(Builtin::Collections(Map), "isEmpty", "()Z"),
        (UnmodifiableMap, "containsKey", HAS) => Self::Delegate(Builtin::Collections(Map), "containsKey", HAS),
        (UnmodifiableMap, "containsValue", HAS) => Self::Delegate(Builtin::Collections(Map), "containsValue", HAS),
        (UnmodifiableMap, "get", GET) => Self::Delegate(Builtin::Collections(Map), "get", GET),
        (UnmodifiableMap, "getOrDefault", PAIR) => Self::Delegate(Builtin::Collections(Map), "getOrDefault", PAIR),
        (UnmodifiableMap, "forEach", FOR_EACH) => Self::Delegate(Builtin::Collections(Map), "forEach", FOR_EACH),
        (UnmodifiableMap, "keySet", SET_VIEW) => Self::View(Projection::Key),
        (UnmodifiableMap, "values", COLLECTION_VIEW) => Self::View(Projection::Value),
        (UnmodifiableMap, "entrySet", SET_VIEW) => Self::View(Projection::Entry),
        (UnmodifiableMap, "equals", HAS) => Self::Delegate(Builtin::Object, "equals", HAS),
        (UnmodifiableMap | UnmodifiableEntry, "hashCode", "()I") => Self::Delegate(Builtin::Object, "hashCode", "()I"),
        (UnmodifiableMap | UnmodifiableEntry, "toString", TEXT) => Self::Delegate(Builtin::Object, "toString", TEXT),
        (UnmodifiableMap, "put" | "putIfAbsent" | "replace", PAIR) => Self::Reject,
        (UnmodifiableMap, "remove", GET | MATCH) => Self::Reject,
        (UnmodifiableMap, "replace", REPLACE) => Self::Reject,
        (UnmodifiableMap, "putAll", MAP) => Self::Reject,
        (UnmodifiableMap, "replaceAll", REPLACE_ALL) => Self::Reject,
        (UnmodifiableMap, "computeIfAbsent", COMPUTE_FUNCTION) => Self::Reject,
        (UnmodifiableMap, "compute" | "computeIfPresent", COMPUTE_BINARY) => Self::Reject,
        (UnmodifiableMap, "merge", MERGE) => Self::Reject,
        (UnmodifiableMap | UnmodifiableEntrySet, "clear", "()V") => Self::Reject,
        (UnmodifiableEntrySet, "size", "()I") => Self::Delegate(Builtin::Collections(Set), "size", "()I"),
        (UnmodifiableEntrySet, "contains", HAS) => Self::ContainsEntry,
        (UnmodifiableEntrySet, "iterator", ITERATOR) => Self::Iterator,
        (UnmodifiableEntrySet, "add" | "remove", HAS) => Self::Reject,
        (UnmodifiableEntrySet, "addAll" | "removeAll" | "retainAll", SET_BULK) => Self::Reject,
        (UnmodifiableEntrySet, "removeIf", "(Ljava/util/function/Predicate;)Z") => Self::Reject,
        (UnmodifiableEntryIterator, "hasNext", HAS_NEXT) => Self::Delegate(Builtin::Collections(Iterator), "hasNext", HAS_NEXT),
        (UnmodifiableEntryIterator, "next", NEXT) => Self::Next,
        (UnmodifiableEntryIterator, "remove", "()V") => Self::Reject,
        (UnmodifiableEntry, "getKey", NEXT) => Self::Delegate(Builtin::Collections(MapEntry), "getKey", NEXT),
        (UnmodifiableEntry, "getValue", NEXT) => Self::Delegate(Builtin::Collections(MapEntry), "getValue", NEXT),
        (UnmodifiableEntry, "setValue", GET) => Self::Reject,
        (UnmodifiableEntry, "equals", HAS) => Self::EntryEquals,
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Factory(_)) {
            PUBLIC | STATIC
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
        let locals = match self {
            Self::Factory(wrapper) => {
                nonnull(0, linker, &mut code);
                let view = linker.builtin_instance(Builtin::Collections(wrapper));
                if linker.classes.target_release() >= 17 {
                    // A wrapper for a different interface must not leak extra operations.
                    let get_class =
                        virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", linker)?;
                    code.extend([
                        W::LocalGet(0),
                        W::Call(get_class),
                        W::Call(linker.class_mirror(view).1),
                        W::RefEq,
                    ]);
                    code.extend([W::If(BlockType::Empty), W::LocalGet(0), W::Return, W::End]);
                }
                code.extend([
                    W::LocalGet(0),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(view),
                ]);
                vec![]
            }
            Self::Reversed => {
                read(class, DELEGATE, 0, &mut code);
                code.extend([
                    W::Call(virtual_method(
                        class,
                        SequencedMap,
                        "reversed",
                        SEQ_MAP,
                        linker,
                    )?),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(
                        linker.builtin_instance(Builtin::Collections(UnmodifiableSequencedMap)),
                    ),
                ]);
                vec![]
            }
            Self::Range(owner, name, descriptor) => {
                read(class, DELEGATE, 0, &mut code);
                let count = linker.signature(descriptor)?.params.len() as u32;
                code.extend((1..=count).map(W::LocalGet));
                let wrapper = if owner == SortedMap {
                    UnmodifiableSortedMap
                } else {
                    UnmodifiableNavigableMap
                };
                code.extend([
                    W::Call(virtual_method(class, owner, name, descriptor, linker)?),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(linker.builtin_instance(Builtin::Collections(wrapper))),
                ]);
                vec![]
            }
            Self::Entry(name, descriptor) => {
                read(class, DELEGATE, 0, &mut code);
                let count = linker.signature(descriptor)?.params.len() as u32;
                let entry = count + 1;
                code.extend((1..=count).map(W::LocalGet));
                code.extend([
                    W::Call(virtual_method(
                        class,
                        NavigableMap,
                        name,
                        descriptor,
                        linker,
                    )?),
                    W::LocalTee(entry),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                    W::LocalGet(entry),
                    W::StructNew(linker.builtin_instance(Builtin::Collections(UnmodifiableEntry))),
                    W::End,
                ]);
                vec![PAYLOAD]
            }
            Self::KeyView(name) => {
                read(class, DELEGATE, 0, &mut code);
                code.extend([
                    W::Call(virtual_method(class, NavigableMap, name, NAV_KEYS, linker)?),
                    W::Call(crate::wasm::bytecode::instant::static_call(
                        class,
                        Builtin::Collections(Collections),
                        "unmodifiableNavigableSet",
                        "(Ljava/util/NavigableSet;)Ljava/util/NavigableSet;",
                        linker,
                    )?),
                ]);
                vec![]
            }
            Self::Delegate(owner, name, descriptor) => {
                if name == "equals" {
                    return_if_same(&mut code);
                }
                read(class, DELEGATE, 0, &mut code);
                let count = linker.signature(descriptor)?.params.len() as u32;
                code.extend((1..=count).map(W::LocalGet));
                code.push(W::Call(virtual_call(owner, name, descriptor, linker)?));
                vec![]
            }
            Self::View(projection) => {
                let (field, wrapper) = match projection {
                    Projection::Key => (1, UnmodifiableSet),
                    Projection::Value => (2, UnmodifiableCollection),
                    Projection::Entry => (3, UnmodifiableEntrySet),
                };
                read(class, field, 0, &mut code);
                code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
                receiver(class, 0, &mut code);
                read(class, DELEGATE, 0, &mut code);
                let (name, descriptor) = projection.ordinary_view();
                code.extend([
                    W::Call(virtual_method(class, Map, name, descriptor, linker)?),
                    W::StructNew(linker.builtin_instance(Builtin::Collections(wrapper))),
                    W::LocalTee(1),
                    set(class, field),
                    W::End,
                    W::LocalGet(1),
                ]);
                vec![PAYLOAD]
            }
            Self::ContainsEntry => {
                require_entry(linker, &mut code);
                read(class, DELEGATE, 0, &mut code);
                // Compare through our equality implementation so the argument
                // cannot receive and mutate a raw entry from the backing set.
                code.extend([
                    W::LocalGet(1),
                    W::StructNew(linker.builtin_instance(Builtin::Collections(UnmodifiableEntry))),
                    W::Call(virtual_method(class, Set, "contains", HAS, linker)?),
                ]);
                vec![]
            }
            Self::Iterator | Self::Next => {
                let (owner, name, descriptor, wrapper) = if matches!(self, Self::Iterator) {
                    (Set, "iterator", ITERATOR, UnmodifiableEntryIterator)
                } else {
                    (Iterator, "next", NEXT, UnmodifiableEntry)
                };
                read(class, DELEGATE, 0, &mut code);
                code.extend([
                    W::Call(virtual_method(class, owner, name, descriptor, linker)?),
                    W::StructNew(linker.builtin_instance(Builtin::Collections(wrapper))),
                ]);
                vec![]
            }
            Self::EntryEquals => {
                return_if_same(&mut code);
                require_entry(linker, &mut code);
                let equals = objects_equal(class, linker)?;
                for (index, name) in ["getKey", "getValue"].into_iter().enumerate() {
                    let accessor = virtual_method(class, MapEntry, name, NEXT, linker)?;
                    read(class, DELEGATE, 0, &mut code);
                    code.extend([
                        W::Call(accessor),
                        W::LocalGet(1),
                        W::Call(accessor),
                        W::Call(equals),
                    ]);
                    if index == 0 {
                        return_if_false(&mut code);
                    }
                }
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

fn require_entry<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let entry = linker.classes.load_builtin(Builtin::Collections(MapEntry));
    code.push(W::LocalGet(1));
    linker.type_test(entry, code);
    return_if_false(code);
}

fn return_if_false(code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
}

fn return_if_same(code: &mut Vec<W<'static>>) {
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
