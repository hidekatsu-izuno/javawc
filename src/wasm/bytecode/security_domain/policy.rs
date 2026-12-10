//! Policy identities and the no-permissions system policy in modern Java.

use wasm_encoder::BlockType;

use crate::java::classfile::{PUBLIC, STATIC};
use crate::wasm::bytecode::{
    concat::word,
    documents::virtual_call,
    exceptions::{self, PAYLOAD},
    instant::static_call,
    link::NULL_REF,
};

use super::{Builtin, Class, Linker, Read, Result, Seek, ValType, W};

pub(in crate::wasm::bytecode) const EMPTY_FIELD: &str = "UNSUPPORTED_EMPTY_COLLECTION";
pub(in crate::wasm::bytecode) const OBJECT_CONSTANTS: &[&str] = &[EMPTY_FIELD];
const OWNER: Builtin = Builtin::SecurityDomain(Class::Policy);
const COLLECTION: Builtin = Builtin::SecurityDomain(Class::PermissionCollection);
const GET: &str = "()Ljava/security/Policy;";
const DOMAIN_COLLECTION: &str =
    "(Ljava/security/ProtectionDomain;)Ljava/security/PermissionCollection;";
const IMPLIES: &str = "(Ljava/security/Permission;)Z";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Constructor,
    Global,
    Install,
    Empty,
    Domain,
    Implies,
    Noop,
    Missing,
    CollectionAdd,
    CollectionImplies,
    CollectionElements,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _descriptor => Self;
        (Class::Policy, "<init>", "()V") => Self::Constructor,
        (Class::Policy, "getPolicy", GET) => Self::Global,
        (Class::Policy, "setPolicy", "(Ljava/security/Policy;)V") => Self::Install,
        (Class::Policy, "getPermissions", "(Ljava/security/CodeSource;)Ljava/security/PermissionCollection;") => Self::Empty,
        (Class::Policy, "getPermissions", DOMAIN_COLLECTION) => Self::Domain,
        (Class::Policy, "implies", "(Ljava/security/ProtectionDomain;Ljava/security/Permission;)Z") => Self::Implies,
        (Class::Policy, "refresh", "()V") => Self::Noop,
        (Class::Policy, "getProvider", "()Ljava/security/Provider;") => Self::Missing,
        (Class::Policy, "getType", "()Ljava/lang/String;") => Self::Missing,
        (Class::Policy, "getParameters", "()Ljava/security/Policy$Parameters;") => Self::Missing,
        (Class::EmptyPolicyPermissions, "add", "(Ljava/security/Permission;)V") => Self::CollectionAdd,
        (Class::EmptyPolicyPermissions, "implies", IMPLIES) => Self::CollectionImplies,
        (Class::EmptyPolicyPermissions, "elements", "()Ljava/util/Enumeration;") => Self::CollectionElements,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Global | Self::Install) {
                STATIC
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
        let legacy = linker.classes.target_release() < 25;
        match self {
            Self::Constructor | Self::Noop => {}
            Self::Global => {
                let slot = linker.system_policy();
                let runtime = linker.builtin_instance(Class::DefaultPolicy.builtin());
                code.extend([
                    W::GlobalGet(slot),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::StructNewDefault(runtime),
                    W::GlobalSet(slot),
                    W::End,
                    W::GlobalGet(slot),
                ]);
            }
            Self::Install if legacy => {
                code.extend([W::LocalGet(0), W::GlobalSet(linker.system_policy())])
            }
            Self::Install => exceptions::throw_new_with_message(
                linker.exception(Builtin::UnsupportedOperationException),
                W::Call(word(
                    "Setting a system-wide Policy object is not supported",
                    linker,
                )),
                code,
            ),
            Self::Missing => code.push(W::RefNull(NULL_REF)),
            Self::Empty | Self::Domain => empty_collection(linker, code),
            Self::Implies if legacy => {
                let get = virtual_call(OWNER, "getPermissions", DOMAIN_COLLECTION, linker)?;
                let implies = virtual_call(COLLECTION, "implies", IMPLIES, linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(get),
                    W::LocalTee(3),
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(0),
                    W::Else,
                    W::LocalGet(3),
                    W::LocalGet(2),
                    W::Call(implies),
                    W::End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Implies | Self::CollectionImplies => code.push(W::I32Const(0)),
            Self::CollectionAdd => exceptions::throw_new_with_message(
                linker.exception(Builtin::SecurityException),
                W::Call(word(
                    "attempt to add a Permission to a readonly Permissions object",
                    linker,
                )),
                code,
            ),
            Self::CollectionElements => {
                let collections =
                    Builtin::Collections(super::super::collections::Class::Collections);
                code.push(W::Call(static_call(
                    class,
                    collections,
                    "emptyEnumeration",
                    "()Ljava/util/Enumeration;",
                    linker,
                )?));
            }
        }
        Ok(vec![])
    }
}

fn empty_collection<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let slot = linker.object_constant(OWNER, EMPTY_FIELD);
    code.extend([
        W::Call(linker.initialize(slot.owner)),
        W::GlobalGet(slot.index),
    ]);
}

pub(in crate::wasm::bytecode) fn empty_value<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let empty = linker.builtin_instance(Class::EmptyPolicyPermissions.builtin());
    let read_only = i32::from(linker.classes.target_release() >= 25);
    code.extend([W::I32Const(read_only), W::StructNew(empty)]);
}
