//! Host-backed Java network interfaces and interface addresses.

use super::{
    Class::{self, Inet4Address, Inet6Address, InetAddress, InterfaceAddress, NetworkInterface},
    emit::*,
};
use crate::wasm::{
    archive_runtime::{Import, http_layout, network_interface as abi},
    bytecode::{
        arrays::ARRAY_HEAP,
        collections, concat, crypto,
        documents::virtual_call,
        exceptions::{self, Builtin, PAYLOAD},
        instant::static_call,
        link::{Linker, NULL_REF},
        streams,
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};

const INET: Builtin = Builtin::Http(InetAddress);
const ARRAYS: Builtin = Builtin::Streams(streams::Class::Arrays);
const COLLECTIONS: Builtin = Builtin::Collections(collections::Class::Collections);
const LIST: Builtin = Builtin::Collections(collections::Class::List);
const KIND: &str = "()Ljava/net/NetworkInterface;";
const ADDRESS: &str = "()Ljava/net/InetAddress;";
const STRING: &str = "()Ljava/lang/String;";
const ENUMERATION: &str = "()Ljava/util/Enumeration;";
const STREAM: &str = "()Ljava/util/stream/Stream;";
const INTERFACES: &str = "[Ljava/net/NetworkInterface;";
const BINDINGS: &str = "[Ljava/net/InterfaceAddress;";
const ADDRESSES: &str = "[Ljava/net/InetAddress;";
const AS_LIST: &str = "([Ljava/lang/Object;)Ljava/util/List;";

pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
];
pub(super) const BINDING_FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Field(u32),
    All(bool),
    Lookup(i32),
    Enumeration(u32),
    Stream(u32),
    Bindings,
    Property(i32),
    Equals(bool),
    Hash(bool),
    Text(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (NetworkInterface, "getName", STRING) => Self::Field(abi::NAME),
        (NetworkInterface, "getDisplayName", STRING) => Self::Field(abi::DISPLAY),
        (NetworkInterface, "getIndex", "()I") => Self::Field(abi::INDEX_FIELD),
        (NetworkInterface, "getParent", KIND) => Self::Field(abi::PARENT),
        (NetworkInterface, "isVirtual", "()Z") => Self::Field(abi::VIRTUAL),
        (NetworkInterface, "getInetAddresses", ENUMERATION) => Self::Enumeration(abi::ADDRESSES),
        (NetworkInterface, "getSubInterfaces", ENUMERATION) => Self::Enumeration(abi::CHILDREN),
        (NetworkInterface, "inetAddresses", STREAM) => Self::Stream(abi::ADDRESSES),
        (NetworkInterface, "subInterfaces", STREAM) => Self::Stream(abi::CHILDREN),
        (NetworkInterface, "getInterfaceAddresses", "()Ljava/util/List;") => Self::Bindings,
        (NetworkInterface, "getNetworkInterfaces", ENUMERATION) => Self::All(false),
        (NetworkInterface, "networkInterfaces", STREAM) => Self::All(true),
        (NetworkInterface, "getByName", "(Ljava/lang/String;)Ljava/net/NetworkInterface;") => Self::Lookup(abi::NAME_QUERY),
        (NetworkInterface, "getByIndex", "(I)Ljava/net/NetworkInterface;") => Self::Lookup(abi::INDEX_QUERY),
        (NetworkInterface, "getByInetAddress", "(Ljava/net/InetAddress;)Ljava/net/NetworkInterface;") => Self::Lookup(abi::ADDRESS_QUERY),
        (NetworkInterface, "isUp", "()Z") => Self::Property(abi::UP),
        (NetworkInterface, "isLoopback", "()Z") => Self::Property(abi::LOOPBACK),
        (NetworkInterface, "isPointToPoint", "()Z") => Self::Property(abi::POINT_TO_POINT),
        (NetworkInterface, "supportsMulticast", "()Z") => Self::Property(abi::MULTICAST),
        (NetworkInterface, "getMTU", "()I") => Self::Property(abi::MTU),
        (NetworkInterface, "getHardwareAddress", "()[B") => Self::Property(abi::HARDWARE),
        (NetworkInterface | InterfaceAddress, "equals", "(Ljava/lang/Object;)Z") => Self::Equals(class == InterfaceAddress),
        (NetworkInterface | InterfaceAddress, "hashCode", "()I") => Self::Hash(class == InterfaceAddress),
        (NetworkInterface | InterfaceAddress, "toString", STRING) => Self::Text(class == InterfaceAddress),
        (InterfaceAddress, "getAddress", ADDRESS) => Self::Field(abi::BOUND_ADDRESS),
        (InterfaceAddress, "getBroadcast", ADDRESS) => Self::Field(abi::BROADCAST),
        (InterfaceAddress, "getNetworkPrefixLength", "()S") => Self::Field(abi::PREFIX),
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::All(true) | Self::Stream(_)) {
            9
        } else {
            8
        }
    }

    pub(super) fn is_static(self) -> bool {
        matches!(self, Self::All(_) | Self::Lookup(_))
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Field(index) => code.extend(get(class, index, 0)),
            Self::All(stream) => {
                snapshot(abi::ALL, 0, linker, code)?;
                if !stream && linker.classes.target_release() == 8 {
                    let array = linker.classes.load(INTERFACES)?;
                    code.extend([
                        W::LocalGet(0),
                        cast(array),
                        W::ArrayLen,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::RefNull(NULL_REF),
                        W::Return,
                        W::End,
                    ]);
                }
                code.push(W::LocalGet(0));
                collection(class, stream, linker, code)?;
                return Ok(vec![PAYLOAD]);
            }
            Self::Lookup(mode) => {
                snapshot(mode, 1, linker, code)?;
                let array = linker.classes.load(INTERFACES)?;
                code.extend([
                    W::LocalGet(1),
                    cast(array),
                    W::ArrayLen,
                    W::I32Eqz,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                    W::LocalGet(1),
                    cast(array),
                    W::I32Const(0),
                    W::ArrayGet(array),
                    W::End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Enumeration(index) | Self::Stream(index) => {
                code.extend(get(class, index, 0));
                collection(class, matches!(self, Self::Stream(_)), linker, code)?;
            }
            Self::Bindings => {
                if linker.classes.target_release() >= 25 {
                    let immutable = static_call(class, LIST, "of", AS_LIST, linker)?;
                    code.extend(get(class, abi::BINDINGS, 0));
                    code.push(W::Call(immutable));
                    return Ok(Vec::new());
                }
                let array_list = Builtin::Collections(collections::Class::ArrayList);
                let (array_list, init) = collections::constructor(
                    class,
                    array_list,
                    "(Ljava/util/Collection;)V",
                    linker,
                )?;
                let as_list = static_call(class, ARRAYS, "asList", AS_LIST, linker)?;
                code.extend(get(class, abi::BINDINGS, 0));
                code.extend([
                    W::Call(as_list),
                    W::LocalSet(1),
                    W::StructNewDefault(array_list),
                    W::LocalTee(2),
                    W::LocalGet(1),
                    W::Call(init),
                    W::LocalGet(2),
                ]);
                return Ok(vec![PAYLOAD, PAYLOAD]);
            }
            Self::Property(kind) => return property(class, kind, linker, code),
            Self::Equals(binding) => return equality(class, binding, linker, code),
            Self::Hash(binding) => hash(class, binding, linker, code)?,
            Self::Text(binding) => return text(class, binding, linker, code),
        }
        Ok(Vec::new())
    }
}

fn snapshot<R: Read + Seek>(
    mode: i32,
    output: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::I32Const(mode));
    match mode {
        abi::INDEX_QUERY => {
            code.extend([
                W::LocalGet(0),
                W::I32Const(0),
                W::I32LtS,
                W::If(BlockType::Empty),
            ]);
            exceptions::throw_new_with_message(
                linker.exception(Builtin::IllegalArgumentException),
                W::Call(concat::word("Interface index can't be negative", linker)),
                code,
            );
            code.extend([W::End, W::LocalGet(0), W::RefNull(ARRAY_HEAP)]);
        }
        abi::NAME_QUERY => {
            nonnull(0, linker, code);
            code.push(W::I32Const(0));
            string_chars(0, linker, code)?;
        }
        abi::ADDRESS_QUERY => {
            nonnull(0, linker, code);
            let inet = linker.classes.load_builtin(INET);
            code.extend(get(inet, http_layout::INET_ADDRESS_SCOPE, 0));
            code.extend(get(inet, http_layout::INET_ADDRESS_BYTES, 0));
            code.push(W::RefCastNullable(ARRAY_HEAP));
        }
        _ => code.extend([W::I32Const(0), W::RefNull(ARRAY_HEAP)]),
    }
    for descriptor in ["[C", "[B", INTERFACES, BINDINGS, ADDRESSES] {
        code.push(empty_array(linker.classes.load(descriptor)?));
    }
    for shape in [NetworkInterface, InterfaceAddress] {
        code.push(W::StructNewDefault(instance(shape, linker)));
    }
    code.push(W::StructNewDefault(linker.runtime_string()));
    for shape in [Inet4Address, Inet6Address] {
        code.push(W::StructNewDefault(instance(shape, linker)));
    }
    code.extend([
        W::Call(linker.import(Import::NetworkInterfaceSnapshot)),
        W::LocalTee(output),
        W::RefIsNull,
    ]);
    socket_error("Network interface enumeration failed", linker, code);
    Ok(())
}

