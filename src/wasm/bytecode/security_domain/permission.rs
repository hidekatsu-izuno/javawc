//! Java permission values and their name-based implication rules.

mod collection;
mod file;
mod jmx;
mod property;
mod socket;

use super::*;
use crate::{
    java::classfile::ABSTRACT,
    wasm::bytecode::{concat, documents::cast, exceptions},
};

const PERMISSION: Builtin = Builtin::SecurityDomain(Class::Permission);
const BASIC: Builtin = Builtin::SecurityDomain(Class::BasicPermission);
const NAME: u32 = 0;
const PATH: u32 = 1;
const WILDCARD: u32 = 2;
const EXIT_VM: u32 = 3;

pub(super) const PERMISSION_FIELDS: &[ValType] = &[PAYLOAD];
pub(super) const BASIC_FIELDS: &[ValType] = &[PAYLOAD, ValType::I32, ValType::I32];
pub(super) use collection::{BASE_FIELDS as COLLECTION_FIELDS, FIELDS as BASIC_COLLECTION_FIELDS};
pub(super) use file::{COLLECTION_STORAGE as FILE_COLLECTION_FIELDS, FIELDS as FILE_FIELDS};
pub(super) use property::{
    COLLECTION_STORAGE as PROPERTY_COLLECTION_FIELDS, FIELDS as PROPERTY_FIELDS,
};

