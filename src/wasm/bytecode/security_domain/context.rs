//! Access-control snapshots and explicit protection-domain permission checks.

use super::{
    permission::{EQUALS, IMPLIES, error, set, store},
    *,
};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        Value, collections, concat,
        documents::{cast, nonnull},
        exceptions,
    },
};

const KIND: Builtin = Builtin::SecurityDomain(Class::AccessContext);
const DOMAIN: Builtin = Builtin::SecurityDomain(Class::ProtectionDomain);
const ERROR: Builtin = Builtin::SecurityDomain(Class::AccessException);
const PERMISSIONS: Builtin = Builtin::SecurityDomain(Class::PermissionCollection);
const LIST: Builtin = Builtin::Collections(collections::Class::List);
const ARRAY_LIST: Builtin = Builtin::Collections(collections::Class::ArrayList);
const DOMAINS: u32 = 0;
const COMBINER: u32 = 1;
const PERMISSION_SLOT: u32 = exceptions::THROWABLE_FIELDS.len() as u32;
const CODE_SOURCE: u32 = 0;
const LOADER: u32 = 1;
const DOMAIN_PERMISSIONS: u32 = 2;
const PRINCIPALS: u32 = 3;
const STATIC_ONLY: u32 = 4;
const DOMAINS_ARG: &str = "([Ljava/security/ProtectionDomain;)V";
const COMBINE: &str = "([Ljava/security/ProtectionDomain;[Ljava/security/ProtectionDomain;)[Ljava/security/ProtectionDomain;";
const COMBINER_ARG: &str = "(Ljava/security/AccessControlContext;Ljava/security/DomainCombiner;)V";
const TWO: &str = "(Ljava/security/CodeSource;Ljava/security/PermissionCollection;)V";
const FOUR: &str = "(Ljava/security/CodeSource;Ljava/security/PermissionCollection;Ljava/lang/ClassLoader;[Ljava/security/Principal;)V";
const CONTEXT: &str = "()Ljava/security/AccessControlContext;";
const CHECK: &str = "(Ljava/security/Permission;)V";
const MESSAGE: &str = "(Ljava/lang/String;)V";
const PLURAL: &str = "(Ljava/lang/String;Ljava/security/Permission;)V";
const DOMAIN_ARRAY: &str = "[Ljava/security/ProtectionDomain;";
const PRINCIPAL_ARRAY: &str = "[Ljava/security/Principal;";
const GET: &str = "(I)Ljava/lang/Object;";
const ADD: &str = "(Ljava/lang/Object;)Z";
const ALL: &str = "(Ljava/util/Collection;)Z";

pub(super) const DOMAIN_FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32];
pub(super) const CONTEXT_FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD];
pub(super) const EXCEPTION_FIELDS: &[ValType] = &[PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    DomainInit(bool),
    DomainPermissions,
    DomainStatic,
    DomainImplies,
    DomainPrincipals,
    Init,
    Combine,
    GetCombiner,
    Check,
    Equal,
    Hash,
    CombineAbstract,
    ExceptionInit(bool),
    GetPermission,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::ProtectionDomain, "<init>", TWO | FOUR) => Self::DomainInit(descriptor == FOUR),
        (Class::ProtectionDomain, "getPermissions", "()Ljava/security/PermissionCollection;") => Self::DomainPermissions,
        (Class::ProtectionDomain, "staticPermissionsOnly", "()Z") => Self::DomainStatic,
        (Class::ProtectionDomain, "implies", IMPLIES) => Self::DomainImplies,
        (Class::ProtectionDomain, "getPrincipals", "()[Ljava/security/Principal;") => Self::DomainPrincipals,
        (Class::AccessContext, "<init>", DOMAINS_ARG) => Self::Init,
        (Class::AccessContext, "<init>", COMBINER_ARG) => Self::Combine,
        (Class::AccessContext, "getDomainCombiner", "()Ljava/security/DomainCombiner;") => Self::GetCombiner,
        (Class::AccessContext, "checkPermission", CHECK) => Self::Check,
        (Class::AccessContext, "equals", EQUALS) => Self::Equal,
        (Class::AccessContext, "hashCode", "()I") => Self::Hash,
        (Class::DomainCombiner, "combine", COMBINE) => Self::CombineAbstract,
        (Class::AccessException, "<init>", MESSAGE | PLURAL) => Self::ExceptionInit(descriptor == PLURAL),
        (Class::AccessException, "getPermission", "()Ljava/security/Permission;") => Self::GetPermission,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::CombineAbstract => ABSTRACT,
                Self::DomainPermissions | Self::DomainStatic | Self::DomainPrincipals => FINAL,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::DomainInit(full) => return domain_init(class, full, linker, code),
            Self::DomainPermissions => field(class, DOMAIN_PERMISSIONS, 0, code),
            Self::DomainStatic => field(class, STATIC_ONLY, 0, code),
            Self::DomainImplies => {
                field(class, DOMAIN_PERMISSIONS, 0, code);
                code.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(0),
                    W::Else,
                ]);
                code.extend([
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::Call(virtual_call(PERMISSIONS, "implies", IMPLIES, linker)?),
                    W::End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::DomainPrincipals => {
                let array = linker.classes.load(PRINCIPAL_ARRAY)?;
                field(class, PRINCIPALS, 0, code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::I32Const(0),
                    W::ArrayNewDefault(array),
                    W::Else,
                    W::LocalGet(1),
                ]);
                copy_certificates(array, 1, code);
                code.push(W::End);
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Init => return context_init(class, linker, code),
            Self::Combine => {
                nonnull(1, linker, code);
                code.extend([W::LocalGet(0), cast(class)]);
                field(class, DOMAINS, 1, code);
                code.push(set(class, DOMAINS));
                store(class, COMBINER, 0, W::LocalGet(2), code);
            }
            Self::GetCombiner => field(class, COMBINER, 0, code),
            Self::Check => return check(class, linker, code),
            Self::Equal => return equals(class, linker, code),
            Self::Hash => return hash(class, linker, code),
            Self::CombineAbstract => code.push(W::Unreachable),
            Self::ExceptionInit(with_permission) => {
                store(class, exceptions::DETAIL_FIELD, 0, W::LocalGet(1), code);
                store(
                    class,
                    exceptions::FLAGS_FIELD,
                    0,
                    W::I32Const(exceptions::CAUSE_LOCKED),
                    code,
                );
                if with_permission {
                    store(class, PERMISSION_SLOT, 0, W::LocalGet(2), code);
                }
            }
            Self::GetPermission => field(class, PERMISSION_SLOT, 0, code),
        }
        Ok(Vec::new())
    }
}

