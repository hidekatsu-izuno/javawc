//! Dispatch application-supplied DatagramSocketImpl objects in the guest.
use super::*;
use crate::wasm::bytecode::{boxing::Primitive, concat::word, documents::virtual_call_from};

const IMPL: Builtin = Builtin::Crypto(Net::DatagramSocketImpl);
const FACTORY: Builtin = Builtin::Crypto(Net::DatagramSocketImplFactory);
const OPTIONS: Builtin = Builtin::Crypto(Net::SocketOptions);
const READY: u32 = 9;
const BOUND: u32 = 10;
pub(super) const SLOT: u32 = 8;

pub(super) fn register<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let slot = l.datagram_factory();
    c.extend([
        W::GlobalGet(slot),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        l.exception(ERROR),
        W::Call(word("factory already defined", l)),
        c,
    );
    c.push(W::End);
    l.publish_shared_object(0, c);
    c.extend([W::LocalGet(0), W::GlobalSet(slot)]);
}

fn call<R: Read + Seek>(name: &str, desc: &str, l: &mut Linker<R>) -> Result<W<'static>> {
    let caller = l.classes.load_builtin(IMPL);
    Ok(W::Call(virtual_call_from(caller, IMPL, name, desc, l)?))
}

fn ensure<R: Read + Seek>(ty: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend(get(ty, READY, 0));
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    c.extend(get(ty, SLOT, 0));
    c.push(call("create", "()V", l)?);
    assign(ty, READY, W::I32Const(1), c);
    c.push(W::End);
    Ok(())
}