const TEXT: &str = "()Ljava/lang/String;";
const STRING: &str = "(Ljava/lang/String;)V";
const STRINGS: &str = "(Ljava/lang/String;Ljava/lang/String;)V";
const OBJECT: &str = "(Ljava/lang/Object;)V";
pub(super) const EQUALS: &str = "(Ljava/lang/Object;)Z";
pub(super) const IMPLIES: &str = "(Ljava/security/Permission;)Z";
const ADD: &str = "(Ljava/security/Permission;)V";
const COLLECTION: &str = "()Ljava/security/PermissionCollection;";
const ENUMERATION: &str = "()Ljava/util/Enumeration;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract,
    InitPermission,
    InitBasic(bool),
    InitNamed { actions: bool, management: bool },
    Name,
    Guard,
    Implies,
    Equals,
    Hash,
    Actions,
    Text,
    NewCollection(bool),
    Collection(collection::Method),
    Property(property::Method),
    File(file::Method),
    Jmx(jmx::Method),
    Socket(socket::Method),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Guard, "checkGuard", OBJECT) => Self::Abstract,
        (Class::Permission, "<init>", STRING) => Self::InitPermission,
        (Class::Permission, "getName", TEXT) => Self::Name,
        (Class::Permission, "checkGuard", OBJECT) => Self::Guard,
        (Class::Permission, "implies", IMPLIES) => Self::Abstract,
        (Class::Permission, "equals", EQUALS) => Self::Abstract,
        (Class::Permission, "hashCode", "()I") => Self::Abstract,
        (Class::Permission, "getActions", TEXT) => Self::Abstract,
        (Class::Permission, "toString", TEXT) => Self::Text,
        (Class::Permission, "newPermissionCollection", COLLECTION) => Self::NewCollection(false),
        (Class::LinkPermission | Class::ManagementPermission, "<init>", STRING | STRINGS) => Self::InitNamed {
            actions: descriptor == STRINGS,
            management: class == Class::ManagementPermission,
        },
        (Class::BasicPermission | Class::SecurityPermission | Class::RuntimePermission | Class::ReflectPermission | Class::NetPermission | Class::SslPermission | Class::SerializablePermission, "<init>", STRING | STRINGS) => Self::InitBasic(descriptor == STRINGS),
        (Class::BasicPermission, "implies", IMPLIES) => Self::Implies,
        (Class::BasicPermission, "equals", EQUALS) => Self::Equals,
        (Class::BasicPermission, "hashCode", "()I") => Self::Hash,
        (Class::BasicPermission, "getActions", TEXT) => Self::Actions,
        (Class::BasicPermission, "newPermissionCollection", COLLECTION) => Self::NewCollection(true),
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
            .or_else(|| {
                collection::Method::operation(class, name, descriptor).map(Self::Collection)
            })
            .or_else(|| property::Method::find(class, name, descriptor).map(Self::Property))
            .or_else(|| socket::Method::operation(class, name, descriptor).map(Self::Socket))
            .or_else(|| jmx::Method::operation(class, name, descriptor).map(Self::Jmx))
            .or_else(|| file::Method::find(class, name, descriptor).map(Self::File))
    }

    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(collection::Method::operation_signatures(class))
            .chain(property::Method::signatures(class))
            .chain(jmx::Method::operation_signatures(class))
            .chain(file::Method::signatures(class))
            .chain(socket::Method::operation_signatures(class))
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Name => PUBLIC | FINAL,
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::Collection(method) => method.access(),
            _ => PUBLIC,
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
            Self::InitPermission => store(class, NAME, 0, W::LocalGet(1), code),
            Self::InitBasic(actions) => return initialize_basic(class, actions, linker, code),
            Self::InitNamed {
                actions,
                management,
            } => {
                let locals = initialize_basic(class, actions, linker, code)?;
                let names = if management {
                    ["control", "monitor"]
                } else {
                    ["hard", "symbolic"]
                };
                for allowed in names {
                    code.extend([
                        W::LocalGet(1),
                        W::Call(concat::word(allowed, linker)),
                        W::Call(linker.string_equals()),
                    ]);
                }
                code.extend([W::I32Or, W::I32Eqz, W::If(BlockType::Empty)]);
                named_error(management, 1, "name", linker, code);
                code.push(W::End);
                if actions {
                    let length = virtual_call(Builtin::String, "length", "()I", linker)?;
                    code.extend([
                        W::LocalGet(2),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(2),
                        W::Call(length),
                        W::If(BlockType::Empty),
                    ]);
                    named_error(management, 2, "actions", linker, code);
                    code.extend([W::End, W::End]);
                }
                return Ok(locals);
            }
            Self::Name => field(class, NAME, 0, code),
            Self::Guard => {
                if linker.classes.target_release() >= 24 {
                    error(
                        Builtin::SecurityException,
                        "checking permissions is not supported",
                        linker,
                        code,
                    );
                }
            }
            Self::Implies | Self::Equals => {
                reject_different_class(linker, code);
                if matches!(self, Self::Equals) {
                    let permission = linker.classes.load_builtin(PERMISSION);
                    field(permission, NAME, 0, code);
                    field(permission, NAME, 1, code);
                    code.push(W::Call(linker.string_equals()));
                } else {
                    imply(class, linker, code)?;
                }
            }
            Self::Hash => {
                field(class, NAME, 0, code);
                code.push(W::Call(virtual_call(
                    Builtin::String,
                    "hashCode",
                    "()I",
                    linker,
                )?));
            }
            Self::Actions => code.push(W::Call(concat::word("", linker))),
            Self::Text => return permission_text(class, linker, code),
            Self::NewCollection(true) => {
                code.extend([W::LocalGet(0), W::Call(linker.object_class_function())]);
                collection::create(1, linker, code)?;
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::NewCollection(false) => code.push(W::RefNull(NULL_REF)),
            Self::Collection(method) => return method.emit(class, linker, code),
            Self::Property(method) => return method.emit(class, linker, code),
            Self::Jmx(method) => return method.emit(class, linker, code),
            Self::File(method) => return method.emit(class, linker, code),
            Self::Socket(method) => return method.emit(class, linker, code),
        }
        Ok(Vec::new())
    }
}

fn reject_different_class<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let get_class = linker.object_class_function();
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(get_class),
        W::LocalGet(1),
        W::Call(get_class),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
}

fn named_error<R: Read + Seek>(
    management: bool,
    argument: u32,
    label: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if management {
        exceptions::throw_new_with_detail(
            linker.exception(Builtin::IllegalArgumentException),
            [
                W::Call(concat::word(&format!("{label}: "), linker)),
                W::LocalGet(argument),
                W::Call(linker.concatenate_strings(2)),
            ],
            code,
        );
    } else {
        error(
            Builtin::IllegalArgumentException,
            &format!("invalid link permission {label}"),
            linker,
            code,
        );
    }
}

