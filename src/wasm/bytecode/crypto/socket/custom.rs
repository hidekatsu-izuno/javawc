//! A socket handle either references a host endpoint or an externalized
//! WasmGC state record. Keep custom implementations and their callbacks in Java.
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive, collections, concat::word, documents::virtual_call_from, http,
    instant::static_call,
};
const IMPL: Builtin = Builtin::Crypto(SocketImpl);
const FACTORY: Builtin = Builtin::Crypto(SocketImplFactory);
const OPTIONS: Builtin = Builtin::Crypto(SocketOptions);
const ISA: Builtin = Builtin::Crypto(InetSocketAddress);
const INET: Builtin = Builtin::Http(http::Class::InetAddress);
const ERROR: Builtin = Builtin::Crypto(SocketException);
const CREATED: i32 = 1;
const BOUND: i32 = 2;
const CONNECTED: i32 = 4;
const CLOSED: i32 = 8;
const INPUT: i32 = 16;
const OUTPUT: i32 = 32;
const ACCEPTED: i32 = CREATED | BOUND | CONNECTED;
const INET_DESC: &str = "()Ljava/net/InetAddress;";

struct State {
    socket: u32,
    state: u32,
    local: u32,
}
impl State {
    fn load(&self, c: &mut Vec<W<'static>>) {
        field(self.socket, 0, self.local, c);
        c.push(W::AnyConvertExtern);
    }
    fn test(&self, c: &mut Vec<W<'static>>) {
        self.load(c);
        c.push(W::RefTestNonNull(HeapType::Concrete(self.state)));
    }
    fn record(&self, c: &mut Vec<W<'static>>) {
        self.load(c);
        c.push(cast(self.state));
    }
    fn get(&self, index: u32, c: &mut Vec<W<'static>>) {
        self.record(c);
        c.push(W::StructGet {
            struct_type_index: self.state,
            field_index: index,
        });
    }
    fn target(&self, c: &mut Vec<W<'static>>) {
        self.get(0, c);
    }
    fn flag(&self, mask: i32, c: &mut Vec<W<'static>>) {
        self.get(1, c);
        c.extend([W::I32Const(mask), W::I32And, W::I32Eqz, W::I32Eqz]);
    }
    fn mark(&self, mask: i32, c: &mut Vec<W<'static>>) {
        self.record(c);
        self.get(1, c);
        c.extend([
            W::I32Const(mask),
            W::I32Or,
            W::StructSet {
                struct_type_index: self.state,
                field_index: 1,
            },
        ]);
    }
    fn check<R: Read + Seek>(
        &self,
        mask: i32,
        required: bool,
        message: &str,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) {
        self.flag(mask, c);
        if required {
            c.push(W::I32Eqz);
        }
        reject(message, l, c);
    }
    fn create<R: Read + Seek>(
        &self,
        stream: W<'static>,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<()> {
        self.flag(CREATED, c);
        c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        self.target(c);
        c.extend([stream, call("create", "(Z)V", l)?]);
        self.mark(CREATED, c);
        c.push(W::End);
        Ok(())
    }
    fn bind<R: Read + Seek>(
        &self,
        addr: Option<u32>,
        port: Option<u32>,
        backlog: Option<W<'static>>,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<()> {
        self.target(c);
        if let Some(local) = addr {
            c.extend([
                W::LocalGet(local),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
            ]);
            wildcard(self.socket, l, c)?;
            c.extend([W::Else, W::LocalGet(local), W::End]);
        } else {
            wildcard(self.socket, l, c)?;
        }
        c.extend([
            port.map_or(W::I32Const(0), W::LocalGet),
            call("bind", "(Ljava/net/InetAddress;I)V", l)?,
        ]);
        if let Some(n) = backlog {
            self.listen(n, l, c)?;
        }
        self.mark(BOUND, c);
        Ok(())
    }
    fn listen<R: Read + Seek>(
        &self,
        n: W<'static>,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<()> {
        self.target(c);
        c.extend([
            n.clone(),
            W::I32Const(50),
            n,
            W::I32Const(0),
            W::I32GtS,
            W::Select,
            call("listen", "(I)V", l)?,
        ]);
        Ok(())
    }
}
fn wildcard<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let bytes = l.classes.load("[B")?;
    c.extend([
        W::I32Const(4),
        W::ArrayNewDefault(bytes),
        W::Call(static_call(
            class,
            INET,
            "getByAddress",
            "([B)Ljava/net/InetAddress;",
            l,
        )?),
    ]);
    Ok(())
}
fn call<R: Read + Seek>(name: &str, desc: &str, l: &mut Linker<R>) -> Result<W<'static>> {
    let caller = l.classes.load_builtin(IMPL);
    Ok(W::Call(virtual_call_from(caller, IMPL, name, desc, l)?))
}
fn reject<R: Read + Seek>(message: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(l.exception(ERROR), W::Call(word(message, l)), c);
    c.push(W::End);
}
pub(super) fn register<R: Read + Seek>(server: bool, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let slot = l.socket_factory(server);
    c.extend([W::GlobalGet(slot), W::RefIsNull, W::I32Eqz]);
    reject("factory already defined", l, c);
    l.publish_shared_object(0, c);
    c.extend([W::LocalGet(0), W::GlobalSet(slot)]);
}
pub(super) fn direct<R: Read + Seek>(
    class: u32,
    server: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    if server {
        nonnull(1, l, c);
    } else {
        c.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Empty),
            NULL_HANDLE,
        ]);
        open(false, 3, 2, l, c);
        set_field(class, 0, [W::LocalGet(3)], c);
        c.extend([W::Return, W::End]);
    }
    set_field(
        class,
        0,
        [
            W::LocalGet(1),
            W::I32Const(0),
            W::StructNew(instance(SocketState, l)),
            W::ExternConvertAny,
        ],
        c,
    );
}
pub(super) fn constructor<R: Read + Seek>(
    method: Op,
    class: u32,
    server: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let slot = l.socket_factory(server);
    let s = State {
        socket: class,
        state: instance(SocketState, l),
        local: 0,
    };
    c.extend([
        W::GlobalGet(slot),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    set_field(
        class,
        0,
        [
            W::GlobalGet(slot),
            W::Call(virtual_call(
                FACTORY,
                "createSocketImpl",
                "()Ljava/net/SocketImpl;",
                l,
            )?),
            W::I32Const(0),
            W::StructNew(s.state),
            W::ExternConvertAny,
        ],
        c,
    );
    match method {
        Op::Init(_, 0) => {}
        Op::Init(true, n) => {
            address::check_port(1, l, c)?;
            s.create(W::I32Const(1), l, c)?;
            s.bind(
                (n == 3).then_some(3),
                Some(1),
                Some(if n >= 2 {
                    W::LocalGet(2)
                } else {
                    W::I32Const(50)
                }),
                l,
                c,
            )?;
        }
        _ => {
            let named = matches!(
                method,
                Op::Init(false, 2) | Op::InitLegacy(true) | Op::InitInet { resolve: true, .. }
            );
            if !named {
                nonnull(1, l, c);
            }
            address::check_port(2, l, c)?;
            let legacy = matches!(method, Op::InitLegacy(_));
            if legacy && l.classes.target_release() >= 25 {
                c.extend([W::LocalGet(3), W::I32Eqz, W::If(BlockType::Empty)]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::IllegalArgumentException),
                    W::Call(word(
                        "Socket constructor does not support creation of datagram sockets",
                        l,
                    )),
                    c,
                );
                c.push(W::End);
            }
            s.create(
                if legacy {
                    W::LocalGet(3)
                } else {
                    W::I32Const(1)
                },
                l,
                c,
            )?;
            if matches!(method, Op::InitInet { bind: true, .. }) {
                address::check_port(4, l, c)?;
                s.bind(Some(3), Some(4), None, l, c)?;
            } else if matches!(method, Op::InitLegacy(false)) {
                s.bind(None, None, None, l, c)?;
            }
            s.target(c);
            c.extend([NULL, W::LocalGet(2), W::LocalGet(1)]);
            if named {
                c.push(W::Call(static_call(
                    class,
                    INET,
                    "getByName",
                    "(Ljava/lang/String;)Ljava/net/InetAddress;",
                    l,
                )?));
            }
            c.extend([
                W::StructNew(instance(InetSocketAddress, l)),
                W::I32Const(0),
                call("connect", "(Ljava/net/SocketAddress;I)V", l)?,
            ]);
            s.mark(BOUND | CONNECTED, c);
        }
    }
    c.extend([W::Return, W::End]);
    Ok(())
}

// ServerSocket supplies fresh placeholder objects to a custom accept callback.
// Clear partial peer information if the callback throws.
fn prepare_accept<R: Read + Seek>(
    client: &State,
    initialize: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    use super::super::socket_impl::{ADDRESS, FD, LOCAL_PORT, REMOTE_PORT};
    use crate::wasm::bytecode::filesystem::path::descriptor;
    let class = l.classes.load_builtin(IMPL);
    for index in [FD, ADDRESS, REMOTE_PORT, LOCAL_PORT] {
        if !initialize && index == FD && l.classes.target_release() < 17 {
            continue;
        }
        client.target(c);
        c.extend([
            cast(class),
            match index {
                FD if initialize => W::StructNewDefault(l.builtin_instance(descriptor::KIND)),
                ADDRESS if initialize => W::StructNewDefault(l.builtin_instance(INET)),
                FD | ADDRESS => NULL,
                _ => W::I32Const(0),
            },
            W::StructSet {
                struct_type_index: class,
                field_index: index,
            },
        ]);
    }
}

pub(super) fn impl_accept<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, l, c);
    let server = State {
        socket: class,
        state: instance(SocketState, l),
        local: 0,
    };
    let client = State {
        socket: instance(Socket, l),
        state: server.state,
        local: 1,
    };
    server.test(c);
    client.test(c);
    c.push(W::I32Ne);
    fail_if(Builtin::IOException, l, c);
    server.test(c);
    c.push(W::If(BlockType::Empty));
    server.check(CLOSED, false, "Socket is closed", l, c);
    server.check(BOUND, true, "Socket is not bound yet", l, c);
    prepare_accept(&client, true, l, c);
    exceptions::open_catch(c);
    server.target(c);
    client.target(c);
    c.push(call("accept", "(Ljava/net/SocketImpl;)V", l)?);
    client.mark(ACCEPTED, c);
    c.push(W::Return);
    exceptions::close_catch(c);
    prepare_accept(&client, false, l, c);
    c.extend([W::Throw(exceptions::TAG), W::End]);
    native(class, c);
    c.extend([W::Call(l.import(Import::SocketAccept)), W::LocalSet(3)]);
    check_status(2, 0, l, c);
    // The platform implementation replaces the old connection. Keep SO_TIMEOUT
    // and discard the newly accepted connection if the target is already closed.
    let release = l.classes.target_release();
    if release >= 17 {
        field(client.socket, 0, 1, c);
        c.push(W::RefAsNonNull);
        control(op::GET_TIMEOUT, W::I32Const(0), l, c);
        c.extend([
            W::LocalTee(2),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        if release >= 21 {
            c.extend([W::LocalGet(3), W::RefAsNonNull]);
            control(op::CLOSE, W::I32Const(0), l, c);
            c.push(W::Drop);
            exceptions::throw_new_with_message(
                l.exception(ERROR),
                W::Call(word("Socket is closed", l)),
                c,
            );
        }
        c.extend([W::Else, W::LocalGet(3), W::RefAsNonNull]);
        control(op::SET_TIMEOUT, W::LocalGet(2), l, c);
        c.extend([W::Drop, W::End]);
        field(client.socket, 0, 1, c);
        c.push(W::RefAsNonNull);
        control(op::CLOSE, W::I32Const(0), l, c);
        c.push(W::Drop);
    }
    if release >= 21 {
        for index in [1, 2] {
            c.extend([
                W::LocalGet(1),
                cast(client.socket),
                NULL,
                W::StructSet {
                    struct_type_index: client.socket,
                    field_index: index,
                },
            ]);
        }
    }
    c.extend([
        W::LocalGet(1),
        cast(client.socket),
        W::LocalGet(3),
        W::StructSet {
            struct_type_index: client.socket,
            field_index: 0,
        },
    ]);
    Ok(())
}

pub(super) fn dispatch<R: Read + Seek>(
    method: Op,
    class: u32,
    server: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use Op::*;
    match method {
        Init(..) | InitInet { .. } | InitLegacy(_) => {
            return constructor(method, class, server, l, c);
        }
        Bind
        | Connect(..)
        | Accept
        | Endpoint { .. }
        | Control(..)
        | Stream(_)
        | GenericOption(_)
        | SupportedOptions
        | Linger => {}
        _ => return Ok(()),
    }
    let s = State {
        socket: class,
        state: instance(SocketState, l),
        local: 0,
    };
    s.test(c);
    c.push(W::If(BlockType::Empty));
    match method {
        Control(op::IS_CLOSED, _, _) => s.flag(CLOSED, c),
        Control(op::IS_CONNECTED, _, _) => s.flag(CONNECTED, c),
        Control(op::IS_BOUND, _, _) => s.flag(BOUND, c),
        Control(op::IS_INPUT_SHUTDOWN, _, _) => s.flag(INPUT, c),
        Control(op::IS_OUTPUT_SHUTDOWN, _, _) => s.flag(OUTPUT, c),
        Control(op::CLOSE, _, _) => {
            s.get(1, c);
            c.extend([
                W::I32Const(CLOSED | CREATED),
                W::I32And,
                W::I32Const(CREATED),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            s.target(c);
            c.extend([call("close", "()V", l)?, W::End]);
            s.mark(CLOSED, c);
        }
        Control(key @ (op::LOCAL_PORT | op::PEER_PORT), _, _) => {
            let local = key == op::LOCAL_PORT;
            s.flag(if local { BOUND } else { CONNECTED }, c);
            c.push(W::If(BlockType::Result(ValType::I32)));
            s.target(c);
            c.extend([
                call(if local { "getLocalPort" } else { "getPort" }, "()I", l)?,
                W::Else,
                W::I32Const(if local { -1 } else { 0 }),
                W::End,
            ]);
        }
        Endpoint { peer, wrapped } => {
            s.flag(if peer { CONNECTED } else { BOUND }, c);
            c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
            if !wrapped && !server && !peer {
                wildcard(class, l, c)?;
            } else {
                c.push(NULL);
            }
            c.extend([W::Return, W::End]);
            if wrapped {
                c.push(NULL);
                s.target(c);
                c.push(call(
                    if peer { "getPort" } else { "getLocalPort" },
                    "()I",
                    l,
                )?);
            }
            s.target(c);
            if server || peer {
                c.push(call("getInetAddress", INET_DESC, l)?);
            } else {
                c.extend([
                    W::I32Const(15),
                    W::Call(virtual_call(
                        OPTIONS,
                        "getOption",
                        "(I)Ljava/lang/Object;",
                        l,
                    )?),
                ]);
            }
            if wrapped {
                c.push(W::StructNew(instance(InetSocketAddress, l)));
            }
        }
        _ => {
            s.check(CLOSED, false, "Socket is closed", l, c);
            s.create(W::I32Const(1), l, c)?;
            match method {
                Bind | Connect(true, _) => {
                    s.check(BOUND, false, "Already bound", l, c);
                    c.extend([
                        W::LocalGet(1),
                        W::RefTestNullable(HeapType::Concrete(instance(InetSocketAddress, l))),
                        W::I32Eqz,
                    ]);
                    fail_if(Builtin::IllegalArgumentException, l, c);
                    c.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(1),
                        W::Call(virtual_call(ISA, "isUnresolved", "()Z", l)?),
                    ]);
                    reject("Unresolved address", l, c);
                    c.push(W::End);
                    s.target(c);
                    c.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::If(BlockType::Result(PAYLOAD)),
                    ]);
                    wildcard(class, l, c)?;
                    c.extend([
                        W::Else,
                        W::LocalGet(1),
                        W::Call(virtual_call(ISA, "getAddress", INET_DESC, l)?),
                        W::End,
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::If(BlockType::Result(ValType::I32)),
                        W::I32Const(0),
                        W::Else,
                        W::LocalGet(1),
                        W::Call(virtual_call(ISA, "getPort", "()I", l)?),
                        W::End,
                        call("bind", "(Ljava/net/InetAddress;I)V", l)?,
                    ]);
                    if server {
                        s.listen(
                            if matches!(method, Connect(_, true)) {
                                W::LocalGet(2)
                            } else {
                                W::I32Const(50)
                            },
                            l,
                            c,
                        )?;
                    }
                    s.mark(BOUND, c);
                }
                Connect(false, timeout) => {
                    s.check(CONNECTED, false, "already connected", l, c);
                    c.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(instance(InetSocketAddress, l))),
                        W::I32Eqz,
                    ]);
                    fail_if(Builtin::IllegalArgumentException, l, c);
                    if timeout {
                        c.extend([W::LocalGet(2), W::I32Const(0), W::I32LtS]);
                        fail_if(Builtin::IllegalArgumentException, l, c);
                    }
                    s.target(c);
                    c.extend([
                        W::LocalGet(1),
                        if timeout {
                            W::LocalGet(2)
                        } else {
                            W::I32Const(0)
                        },
                        call("connect", "(Ljava/net/SocketAddress;I)V", l)?,
                    ]);
                    s.mark(BOUND | CONNECTED, c);
                }
                Accept => {
                    s.check(BOUND, true, "Socket is not bound yet", l, c);
                    let (client, init) =
                        collections::constructor(class, Builtin::Crypto(Socket), "()V", l)?;
                    let accept = virtual_call_from(
                        class,
                        Builtin::Crypto(ServerSocket),
                        "implAccept",
                        "(Ljava/net/Socket;)V",
                        l,
                    )?;
                    c.extend([
                        W::StructNewDefault(client),
                        W::LocalTee(3),
                        W::Call(init),
                        W::LocalGet(0),
                        W::LocalGet(3),
                        W::Call(accept),
                        W::LocalGet(3),
                    ]);
                }
                Stream(output) => {
                    s.check(CONNECTED, true, "Socket is not connected", l, c);
                    s.check(
                        if output { OUTPUT } else { INPUT },
                        false,
                        if output {
                            "Socket output is shutdown"
                        } else {
                            "Socket input is shutdown"
                        },
                        l,
                        c,
                    );
                    let wrap = l.classes.target_release() >= 17;
                    let index = if output { 2 } else { 1 };
                    if wrap {
                        field(class, index, 0, c);
                        c.extend([
                            W::LocalTee(2),
                            W::RefIsNull,
                            W::If(BlockType::Empty),
                            NULL_HANDLE,
                            W::LocalGet(0),
                        ]);
                    }
                    s.target(c);
                    c.push(if output {
                        call("getOutputStream", "()Ljava/io/OutputStream;", l)?
                    } else {
                        call("getInputStream", "()Ljava/io/InputStream;", l)?
                    });
                    if wrap {
                        c.extend([
                            W::StructNew(instance(
                                if output { SocketOutput } else { SocketInput },
                                l,
                            )),
                            W::LocalSet(2),
                        ]);
                        set_field(class, index, [W::LocalGet(2)], c);
                        c.extend([W::End, W::LocalGet(2)]);
                    }
                }
                Control(key @ (op::SHUTDOWN_INPUT | op::SHUTDOWN_OUTPUT), _, _) => {
                    s.check(CONNECTED, true, "Socket is not connected", l, c);
                    let input = key == op::SHUTDOWN_INPUT;
                    let flag = if input { INPUT } else { OUTPUT };
                    s.check(
                        flag,
                        false,
                        if input {
                            "Socket input is already shutdown"
                        } else {
                            "Socket output is already shutdown"
                        },
                        l,
                        c,
                    );
                    s.target(c);
                    c.push(call(
                        if input {
                            "shutdownInput"
                        } else {
                            "shutdownOutput"
                        },
                        "()V",
                        l,
                    )?);
                    s.mark(flag, c);
                }
                Control(op::SEND_URGENT, _, _) => {
                    s.target(c);
                    c.extend([call("supportsUrgentData", "()Z", l)?, W::I32Eqz]);
                    reject("Urgent data not supported", l, c);
                    s.target(c);
                    c.extend([W::LocalGet(1), call("sendUrgentData", "(I)V", l)?]);
                }
                SupportedOptions => {
                    s.target(c);
                    c.push(call("supportedOptions", SUPPORTED_OPTIONS, l)?);
                }
                GenericOption(set) => {
                    nonnull(1, l, c);
                    s.target(c);
                    c.push(W::LocalGet(1));
                    if set {
                        c.extend([
                            W::LocalGet(2),
                            call(
                                "setOption",
                                "(Ljava/net/SocketOption;Ljava/lang/Object;)V",
                                l,
                            )?,
                            W::LocalGet(0),
                        ]);
                    } else {
                        c.push(call("getOption", GET_OPTION, l)?);
                    }
                }
                Control(..) | Linger => option(&s, method, l, c)?,
                _ => unreachable!(),
            }
        }
    }
    c.extend([W::Return, W::End]);
    Ok(())
}