fn domain_init<R: Read + Seek>(
    class: u32,
    full: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    store(class, CODE_SOURCE, 0, W::LocalGet(1), code);
    store(class, DOMAIN_PERMISSIONS, 0, W::LocalGet(2), code);
    code.extend([
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(2),
        W::Call(virtual_call(PERMISSIONS, "setReadOnly", "()V", linker)?),
        W::End,
    ]);
    if full {
        store(class, LOADER, 0, W::LocalGet(3), code);
        let array = linker.classes.load(PRINCIPAL_ARRAY)?;
        code.extend([W::LocalGet(0), cast(class), W::LocalGet(4)]);
        copy_certificates(array, 5, code);
        code.push(set(class, PRINCIPALS));
        Ok(vec![PAYLOAD; 2])
    } else {
        store(class, STATIC_ONLY, 0, W::I32Const(1), code);
        Ok(Vec::new())
    }
}

fn context_init<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const RESULT: u32 = 2;
    const ITEM: u32 = 3;
    const INDEX: u32 = 4;
    let array = linker.classes.load(DOMAIN_ARRAY)?;
    let contains = virtual_call(LIST, "contains", ADD, linker)?;
    let add = virtual_call(LIST, "add", ADD, linker)?;
    nonnull(1, linker, code);
    create_list(RESULT, class, linker, code)?;
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalTee(ITEM),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(RESULT),
        W::LocalGet(ITEM),
        W::Call(contains),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(RESULT),
        W::LocalGet(ITEM),
        W::Call(add),
        W::Drop,
        W::End,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    store(class, DOMAINS, 0, W::LocalGet(RESULT), code);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

fn create_list<R: Read + Seek>(
    local: u32,
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let list = linker.builtin_instance(ARRAY_LIST);
    let init = linker
        .construct(
            caller,
            &MethodRef {
                class: ARRAY_LIST.name().into(),
                name: "<init>".into(),
                descriptor: "()V".into(),
            },
            list,
            list,
        )?
        .expect("ArrayList constructor");
    code.extend([W::StructNewDefault(list), W::LocalTee(local), W::Call(init)]);
    Ok(())
}

