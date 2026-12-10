//! Combine property action grants indexed by name and wildcard prefixes.

use super::*;
use crate::wasm::bytecode::collections::Class::ConcurrentHashMap;

const MAP: Builtin = Builtin::Collections(ConcurrentHashMap);
const READ_ONLY: u32 = 0;
const CONTENTS: u32 = 1;
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PAIR: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const REPLACE: &str = "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/Object;)Z";

pub(in crate::wasm::bytecode::security_domain) const FIELDS: &[ValType] = &[PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Add,
    Implies,
    Elements,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::PropertyPermissionCollection, "<init>", "()V") => Self::Init,
        (Class::PropertyPermissionCollection, "add", ADD) => Self::Add,
        (Class::PropertyPermissionCollection, "implies", IMPLIES) => Self::Implies,
        (Class::PropertyPermissionCollection, "elements", ENUMERATION) => Self::Elements,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => {
                collection::allocate_map(class, 1, linker, code)?;
                store(class, CONTENTS, 0, W::LocalGet(1), code);
                Ok(vec![PAYLOAD])
            }
            Self::Add => add(class, linker, code),
            Self::Implies => check(class, linker, code),
            Self::Elements => {
                field(class, CONTENTS, 0, code);
                code.push(W::Call(virtual_call(MAP, "elements", ENUMERATION, linker)?));
                Ok(Vec::new())
            }
        }
    }
}

fn add<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const KEY: u32 = 2;
    const OLD: u32 = 3;
    const OLD_MASK: u32 = 4;
    const NEW_MASK: u32 = 5;
    const MERGED_MASK: u32 = 6;
    const REPLACEMENT: u32 = 7;
    let property = linker.builtin_instance(PROPERTY);
    let java8 = linker.classes.target_release() == 8;
    let absent = virtual_call(MAP, "putIfAbsent", PAIR, linker)?;
    let replace = virtual_call(MAP, "replace", REPLACE, linker)?;
    let base = base_constructor(property, linker)?;
    code.push(W::LocalGet(1));
    linker.type_test(property, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    collection::invalid(KEY, linker, code)?;
    code.push(W::End);
    field(class, READ_ONLY, 0, code);
    code.push(W::If(BlockType::Empty));
    error(
        Builtin::SecurityException,
        "attempt to add a Permission to a readonly PermissionCollection",
        linker,
        code,
    );
    code.push(W::End);
    field(property, NAME, 1, code);
    code.push(W::LocalSet(KEY));
    field(property, MASK, 1, code);
    code.extend([W::LocalSet(NEW_MASK), W::Loop(BlockType::Empty)]);
    field(class, CONTENTS, 0, code);
    code.extend([
        W::LocalGet(KEY),
        W::LocalGet(1),
        W::Call(absent),
        W::LocalTee(OLD),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    field(property, MASK, OLD, code);
    code.extend([
        W::LocalTee(OLD_MASK),
        W::LocalGet(NEW_MASK),
        W::I32Or,
        W::LocalSet(MERGED_MASK),
    ]);
    code.extend([
        W::LocalGet(OLD_MASK),
        W::LocalGet(if java8 { NEW_MASK } else { MERGED_MASK }),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    if !java8 {
        code.extend([
            W::LocalGet(MERGED_MASK),
            W::LocalGet(NEW_MASK),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::LocalSet(REPLACEMENT),
            W::Else,
        ]);
    }
    code.extend([
        W::StructNewDefault(property),
        W::LocalTee(REPLACEMENT),
        W::LocalGet(KEY),
        W::RefNull(NULL_REF),
        W::Call(base),
    ]);
    store(property, MASK, REPLACEMENT, W::LocalGet(MERGED_MASK), code);
    if !java8 {
        code.push(W::End);
    }
    field(class, CONTENTS, 0, code);
    code.extend([
        W::LocalGet(KEY),
        W::LocalGet(OLD),
        W::LocalGet(REPLACEMENT),
        W::Call(replace),
        W::I32Eqz,
        W::BrIf(0),
        W::End,
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}

fn check<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const KEY: u32 = 2;
    const MATCH: u32 = 3;
    const POSITION: u32 = 4;
    const REQUIRED: u32 = 5;
    const EFFECTIVE: u32 = 6;
    let property = linker.classes.load_builtin(PROPERTY);
    let get = virtual_call(MAP, "get", GET, linker)?;
    let count = virtual_call(Builtin::String, "length", "()I", linker)?;
    let find_dot = virtual_call(Builtin::String, "lastIndexOf", "(II)I", linker)?;
    let substring = virtual_call(
        Builtin::String,
        "substring",
        "(II)Ljava/lang/String;",
        linker,
    )?;
    let wildcard = concat::word("*", linker);
    let join = linker.concatenate_strings(2);

    reject_other(property, linker, code);
    field(property, MASK, 1, code);
    code.push(W::LocalSet(REQUIRED));
    field(class, CONTENTS, 0, code);
    code.extend([W::Call(wildcard), W::Call(get)]);
    include_mask(property, MATCH, EFFECTIVE, REQUIRED, code);
    field(property, NAME, 1, code);
    code.push(W::LocalSet(KEY));
    field(class, CONTENTS, 0, code);
    code.extend([W::LocalGet(KEY), W::Call(get)]);
    include_mask(property, MATCH, EFFECTIVE, REQUIRED, code);
    code.extend([
        W::LocalGet(KEY),
        W::Call(count),
        W::LocalSet(POSITION),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(KEY),
        W::I32Const(i32::from(b'.')),
        W::LocalGet(POSITION),
        W::I32Const(1),
        W::I32Sub,
        W::Call(find_dot),
        W::LocalTee(POSITION),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
    ]);
    field(class, CONTENTS, 0, code);
    code.extend([
        W::LocalGet(KEY),
        W::I32Const(0),
        W::LocalGet(POSITION),
        W::I32Const(1),
        W::I32Add,
        W::Call(substring),
        W::Call(wildcard),
        W::Call(join),
        W::Call(get),
    ]);
    include_mask(property, MATCH, EFFECTIVE, REQUIRED, code);
    code.extend([W::Br(0), W::End, W::End, W::I32Const(0)]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

fn include_mask(
    property: u32,
    matched: u32,
    effective: u32,
    required: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalTee(matched),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(property, MASK, matched, code);
    code.extend([
        W::LocalGet(effective),
        W::I32Or,
        W::LocalTee(effective),
        W::LocalGet(required),
        W::I32And,
        W::LocalGet(required),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::End,
    ]);
}
