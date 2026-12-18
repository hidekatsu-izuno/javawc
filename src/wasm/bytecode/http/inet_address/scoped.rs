//! IPv6-only construction retains mapped bytes and distinguishes %0 from no zone.
use super::*;

const INTERFACE: Builtin = Builtin::Http(Class::NetworkInterface);
const V6: Builtin = Builtin::Http(Inet6Address);
pub(super) const BY_INTERFACE: &str =
    "(Ljava/lang/String;[BLjava/net/NetworkInterface;)Ljava/net/Inet6Address;";

pub(super) fn construct<R: Read + Seek>(
    interface: bool,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OBJECT: u32 = 3;
    const ADDRESSES: u32 = 4;
    const INDEX: u32 = 5;
    const CANDIDATE: u32 = 6;
    let v6 = instance(Inet6Address, linker);
    let unknown = linker.exception(Builtin::Crypto(crypto::Class::UnknownHostException));
    code.extend([
        W::I32Const(abi::RAW_V6),
        W::LocalGet(1),
        W::RefCastNullable(HeapType::Concrete(bytes)),
        empty_array(bytes),
        W::Call(linker.import(Import::InetAddressCreate)),
        W::Drop,
        W::Drop,
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        unknown,
        W::Call(concat::word("addr is of illegal length", linker)),
        code,
    );
    code.push(W::End);
    normalize_host_name(0, linker, code)?;
    code.extend([W::LocalGet(1), W::LocalGet(0)]);
    if !interface {
        code.extend([
            W::LocalGet(2),
            W::I32Const(0),
            W::I32Const(0),
            W::LocalGet(2),
            W::I32LtS,
            W::Select,
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::LocalGet(2),
            W::I32Eqz,
            W::StructNew(v6),
        ]);
        return Ok(vec![]);
    }
    code.extend([
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::LocalGet(2),
        W::I32Const(0),
        W::StructNew(v6),
        W::LocalSet(OBJECT),
        W::LocalGet(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(OBJECT),
        W::Return,
        W::End,
    ]);
    // Search the supplied snapshot, preserving the exact interface object.
    let array = linker.classes.load("[Ljava/net/InetAddress;")?;
    let nic = linker.classes.load_builtin(INTERFACE);
    code.extend(get(
        nic,
        crate::wasm::archive_runtime::network_interface::ADDRESSES,
        2,
    ));
    code.extend([
        W::LocalSet(ADDRESSES),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(ADDRESSES),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ADDRESSES),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(CANDIDATE),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::LocalGet(CANDIDATE),
        W::RefTestNonNull(HeapType::Concrete(v6)),
        W::I32Eqz,
        W::BrIf(0),
    ]);
    for method in ["isLinkLocalAddress", "isSiteLocalAddress"] {
        let test = virtual_call(V6, method, "()Z", linker)?;
        code.extend([
            W::LocalGet(OBJECT),
            W::Call(test),
            W::LocalGet(CANDIDATE),
            W::Call(test),
            W::I32Eqz,
            W::I32And,
            W::BrIf(0),
        ]);
    }
    code.extend([W::LocalGet(OBJECT), cast(v6)]);
    code.extend(get(v6, layout::INET_ADDRESS_SCOPE, CANDIDATE));
    code.extend([
        W::StructSet {
            struct_type_index: v6,
            field_index: layout::INET_ADDRESS_SCOPE,
        },
        W::LocalGet(OBJECT),
        W::Return,
        W::End,
        W::End,
    ]);
    exceptions::throw_new_with_message(
        unknown,
        W::Call(concat::word("no scope_id found", linker)),
        code,
    );
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}

pub(super) fn literal<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    // create() uses slot 0 for the input, 1 for the octets, 3 for the name kind.
    let class = linker.classes.load_builtin(V6);
    let find = static_call(
        class,
        INTERFACE,
        "getByName",
        "(Ljava/lang/String;)Ljava/net/NetworkInterface;",
        linker,
    )?;
    let construct = static_call(class, V6, "getByAddress", BY_INTERFACE, linker)?;
    let string = Builtin::String;
    let index = virtual_call(string, "indexOf", "(I)I", linker)?;
    let length = virtual_call(string, "length", "()I", linker)?;
    let ends = virtual_call(string, "endsWith", "(Ljava/lang/String;)Z", linker)?;
    let part = virtual_call(string, "substring", "(II)Ljava/lang/String;", linker)?;
    code.extend([
        W::LocalGet(3),
        W::I32Const(abi::NAMED_SCOPE),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(0),
        W::I32Const(37),
        W::Call(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(0),
        W::Call(length),
        W::LocalGet(0),
        W::Call(concat::word("]", linker)),
        W::Call(ends),
        W::I32Sub,
        W::Call(part),
        W::Call(find),
        W::LocalTee(4),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::LocalGet(1),
        W::LocalGet(4),
        W::Call(construct),
        W::Return,
        W::End,
        W::RefNull(NULL_REF),
        W::Br(1),
    ]);
    exceptions::close_catch(code);
    // Translate missing or incompatible interfaces into the usual literal error.
    code.extend([
        W::LocalTee(4),
        W::RefTestNullable(HeapType::Concrete(linker.exception(Builtin::IOException))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::Throw(TAG),
        W::End,
        W::RefNull(NULL_REF),
        W::LocalSet(1),
        W::End,
    ]);
    Ok(())
}