fn first_domains(class: u32, receiver: u32, local: u32, code: &mut Vec<W<'static>>) {
    field(class, DOMAINS, receiver, code);
    code.extend([
        W::LocalSet(local),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
}

fn domain_item<R: Read + Seek>(
    list: u32,
    index: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let size = virtual_call(LIST, "size", "()I", linker)?;
    let get = virtual_call(LIST, "get", GET, linker)?;
    code.extend([
        W::LocalGet(index),
        W::LocalGet(list),
        W::Call(size),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(list),
        W::LocalGet(index),
        W::Call(get),
    ]);
    Ok(())
}

fn next_domain(index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

fn check<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if linker.classes.target_release() >= 24 {
        let message = W::Call(concat::word(
            "checking permissions is not supported",
            linker,
        ));
        failure(message, W::RefNull(NULL_REF), linker, code);
        return Ok(Vec::new());
    }
    const DOMAIN_LIST: u32 = 2;
    const TEXT: u32 = 3;
    const INDEX: u32 = 4;
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    error(
        Builtin::NullPointerException,
        "permission can't be null",
        linker,
        code,
    );
    code.push(W::End);
    first_domains(class, 0, DOMAIN_LIST, code);
    domain_item(DOMAIN_LIST, INDEX, linker, code)?;
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(DOMAIN, "implies", IMPLIES, linker)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(concat::word("access denied ", linker)),
        W::LocalGet(1),
        W::Call(linker.object_to_string()?),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(TEXT),
    ]);
    failure(W::LocalGet(TEXT), W::LocalGet(1), linker, code);
    code.push(W::End);
    next_domain(INDEX, code);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
}

fn failure<R: Read + Seek>(
    text: W<'static>,
    permission: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.exception(ERROR);
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        text,
        W::I32Const(exceptions::CAUSE_LOCKED),
        W::RefNull(NULL_REF),
        permission,
        W::StructNew(class),
        W::Throw(exceptions::TAG),
    ]);
}

fn equals<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let all = virtual_call(LIST, "containsAll", ALL, linker)?;
    let combiner_eq = linker.call(
        class,
        &MethodRef {
            class: Builtin::Objects.name().into(),
            name: "equals".into(),
            descriptor: "(Ljava/lang/Object;Ljava/lang/Object;)Z".into(),
        },
        false,
    )?;
    code.push(W::LocalGet(1));
    linker.type_test(class, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    for (left, right) in [(0, 1), (1, 0)] {
        field(class, DOMAINS, left, code);
        field(class, DOMAINS, right, code);
        code.extend([
            W::Call(all),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    }
    field(class, COMBINER, 0, code);
    field(class, COMBINER, 1, code);
    code.push(W::Call(combiner_eq));
    Ok(Vec::new())
}

fn hash<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const DOMAIN_LIST: u32 = 1;
    const INDEX: u32 = 2;
    const HASH: u32 = 3;
    first_domains(class, 0, DOMAIN_LIST, code);
    code.push(W::LocalGet(HASH));
    domain_item(DOMAIN_LIST, INDEX, linker, code)?;
    code.extend([
        W::Call(virtual_call(Builtin::Object, "hashCode", "()I", linker)?),
        W::I32Xor,
        W::LocalSet(HASH),
    ]);
    next_domain(INDEX, code);
    code.push(W::LocalGet(HASH));
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
}

pub(in crate::wasm::bytecode) fn controller_get<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let context = linker.builtin_instance(KIND);
    let domain = linker.builtin_instance(DOMAIN);
    let cached = linker.global(Value::Ref(context));
    code.extend([W::GlobalGet(cached), W::RefIsNull, W::If(BlockType::Empty)]);
    create_list(1, caller, linker, code)?;
    code.extend([
        W::LocalGet(1),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I32Const(1),
        W::StructNew(domain),
        W::Call(virtual_call(LIST, "add", ADD, linker)?),
        W::Drop,
        W::LocalGet(1),
        W::RefNull(NULL_REF),
        W::StructNew(context),
        W::GlobalSet(cached),
        W::End,
        W::GlobalGet(cached),
    ]);
    if linker.classes.target_release() < 24 {
        // Legacy captures have fresh identity. With no policy engine installed,
        // the default capture cannot grant a Java permission.
        code.push(W::LocalSet(0));
        field(context, DOMAINS, 0, code);
        let thread = linker.classes.load_builtin(Builtin::Thread);
        let combiner = linker.builtin_instance(Builtin::Auth(super::super::auth::Class::Combiner));
        code.extend([
            W::Call(linker.current_thread()),
            cast(thread),
            W::StructGet {
                struct_type_index: thread,
                field_index: super::super::threads::SUBJECT,
            },
            W::LocalTee(1),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::RefNull(NULL_REF),
            W::Else,
            W::LocalGet(1),
            W::StructNew(combiner),
            W::End,
            W::StructNew(context),
        ]);
    }
    Ok(vec![PAYLOAD; 2])
}

pub(in crate::wasm::bytecode) fn controller_check<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let get = linker.call(
        caller,
        &MethodRef {
            class: "java/security/AccessController".into(),
            name: "getContext".into(),
            descriptor: CONTEXT.into(),
        },
        false,
    )?;
    let check = virtual_call(KIND, "checkPermission", CHECK, linker)?;
    code.extend([W::Call(get), W::LocalGet(0), W::Call(check)]);
    Ok(())
}
