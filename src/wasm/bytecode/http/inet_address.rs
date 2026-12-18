//! InetAddress objects and bind failures for archive clients.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::{
    archive_runtime::{Import, http_layout as layout, inet_address as abi},
    bytecode::{
        Value,
        arrays::ARRAY_HEAP,
        concat, crypto,
        documents::virtual_call,
        exceptions::{self, Builtin, PAYLOAD, TAG},
        instant::static_call,
        link::{Linker, NULL_REF},
    },
};

use super::{
    Class::{self, Inet4Address, Inet6Address, InetAddress},
    emit::{cast, empty_array, get, instance, nonnull, string_chars},
};

mod lookup;
mod predicates;
mod resolver;
mod scoped;
use scoped::BY_INTERFACE;
mod values;

use lookup::ALL;
use predicates::Predicate;
use resolver::{GET as GET_RESOLVER, LOOKUP as RESOLVE_NAME, REVERSE as RESOLVE_ADDRESS};

const ADDRESS: &str = "()Ljava/net/InetAddress;";
const ADDRESS_BYTES: &str = "([B)Ljava/net/InetAddress;";
const ADDRESS_NAMED: &str = "(Ljava/lang/String;[B)Ljava/net/InetAddress;";
const ADDRESS_TEXT: &str = "(Ljava/lang/String;)Ljava/net/InetAddress;";
const STRING: &str = "()Ljava/lang/String;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create { mode: i32, params: u32 },
    Reachable(bool),
    LocalHost,
    LookupAll,
    Policy,
    Characteristics,
    ResolverAbstract,
    BuiltinResolver,
    LookupName,
    LookupAddress,
    LocalName,
    Bytes,
    Text(bool),
    Scope(bool),
    ScopedAddress(bool),
    HostName(bool),
    Predicate(Predicate),
    Equals,
    Hash,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Method;
        (Class::LookupPolicy, "of", "(I)Ljava/net/spi/InetAddressResolver$LookupPolicy;") => Self::Policy,
        (Class::LookupPolicy, "characteristics", "()I") => Self::Characteristics,
        (Class::ResolverProvider, "name", STRING) => Self::ResolverAbstract,
        (Class::ResolverProvider, "get", GET_RESOLVER) => Self::ResolverAbstract,
        (Class::ResolverConfig | Class::ResolverConfigImpl, "builtinResolver", "()Ljava/net/spi/InetAddressResolver;") => Self::BuiltinResolver,
        (Class::ResolverConfig | Class::ResolverConfigImpl, "lookupLocalHostName", STRING) => Self::LocalName,
        (Class::Resolver | Class::BuiltinResolver, "lookupByName", RESOLVE_NAME) => Self::LookupName,
        (Class::Resolver | Class::BuiltinResolver, "lookupByAddress", RESOLVE_ADDRESS) => Self::LookupAddress,
        (InetAddress, "isReachable", "(I)Z") => Self::Reachable(false),
        (InetAddress, "isReachable", "(Ljava/net/NetworkInterface;II)Z") => Self::Reachable(true),
        (InetAddress, "getByAddress", ADDRESS_BYTES) => Self::Create { mode: abi::RAW, params: 1 },
        (InetAddress, "getByAddress", ADDRESS_NAMED) => Self::Create { mode: abi::RAW, params: 2 },
        (InetAddress, "getByName", ADDRESS_TEXT) => Self::Create { mode: abi::LOOKUP, params: 1 },
        (InetAddress, "getAllByName", ALL) => Self::LookupAll,
        (InetAddress, "getLoopbackAddress", ADDRESS) => Self::Create { mode: abi::LOOPBACK, params: 0 },
        (InetAddress, "getLocalHost", ADDRESS) => Self::LocalHost,
        (Inet4Address, "ofLiteral", "(Ljava/lang/String;)Ljava/net/Inet4Address;") => Self::Create {mode:abi::LITERAL_V4,params:1},
        (Inet4Address, "ofPosixLiteral", "(Ljava/lang/String;)Ljava/net/Inet4Address;") => Self::Create {mode:abi::POSIX_V4,params:1},
        (Inet6Address, "ofLiteral", ADDRESS_TEXT) => Self::Create {mode:abi::LITERAL_V6,params:1},
        (Inet6Address, "getByAddress", "(Ljava/lang/String;[BI)Ljava/net/Inet6Address;") => Self::ScopedAddress(false),
        (Inet6Address, "getByAddress", BY_INTERFACE) => Self::ScopedAddress(true),
        (InetAddress, "ofLiteral", ADDRESS_TEXT) => Self::Create { mode: abi::LITERAL, params: 1 },
        (InetAddress | Inet4Address | Inet6Address, "getAddress", "()[B") => Self::Bytes,
        (InetAddress | Inet4Address | Inet6Address, "getHostAddress", STRING) => Self::Text(false),
        (InetAddress, "getHostName" | "getCanonicalHostName", STRING) => Self::HostName(name == "getCanonicalHostName"),
        (InetAddress | Inet4Address | Inet6Address, "toString", STRING) => Self::Text(true),
        (Inet6Address, "getScopeId", "()I") => Self::Scope(false),
        (Inet6Address, "getScopedInterface", "()Ljava/net/NetworkInterface;") => Self::Scope(true),
        (InetAddress | Inet4Address | Inet6Address, "isAnyLocalAddress", "()Z") => Self::Predicate(Predicate::AnyLocal),
        (InetAddress | Inet4Address | Inet6Address, "isLoopbackAddress", "()Z") => Self::Predicate(Predicate::Loopback),
        (InetAddress | Inet4Address | Inet6Address, "isLinkLocalAddress", "()Z") => Self::Predicate(Predicate::LinkLocal),
        (InetAddress | Inet4Address | Inet6Address, "isSiteLocalAddress", "()Z") => Self::Predicate(Predicate::SiteLocal),
        (InetAddress | Inet4Address | Inet6Address, "isMulticastAddress", "()Z") => Self::Predicate(Predicate::Multicast),
        (InetAddress | Inet4Address | Inet6Address, "isMCGlobal", "()Z") => Self::Predicate(Predicate::GlobalMulticast),
        (InetAddress | Inet4Address | Inet6Address, "isMCNodeLocal", "()Z") => Self::Predicate(Predicate::NodeMulticast),
        (InetAddress | Inet4Address | Inet6Address, "isMCLinkLocal", "()Z") => Self::Predicate(Predicate::LinkMulticast),
        (InetAddress | Inet4Address | Inet6Address, "isMCSiteLocal", "()Z") => Self::Predicate(Predicate::SiteMulticast),
        (InetAddress | Inet4Address | Inet6Address, "isMCOrgLocal", "()Z") => Self::Predicate(Predicate::OrganizationMulticast),
        (Inet6Address, "isIPv4CompatibleAddress", "()Z") => Self::Predicate(Predicate::Ipv4Compatible),
        (InetAddress | Inet4Address | Inet6Address, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (InetAddress | Inet4Address | Inet6Address, "hashCode", "()I") => Self::Hash,
    }

    pub(super) fn is_static(self) -> bool {
        matches!(
            self,
            Self::Create { .. }
                | Self::ScopedAddress(_)
                | Self::LocalHost
                | Self::LookupAll
                | Self::Policy
        )
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Create {
                mode: abi::LITERAL | abi::LITERAL_V4 | abi::LITERAL_V6,
                ..
            } => 22,
            Self::Create {
                mode: abi::POSIX_V4,
                ..
            } => 23,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let bytes = linker.classes.load("[B")?;
        match self {
            Self::Policy => {
                resolver::policy(class, linker, code);
                Ok(vec![])
            }
            Self::Characteristics => {
                code.extend(get(class, 0, 0));
                Ok(vec![])
            }
            Self::ResolverAbstract => unreachable!("abstract resolver provider"),
            Self::BuiltinResolver => {
                resolver::builtin(linker, code);
                Ok(vec![])
            }
            Self::LocalName => {
                let chars = linker.classes.load("[C")?;
                code.extend([
                    empty_array(chars),
                    W::Call(linker.import(Import::InetAddressLocalHostName)),
                    W::StructNew(linker.runtime_string()),
                ]);
                Ok(vec![])
            }
            Self::LookupName => resolver::builtin_lookup(class, bytes, linker, code),
            Self::LookupAddress => resolver::builtin_reverse(bytes, linker, code),
            Self::Create {
                mode: abi::LOOKUP, ..
            } if resolver::enabled(linker) => resolver::by_name(class, linker, code),
            Self::Create { mode, params } => create(mode, params, bytes, linker, code),
            Self::Reachable(full) => reachable(class, full, linker, code),
            Self::LocalHost => local_host(class, linker, code),
            Self::LookupAll if resolver::enabled(linker) => resolver::all(bytes, linker, code),
            Self::LookupAll => lookup::emit(bytes, false, linker, code),
            Self::HostName(canonical) => host_name(class, bytes, canonical, linker, code),
            Self::ScopedAddress(interface) => scoped::construct(interface, bytes, linker, code),
            Self::Scope(interface) => {
                let field = if interface {
                    layout::INET6_ADDRESS_INTERFACE
                } else {
                    layout::INET_ADDRESS_SCOPE
                };
                code.extend(get(class, field, 0));
                Ok(Vec::new())
            }
            Self::Predicate(_) | Self::Equals | Self::Hash => {
                let Some(Builtin::Http(family)) = linker.classes.builtin(class) else {
                    unreachable!("InetAddress value owner")
                };
                Ok(match self {
                    Self::Predicate(predicate) => predicate.emit(class, family, bytes, code),
                    Self::Equals => values::compare(family, class, bytes, code),
                    Self::Hash => values::hash(family, class, bytes, code),
                    _ => unreachable!(),
                })
            }
            Self::Bytes => {
                code.extend(get(class, layout::INET_ADDRESS_BYTES, 0));
                code.extend([
                    cast(bytes),
                    W::LocalTee(1),
                    cast(bytes),
                    W::ArrayLen,
                    W::LocalTee(3),
                    W::ArrayNewDefault(bytes),
                    W::LocalTee(2),
                    cast(bytes),
                ]);
                code.extend([
                    W::I32Const(0),
                    W::LocalGet(1),
                    cast(bytes),
                    W::I32Const(0),
                    W::LocalGet(3),
                    W::ArrayCopy {
                        array_type_index_dst: bytes,
                        array_type_index_src: bytes,
                    },
                    W::LocalGet(2),
                ]);
                Ok(vec![PAYLOAD, PAYLOAD, ValType::I32])
            }
            Self::Text(full) => {
                let chars = linker.classes.load("[C")?;
                let string = linker.runtime_string();
                let scoped = linker.classes.builtin(class) == Some(Builtin::Http(Inet6Address));
                let scoped_interface = if full { 2 } else { 1 };
                code.extend(get(class, layout::INET_ADDRESS_BYTES, 0));
                code.push(cast(bytes));
                if full {
                    code.extend(get(class, layout::INET_ADDRESS_NAME, 0));
                    code.push(W::LocalSet(1));
                    nullable_chars(1, linker, code)?;
                } else {
                    code.push(W::RefNull(ARRAY_HEAP));
                }
                if scoped {
                    code.extend(get(class, layout::INET6_ADDRESS_INTERFACE, 0));
                    code.extend([
                        W::LocalTee(scoped_interface),
                        W::RefIsNull,
                        W::If(BlockType::Result(ValType::I32)),
                    ]);
                }
                code.extend(get(class, layout::INET_ADDRESS_SCOPE, 0));
                if scoped {
                    code.extend([W::Else, W::I32Const(0), W::End]);
                }
                code.extend([
                    W::I32Const(i32::from(full)),
                    empty_array(chars),
                    W::Call(linker.import(Import::InetAddressText)),
                    W::StructNew(string),
                ]);
                if scoped {
                    let output = scoped_interface + 1;
                    let interface = linker
                        .classes
                        .load_builtin(Builtin::Http(Class::NetworkInterface));
                    code.extend([
                        W::LocalSet(output),
                        W::LocalGet(scoped_interface),
                        W::RefIsNull,
                        W::If(BlockType::Result(PAYLOAD)),
                    ]);
                    code.extend(get(class, layout::INET6_EXPLICIT_ZERO, 0));
                    code.extend([
                        W::If(BlockType::Result(PAYLOAD)),
                        W::LocalGet(output),
                        W::Call(concat::word("%0", linker)),
                        W::Call(linker.concatenate_strings(2)),
                        W::Else,
                        W::LocalGet(output),
                        W::End,
                        W::Else,
                        W::LocalGet(output),
                        W::Call(concat::word("%", linker)),
                    ]);
                    code.extend(get(
                        interface,
                        crate::wasm::archive_runtime::network_interface::NAME,
                        scoped_interface,
                    ));
                    code.extend([W::Call(linker.concatenate_strings(3)), W::End]);
                }
                Ok(vec![PAYLOAD; usize::from(full) + 2 * usize::from(scoped)])
            }
        }
    }
}