fn option<R: Read + Seek>(
    s: &State,
    method: Op,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (id, set, kind) = match method {
        Op::Linger => (128, true, Primitive::Int),
        Op::Control(op::SET_TIMEOUT | op::GET_TIMEOUT, set, _) => (4102, set, Primitive::Int),
        Op::Control(key, set, _) => {
            let (id, kind) = match op::tcp_option(key).0 {
                op::KEEP_ALIVE => (8, Primitive::Boolean),
                op::NO_DELAY => (1, Primitive::Boolean),
                op::REUSE_ADDRESS => (4, Primitive::Boolean),
                op::OOB_INLINE => (4099, Primitive::Boolean),
                op::SEND_BUFFER => (4097, Primitive::Int),
                op::RECEIVE_BUFFER => (4098, Primitive::Int),
                op::TRAFFIC_CLASS => (3, Primitive::Int),
                op::LINGER => (128, Primitive::Int),
                _ => unreachable!(),
            };
            (id, set, kind)
        }
        _ => unreachable!(),
    };
    s.target(c);
    c.push(W::I32Const(id));
    if set {
        if id == 128 {
            c.extend([
                W::LocalGet(1),
                W::If(BlockType::Result(PAYLOAD)),
                W::LocalGet(2),
                W::I32Const(0),
                W::I32LtS,
            ]);
            fail_if(Builtin::IllegalArgumentException, l, c);
            c.extend([
                W::LocalGet(2),
                W::I32Const(65535),
                W::LocalGet(2),
                W::I32Const(65535),
                W::I32LtS,
                W::Select,
                W::Call(l.wrapper_factory(kind)),
                W::Else,
                W::I32Const(0),
                W::Call(l.wrapper_factory(Primitive::Boolean)),
                W::End,
            ]);
        } else {
            if matches!(id, 4097 | 4098 | 4102 | 3) {
                c.extend([
                    W::LocalGet(1),
                    W::I32Const(if id == 3 { 255 } else { 0 }),
                    match id {
                        3 => W::I32GtU,
                        4102 => W::I32LtS,
                        _ => W::I32LeS,
                    },
                ]);
                fail_if(Builtin::IllegalArgumentException, l, c);
            }
            c.extend([W::LocalGet(1), W::Call(l.wrapper_factory(kind))]);
        }
        c.push(W::Call(virtual_call(
            OPTIONS,
            "setOption",
            "(ILjava/lang/Object;)V",
            l,
        )?));
    } else {
        let wrapper = l.classes.load_builtin(Builtin::Wrapper(kind));
        c.push(W::Call(virtual_call(
            OPTIONS,
            "getOption",
            "(I)Ljava/lang/Object;",
            l,
        )?));
        // SO_LINGER returns Boolean.FALSE when disabled. Other numeric
        // options also accept a missing value from a custom implementation.
        if matches!(id, 128 | 4102 | 4097 | 4098) {
            c.extend([
                W::LocalTee(2),
                W::RefTestNonNull(HeapType::Concrete(wrapper)),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::I32Const(if id == 128 { -1 } else { 0 }),
                W::Return,
                W::End,
                W::LocalGet(2),
            ]);
        } else {
            c.extend([W::LocalTee(2), W::RefIsNull, W::If(BlockType::Empty)]);
            throw(Builtin::NullPointerException, l, c);
            c.extend([
                W::End,
                W::LocalGet(2),
                W::RefTestNonNull(HeapType::Concrete(wrapper)),
                W::I32Eqz,
            ]);
            fail_if(Builtin::ClassCastException, l, c);
            c.push(W::LocalGet(2));
        }
        c.extend([
            cast(wrapper),
            W::StructGet {
                struct_type_index: wrapper,
                field_index: 0,
            },
        ]);
    }
    Ok(())
}

