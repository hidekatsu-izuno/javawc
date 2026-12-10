//! Heterogeneous permissions and their per-class implication collections.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::PUBLIC;
use crate::wasm::bytecode::{
    collections::{self, Class as Collection},
    concat::{object_string, word},
    documents::{field, nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::Linker,
};

use super::{Class, permission};

const READ_ONLY: u32 = 0;
const MAP: u32 = 1;
const ALL: u32 = 2;
const PRESENT: u32 = 1;
const PERMISSION: Builtin = Builtin::SecurityDomain(Class::Permission);
const COLLECTION: Builtin = Builtin::SecurityDomain(Class::PermissionCollection);
const ALL_PERMISSION: Builtin = Builtin::SecurityDomain(Class::AllPermission);
const ALL_COLLECTION: Builtin = Builtin::SecurityDomain(Class::AllPermissionCollection);
const FALLBACK: Builtin = Builtin::SecurityDomain(Class::PermissionsHash);
const HASH_MAP: Builtin = Builtin::Collections(Collection::ConcurrentHashMap);
const ARRAY_LIST: Builtin = Builtin::Collections(Collection::ArrayList);
const ITERATOR: Builtin = Builtin::Collections(Collection::Iterator);
const ENUMERATION: Builtin = Builtin::Collections(Collection::Enumeration);
const ADD: &str = "(Ljava/security/Permission;)V";
const IMPLIES: &str = "(Ljava/security/Permission;)Z";
const ELEMENTS: &str = "()Ljava/util/Enumeration;";
const NEW_COLLECTION: &str = "()Ljava/security/PermissionCollection;";
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const NEXT: &str = "()Ljava/lang/Object;";
const VALUES: &str = "()Ljava/util/Collection;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Add,
    Implies,
    Elements,
    HashAdd,
    HashImplies,
    HashElements,
    AllInit,
    True,
    AllEquals,
    Actions,
    AllCollection,
    MarkAll,
    ContainsAll,
    AllElements,
    EmptyInit,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _descriptor => Self;
        (Class::Permissions | Class::PermissionsHash, "<init>", "()V") => Self::Init(class == Class::Permissions),
        (Class::Permissions, "add", ADD) => Self::Add,
        (Class::Permissions, "implies", IMPLIES) => Self::Implies,
        (Class::Permissions, "elements", ELEMENTS) => Self::Elements,
        (Class::PermissionsHash, "add", ADD) => Self::HashAdd,
        (Class::PermissionsHash, "implies", IMPLIES) => Self::HashImplies,
        (Class::PermissionsHash, "elements", ELEMENTS) => Self::HashElements,
        (Class::AllPermission, "<init>", "()V" | "(Ljava/lang/String;Ljava/lang/String;)V") => Self::AllInit,
        (Class::AllPermission, "implies", IMPLIES) => Self::True,
        (Class::AllPermission, "equals", "(Ljava/lang/Object;)Z") => Self::AllEquals,
        (Class::AllPermission, "hashCode", "()I") => Self::True,
        (Class::AllPermission, "getActions", "()Ljava/lang/String;") => Self::Actions,
        (Class::AllPermission, "newPermissionCollection", NEW_COLLECTION) => Self::AllCollection,
        (Class::AllPermissionCollection, "<init>", "()V") => Self::EmptyInit,
        (Class::AllPermissionCollection, "add", ADD) => Self::MarkAll,
        (Class::AllPermissionCollection, "implies", IMPLIES) => Self::ContainsAll,
        (Class::AllPermissionCollection, "elements", ELEMENTS) => Self::AllElements,
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Init(false) | Self::EmptyInit) {
            0
        } else {
            PUBLIC
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init(_) => {
                let (map, init) = collections::constructor(class, HASH_MAP, "()V", linker)?;
                code.extend([W::StructNewDefault(map), W::LocalTee(1), W::Call(init)]);
                permission::store(class, MAP, 0, W::LocalGet(1), code);
                return Ok(vec![PAYLOAD]);
            }
            Self::Add => return add(class, linker, code),
            Self::Implies => return implies(class, linker, code),
            Self::Elements => return elements(class, linker, code),
            Self::HashAdd => {
                field(class, MAP, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(1),
                    W::Call(virtual_call(HASH_MAP, "put", PUT, linker)?),
                    W::Drop,
                ]);
            }
            Self::HashImplies => return hash_implies(class, linker, code),
            Self::HashElements => {
                values(class, linker, code)?;
                enumerate(class, linker, code)?;
            }
            Self::AllInit => permission::store(
                class,
                0,
                0,
                W::Call(word("<all permissions>", linker)),
                code,
            ),
            Self::True => code.push(W::I32Const(1)),
            Self::AllEquals => {
                code.extend([W::LocalGet(1), W::RefTestNonNull(HeapType::Concrete(class))])
            }
            Self::Actions => code.push(W::Call(word("<all actions>", linker))),
            Self::AllCollection => {
                code.push(W::StructNewDefault(linker.builtin_instance(ALL_COLLECTION)))
            }
            Self::EmptyInit => {}
            Self::ContainsAll => field(class, PRESENT, 0, code),
            Self::MarkAll => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(linker.builtin_instance(ALL_PERMISSION))),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.push(W::Call(word("invalid permission: ", linker)));
                object_string(1, linker, code)?;
                code.extend([W::Call(linker.concatenate_strings(2)), W::LocalSet(2)]);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IllegalArgumentException),
                    W::LocalGet(2),
                    code,
                );
                code.push(W::End);
                read_only(
                    class,
                    "attempt to add a Permission to a readonly PermissionCollection",
                    linker,
                    code,
                );
                permission::store(class, PRESENT, 0, W::I32Const(1), code);
                return Ok(vec![PAYLOAD]);
            }
            Self::AllElements => return all_elements(class, linker, code),
        }
        Ok(Vec::new())
    }
}

