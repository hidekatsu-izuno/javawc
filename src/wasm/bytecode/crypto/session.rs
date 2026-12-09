pub(super) mod handshake;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::{ABSTRACT, MethodRef, PUBLIC},
    wasm::archive_runtime::{Import, crypto as jca},
};

use super::{
    Builtin, Class, Class::*, EXTERN, Linker, PAYLOAD, cast, fail_if, field, instance, literal,
    native, nonnull, nonnull_with, set_field,
};
use crate::wasm::bytecode::collections::{self, ENUMERATION};
use crate::wasm::bytecode::exceptions::{self, TAG};

const NULL: W<'static> = W::RefNull(RefType::EQREF.heap_type);
const CONTEXT: &str = "()Ljavax/net/ssl/SSLSessionContext;";
const LOOKUP: &str = "([B)Ljavax/net/ssl/SSLSession;";
const SESSION_HANDLE: u32 = 4;
const BINDINGS: u32 = 5;
const EVENT: &str = "(Ljavax/net/ssl/SSLSessionBindingEvent;)V";
const KEY: &str = "(Ljava/lang/String;)V";
const VALUE: &str = "(Ljava/lang/String;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/String;Ljava/lang/Object;)V";
const NAMES: &str = "()[Ljava/lang/String;";
const NAMES_TYPE: &str = "[Ljava/lang/String;";
const LIST: &str = "()Ljava/util/List;";
const EXPORT_DATA: &str = "(Ljava/lang/String;[BI)[B";
const EXPORT_KEY: &str = "(Ljava/lang/String;Ljava/lang/String;[BI)Ljavax/crypto/SecretKey;";

#[derive(Clone, Copy)]
pub(super) enum Op {
    Abstract,
    RootContext(bool),
    Context,
    State(i32),
    Id,
    Equal,
    IdentityEqual,
    Hash,
    Immutable,
    Binding(i32),
    Names,
    BindingEvent,
    EventField(u32),
    Constructor,
    MetadataUnavailable(u16),
    Schemes(bool),
    ServerNames,
    StatusResponses,
    Export(bool),
    Control(i32, bool),
    Lookup,
    Ids,
}