fn reachable<R: Read + Seek>(
    class: u32,
    full: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if !full {
        let probe = virtual_call(
            Builtin::Http(InetAddress),
            "isReachable",
            "(Ljava/net/NetworkInterface;II)Z",
            linker,
        )?;
        code.extend([
            W::LocalGet(0),
            W::RefNull(NULL_REF),
            W::I32Const(0),
            W::LocalGet(1),
            W::Call(probe),
        ]);
        return Ok(vec![]);
    }
    for (slot, message) in [
        (2, "ttl can't be negative"),
        (3, "timeout can't be negative"),
    ] {
        code.extend([
            W::LocalGet(slot),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::Call(concat::word(message, linker)),
            code,
        );
        code.push(W::End);
    }
    let interface = linker
        .classes
        .load_builtin(Builtin::Http(Class::NetworkInterface));
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(1),
        W::RefCastNullable(HeapType::Concrete(interface)),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(linker.import(Import::InetAddressReachable)),
        W::LocalSet(2),
    ]);
    for (status, error) in [
        (-1, crypto::Class::SocketException),
        (-2, crypto::Class::ConnectException),
        (-3, crypto::Class::InterruptedIo),
    ] {
        code.extend([
            W::LocalGet(2),
            W::I32Const(status),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::Crypto(error)),
        ));
        code.push(W::End);
    }
    code.push(W::LocalGet(2));
    Ok(vec![])
}