fn read_only<R: Read + Seek>(
    class: u32,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, READ_ONLY, 0, code);
    code.push(W::If(BlockType::Empty));
    permission::error(Builtin::SecurityException, message, linker, code);
    code.push(W::End);
}

fn add<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    read_only(
        class,
        "attempt to add a Permission to a readonly Permissions object",
        linker,
        code,
    );
    lookup_group(class, linker, code)?;
    code.extend([
        W::LocalTee(3),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(virtual_call(
            PERMISSION,
            "newPermissionCollection",
            NEW_COLLECTION,
            linker,
        )?),
        W::LocalTee(3),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    let (hash, init) = collections::constructor(class, FALLBACK, "()V", linker)?;
    code.extend([
        W::StructNewDefault(hash),
        W::LocalTee(3),
        W::Call(init),
        W::End,
    ]);
    field(class, MAP, 0, code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(HASH_MAP, "putIfAbsent", PUT, linker)?),
        W::LocalTee(4),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::LocalSet(3),
        W::End,
        W::End,
        W::LocalGet(3),
        W::LocalGet(1),
        W::Call(virtual_call(COLLECTION, "add", ADD, linker)?),
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(linker.builtin_instance(ALL_PERMISSION))),
        W::If(BlockType::Empty),
    ]);
    permission::store(class, ALL, 0, W::LocalGet(3), code);
    code.push(W::End);
    Ok(vec![PAYLOAD; 3])
}

fn lookup_group<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, linker, code);
    field(class, MAP, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(linker.object_class_function()),
        W::LocalTee(2),
        W::Call(virtual_call(HASH_MAP, "get", GET, linker)?),
    ]);
    Ok(())
}

fn implies<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, ALL, 0, code);
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    lookup_group(class, linker, code)?;
    code.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(virtual_call(COLLECTION, "implies", IMPLIES, linker)?),
        W::End,
    ]);
    Ok(vec![PAYLOAD])
}

fn hash_implies<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, MAP, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            HASH_MAP,
            "containsKey",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    values(class, linker, code)?;
    each_value(2, linker, code, |linker, code| {
        code.extend([
            W::LocalGet(1),
            W::Call(virtual_call(PERMISSION, "implies", IMPLIES, linker)?),
            W::If(BlockType::Empty),
            W::I32Const(1),
            W::Return,
            W::End,
        ]);
        Ok(())
    })?;
    code.push(W::I32Const(0));
    Ok(vec![PAYLOAD])
}

fn values<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, MAP, 0, code);
    code.push(W::Call(virtual_call(HASH_MAP, "values", VALUES, linker)?));
    Ok(())
}

fn enumerate<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let enumeration = static_call(
        class,
        Builtin::Collections(Collection::Collections),
        "enumeration",
        "(Ljava/util/Collection;)Ljava/util/Enumeration;",
        linker,
    )?;
    code.push(W::Call(enumeration));
    Ok(())
}

fn each_value<R: Read + Seek>(
    iterator: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
    body: impl FnOnce(&mut Linker<R>, &mut Vec<W<'static>>) -> Result<()>,
) -> Result<()> {
    code.extend([
        W::Call(virtual_call(
            Builtin::Collections(Collection::Collection),
            "iterator",
            "()Ljava/util/Iterator;",
            linker,
        )?),
        W::LocalSet(iterator),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(iterator),
        W::Call(virtual_call(ITERATOR, "hasNext", "()Z", linker)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(iterator),
        W::Call(virtual_call(ITERATOR, "next", NEXT, linker)?),
    ]);
    body(linker, code)?;
    code.extend([W::Br(0), W::End, W::End]);
    Ok(())
}

fn elements<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (list, init) = collections::constructor(class, ARRAY_LIST, "()V", linker)?;
    let add = virtual_call(ARRAY_LIST, "add", "(Ljava/lang/Object;)Z", linker)?;
    let more = virtual_call(ENUMERATION, "hasMoreElements", "()Z", linker)?;
    let next = virtual_call(ENUMERATION, "nextElement", NEXT, linker)?;
    code.extend([W::StructNewDefault(list), W::LocalTee(1), W::Call(init)]);
    values(class, linker, code)?;
    each_value(2, linker, code, |linker, code| {
        code.extend([
            W::Call(virtual_call(COLLECTION, "elements", ELEMENTS, linker)?),
            W::LocalSet(3),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(3),
            W::Call(more),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(1),
            W::LocalGet(3),
            W::Call(next),
            W::Call(add),
            W::Drop,
            W::Br(0),
            W::End,
            W::End,
        ]);
        Ok(())
    })?;
    code.push(W::LocalGet(1));
    enumerate(class, linker, code)?;
    Ok(vec![PAYLOAD; 3])
}

fn all_elements<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let collections = Builtin::Collections(Collection::Collections);
    let empty = static_call(class, collections, "emptyEnumeration", ELEMENTS, linker)?;
    let singleton = static_call(
        class,
        collections,
        "singletonList",
        "(Ljava/lang/Object;)Ljava/util/List;",
        linker,
    )?;
    let (all, init) = collections::constructor(class, ALL_PERMISSION, "()V", linker)?;
    field(class, PRESENT, 0, code);
    code.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::StructNewDefault(all),
        W::LocalTee(1),
        W::Call(init),
        W::LocalGet(1),
        W::Call(singleton),
    ]);
    enumerate(class, linker, code)?;
    code.extend([W::Else, W::Call(empty), W::End]);
    Ok(vec![PAYLOAD])
}