fn collection<R: Read + Seek>(
    class: u32,
    stream: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if stream {
        code.push(W::Call(static_call(
            class,
            ARRAYS,
            "stream",
            "([Ljava/lang/Object;)Ljava/util/stream/Stream;",
            linker,
        )?));
    } else {
        let list = static_call(class, ARRAYS, "asList", AS_LIST, linker)?;
        let enumeration = static_call(
            class,
            COLLECTIONS,
            "enumeration",
            "(Ljava/util/Collection;)Ljava/util/Enumeration;",
            linker,
        )?;
        code.extend([W::Call(list), W::Call(enumeration)]);
    }
    Ok(())
}

fn property<R: Read + Seek>(
    class: u32,
    kind: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend(get(class, abi::NAME, 0));
    code.push(W::LocalSet(1));
    string_chars(1, linker, code)?;
    code.extend(get(class, abi::INDEX_FIELD, 0));
    code.extend([
        W::I32Const(kind),
        empty_array(linker.classes.load("[B")?),
        W::Call(linker.import(Import::NetworkInterfaceProperty)),
        W::LocalSet(1),
        W::LocalTee(2),
        W::I32Const(0),
        W::I32LtS,
    ]);
    socket_error("Network interface property lookup failed", linker, code);
    code.push(W::LocalGet(if kind == abi::HARDWARE { 1 } else { 2 }));
    Ok(vec![PAYLOAD, ValType::I32])
}