pub(in crate::wasm::bytecode) fn initialize_basic<R: Read + Seek>(
    class: u32,
    actions: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let length = if actions { 3 } else { 2 };
    let count = virtual_call(Builtin::String, "length", "()I", linker)?;
    let ends = virtual_call(Builtin::String, "endsWith", "(Ljava/lang/String;)Z", linker)?;
    let substring = virtual_call(
        Builtin::String,
        "substring",
        "(II)Ljava/lang/String;",
        linker,
    )?;
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    error(
        Builtin::NullPointerException,
        "name can't be null",
        linker,
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(1),
        W::Call(count),
        W::LocalTee(length),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    error(
        Builtin::IllegalArgumentException,
        "name can't be empty",
        linker,
        code,
    );
    code.push(W::End);
    store(class, NAME, 0, W::LocalGet(1), code);
    code.extend([
        W::LocalGet(1),
        W::Call(concat::word("exitVM", linker)),
        W::Call(linker.string_equals()),
        W::If(BlockType::Empty),
    ]);
    store(class, EXIT_VM, 0, W::I32Const(1), code);
    store(class, WILDCARD, 0, W::I32Const(1), code);
    let exit_path = concat::word("exitVM.", linker);
    store(class, PATH, 0, W::Call(exit_path), code);
    code.extend([
        W::Else,
        W::LocalGet(1),
        W::Call(concat::word("*", linker)),
        W::Call(linker.string_equals()),
        W::LocalGet(1),
        W::Call(concat::word(".*", linker)),
        W::Call(ends),
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    store(class, WILDCARD, 0, W::I32Const(1), code);
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(1),
        W::I32Const(0),
        W::LocalGet(length),
        W::I32Const(1),
        W::I32Sub,
        W::Call(substring),
        set(class, PATH),
        W::Else,
    ]);
    store(class, PATH, 0, W::LocalGet(1), code);
    code.extend([W::End, W::End]);
    Ok(vec![ValType::I32])
}

fn imply<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let length = virtual_call(Builtin::String, "length", "()I", linker)?;
    let starts = virtual_call(
        Builtin::String,
        "startsWith",
        "(Ljava/lang/String;)Z",
        linker,
    )?;
    field(class, WILDCARD, 0, code);
    code.push(W::If(BlockType::Result(ValType::I32)));
    field(class, WILDCARD, 1, code);
    code.push(W::I32Eqz);
    code.push(W::If(BlockType::Empty));
    field(class, PATH, 1, code);
    code.push(W::Call(length));
    field(class, PATH, 0, code);
    code.extend([
        W::Call(length),
        W::I32LeS,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::End,
    ]);
    field(class, PATH, 1, code);
    field(class, PATH, 0, code);
    code.extend([W::Call(starts), W::Else]);
    field(class, WILDCARD, 1, code);
    code.push(W::If(BlockType::Result(ValType::I32)));
    code.extend([W::I32Const(0), W::Else]);
    field(class, PATH, 0, code);
    field(class, PATH, 1, code);
    code.extend([W::Call(linker.string_equals()), W::End, W::End]);
    Ok(())
}

fn permission_text<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const NAME_LOCAL: u32 = 1;
    const ACTIONS: u32 = 2;
    let name = virtual_call(Builtin::Class, "getName", TEXT, linker)?;
    let actions = virtual_call(PERMISSION, "getActions", TEXT, linker)?;
    let empty = virtual_call(Builtin::String, "isEmpty", "()Z", linker)?;
    field(class, NAME, 0, code);
    code.extend([
        W::LocalSet(NAME_LOCAL),
        W::LocalGet(0),
        W::Call(actions),
        W::LocalSet(ACTIONS),
        W::Call(concat::word("(\"", linker)),
        W::LocalGet(0),
        W::Call(linker.object_class_function()),
        W::Call(name),
        W::Call(concat::word("\" \"", linker)),
    ]);
    concat::object_string(NAME_LOCAL, linker, code)?;
    code.extend([
        W::Call(concat::word("\"", linker)),
        W::LocalGet(ACTIONS),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(ACTIONS),
        W::Call(empty),
        W::End,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word(")", linker)),
        W::Else,
        W::Call(concat::word(" \"", linker)),
        W::LocalGet(ACTIONS),
        W::Call(concat::word("\")", linker)),
        W::Call(linker.concatenate_strings(3)),
        W::End,
        W::Call(linker.concatenate_strings(6)),
    ]);
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn error<R: Read + Seek>(
    class: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let message = W::Call(concat::word(message, linker));
    exceptions::throw_new_with_message(linker.exception(class), message, code);
}

fn canonical_name<R: Read + Seek>(
    basic: u32,
    permission: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(basic, EXIT_VM, permission, code);
    code.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("exitVM.*", linker)),
        W::Else,
    ]);
    field(basic, NAME, permission, code);
    code.push(W::End);
}

pub(super) fn set(class: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index,
    }
}

pub(super) fn store(
    class: u32,
    slot: u32,
    object: u32,
    value: W<'static>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(object), cast(class), value, set(class, slot)]);
}