fn local_host<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let record = linker.builtin_global("java/net/InetAddress/localHost", Value::Ref(class));
    let expires = linker.builtin_global("java/net/InetAddress/localHostExpires", Value::Long);
    let now = static_call(class, Builtin::System, "nanoTime", "()J", linker)?;
    let find = static_call(
        class,
        Builtin::Http(InetAddress),
        "getByName",
        ADDRESS_TEXT,
        linker,
    )?;
    let loopback = static_call(
        class,
        Builtin::Http(InetAddress),
        "getLoopbackAddress",
        ADDRESS,
        linker,
    )?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend([
        W::GlobalGet(record),
        W::RefIsNull,
        W::GlobalGet(expires),
        W::Call(now),
        W::I64Sub,
        W::I64Const(0),
        W::I64LtS,
        W::I32Or,
        W::If(BlockType::Empty),
        empty_array(chars),
        W::Call(linker.import(Import::InetAddressLocalHostName)),
        W::StructNew(string),
        W::LocalTee(0),
        W::Call(concat::word("localhost", linker)),
        W::Call(linker.string_equals()),
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(loopback),
        W::Else,
        W::LocalGet(0),
        W::Call(find),
        W::End,
        W::GlobalSet(record),
        W::Call(now),
        W::I64Const(5_000_000_000),
        W::I64Add,
        W::GlobalSet(expires),
        W::End,
        W::GlobalGet(record),
    ]);
    Ok(vec![PAYLOAD])
}

