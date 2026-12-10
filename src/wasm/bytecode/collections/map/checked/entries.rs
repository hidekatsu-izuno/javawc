//! Checked entry views, including the wrappers used by iteration and array conversion.

use super::*;
use crate::wasm::bytecode::collections::list::abstract_methods::{
    Bulk, Method as CollectionMethod,
};

const DELEGATE: u32 = 0;
const TYPE: u32 = 1;
const COLLECTION: &str = "(Ljava/util/Collection;)Z";
const TYPED_ARRAY: &str = "([Ljava/lang/Object;)[Ljava/lang/Object;";
const ENTRY_ADD: &str = "(Ljava/util/Map$Entry;)Z";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Delegate(Builtin, &'static str, &'static str),
    WrapIterator,
    WrapEntry,
    Contains,
    Remove,
    EqualsSet,
    EqualsEntry,
    SetValue,
    Common(CollectionMethod),
    Reject(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (CheckedEntrySet, "size", "()I") => Self::Delegate(Builtin::Collections(Set), "size", "()I"),
        (CheckedEntrySet, "isEmpty", "()Z") => Self::Delegate(Builtin::Collections(Set), "isEmpty", "()Z"),
        (CheckedEntrySet, "clear", "()V") => Self::Delegate(Builtin::Collections(Set), "clear", "()V"),
        (CheckedEntrySet | CheckedEntry, "toString", TEXT) => Self::Delegate(Builtin::Object, "toString", TEXT),
        (CheckedEntrySet | CheckedEntry, "hashCode", "()I") => Self::Delegate(Builtin::Object, "hashCode", "()I"),
        (CheckedEntrySet, "iterator", ITERATOR) => Self::WrapIterator,
        (CheckedEntrySet, "contains", HAS) => Self::Contains,
        (CheckedEntrySet, "remove", HAS) => Self::Remove,
        (CheckedEntrySet, "equals", HAS) => Self::EqualsSet,
        (CheckedEntrySet, "add", HAS | ENTRY_ADD) => Self::Reject(descriptor == HAS),
        (CheckedEntrySet, "addAll", COLLECTION) => Self::Reject(false),
        (CheckedEntrySet, "containsAll", COLLECTION) => Self::Common(CollectionMethod::Bulk(Bulk::Contains)),
        (CheckedEntrySet, "removeAll", COLLECTION) => Self::Common(CollectionMethod::Bulk(Bulk::Remove)),
        (CheckedEntrySet, "retainAll", COLLECTION) => Self::Common(CollectionMethod::Bulk(Bulk::Retain)),
        (CheckedEntrySet, "toArray", PLAIN_ARRAY | TYPED_ARRAY) => Self::Common(CollectionMethod::ToArray(descriptor == TYPED_ARRAY)),
        (CheckedEntryIterator, "hasNext", HAS_NEXT) => Self::Delegate(Builtin::Collections(Iterator), "hasNext", HAS_NEXT),
        (CheckedEntryIterator, "next", NEXT) => Self::WrapEntry,
        (CheckedEntryIterator, "remove", "()V") => Self::Delegate(Builtin::Collections(Iterator), "remove", "()V"),
        (CheckedEntry, "getKey", NEXT) => Self::Delegate(Builtin::Collections(MapEntry), "getKey", NEXT),
        (CheckedEntry, "getValue", NEXT) => Self::Delegate(Builtin::Collections(MapEntry), "getValue", NEXT),
        (CheckedEntry, "setValue", GET) => Self::SetValue,
        (CheckedEntry, "equals", HAS) => Self::EqualsEntry,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Reject(true)) {
                crate::java::classfile::BRIDGE | crate::java::classfile::SYNTHETIC
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Delegate(owner, name, descriptor) => {
                read(class, DELEGATE, 0, &mut code);
                code.push(W::Call(virtual_call(owner, name, descriptor, linker)?));
                vec![]
            }
            Self::WrapIterator => {
                read(class, DELEGATE, 0, &mut code);
                code.push(W::Call(virtual_method(
                    class, Collection, "iterator", ITERATOR, linker,
                )?));
                read(class, TYPE, 0, &mut code);
                code.push(W::StructNew(instance(CheckedEntryIterator, linker)));
                vec![]
            }
            Self::WrapEntry => {
                read(class, DELEGATE, 0, &mut code);
                code.extend([
                    W::Call(virtual_method(class, Iterator, "next", NEXT, linker)?),
                    W::LocalSet(1),
                ]);
                nonnull(1, linker, &mut code);
                wrapped_argument(class, 1, linker, &mut code);
                vec![PAYLOAD]
            }
            Self::Contains => {
                entry_or_false(1, linker, &mut code);
                read(class, DELEGATE, 0, &mut code);
                let wrapper = linker
                    .classes
                    .load_builtin(Builtin::Collections(CheckedEntry));
                code.push(W::LocalGet(1));
                linker.type_test(wrapper, &mut code);
                code.extend([W::If(BlockType::Result(PAYLOAD)), W::LocalGet(1), W::Else]);
                wrapped_argument(class, 1, linker, &mut code);
                code.extend([
                    W::End,
                    W::Call(virtual_method(class, Set, "contains", HAS, linker)?),
                ]);
                vec![]
            }
            Self::Remove | Self::EqualsEntry => {
                let equals = matches!(self, Self::EqualsEntry);
                if equals {
                    return_if_same(&mut code);
                }
                entry_or_false(1, linker, &mut code);
                read(class, DELEGATE, 0, &mut code);
                // Compare against a snapshot so the backing entry's equality implementation
                // never sees the caller's mutable entry.
                snapshot(class, 1, linker, &mut code)?;
                let method = if equals {
                    virtual_call(Builtin::Object, "equals", HAS, linker)?
                } else {
                    virtual_method(class, Set, "remove", HAS, linker)?
                };
                code.push(W::Call(method));
                vec![]
            }
            Self::EqualsSet => {
                return_if_same(&mut code);
                let set = linker.classes.load_builtin(Builtin::Collections(Set));
                code.push(W::LocalGet(1));
                linker.type_test(set, &mut code);
                return_if_false(&mut code);
                let size = virtual_method(class, Set, "size", "()I", linker)?;
                code.push(W::LocalGet(1));
                code.push(W::Call(size));
                read(class, DELEGATE, 0, &mut code);
                code.extend([W::Call(size), W::I32Eq]);
                return_if_false(&mut code);
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_method(
                        class,
                        Set,
                        "containsAll",
                        COLLECTION,
                        linker,
                    )?),
                ]);
                vec![]
            }
            Self::SetValue => {
                read(class, TYPE, 0, &mut code);
                code.push(W::LocalSet(2));
                check_type(1, 2, false, linker, &mut code)?;
                read(class, DELEGATE, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_method(class, MapEntry, "setValue", GET, linker)?),
                ]);
                vec![PAYLOAD; 2]
            }
            Self::Common(method) => method.emit_instructions(class, linker, &mut code)?,
            Self::Reject(bridge) => {
                if bridge {
                    code.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    require_entry(1, linker, &mut code);
                    code.push(W::End);
                }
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

fn wrapped_argument<R: Read + Seek>(
    class: u32,
    argument: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalGet(argument));
    read(class, TYPE, 0, code);
    code.push(W::StructNew(instance(CheckedEntry, linker)));
}

fn snapshot<R: Read + Seek>(
    class: u32,
    argument: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    for name in ["getKey", "getValue"] {
        code.extend([
            W::LocalGet(argument),
            W::Call(virtual_method(class, MapEntry, name, NEXT, linker)?),
        ]);
    }
    code.push(W::StructNew(instance(SimpleImmutableEntry, linker)));
    Ok(())
}

fn entry_or_false<R: Read + Seek>(
    argument: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    is_entry(argument, linker, code);
    return_if_false(code);
}

pub(super) fn require_entry<R: Read + Seek>(
    argument: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    nonnull(argument, linker, code);
    is_entry(argument, linker, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ClassCastException),
    ));
    code.push(W::End);
}

fn is_entry<R: Read + Seek>(argument: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let entry = linker.classes.load_builtin(Builtin::Collections(MapEntry));
    code.push(W::LocalGet(argument));
    linker.type_test(entry, code);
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