impl Op {
    runtime_methods! {
        class, name, descriptor => Self;
        (SslContext, "getClientSessionContext", CONTEXT) => Self::RootContext(false),
        (SslContext, "getServerSessionContext", CONTEXT) => Self::RootContext(true),
        (SslSession, "getId", "()[B") => Self::Abstract,
        (SslSession, "getCreationTime" | "getLastAccessedTime", "()J") => Self::Abstract,
        (SslSession, "isValid", "()Z") => Self::Abstract,
        (SslSession, "invalidate", "()V") => Self::Abstract,
        (SslSession, "getSessionContext", CONTEXT) => Self::Abstract,
        (SslSession, "getValue", VALUE) => Self::Abstract,
        (SslSession, "getValueNames", NAMES) => Self::Abstract,
        (SslSession, "putValue", PUT) => Self::Abstract,
        (SslSession, "removeValue", KEY) => Self::Abstract,
        (ExtendedSslSession, "<init>", "()V") => Self::Constructor,
        (ExtendedSslSession, "getLocalSupportedSignatureAlgorithms" | "getPeerSupportedSignatureAlgorithms", NAMES) => Self::Abstract,
        (ExtendedSslSession, "getRequestedServerNames", LIST) => Self::MetadataUnavailable(8),
        (ExtendedSslSession, "getStatusResponses", LIST) => Self::MetadataUnavailable(9),
        (ExtendedSslSession | HttpSessionImpl, "exportKeyingMaterialData", EXPORT_DATA) => Self::MetadataUnavailable(25),
        (ExtendedSslSession | HttpSessionImpl, "exportKeyingMaterialKey", EXPORT_KEY) => Self::MetadataUnavailable(25),
        (SessionImpl, "getId", "()[B") => Self::Id,
        (SessionImpl, "getCreationTime", "()J") => Self::State(jca::SESSION_CREATION),
        (SessionImpl, "getLastAccessedTime", "()J") => Self::State(jca::SESSION_LAST_ACCESS),
        (SessionImpl, "isValid", "()Z") => Self::State(jca::SESSION_VALID),
        (SessionImpl, "invalidate", "()V") => Self::State(jca::SESSION_INVALIDATE),
        (SessionImpl, "getSessionContext", CONTEXT) => Self::Context,
        (SessionImpl, "equals", "(Ljava/lang/Object;)Z") => Self::Equal,
        (SessionImpl, "hashCode", "()I") => Self::Hash,
        (SessionImpl, "getValue", VALUE) => Self::Binding(jca::BIND_GET),
        (SessionImpl, "putValue", PUT) => Self::Binding(jca::BIND_PUT),
        (SessionImpl, "removeValue", KEY) => Self::Binding(jca::BIND_REMOVE),
        (SessionImpl, "getLocalSupportedSignatureAlgorithms", NAMES) => Self::Schemes(false),
        (SessionImpl, "getPeerSupportedSignatureAlgorithms", NAMES) => Self::Schemes(true),
        (SessionImpl, "getRequestedServerNames", LIST) => Self::ServerNames,
        (SessionImpl, "getStatusResponses", LIST) => Self::StatusResponses,
        (SessionImpl, "exportKeyingMaterialData", EXPORT_DATA) => Self::Export(false),
        (SessionImpl, "exportKeyingMaterialKey", EXPORT_KEY) => Self::Export(true),
        (SessionImpl, "getValueNames", NAMES) => Self::Names,
        (HttpSessionImpl, "invalidate", "()V") => Self::Immutable,
        (HttpSessionImpl, "putValue", PUT) => Self::Immutable,
        (HttpSessionImpl, "removeValue", KEY) => Self::Immutable,
        (HttpSessionImpl, "equals", "(Ljava/lang/Object;)Z") => Self::IdentityEqual,
        (SslSessionBindingListener, "valueBound" | "valueUnbound", EVENT) => Self::Abstract,
        (SslSessionBindingEvent, "<init>", "(Ljavax/net/ssl/SSLSession;Ljava/lang/String;)V") => Self::BindingEvent,
        (SslSessionBindingEvent, "getName", "()Ljava/lang/String;") => Self::EventField(1),
        (SslSessionBindingEvent, "getSession", "()Ljavax/net/ssl/SSLSession;") => Self::EventField(0),
        (SslSessionContext, "getSessionCacheSize" | "getSessionTimeout", "()I") => Self::Abstract,
        (SslSessionContext, "setSessionCacheSize" | "setSessionTimeout", "(I)V") => Self::Abstract,
        (SslSessionContext, "getSession", LOOKUP) => Self::Abstract,
        (SslSessionContext, "getIds", ENUMERATION) => Self::Abstract,
        (SessionContextImpl, "getSessionCacheSize", "()I") => Self::Control(jca::CACHE_GET_SIZE, false),
        (SessionContextImpl, "setSessionCacheSize", "(I)V") => Self::Control(jca::CACHE_SET_SIZE, true),
        (SessionContextImpl, "getSessionTimeout", "()I") => Self::Control(jca::CACHE_GET_TIMEOUT, false),
        (SessionContextImpl, "setSessionTimeout", "(I)V") => Self::Control(jca::CACHE_SET_TIMEOUT, true),
        (SessionContextImpl, "getSession", LOOKUP) => Self::Lookup,
        (SessionContextImpl, "getIds", ENUMERATION) => Self::Ids,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor).or_else(|| {
            (class == SslSession && name == "hashCode" && descriptor == "()I")
                .then_some(Self::Abstract)
        })
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Abstract) {
                ABSTRACT
            } else {
                0
            }
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::StatusResponses => 9,
            Self::Export(_) => 25,
            Self::MetadataUnavailable(version) => version,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let mut locals = Vec::new();
        match self {
            Self::Abstract => code.push(W::Unreachable),
            Self::Constructor => {}
            Self::MetadataUnavailable(25) => {
                let error = linker.exception(Builtin::UnsupportedOperationException);
                let message = literal("Underlying provider does not implement the method", linker);
                code.extend(exceptions::new_throwable(
                    error,
                    NULL.clone(),
                    message,
                    false,
                ));
                code.push(W::Throw(TAG));
            }
            Self::MetadataUnavailable(_) => code.extend(exceptions::throw_new(
                linker.exception(Builtin::UnsupportedOperationException),
            )),
            Self::RootContext(server) => {
                locals.push(PAYLOAD);
                let cache = if server { 3 } else { 2 };
                field(class, cache, 0, code);
                code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
                native(class, code);
                code.extend([
                    W::I32Const(i32::from(server)),
                    W::Call(linker.import(Import::TlsContextFor)),
                    W::StructNew(instance(SessionContextImpl, linker)),
                    W::LocalSet(1),
                ]);
                set_field(class, cache, [W::LocalGet(1)], code);
                code.extend([W::End, W::LocalGet(1)]);
            }
            Self::Context => {
                locals.push(EXTERN);
                field(class, SESSION_HANDLE, 0, code);
                code.extend([
                    W::Call(linker.import(Import::TlsSessionContext)),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    NULL.clone(),
                    W::Else,
                    W::LocalGet(1),
                    W::StructNew(instance(SessionContextImpl, linker)),
                    W::End,
                ]);
            }
            Self::State(operation) => {
                field(class, SESSION_HANDLE, 0, code);
                code.extend([
                    W::I32Const(operation),
                    W::Call(linker.import(Import::TlsSessionState)),
                ]);
                match operation {
                    jca::SESSION_VALID => code.push(W::I32WrapI64),
                    jca::SESSION_INVALIDATE => code.push(W::Drop),
                    _ => {}
                }
            }
            Self::Id => {
                field(class, SESSION_HANDLE, 0, code);
                array("[B", linker, code)?;
                code.push(W::Call(linker.import(Import::TlsSessionId)));
            }
            Self::Equal => {
                code.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(
                        linker
                            .classes
                            .load_builtin(Builtin::Crypto(HttpSessionImpl)),
                    )),
                    W::I32Eqz,
                    W::I32And,
                    W::If(BlockType::Result(ValType::I32)),
                ]);
                field(class, SESSION_HANDLE, 0, code);
                field(class, SESSION_HANDLE, 1, code);
                code.extend([
                    W::Call(linker.import(Import::TlsSessionEqual)),
                    W::Else,
                    W::I32Const(0),
                    W::End,
                ]);
            }
            Self::IdentityEqual => code.extend([W::LocalGet(0), W::LocalGet(1), W::RefEq]),
            Self::Hash => {
                field(class, SESSION_HANDLE, 0, code);
                code.push(W::Call(linker.import(Import::TlsSessionHash)));
            }
            Self::Immutable => {
                let error = linker.exception(Builtin::UnsupportedOperationException);
                let message = literal("session is not mutable", linker);
                code.extend(exceptions::new_throwable(
                    error,
                    NULL.clone(),
                    message,
                    false,
                ));
                code.push(W::Throw(TAG));
            }
            Self::Binding(operation) => {
                let put = operation == jca::BIND_PUT;
                nonnull_with(1, Builtin::IllegalArgumentException, linker, code);
                if put {
                    nonnull_with(2, Builtin::IllegalArgumentException, linker, code);
                }
                field(class, BINDINGS, 0, code);
                code.extend([
                    cast(instance(SslSessionValues, linker)),
                    W::LocalGet(1),
                    cast(linker.runtime_string()),
                    W::I32Const(operation),
                ]);
                if put {
                    code.extend([
                        W::LocalGet(2),
                        W::StructNewDefault(instance(SslSessionValueEntry, linker)),
                    ]);
                } else {
                    code.extend([
                        NULL.clone(),
                        W::RefNull(HeapType::Abstract {
                            shared: false,
                            ty: wasm_encoder::AbstractHeapType::Struct,
                        }),
                    ]);
                }
                code.push(W::Call(linker.import(Import::TlsBindingValue)));
                if operation != jca::BIND_GET {
                    locals.push(PAYLOAD);
                    let old = if put { 3 } else { 2 };
                    code.push(W::LocalSet(old));
                    notify(old, "valueUnbound", linker, code)?;
                    if put {
                        notify(2, "valueBound", linker, code)?;
                    }
                }
            }
            Self::Names => {
                field(class, BINDINGS, 0, code);
                code.push(cast(instance(SslSessionValues, linker)));
                array(NAMES_TYPE, linker, code)?;
                code.push(W::Call(linker.import(Import::TlsBindingNames)));
            }
            Self::BindingEvent => {
                nonnull_with(1, Builtin::IllegalArgumentException, linker, code);
                set_field(class, 0, [W::LocalGet(1)], code);
                set_field(class, 1, [W::LocalGet(2)], code);
            }
            Self::EventField(index) => field(class, index, 0, code),
            Self::Schemes(peer) => {
                field(class, SESSION_HANDLE, 0, code);
                code.push(W::I32Const(i32::from(peer)));
                array(NAMES_TYPE, linker, code)?;
                string_witness(linker, code)?;
                code.push(W::Call(linker.import(Import::TlsSignatureSchemes)));
            }
            Self::ServerNames => collections::snapshot_list(linker, code, |linker, code| {
                field(class, SESSION_HANDLE, 0, code);
                array("[Ljava/lang/Object;", linker, code)?;
                super::sni::witnesses(linker, code)?;
                code.push(W::Call(linker.import(Import::TlsSessionServerNames)));
                Ok(())
            })?,
            Self::StatusResponses => collections::snapshot_list(linker, code, |linker, code| {
                field(class, SESSION_HANDLE, 0, code);
                array("[Ljava/lang/Object;", linker, code)?;
                array("[B", linker, code)?;
                code.push(W::Call(linker.import(Import::TlsSessionStatuses)));
                Ok(())
            })?,
            Self::Export(secret_key) => {
                locals = export(secret_key, class, linker, code)?;
            }
            Self::Control(operation, setter) => {
                native(class, code);
                code.extend([
                    W::I32Const(operation),
                    if setter {
                        W::LocalGet(1)
                    } else {
                        W::I32Const(0)
                    },
                    W::Call(linker.import(Import::TlsCacheControl)),
                ]);
                if setter {
                    code.extend([W::I32Const(0), W::I32LtS]);
                    fail_if(Builtin::IllegalArgumentException, linker, code);
                }
            }
            Self::Lookup => {
                nonnull(1, linker, code);
                native(class, code);
                code.extend([W::LocalGet(1), cast(linker.classes.load("[B")?)]);
                templates(linker, code)?;
                code.push(W::Call(linker.import(Import::TlsCacheLookup)));
            }
            Self::Ids => {
                native(class, code);
                array("[[B", linker, code)?;
                array("[B", linker, code)?;
                code.push(W::Call(linker.import(Import::TlsCacheIds)));
                collections::enumerate(1, linker, code);
            }
        }
        Ok(locals)
    }
}