fn host_name<R: Read + Seek>(
    class: u32,
    bytes: u32,
    canonical: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let slot = if canonical {
        layout::INET_ADDRESS_CANONICAL
    } else {
        layout::INET_ADDRESS_NAME
    };
    code.extend(get(class, slot, 0));
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
    ]);
    let custom = resolver::enabled(linker);
    if custom {
        resolver::reverse(class, linker, code)?;
    } else {
        code.extend(get(class, layout::INET_ADDRESS_BYTES, 0));
        code.push(cast(bytes));
        code.extend(get(class, layout::INET_ADDRESS_SCOPE, 0));
        code.extend([
            empty_array(chars),
            W::Call(linker.import(Import::InetAddressReverseName)),
            W::StructNew(string),
        ]);
    }
    code.extend([
        W::LocalTee(1),
        W::StructSet {
            struct_type_index: class,
            field_index: slot,
        },
        W::End,
        W::LocalGet(1),
    ]);
    Ok(if custom {
        vec![PAYLOAD, PAYLOAD, ValType::I32]
    } else {
        vec![PAYLOAD]
    })
}

fn create<R: Read + Seek>(
    mode: i32,
    params: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let address = params;
    let scope = params + 1;
    let name_kind = params + 2;
    let name = params + 3;
    code.push(W::I32Const(mode));
    match mode {
        abi::RAW => code.extend([
            W::LocalGet(params - 1),
            W::RefCastNullable(HeapType::Concrete(bytes)),
        ]),
        abi::LOOKUP => nullable_chars(0, linker, code)?,
        abi::LITERAL | abi::LITERAL_V4 | abi::LITERAL_V6 | abi::POSIX_V4 => {
            nonnull(0, linker, code);
            string_chars(0, linker, code)?;
        }
        _ => code.push(W::RefNull(ARRAY_HEAP)),
    }
    code.extend([
        empty_array(bytes),
        W::Call(linker.import(Import::InetAddressCreate)),
        W::LocalSet(name_kind),
        W::LocalSet(scope),
        W::LocalSet(address),
    ]);
    if matches!(mode, abi::LITERAL | abi::LITERAL_V6) {
        scoped::literal(linker, code)?;
    }
    code.extend([W::LocalGet(address), W::RefIsNull, W::If(BlockType::Empty)]);
    let (error, detail) = match mode {
        abi::RAW => (
            Builtin::Crypto(crypto::Class::UnknownHostException),
            W::Call(concat::word("addr is of illegal length", linker)),
        ),
        abi::LITERAL | abi::LITERAL_V4 | abi::LITERAL_V6 | abi::POSIX_V4 => {
            string_chars(0, linker, code)?;
            code.extend([
                W::ArrayLen,
                W::I32Eqz,
                W::If(BlockType::Result(PAYLOAD)),
                W::Call(concat::word("Invalid IP address literal:", linker)),
                W::Else,
                W::Call(concat::word("Invalid IP address literal: ", linker)),
                W::LocalGet(0),
                W::Call(super::upload::virtual_call(
                    linker,
                    "java/lang/String",
                    "concat",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    false,
                )?),
                W::End,
                W::LocalSet(name),
            ]);
            (Builtin::IllegalArgumentException, W::LocalGet(name))
        }
        _ => (
            Builtin::Crypto(crypto::Class::UnknownHostException),
            W::LocalGet(0),
        ),
    };
    code.extend(exceptions::new_throwable(
        linker.exception(error),
        W::RefNull(NULL_REF),
        detail,
        true,
    ));
    code.extend([W::Throw(TAG), W::End]);
    code.extend([
        W::LocalGet(name_kind),
        W::I32Const(abi::LOCALHOST),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("localhost", linker)),
        W::Else,
    ]);
    if params == 2 || mode == abi::LOOKUP {
        code.extend([
            W::LocalGet(name_kind),
            W::I32Const(abi::INPUT_NAME),
            W::I32Eq,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(0),
            W::Else,
            W::RefNull(NULL_REF),
            W::End,
        ]);
    } else {
        code.push(W::RefNull(NULL_REF));
    }
    code.extend([W::End, W::LocalSet(name)]);
    if mode == abi::RAW && params == 2 {
        normalize_host_name(name, linker, code)?;
    }
    address_record(address, name, scope, bytes, linker, code);
    if matches!(mode, abi::LITERAL | abi::LITERAL_V6) {
        let v6 = instance(Inet6Address, linker);
        code.extend([
            W::LocalSet(address),
            W::LocalGet(name_kind),
            W::I32Const(abi::ZERO_SCOPE),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(address),
            cast(v6),
            W::I32Const(1),
            W::StructSet {
                struct_type_index: v6,
                field_index: layout::INET6_EXPLICIT_ZERO,
            },
            W::End,
            W::LocalGet(address),
        ]);
    }
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32, PAYLOAD])
}

