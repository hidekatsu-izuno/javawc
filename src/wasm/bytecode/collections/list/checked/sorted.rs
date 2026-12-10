//! Checked sorted and navigable views over a live backing set.

use super::*;
use crate::java::classfile::{BRIDGE, SYNTHETIC};

const SORTED_ONE: &str = "(Ljava/lang/Object;)Ljava/util/SortedSet;";
const SORTED_TWO: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/SortedSet;";
const NAVIGABLE: &str = "()Ljava/util/NavigableSet;";
const NAVIGABLE_ONE: &str = "(Ljava/lang/Object;)Ljava/util/NavigableSet;";
const NAVIGABLE_TWO: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/NavigableSet;";
const INCLUSIVE_ONE: &str = "(Ljava/lang/Object;Z)Ljava/util/NavigableSet;";
const INCLUSIVE_TWO: &str = "(Ljava/lang/Object;ZLjava/lang/Object;Z)Ljava/util/NavigableSet;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    SortedRange(&'static str, &'static str, u32),
    NavigableRange(&'static str, &'static str, u32),
    StandardBounds(&'static str, bool),
    SubSet,
    Bridge(&'static str, &'static str, u32),
    DescendingSet,
    DescendingIterator,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (CheckedSortedSet, "headSet", SORTED_ONE) => Self::SortedRange("headSet", SORTED_ONE, 1),
        (CheckedSortedSet, "tailSet", SORTED_ONE) => Self::SortedRange("tailSet", SORTED_ONE, 1),
        (CheckedSortedSet, "subSet", SORTED_TWO) => Self::SortedRange("subSet", SORTED_TWO, 2),
        (CheckedNavigableSet, "headSet", INCLUSIVE_ONE) => Self::NavigableRange("headSet", INCLUSIVE_ONE, 2),
        (CheckedNavigableSet, "tailSet", INCLUSIVE_ONE) => Self::NavigableRange("tailSet", INCLUSIVE_ONE, 2),
        (CheckedNavigableSet, "subSet", INCLUSIVE_TWO) => Self::NavigableRange("subSet", INCLUSIVE_TWO, 4),
        (CheckedNavigableSet, "headSet", NAVIGABLE_ONE) => Self::StandardBounds("headSet", false),
        (CheckedNavigableSet, "tailSet", NAVIGABLE_ONE) => Self::StandardBounds("tailSet", true),
        (CheckedNavigableSet, "subSet", NAVIGABLE_TWO) => Self::SubSet,
        (CheckedNavigableSet, "headSet", SORTED_ONE) => Self::Bridge("headSet", NAVIGABLE_ONE, 1),
        (CheckedNavigableSet, "tailSet", SORTED_ONE) => Self::Bridge("tailSet", NAVIGABLE_ONE, 1),
        (CheckedNavigableSet, "subSet", SORTED_TWO) => Self::Bridge("subSet", NAVIGABLE_TWO, 2),
        (CheckedNavigableSet, "descendingSet", NAVIGABLE) => Self::DescendingSet,
        (CheckedNavigableSet, "descendingIterator", ITERATOR) => Self::DescendingIterator,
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
        match self {
            Self::SortedRange(name, descriptor, arguments) => {
                code.extend(get(class, BASE, 0));
                code.extend((1..=arguments).map(W::LocalGet));
                code.push(W::Call(call(linker, SortedSet, name, descriptor)?));
                wrap(class, CheckedSortedSet, linker, &mut code)?;
            }
            Self::NavigableRange(name, descriptor, arguments) => {
                code.extend(get(class, BASE, 0));
                code.extend((1..=arguments).map(W::LocalGet));
                code.push(W::Call(call(linker, NavigableSet, name, descriptor)?));
                wrap(class, CheckedNavigableSet, linker, &mut code)?;
            }
            Self::StandardBounds(name, inclusive) => {
                code.extend(get(class, BASE, 0));
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(i32::from(inclusive)),
                    W::Call(call(linker, NavigableSet, name, INCLUSIVE_ONE)?),
                ]);
                wrap(class, CheckedNavigableSet, linker, &mut code)?;
            }
            Self::SubSet => {
                code.extend(get(class, BASE, 0));
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::LocalGet(2),
                    W::I32Const(0),
                    W::Call(call(linker, NavigableSet, "subSet", INCLUSIVE_TWO)?),
                ]);
                wrap(class, CheckedNavigableSet, linker, &mut code)?;
            }
            Self::Bridge(name, descriptor, arguments) => {
                let target = MethodRef {
                    class: CheckedNavigableSet.name().into(),
                    name: name.into(),
                    descriptor: descriptor.into(),
                };
                code.extend((0..=arguments).map(W::LocalGet));
                code.push(W::Call(linker.virtual_call(class, &target, false)?.0));
            }
            Self::DescendingSet => {
                code.extend(get(class, BASE, 0));
                code.push(W::Call(call(
                    linker,
                    NavigableSet,
                    "descendingSet",
                    NAVIGABLE,
                )?));
                wrap(class, CheckedNavigableSet, linker, &mut code)?;
            }
            Self::DescendingIterator => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(call(linker, NavigableSet, "descendingSet", NAVIGABLE)?),
                    W::Call(call(linker, Collection, "iterator", ITERATOR)?),
                ]);
            }
        }
        code.push(W::End);
        Ok(Body::new([], code))
    }
}

fn wrap<R: Read + Seek>(
    class: u32,
    view: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (name, descriptor) = if view == CheckedSortedSet {
        ("checkedSortedSet", SORTED_FACTORY)
    } else {
        ("checkedNavigableSet", NAVIGABLE_FACTORY)
    };
    let factory = MethodRef {
        class: Collections.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    code.extend(get(class, TYPE, 0));
    code.push(W::Call(linker.call(class, &factory, false)?));
    Ok(())
}