pub(super) fn init<R: Read + Seek>(
    ty: u32,
    multi: bool,
    kind: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let slot = l.datagram_factory();
    c.extend([
        W::GlobalGet(slot),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::GlobalGet(slot),
        W::Call(virtual_call(
            FACTORY,
            "createDatagramSocketImpl",
            "()Ljava/net/DatagramSocketImpl;",
            l,
        )?),
        W::LocalTee(tmp + 1),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::NullPointerException),
        W::Call(word(
            "Implementation returned by installed DatagramSocketImplFactory is null",
            l,
        )),
        c,
    );
    c.push(W::End);
    assign(ty, SLOT, W::LocalGet(tmp + 1), c);
    assign(ty, REMOTE, W::I32Const(-1), c);
    ensure(ty, l, c)?;
    if multi {
        c.extend([
            W::LocalGet(0),
            W::I32Const(1),
            W::Call(virtual_call(SOCKET, "setReuseAddress", "(Z)V", l)?),
        ]);
    }
    if kind == 3 {
        c.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(1),
        ]);
    } else {
        let (a, init) = collections::constructor(ty, ISA, "(Ljava/net/InetAddress;I)V", l)?;
        c.extend([
            W::StructNewDefault(a),
            W::LocalTee(tmp + 1),
            if kind == 2 {
                W::LocalGet(2)
            } else {
                W::RefNull(NULL_REF)
            },
            if kind == 0 {
                W::I32Const(0)
            } else {
                W::LocalGet(1)
            },
            W::Call(init),
            W::LocalGet(0),
            W::LocalGet(tmp + 1),
        ]);
    }
    c.push(W::Call(virtual_call(SOCKET, "bind", BIND, l)?));
    if kind == 3 {
        c.push(W::End);
    }
    if l.classes.target_release() >= 17 {
        // An implementation can decline the optional SO_BROADCAST default.
        exceptions::open_catch(c);
        c.extend([
            W::LocalGet(0),
            W::I32Const(1),
            W::Call(virtual_call(SOCKET, "setBroadcast", "(Z)V", l)?),
            W::RefNull(NULL_REF),
            W::Br(1),
        ]);
        exceptions::close_catch(c);
        c.extend([
            W::LocalTee(tmp + 1),
            W::RefTestNullable(HeapType::Concrete(l.exception(Builtin::IOException))),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(tmp + 1),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
    }
    c.extend([W::Return, W::End]);
    Ok(())
}

pub(super) fn begin(ty: u32, c: &mut Vec<W<'static>>) {
    c.extend(get(ty, SLOT, 0));
    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
}

pub(super) fn endpoint<R: Read + Seek>(
    ty: u32,
    connect: bool,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    begin(ty, c);
    ensure(ty, l, c)?;
    if connect {
        auto_bind(ty, l, c)?;
        c.extend(get(ty, SLOT, 0));
        c.extend([
            W::LocalGet(tmp + 1),
            W::LocalGet(tmp),
            call("connect", "(Ljava/net/InetAddress;I)V", l)?,
        ]);
        assign(ty, PEER, W::LocalGet(tmp + 1), c);
        assign(ty, REMOTE, W::LocalGet(tmp), c);
    } else {
        c.extend(get(ty, BOUND, 0));
        reject(ERROR, l, c);
        let bytes = l.classes.load("[B")?;
        c.extend([
            W::LocalGet(tmp + 1),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(4),
            W::ArrayNewDefault(bytes),
            W::Call(static_call(
                ty,
                INET,
                "getByAddress",
                "([B)Ljava/net/InetAddress;",
                l,
            )?),
            W::LocalSet(tmp + 1),
            W::End,
        ]);
        exceptions::open_catch(c);
        c.extend(get(ty, SLOT, 0));
        c.extend([
            W::LocalGet(tmp),
            W::LocalGet(tmp + 1),
            call("bind", "(ILjava/net/InetAddress;)V", l)?,
            W::RefNull(NULL_REF),
            W::Br(1),
        ]);
        exceptions::close_catch(c);
        c.extend([
            W::LocalTee(tmp + 2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(tmp + 2),
            W::RefTestNonNull(HeapType::Concrete(l.exception(ERROR))),
            W::If(BlockType::Empty),
        ]);
        c.extend(get(ty, SLOT, 0));
        c.extend([
            call("close", "()V", l)?,
            W::End,
            W::LocalGet(tmp + 2),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
        assign(ty, LOCAL, W::LocalGet(tmp + 1), c);
        assign(ty, BOUND, W::I32Const(1), c);
        assign(ty, PORT, W::LocalGet(tmp), c);
    }
    c.extend([W::Return, W::End]);
    Ok(())
}

fn auto_bind<R: Read + Seek>(ty: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend(get(ty, BOUND, 0));
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::RefNull(NULL_REF),
        W::Call(virtual_call(SOCKET, "bind", BIND, l)?),
        W::End,
    ]);
    Ok(())
}

pub(super) fn transfer<R: Read + Seek>(
    ty: u32,
    receive: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    begin(ty, c);
    auto_bind(ty, l, c)?;
    c.extend(get(ty, SLOT, 0));
    c.extend([
        W::LocalGet(1),
        call(if receive { "receive" } else { "send" }, SEND, l)?,
        W::Return,
        W::End,
    ]);
    Ok(())
}

pub(super) fn before<R: Read + Seek>(
    method: Method,
    ty: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use Method::*;
    if !matches!(
        method,
        Bound
            | Address(true)
            | Port(true)
            | Close
            | Disconnect
            | Timeout(_)
            | Option(..)
            | Options(_)
            | Group(..)
            | Interface(..)
    ) {
        return Ok(());
    }
    begin(ty, c);
    if !matches!(
        method,
        Bound | Close | Disconnect | Address(true) | Port(true)
    ) {
        closed(ty, c);
        reject(ERROR, l, c);
        ensure(ty, l, c)?;
    }
    match method {
        Bound => c.extend(get(ty, BOUND, 0)),
        Address(true) => {
            closed(ty, c);
            c.extend([
                W::If(BlockType::Empty),
                W::RefNull(NULL_REF),
                W::Return,
                W::End,
            ]);
            exceptions::open_catch(c);
            ensure(ty, l, c)?;
            c.extend(get(ty, SLOT, 0));
            c.extend([
                W::I32Const(15),
                W::Call(virtual_call(
                    OPTIONS,
                    "getOption",
                    "(I)Ljava/lang/Object;",
                    l,
                )?),
                W::LocalTee(1),
                W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(INET))),
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::Return,
                W::End,
                W::RefNull(NULL_REF),
                W::Br(1),
            ]);
            exceptions::close_catch(c);
            c.extend([
                W::LocalTee(1),
                W::RefTestNullable(HeapType::Concrete(l.exception(Builtin::Exception))),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::Throw(exceptions::TAG),
                W::End,
            ]);
            let bytes = l.classes.load("[B")?;
            c.extend([
                W::I32Const(4),
                W::ArrayNewDefault(bytes),
                W::Call(static_call(
                    ty,
                    INET,
                    "getByAddress",
                    "([B)Ljava/net/InetAddress;",
                    l,
                )?),
            ]);
        }
        Port(true) => {
            closed(ty, c);
            c.extend([W::If(BlockType::Empty), W::I32Const(-1), W::Return, W::End]);
            ensure(ty, l, c)?;
            c.extend(get(ty, SLOT, 0));
            c.push(call("getLocalPort", "()I", l)?);
        }
        Close | Disconnect => {
            closed(ty, c);
            c.extend([W::If(BlockType::Empty), W::Return, W::End]);
            if matches!(method, Disconnect) {
                c.extend(get(ty, PEER, 0));
                c.extend([W::RefIsNull, W::If(BlockType::Empty), W::Return, W::End]);
                c.extend(get(ty, SLOT, 0));
                c.push(call("disconnect", "()V", l)?);
                assign(ty, PEER, W::RefNull(NULL_REF), c);
                assign(ty, REMOTE, W::I32Const(-1), c);
            } else {
                c.extend(get(ty, SLOT, 0));
                c.push(call("close", "()V", l)?);
                assign(ty, FD, W::I32Const(-1), c);
            }
        }
        Options(set) => {
            c.extend(get(ty, SLOT, 0));
            if set.is_some() {
                nonnull(1, l, c);
                c.push(W::LocalGet(1));
            }
            match set {
                None => c.push(call("supportedOptions", "()Ljava/util/Set;", l)?),
                Some(true) => c.extend([
                    W::LocalGet(2),
                    call(
                        "setOption",
                        "(Ljava/net/SocketOption;Ljava/lang/Object;)V",
                        l,
                    )?,
                    W::LocalGet(0),
                ]),
                Some(false) => c.push(call(
                    "getOption",
                    "(Ljava/net/SocketOption;)Ljava/lang/Object;",
                    l,
                )?),
            }
        }
        Group(join, legacy, _) => {
            c.extend(get(ty, SLOT, 0));
            c.push(W::LocalGet(1));
            if legacy {
                c.push(call(
                    if join { "join" } else { "leave" },
                    "(Ljava/net/InetAddress;)V",
                    l,
                )?);
            } else {
                c.extend([
                    W::LocalGet(2),
                    call(if join { "joinGroup" } else { "leaveGroup" }, GROUP, l)?,
                ]);
            }
        }
        Option(_, 33 | -33, set) => {
            let byte = matches!(method, Option(_, -33, _));
            let (name, desc) = match (byte, set) {
                (true, true) => ("setTTL", "(B)V"),
                (true, false) => ("getTTL", "()B"),
                (false, true) => ("setTimeToLive", "(I)V"),
                (false, false) => ("getTimeToLive", "()I"),
            };
            c.extend(get(ty, SLOT, 0));
            if set {
                c.push(W::LocalGet(1));
            }
            c.push(call(name, desc, l)?);
        }
        _ => {
            let (id, set, kind) = match method {
                Timeout(set) => (4102, set, Some(Primitive::Int)),
                Interface(set, address) => (if address { 16 } else { 31 }, set, None),
                Option(_, key, set) => match key {
                    1 => (3, set, Some(Primitive::Int)),
                    2 => (4, set, Some(Primitive::Boolean)),
                    6 => (32, set, Some(Primitive::Boolean)),
                    7 => (4097, set, Some(Primitive::Int)),
                    8 => (4098, set, Some(Primitive::Int)),
                    34 => (18, set, Some(Primitive::Boolean)),
                    _ => unreachable!(),
                },
                _ => unreachable!(),
            };
            if set {
                match id {
                    4102 => {
                        c.extend([W::LocalGet(1), W::I32Const(0), W::I32LtS]);
                        reject(ARG, l, c);
                    }
                    4097 | 4098 => {
                        c.extend([W::LocalGet(1), W::I32Const(0), W::I32LeS]);
                        reject(ARG, l, c);
                    }
                    3 => {
                        c.extend([W::LocalGet(1), W::I32Const(255), W::I32GtU]);
                        reject(ARG, l, c);
                    }
                    _ => {}
                }
            }
            c.extend(get(ty, SLOT, 0));
            c.push(W::I32Const(id));
            if set {
                c.push(W::LocalGet(1));
                if let Some(kind) = kind {
                    c.push(W::Call(l.wrapper_factory(kind)));
                }
                c.push(W::Call(virtual_call(
                    OPTIONS,
                    "setOption",
                    "(ILjava/lang/Object;)V",
                    l,
                )?));
            } else {
                c.push(W::Call(virtual_call(
                    OPTIONS,
                    "getOption",
                    "(I)Ljava/lang/Object;",
                    l,
                )?));
                if let Some(kind) = kind {
                    let wrapper = l.classes.load_builtin(Builtin::Wrapper(kind));
                    c.extend([
                        cast(wrapper),
                        W::StructGet {
                            struct_type_index: wrapper,
                            field_index: 0,
                        },
                    ]);
                }
            }
        }
    }
    c.extend([W::Return, W::End]);
    Ok(())
}
