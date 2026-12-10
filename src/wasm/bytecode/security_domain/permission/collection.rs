//! Typed, wildcard-indexed BasicPermission collections.

use super::*;
use crate::{java::classfile::MethodRef, wasm::bytecode::collections};

const KIND: Builtin = Builtin::SecurityDomain(Class::BasicPermissionCollection);
const MAP: Builtin = Builtin::Collections(collections::Class::ConcurrentHashMap);
const READONLY: u32 = 0;
const CONTENTS: u32 = 1;
const MEMBER_CLASS: u32 = 2;
const ALL_ALLOWED: u32 = 3;
const CLASS_ARG: &str = "(Ljava/lang/Class;)V";
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";

pub(in crate::wasm::bytecode::security_domain) const BASE_FIELDS: &[ValType] = &[ValType::I32];
pub(in crate::wasm::bytecode::security_domain) const FIELDS: &[ValType] =
    &[PAYLOAD, PAYLOAD, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    BaseInit,
    BasicInit,
    Abstract,
    ReadOnly(bool),
    Add,
    Check,
    Elements,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::PermissionCollection, "<init>", "()V") => Self::BaseInit,
        (Class::PermissionCollection, "setReadOnly", "()V") => Self::ReadOnly(true),
        (Class::PermissionCollection, "isReadOnly", "()Z") => Self::ReadOnly(false),
        (Class::PermissionCollection, "add", ADD) => Self::Abstract,
        (Class::PermissionCollection, "implies", IMPLIES) => Self::Abstract,
        (Class::PermissionCollection, "elements", ENUMERATION) => Self::Abstract,
        (Class::BasicPermissionCollection, "<init>", CLASS_ARG) => Self::BasicInit,
        (Class::BasicPermissionCollection, "add", ADD) => Self::Add,
        (Class::BasicPermissionCollection, "implies", IMPLIES) => Self::Check,
        (Class::BasicPermissionCollection, "elements", ENUMERATION) => Self::Elements,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Abstract) {
                ABSTRACT
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::BaseInit => {}
            Self::BasicInit => {
                allocate_map(class, 2, linker, code)?;
                store(class, CONTENTS, 0, W::LocalGet(2), code);
                store(class, MEMBER_CLASS, 0, W::LocalGet(1), code);
                return Ok(vec![PAYLOAD]);
            }
            Self::ReadOnly(true) => store(class, READONLY, 0, W::I32Const(1), code),
            Self::ReadOnly(false) => field(class, READONLY, 0, code),
            Self::Add => return add(class, linker, code),
            Self::Check => return implies(class, linker, code),
            Self::Elements => {
                field(class, CONTENTS, 0, code);
                code.push(W::Call(virtual_call(MAP, "elements", ENUMERATION, linker)?));
            }
        }
        Ok(Vec::new())
    }
}

pub(super) fn create<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::LocalSet(local));
    let class = linker.builtin_instance(KIND);
    allocate_map(class, local + 1, linker, code)?;
    code.extend([
        W::I32Const(0),
        W::LocalGet(local + 1),
        W::LocalGet(local),
        W::I32Const(0),
        W::StructNew(class),
    ]);
    Ok(())
}

pub(super) fn allocate_map<R: Read + Seek>(
    owner: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let map = linker.builtin_instance(MAP);
    let init = linker
        .construct(
            owner,
            &MethodRef {
                class: MAP.name().into(),
                name: "<init>".into(),
                descriptor: "(I)V".into(),
            },
            map,
            map,
        )?
        .expect("ConcurrentHashMap constructor");
    code.extend([
        W::StructNewDefault(map),
        W::LocalTee(local),
        W::I32Const(11),
        W::Call(init),
    ]);
    Ok(())
}

