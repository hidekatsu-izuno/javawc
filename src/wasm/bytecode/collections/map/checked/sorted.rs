//! Live checked range, entry, and key views of ordered maps.

use super::*;
use crate::java::classfile::{BRIDGE, SYNTHETIC};

const SORTED_ONE: &str = "(Ljava/lang/Object;)Ljava/util/SortedMap;";
const SORTED_TWO: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/SortedMap;";
const NAVIGABLE: &str = "()Ljava/util/NavigableMap;";
const NAVIGABLE_ONE: &str = "(Ljava/lang/Object;)Ljava/util/NavigableMap;";
const NAVIGABLE_TWO: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/NavigableMap;";
const INCLUSIVE_ONE: &str = "(Ljava/lang/Object;Z)Ljava/util/NavigableMap;";
const INCLUSIVE_TWO: &str = "(Ljava/lang/Object;ZLjava/lang/Object;Z)Ljava/util/NavigableMap;";
const NAVIGABLE_KEYS: &str = "()Ljava/util/NavigableSet;";
const CHECKED_KEYS: &str = "(Ljava/util/NavigableSet;Ljava/lang/Class;)Ljava/util/NavigableSet;";
const ENTRY_QUERY: &str = "(Ljava/lang/Object;)Ljava/util/Map$Entry;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    View(Class, &'static str, &'static str, u32),
    DefaultBound(&'static str, bool),
    DefaultRange,
    Bridge(&'static str, &'static str, u32),
    KeySet,
    KeyView(&'static str),
    Entry(&'static str, &'static str, u32),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (CheckedSortedMap, "headMap", SORTED_ONE) => Self::View(SortedMap, "headMap", SORTED_ONE, 1),
        (CheckedSortedMap, "tailMap", SORTED_ONE) => Self::View(SortedMap, "tailMap", SORTED_ONE, 1),
        (CheckedSortedMap, "subMap", SORTED_TWO) => Self::View(SortedMap, "subMap", SORTED_TWO, 2),
        (CheckedNavigableMap, "headMap", INCLUSIVE_ONE) => Self::View(NavigableMap, "headMap", INCLUSIVE_ONE, 2),
        (CheckedNavigableMap, "tailMap", INCLUSIVE_ONE) => Self::View(NavigableMap, "tailMap", INCLUSIVE_ONE, 2),
        (CheckedNavigableMap, "subMap", INCLUSIVE_TWO) => Self::View(NavigableMap, "subMap", INCLUSIVE_TWO, 4),
        (CheckedNavigableMap, "headMap", NAVIGABLE_ONE) => Self::DefaultBound("headMap", false),
        (CheckedNavigableMap, "tailMap", NAVIGABLE_ONE) => Self::DefaultBound("tailMap", true),
        (CheckedNavigableMap, "subMap", NAVIGABLE_TWO) => Self::DefaultRange,
        (CheckedNavigableMap, "headMap", SORTED_ONE) => Self::Bridge("headMap", NAVIGABLE_ONE, 1),
        (CheckedNavigableMap, "tailMap", SORTED_ONE) => Self::Bridge("tailMap", NAVIGABLE_ONE, 1),
        (CheckedNavigableMap, "subMap", SORTED_TWO) => Self::Bridge("subMap", NAVIGABLE_TWO, 2),
        (CheckedNavigableMap, "descendingMap", NAVIGABLE) => Self::View(NavigableMap, "descendingMap", NAVIGABLE, 0),
        (CheckedNavigableMap, "keySet", SET_VIEW) => Self::Bridge("keySet", NAVIGABLE_KEYS, 0),
        (CheckedNavigableMap, "keySet", NAVIGABLE_KEYS) => Self::KeySet,
        (CheckedNavigableMap, "navigableKeySet", NAVIGABLE_KEYS) => Self::KeyView("navigableKeySet"),
        (CheckedNavigableMap, "descendingKeySet", NAVIGABLE_KEYS) => Self::KeyView("descendingKeySet"),
        (CheckedNavigableMap, "lowerEntry", ENTRY_QUERY) => Self::Entry("lowerEntry", ENTRY_QUERY, 1),
        (CheckedNavigableMap, "floorEntry", ENTRY_QUERY) => Self::Entry("floorEntry", ENTRY_QUERY, 1),
        (CheckedNavigableMap, "ceilingEntry", ENTRY_QUERY) => Self::Entry("ceilingEntry", ENTRY_QUERY, 1),
        (CheckedNavigableMap, "higherEntry", ENTRY_QUERY) => Self::Entry("higherEntry", ENTRY_QUERY, 1),
        (CheckedNavigableMap, "firstEntry", ENTRY) => Self::Entry("firstEntry", ENTRY, 0),
        (CheckedNavigableMap, "lastEntry", ENTRY) => Self::Entry("lastEntry", ENTRY, 0),
        (CheckedNavigableMap, "pollFirstEntry", ENTRY) => Self::Entry("pollFirstEntry", ENTRY, 0),
        (CheckedNavigableMap, "pollLastEntry", ENTRY) => Self::Entry("pollLastEntry", ENTRY, 0),
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Bridge(..)) {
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
        let locals = match self {
            Self::View(owner, name, descriptor, count) => {
                read(class, BASE, 0, &mut code);
                code.extend((1..=count).map(W::LocalGet));
                code.push(W::Call(virtual_method(
                    class, owner, name, descriptor, linker,
                )?));
                wrap_map(class, owner, linker, &mut code)?;
                vec![]
            }
            Self::DefaultBound(name, inclusive) => {
                read(class, BASE, 0, &mut code);
                code.extend([W::LocalGet(1), W::I32Const(i32::from(inclusive))]);
                code.push(W::Call(virtual_method(
                    class,
                    NavigableMap,
                    name,
                    INCLUSIVE_ONE,
                    linker,
                )?));
                wrap_map(class, NavigableMap, linker, &mut code)?;
                vec![]
            }
            Self::DefaultRange => {
                read(class, BASE, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::LocalGet(2),
                    W::I32Const(0),
                ]);
                code.push(W::Call(virtual_method(
                    class,
                    NavigableMap,
                    "subMap",
                    INCLUSIVE_TWO,
                    linker,
                )?));
                wrap_map(class, NavigableMap, linker, &mut code)?;
                vec![]
            }
            Self::Bridge(name, descriptor, count) => {
                code.extend((0..=count).map(W::LocalGet));
                code.push(W::Call(virtual_method(
                    class,
                    CheckedNavigableMap,
                    name,
                    descriptor,
                    linker,
                )?));
                vec![]
            }
            Self::KeySet => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_method(
                        class,
                        NavigableMap,
                        "navigableKeySet",
                        NAVIGABLE_KEYS,
                        linker,
                    )?),
                ]);
                vec![]
            }
            Self::KeyView(name) => {
                read(class, BASE, 0, &mut code);
                code.push(W::Call(virtual_method(
                    class,
                    NavigableMap,
                    name,
                    NAVIGABLE_KEYS,
                    linker,
                )?));
                read(class, KEY_TYPE, 0, &mut code);
                code.push(W::Call(factory(
                    class,
                    "checkedNavigableSet",
                    CHECKED_KEYS,
                    linker,
                )?));
                vec![]
            }
            Self::Entry(name, descriptor, count) => {
                let entry = count + 1;
                read(class, BASE, 0, &mut code);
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
                ]);
                read(class, VALUE_TYPE, 0, &mut code);
                code.extend([W::StructNew(instance(CheckedEntry, linker)), W::End]);
                vec![PAYLOAD]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn wrap_map<R: Read + Seek>(
    class: u32,
    owner: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (name, descriptor) = if owner == SortedMap {
        ("checkedSortedMap", SORTED_FACTORY)
    } else {
        ("checkedNavigableMap", NAVIGABLE_FACTORY)
    };
    read(class, KEY_TYPE, 0, code);
    read(class, VALUE_TYPE, 0, code);
    code.push(W::Call(factory(class, name, descriptor, linker)?));
    Ok(())
}

fn factory<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        class,
        &MethodRef {
            class: Collections.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}