fn normalize_host_name<R: Read + Seek>(
    name: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = Builtin::String;
    let starts = virtual_call(string, "startsWith", "(Ljava/lang/String;)Z", linker)?;
    let ends = virtual_call(string, "endsWith", "(Ljava/lang/String;)Z", linker)?;
    let length = virtual_call(string, "length", "()I", linker)?;
    let substring = virtual_call(string, "substring", "(II)Ljava/lang/String;", linker)?;
    code.extend([
        W::LocalGet(name),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(name),
        W::Call(concat::word("[", linker)),
        W::Call(starts),
        W::LocalGet(name),
        W::Call(concat::word("]", linker)),
        W::Call(ends),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(name),
        W::I32Const(1),
        W::LocalGet(name),
        W::Call(length),
        W::I32Const(1),
        W::I32Sub,
        W::Call(substring),
        W::LocalSet(name),
        W::End,
        W::End,
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn address_record<R: Read + Seek>(
    address: u32,
    name: u32,
    scope: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(address),
        cast(bytes),
        W::ArrayLen,
        W::I32Const(4),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    for kind in [Inet4Address, Inet6Address] {
        code.extend([
            W::LocalGet(address),
            W::LocalGet(name),
            W::LocalGet(scope),
            W::RefNull(NULL_REF),
        ]);
        if kind == Inet6Address {
            code.extend([W::RefNull(NULL_REF), W::I32Const(0)]);
        }
        code.push(W::StructNew(instance(kind, linker)));
        if kind == Inet4Address {
            code.push(W::Else);
        }
    }
    code.push(W::End);
}

fn nullable_chars<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::Ref(
            wasm_encoder::RefType::ARRAYREF,
        ))),
        W::RefNull(ARRAY_HEAP),
        W::Else,
    ]);
    string_chars(local, linker, code)?;
    code.push(W::End);
    Ok(())
}

pub(in crate::wasm::bytecode) fn bind_failure<R: Read + Seek>(
    detail: u32,
    synchronous: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::RefNull(NULL_REF));
    let connection = Builtin::Crypto(crypto::Class::ConnectException);
    let errors = [
        Builtin::Crypto(crypto::Class::BindException),
        connection,
        connection,
    ];
    for error in errors.into_iter().take(if synchronous { 3 } else { 2 }) {
        code.extend(
            exceptions::new_throwable(linker.exception(error), W::Nop, W::LocalGet(detail), true)
                .into_iter()
                .skip(1),
        );
    }
}