fn add<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let basic = linker.classes.load_builtin(BASIC);
    code.push(W::LocalGet(1));
    linker.type_test(basic, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    invalid(2, linker, code)?;
    code.push(W::End);
    field(class, READONLY, 0, code);
    code.push(W::If(BlockType::Empty));
    error(
        Builtin::SecurityException,
        "attempt to add a Permission to a readonly PermissionCollection",
        linker,
        code,
    );
    code.push(W::End);
    code.extend([
        W::LocalGet(1),
        W::Call(linker.object_class_function()),
        W::LocalSet(2),
    ]);
    field(class, MEMBER_CLASS, 0, code);
    code.extend([W::LocalTee(3), W::RefIsNull, W::If(BlockType::Empty)]);
    store(class, MEMBER_CLASS, 0, W::LocalGet(2), code);
    code.extend([
        W::Else,
        W::LocalGet(3),
        W::LocalGet(2),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    invalid(2, linker, code)?;
    code.extend([W::End, W::End]);
    canonical_name(basic, 1, linker, code);
    code.push(W::LocalSet(2));
    field(class, CONTENTS, 0, code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(virtual_call(MAP, "put", PUT, linker)?),
        W::Drop,
        W::LocalGet(2),
        W::Call(concat::word("*", linker)),
        W::Call(linker.string_equals()),
        W::If(BlockType::Empty),
    ]);
    store(class, ALL_ALLOWED, 0, W::I32Const(1), code);
    code.push(W::End);
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn invalid<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::Call(concat::word("invalid permission: ", linker)));
    concat::object_string(1, linker, code)?;
    code.extend([W::Call(linker.concatenate_strings(2)), W::LocalSet(local)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(local),
        code,
    );
    Ok(())
}

fn implies<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const QUERY: u32 = 2;
    const MATCH: u32 = 3;
    const POSITION: u32 = 4;
    let basic = linker.classes.load_builtin(BASIC);
    code.push(W::LocalGet(1));
    linker.type_test(basic, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    code.extend([W::LocalGet(1), W::Call(linker.object_class_function())]);
    field(class, MEMBER_CLASS, 0, code);
    code.extend([
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    field(class, ALL_ALLOWED, 0, code);
    code.extend([W::If(BlockType::Empty), W::I32Const(1), W::Return, W::End]);
    canonical_name(basic, 1, linker, code);
    code.push(W::LocalSet(QUERY));
    let get = virtual_call(MAP, "get", GET, linker)?;
    let imply = virtual_call(PERMISSION, "implies", IMPLIES, linker)?;
    let length = virtual_call(Builtin::String, "length", "()I", linker)?;
    let previous_dot = virtual_call(Builtin::String, "lastIndexOf", "(II)I", linker)?;
    let substring = virtual_call(
        Builtin::String,
        "substring",
        "(II)Ljava/lang/String;",
        linker,
    )?;
    let wildcard = concat::word("*", linker);
    let join = linker.concatenate_strings(2);

    field(class, CONTENTS, 0, code);
    code.extend([W::LocalGet(QUERY), W::Call(get)]);
    check_match(MATCH, imply, code);
    code.extend([
        W::LocalGet(QUERY),
        W::Call(length),
        W::LocalSet(POSITION),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(QUERY),
        W::I32Const(i32::from(b'.')),
        W::LocalGet(POSITION),
        W::I32Const(1),
        W::I32Sub,
        W::Call(previous_dot),
        W::LocalTee(POSITION),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
    ]);
    field(class, CONTENTS, 0, code);
    code.extend([
        W::LocalGet(QUERY),
        W::I32Const(0),
        W::LocalGet(POSITION),
        W::I32Const(1),
        W::I32Add,
        W::Call(substring),
        W::Call(wildcard),
        W::Call(join),
        W::Call(get),
    ]);
    check_match(MATCH, imply, code);
    code.extend([W::Br(0), W::End, W::End, W::I32Const(0)]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

fn check_match(local: u32, imply: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalTee(local),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(local),
        W::LocalGet(1),
        W::Call(imply),
        W::Return,
        W::End,
    ]);
}
