//! Convert symbolic POSIX modes and capture immutable file-creation attributes.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, BRIDGE, PUBLIC, STATIC, SYNTHETIC},
    wasm::bytecode::{
        Body, collections,
        concat::word,
        documents::{field, nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        link::Linker,
        standard,
    },
};

use super::{Class, attributes::PERMISSIONS, cast, input};

const PERMISSION: Builtin = Builtin::NioPath(Class::PosixPermission);
const ATTRIBUTE: Builtin = Builtin::NioPath(Class::PosixPermissionAttribute);
const ENUM_SET: Builtin = Builtin::Collections(collections::Class::EnumSet);
const SET: Builtin = Builtin::Collections(collections::Class::Set);
const HASH_SET: Builtin = Builtin::Collections(collections::Class::HashSet);
const COLLECTIONS: Builtin = Builtin::Collections(collections::Class::Collections);
const ITERATOR: Builtin = Builtin::Collections(collections::Class::Iterator);
const LETTERS: &[u8; 9] = b"rwxrwxrwx";
const FROM: &str = "(Ljava/lang/String;)Ljava/util/Set;";
const TO: &str = "(Ljava/util/Set;)Ljava/lang/String;";
const AS_ATTRIBUTE: &str = "(Ljava/util/Set;)Ljava/nio/file/attribute/FileAttribute;";
const VALUE: &str = "()Ljava/util/Set;";
const OBJECT: &str = "()Ljava/lang/Object;";
const NAME: &str = "()Ljava/lang/String;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Parse,
    Format,
    Snapshot,
    Abstract,
    Name,
    Value,
    BridgeValue,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::PosixPermissions, "fromString", FROM) => Self::Parse,
        (Class::PosixPermissions, "toString", TO) => Self::Format,
        (Class::PosixPermissions, "asFileAttribute", AS_ATTRIBUTE) => Self::Snapshot,
        (Class::FileAttribute, "name", NAME) => Self::Abstract,
        (Class::FileAttribute, "value", OBJECT) => Self::Abstract,
        (Class::PosixPermissionAttribute, "name", NAME) => Self::Name,
        (Class::PosixPermissionAttribute, "value", VALUE) => Self::Value,
        (Class::PosixPermissionAttribute, "value", OBJECT) => Self::BridgeValue,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Parse | Self::Format | Self::Snapshot => STATIC,
                Self::Abstract => ABSTRACT,
                Self::BridgeValue => SYNTHETIC | BRIDGE,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Parse => parse(linker, &mut code)?,
            Self::Format => format(linker, &mut code)?,
            Self::Snapshot => snapshot(linker, &mut code)?,
            Self::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::Name => {
                code.push(W::Call(word("posix:permissions", linker)));
                Vec::new()
            }
            Self::Value | Self::BridgeValue => {
                let class = linker.classes.load_builtin(ATTRIBUTE);
                field(class, 0, 0, &mut code);
                let wrap = input::call(
                    COLLECTIONS,
                    "unmodifiableSet",
                    "(Ljava/util/Set;)Ljava/util/Set;",
                    linker,
                )?;
                code.push(W::Call(wrap));
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn parse<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const MODE: u32 = 1;
    const RESULT: u32 = 2;
    const UNIT: u32 = 3;
    check_input("String.length()", "perms", linker, code);
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.push(W::Block(BlockType::Empty));
    code.extend(standard::text(0, string, chars));
    code.extend([
        W::LocalTee(MODE),
        cast(chars),
        W::ArrayLen,
        W::I32Const(LETTERS.len() as i32),
        W::I32Ne,
        W::BrIf(0),
    ]);
    let permission = linker.classes.load_builtin(PERMISSION);
    let (_, mirror) = linker.class_mirror(permission);
    let none = input::call(
        ENUM_SET,
        "noneOf",
        "(Ljava/lang/Class;)Ljava/util/EnumSet;",
        linker,
    )?;
    let add = virtual_call(ENUM_SET, "add", "(Ljava/lang/Object;)Z", linker)?;
    code.extend([W::Call(mirror), W::Call(none), W::LocalSet(RESULT)]);
    for (index, (&name, &letter)) in PERMISSIONS.iter().zip(LETTERS).enumerate() {
        let value = linker.object_constant(PERMISSION, name);
        code.extend([
            W::LocalGet(MODE),
            cast(chars),
            W::I32Const(index as i32),
            W::ArrayGetU(chars),
            W::LocalTee(UNIT),
            W::I32Const(i32::from(letter)),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::Call(linker.initialize(value.owner)),
            W::LocalGet(RESULT),
            W::GlobalGet(value.index),
            W::Call(add),
            W::Drop,
            W::Else,
            W::LocalGet(UNIT),
            W::I32Const(i32::from(b'-')),
            W::I32Ne,
            W::BrIf(1),
            W::End,
        ]);
    }
    code.extend([W::LocalGet(RESULT), W::Return, W::End]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(word("Invalid mode", linker)),
        code,
    );
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

fn format<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    check_input("java.util.Set.contains(Object)", "perms", linker, code);
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let contains = virtual_call(SET, "contains", "(Ljava/lang/Object;)Z", linker)?;
    for (&name, &letter) in PERMISSIONS.iter().zip(LETTERS) {
        let value = linker.object_constant(PERMISSION, name);
        code.extend([
            W::I32Const(i32::from(letter)),
            W::I32Const(i32::from(b'-')),
            W::Call(linker.initialize(value.owner)),
            W::LocalGet(0),
            W::GlobalGet(value.index),
            W::Call(contains),
            W::Select,
        ]);
    }
    code.extend([
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: LETTERS.len() as u32,
        },
        W::StructNew(string),
    ]);
    Ok(Vec::new())
}