// Newer JDKs cache socket-owned streams. Single-byte operations go through
// the delegate's bulk methods, even when it overrides both overloads.
pub(super) fn stream_dispatch<R: Read + Seek>(
    method: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use Op::*;
    if matches!(method, Flush) {
        return Ok(());
    }
    field(class, 2, 0, c);
    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    match method {
        Available => {
            field(class, 2, 0, c);
            c.push(W::Call(virtual_call(
                Builtin::InputStream,
                "available",
                "()I",
                l,
            )?));
        }
        Read(range) | Write(range) => {
            let read = matches!(method, Read(_));
            let bytes = l.classes.load("[B")?;
            field(class, 2, 0, c);
            if range {
                c.extend([W::LocalGet(1), W::LocalGet(2), W::LocalGet(3)]);
            } else {
                c.extend([
                    if read { W::I32Const(0) } else { W::LocalGet(1) },
                    W::ArrayNewFixed {
                        array_type_index: bytes,
                        array_size: 1,
                    },
                ]);
                if read {
                    // Reuse the native path's socket local for the temporary array.
                    c.push(W::LocalTee(2));
                }
                c.extend([W::I32Const(0), W::I32Const(1)]);
            }
            c.push(W::Call(if read {
                virtual_call(Builtin::InputStream, "read", "([BII)I", l)?
            } else {
                virtual_call(Builtin::OutputStream, "write", "([BII)V", l)?
            }));
            if read && !range {
                c.extend([
                    W::I32Const(0),
                    W::I32GtS,
                    W::If(BlockType::Result(ValType::I32)),
                    W::LocalGet(2),
                    cast(bytes),
                    W::I32Const(0),
                    W::ArrayGetU(bytes),
                    W::Else,
                    W::I32Const(-1),
                    W::End,
                ]);
            }
        }
        _ => unreachable!(),
    }
    c.extend([W::Return, W::End]);
    Ok(())
}