fn export<R: Read + Seek>(
    secret_key: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let label = if secret_key { 2 } else { 1 };
    let context = label + 1;
    let length = context + 1;
    let exported = length + 1;
    let status = exported + 1;
    let java_string = linker.runtime_string();
    if secret_key {
        nonnull(1, linker, code);
        code.extend([
            W::LocalGet(1),
            cast(java_string),
            W::StructGet {
                struct_type_index: java_string,
                field_index: 0,
            },
            cast(linker.classes.load("[C")?),
            W::ArrayLen,
            W::I32Eqz,
        ]);
        export_error(
            Builtin::IllegalArgumentException,
            "keyAlg is empty",
            linker,
            code,
        );
    }
    nonnull(label, linker, code);
    code.extend([W::LocalGet(length), W::I32Const(0), W::I32LeS]);
    export_error(
        Builtin::IllegalArgumentException,
        "length must be positive",
        linker,
        code,
    );
    field(class, SESSION_HANDLE, 0, code);
    code.extend([
        W::LocalGet(label),
        cast(java_string),
        W::StructGet {
            struct_type_index: java_string,
            field_index: 0,
        },
        cast(linker.classes.load("[C")?),
        W::LocalGet(context),
        W::RefCastNullable(HeapType::Concrete(linker.classes.load("[B")?)),
        W::LocalGet(length),
    ]);
    array("[B", linker, code)?;
    code.extend([
        W::Call(linker.import(Import::TlsExportKeyingMaterial)),
        W::LocalSet(exported),
        W::LocalSet(status),
    ]);
    for (state, exception, message) in [
        (
            jca::EXPORT_LABEL,
            Builtin::IllegalArgumentException,
            "label length outside range",
        ),
        (
            jca::EXPORT_CONTEXT,
            Builtin::IllegalArgumentException,
            "context length outside range",
        ),
        (
            jca::EXPORT_LENGTH,
            Builtin::IllegalArgumentException,
            "length is too large",
        ),
        (
            jca::EXPORT_MISSING,
            Builtin::IllegalStateException,
            "Exporter material not captured",
        ),
        (
            jca::EXPORT_UNSUPPORTED,
            Builtin::Crypto(SslKeyException),
            "Exporters not supported in this session",
        ),
        (
            jca::EXPORT_EXTENDED_MASTER_REQUIRED,
            Builtin::Crypto(SslKeyException),
            "Exporters require extended master secrets",
        ),
        (
            jca::EXPORT_RESERVED_LABEL,
            Builtin::Crypto(SslKeyException),
            "Exporter label is reserved",
        ),
        (
            jca::EXPORT_FAILED,
            Builtin::Crypto(SslKeyException),
            "Could not generate exported keying material",
        ),
        (
            jca::EXPORT_MEMORY,
            Builtin::OutOfMemoryError,
            "Could not allocate exported keying material",
        ),
    ] {
        code.extend([W::LocalGet(status), W::I32Const(state), W::I32Eq]);
        export_error(exception, message, linker, code);
    }
    code.push(W::LocalGet(exported));
    if secret_key {
        code.extend([
            W::LocalGet(1),
            W::StructNew(instance(SecretKeySpec, linker)),
        ]);
    }
    Ok(vec![PAYLOAD, ValType::I32])
}