fn snapshot<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const COPY: u32 = 1;
    const ITER: u32 = 2;
    const ELEMENT: u32 = 3;
    check_input("java.util.Collection.size()", "c", linker, code);
    let (hash_set, init) = input::construct(HASH_SET, "(Ljava/util/Collection;)V", linker)?;
    let iter = virtual_call(HASH_SET, "iterator", "()Ljava/util/Iterator;", linker)?;
    let has = virtual_call(ITERATOR, "hasNext", "()Z", linker)?;
    let next = virtual_call(ITERATOR, "next", OBJECT, linker)?;
    let permission = linker.classes.load_builtin(PERMISSION);
    code.extend([
        W::StructNewDefault(hash_set),
        W::LocalTee(COPY),
        W::LocalGet(0),
        W::Call(init),
        W::LocalGet(COPY),
        W::Call(iter),
        W::LocalSet(ITER),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ITER),
        W::Call(has),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(ITER),
        W::Call(next),
        W::LocalSet(ELEMENT),
    ]);
    nonnull(ELEMENT, linker, code);
    code.push(W::LocalGet(ELEMENT));
    linker.checked_cast(permission, ELEMENT, code);
    code.extend([
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(COPY),
        W::StructNew(linker.builtin_instance(ATTRIBUTE)),
    ]);
    Ok(vec![PAYLOAD; 3])
}

fn check_input<R: Read + Seek>(
    operation: &str,
    parameter: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let release = linker.classes.target_release();
    if release < 17 {
        nonnull(0, linker, code);
        return;
    }
    let parameter = if release <= 17 {
        "<parameter1>"
    } else {
        parameter
    };
    let message = format!("Cannot invoke \"{operation}\" because \"{parameter}\" is null");
    code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(word(&message, linker)),
        code,
    );
    code.push(W::End);
}

pub(super) fn class_signature(owner: &str) -> Option<&'static str> {
    match owner {
        "java/nio/file/attribute/FileAttribute" => Some("<T:Ljava/lang/Object;>Ljava/lang/Object;"),
        "java/nio/file/attribute/PosixFilePermissions$1" => Some(
            "Ljava/lang/Object;Ljava/nio/file/attribute/FileAttribute<Ljava/util/Set<Ljava/nio/file/attribute/PosixFilePermission;>;>;",
        ),
        _ => None,
    }
}

pub(super) fn signature(owner: &str, name: &str, descriptor: &str) -> Option<&'static str> {
    match (owner, name, descriptor) {
        ("java/nio/file/attribute/PosixFilePermissions", "fromString", FROM) => Some(
            "(Ljava/lang/String;)Ljava/util/Set<Ljava/nio/file/attribute/PosixFilePermission;>;",
        ),
        ("java/nio/file/attribute/PosixFilePermissions", "toString", TO) => Some(
            "(Ljava/util/Set<Ljava/nio/file/attribute/PosixFilePermission;>;)Ljava/lang/String;",
        ),
        ("java/nio/file/attribute/PosixFilePermissions", "asFileAttribute", AS_ATTRIBUTE) => Some(
            "(Ljava/util/Set<Ljava/nio/file/attribute/PosixFilePermission;>;)Ljava/nio/file/attribute/FileAttribute<Ljava/util/Set<Ljava/nio/file/attribute/PosixFilePermission;>;>;",
        ),
        ("java/nio/file/attribute/FileAttribute", "value", OBJECT) => Some("()TT;"),
        ("java/nio/file/attribute/PosixFilePermissions$1", "value", VALUE) => {
            Some("()Ljava/util/Set<Ljava/nio/file/attribute/PosixFilePermission;>;")
        }
        _ => None,
    }
}