fn socket_error<R: Read + Seek>(message: &str, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        linker.exception(Builtin::Crypto(crypto::Class::SocketException)),
        W::Call(concat::word(message, linker)),
        code,
    );
    code.push(W::End);
}

fn equality<R: Read + Seek>(
    class: u32,
    binding: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(class)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    let compare = static_call(
        class,
        Builtin::Objects,
        "equals",
        "(Ljava/lang/Object;Ljava/lang/Object;)Z",
        linker,
    )?;
    let first = if binding {
        abi::BOUND_ADDRESS
    } else {
        abi::NAME
    };
    code.extend(get(class, first, 0));
    code.extend(get(class, first, 1));
    code.extend([
        W::Call(compare),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    if binding {
        for local in [0, 1] {
            code.extend(get(class, abi::BROADCAST, local));
        }
        code.push(W::Call(compare));
        for local in [0, 1] {
            code.extend(get(class, abi::PREFIX, local));
        }
        code.extend([W::I32Eq, W::I32And]);
        return Ok(Vec::new());
    }

    let as_list = static_call(class, ARRAYS, "asList", AS_LIST, linker)?;
    let size = virtual_call(LIST, "size", "()I", linker)?;
    let contains_all = virtual_call(LIST, "containsAll", "(Ljava/util/Collection;)Z", linker)?;
    for (local, output) in [(0, 2), (1, 3)] {
        code.extend(get(class, abi::ADDRESSES, local));
        code.extend([W::Call(as_list), W::LocalTee(output), W::Call(size)]);
    }
    code.extend([
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(3),
        W::LocalGet(2),
        W::Call(contains_all),
        W::Else,
        W::I32Const(0),
        W::End,
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}

fn hash<R: Read + Seek>(
    class: u32,
    binding: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let hash = static_call(
        class,
        Builtin::Objects,
        "hashCode",
        "(Ljava/lang/Object;)I",
        linker,
    )?;
    if binding {
        for slot in [abi::BOUND_ADDRESS, abi::BROADCAST] {
            code.extend(get(class, slot, 0));
            code.push(W::Call(hash));
        }
        code.push(W::I32Add);
        code.extend(get(class, abi::PREFIX, 0));
        code.push(W::I32Add);
    } else {
        code.extend(get(class, abi::NAME, 0));
        code.push(W::Call(hash));
    }
    Ok(())
}

fn text<R: Read + Seek>(
    class: u32,
    binding: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let to_string = linker.object_to_string()?;
    if binding {
        code.extend(get(class, abi::BOUND_ADDRESS, 0));
        code.extend([W::Call(to_string), W::Call(concat::word("/", linker))]);
        code.extend(get(class, abi::PREFIX, 0));
        let integer = static_call(
            class,
            Builtin::Wrapper(crate::wasm::bytecode::boxing::Primitive::Int),
            "toString",
            "(I)Ljava/lang/String;",
            linker,
        )?;
        code.extend([W::Call(integer), W::Call(concat::word(" [", linker))]);
        code.extend(get(class, abi::BROADCAST, 0));
        code.push(W::LocalSet(1));
        concat::object_string(1, linker, code)?;
        code.extend([
            W::Call(concat::word("]", linker)),
            W::Call(linker.concatenate_strings(6)),
        ]);
        return Ok(vec![PAYLOAD]);
    }
    code.extend([W::Call(concat::word("name:", linker))]);
    code.extend(get(class, abi::NAME, 0));
    code.extend([
        W::Call(to_string),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(1),
    ]);
    code.extend(get(class, abi::DISPLAY, 0));
    code.extend([
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(1),
        W::Else,
        W::LocalGet(1),
        W::Call(concat::word(" (", linker)),
        W::LocalGet(2),
        W::Call(concat::word(")", linker)),
        W::Call(linker.concatenate_strings(4)),
        W::End,
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}