fn export_error<R: Read + Seek>(
    exception: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let exception = linker.exception(exception);
    let message = literal(message, linker);
    code.push(W::If(BlockType::Empty));
    code.extend(exceptions::new_throwable(
        exception,
        NULL.clone(),
        message,
        false,
    ));
    code.extend([W::Throw(TAG), W::End]);
}

fn notify<R: Read + Seek>(
    value: u32,
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let listener = linker
        .classes
        .load_builtin(Builtin::Crypto(SslSessionBindingListener));
    let event = instance(SslSessionBindingEvent, linker);
    let method = MethodRef {
        class: SslSessionBindingListener.name().into(),
        name: name.into(),
        descriptor: EVENT.into(),
    };
    let (dispatch, _) = linker.virtual_call(listener, &method, true)?;
    code.push(W::LocalGet(value));
    linker.type_test(listener, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(value),
        W::LocalGet(0),
        W::LocalGet(1),
        W::StructNew(event),
        W::Call(dispatch),
        W::End,
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn witness(session: u32, bindings: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        NULL.clone(),
        NULL.clone(),
        NULL.clone(),
        W::I32Const(-1),
        W::RefNull(RefType::EXTERNREF.heap_type),
        W::StructNewDefault(bindings),
        W::StructNew(session),
    ]);
}

pub(super) fn templates<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    witness(
        instance(SessionImpl, linker),
        instance(SslSessionValues, linker),
        code,
    );
    code.push(W::StructNewDefault(linker.runtime_string()));
    array("[C", linker, code)
}

pub(super) fn string_witness<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    array("[C", linker, code)?;
    code.push(W::StructNew(linker.runtime_string()));
    Ok(())
}

pub(super) fn array<R: Read + Seek>(
    descriptor: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(linker.classes.load(descriptor)?),
    ]);
    Ok(())
}
