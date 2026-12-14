//! RMI transport factories share the ordinary OpenSSL-backed socket implementation.
use super::*;
use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{collections, exceptions, instant::static_call, streams};
const CONTEXT: u32 = 0;
const SUITES: u32 = 1;
const VERSIONS: u32 = 2;
const NEED_AUTH: u32 = 3;
const CLIENT: &str = "(Ljava/lang/String;I)Ljava/net/Socket;";
const SERVER: &str = "(I)Ljava/net/ServerSocket;";
const SET: &str = "([Ljava/lang/String;)V";
const NIL: W<'static> = W::RefNull(RefType::EQREF.heap_type);
const ARRAYS: Builtin = Builtin::Streams(streams::Class::Arrays);

#[derive(Clone, Copy)]
pub(super) enum Method {
    Abstract,
    Init,
    ServerInit(bool),
    Get(u32),
    Create(bool),
    Equals(bool),
    Hash(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (RmiClientFactory,"createSocket",CLIENT)=>Self::Abstract,
        (RmiServerFactory,"createServerSocket",SERVER)=>Self::Abstract,
        (SslRmiClient | SslRmiServer,"<init>","()V")=>Self::Init,
        (SslRmiServer,"<init>","([Ljava/lang/String;[Ljava/lang/String;Z)V")=>Self::ServerInit(false),
        (SslRmiServer,"<init>","(Ljavax/net/ssl/SSLContext;[Ljava/lang/String;[Ljava/lang/String;Z)V")=>Self::ServerInit(true),
        (SslRmiServer,"getEnabledCipherSuites",PROTOCOLS)=>Self::Get(SUITES),
        (SslRmiServer,"getEnabledProtocols",PROTOCOLS)=>Self::Get(VERSIONS),
        (SslRmiServer,"getNeedClientAuth","()Z")=>Self::Get(NEED_AUTH),
        (SslRmiServer,"createServerSocket",SERVER)=>Self::Create(true),
        (SslRmiClient,"createSocket",CLIENT)=>Self::Create(false),
        (SslRmiClient | SslRmiServer,"equals","(Ljava/lang/Object;)Z")=>Self::Equals(class==SslRmiServer),
        (SslRmiClient | SslRmiServer,"hashCode","()I")=>Self::Hash(class==SslRmiServer),
    }
    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::Get(_) => FINAL,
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
            Self::Abstract => code.push(W::Unreachable),
            Self::Init => {}
            Self::ServerInit(context) => {
                let first = 1 + u32::from(context);
                let tmp = first + 3;
                if context {
                    set_field(class, CONTEXT, [W::LocalGet(1)], code);
                }
                set_field(class, NEED_AUTH, [W::LocalGet(first + 2)], code);
                let strings = linker.classes.load("[Ljava/lang/String;")?;
                for slot in [SUITES, VERSIONS] {
                    code.extend([NIL, W::LocalSet(tmp)]);
                    clone_array(strings, first + slot - 1, tmp, tmp + 1, true, code);
                    set_field(class, slot, [W::LocalGet(tmp)], code);
                }
                // Use the selected provider to validate both arrays before a listener is bound.
                factory(class, false, true, linker, code)?;
                code.extend([
                    W::LocalGet(first),
                    W::RefIsNull,
                    W::LocalGet(first + 1),
                    W::RefIsNull,
                    W::I32And,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                    W::Call(virtual_call(
                        Builtin::Crypto(SocketFactory),
                        "createSocket",
                        "()Ljava/net/Socket;",
                        linker,
                    )?),
                    W::LocalSet(tmp),
                ]);
                configure(class, tmp, false, linker, code)?;
                code.extend([
                    W::LocalGet(tmp),
                    W::Call(virtual_call(
                        Builtin::Crypto(Socket),
                        "close",
                        "()V",
                        linker,
                    )?),
                ]);
                return Ok(vec![PAYLOAD, ValType::I32]);
            }
            Self::Get(NEED_AUTH) => field(class, NEED_AUTH, 0, code),
            Self::Get(slot) => {
                field(class, slot, 0, code);
                code.push(W::LocalSet(1));
                clone_array(
                    linker.classes.load("[Ljava/lang/String;")?,
                    1,
                    2,
                    3,
                    true,
                    code,
                );
                code.push(W::LocalGet(2));
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
            }
            Self::Create(true) => {
                factory(class, true, true, linker, code)?;
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::Crypto(ServerSocketFactory),
                        "createServerSocket",
                        SERVER,
                        linker,
                    )?),
                    W::LocalSet(2),
                ]);
                configure(class, 2, true, linker, code)?;
                code.push(W::LocalGet(2));
                field(class, NEED_AUTH, 0, code);
                code.extend([
                    W::Call(virtual_call(
                        Builtin::Crypto(SslServerSocket),
                        "setNeedClientAuth",
                        "(Z)V",
                        linker,
                    )?),
                    W::LocalGet(2),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Create(false) => return client(class, linker, code),
            Self::Equals(server) => {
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
                ]);
                if server {
                    code.extend([
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                    field(class, CONTEXT, 0, code);
                    field(class, CONTEXT, 1, code);
                    code.push(W::RefEq);
                    field(class, NEED_AUTH, 0, code);
                    field(class, NEED_AUTH, 1, code);
                    code.extend([W::I32Eq, W::I32And]);
                    let equals = static_call(
                        class,
                        ARRAYS,
                        "equals",
                        "([Ljava/lang/Object;[Ljava/lang/Object;)Z",
                        linker,
                    )?;
                    for slot in [SUITES, VERSIONS] {
                        field(class, slot, 0, code);
                        field(class, slot, 1, code);
                        code.extend([W::Call(equals), W::I32And]);
                    }
                }
            }
            Self::Hash(server) => {
                let hash = virtual_call(Builtin::Object, "hashCode", "()I", linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.object_class_function()),
                    W::Call(hash),
                ]);
                if server {
                    field(class, CONTEXT, 0, code);
                    code.extend([
                        W::RefIsNull,
                        W::If(BlockType::Result(ValType::I32)),
                        W::I32Const(0),
                        W::Else,
                    ]);
                    field(class, CONTEXT, 0, code);
                    code.extend([
                        W::Call(hash),
                        W::End,
                        W::I32Add,
                        W::I32Const(1231),
                        W::I32Const(1237),
                    ]);
                    field(class, NEED_AUTH, 0, code);
                    code.extend([W::Select, W::I32Add]);
                    let array_hash =
                        static_call(class, ARRAYS, "hashCode", "([Ljava/lang/Object;)I", linker)?;
                    for slot in [SUITES, VERSIONS] {
                        field(class, slot, 0, code);
                        code.extend([W::Call(array_hash), W::I32Add]);
                    }
                }
            }
        }
        Ok(vec![])
    }
}

fn factory<R: Read + Seek>(
    class: u32,
    server: bool,
    context: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (owner, desc, accessor, result) = if server {
        (
            SslServerSocketFactory,
            "()Ljavax/net/ServerSocketFactory;",
            "getServerSocketFactory",
            "()Ljavax/net/ssl/SSLServerSocketFactory;",
        )
    } else {
        (
            SslSocketFactory,
            "()Ljavax/net/SocketFactory;",
            "getSocketFactory",
            "()Ljavax/net/ssl/SSLSocketFactory;",
        )
    };
    if context {
        field(class, CONTEXT, 0, code);
        code.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
    }
    code.push(W::Call(static_call(
        class,
        Builtin::Crypto(owner),
        "getDefault",
        desc,
        linker,
    )?));
    if context {
        code.push(W::Else);
        field(class, CONTEXT, 0, code);
        code.extend([
            W::Call(virtual_call(
                Builtin::Crypto(SslContext),
                accessor,
                result,
                linker,
            )?),
            W::End,
        ]);
    }
    Ok(())
}

fn configure<R: Read + Seek>(
    class: u32,
    socket: u32,
    server: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let owner = Builtin::Crypto(if server { SslServerSocket } else { SslSocket });
    for (slot, method) in [
        (SUITES, "setEnabledCipherSuites"),
        (VERSIONS, "setEnabledProtocols"),
    ] {
        field(class, slot, 0, code);
        code.extend([
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(socket),
        ]);
        field(class, slot, 0, code);
        code.extend([W::Call(virtual_call(owner, method, SET, linker)?), W::End]);
    }
    Ok(())
}

fn client<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SOCKET: u32 = 3;
    const PROPERTY: u32 = 4;
    const TOKENS: u32 = 5;
    const ITEMS: u32 = 6;
    const INDEX: u32 = 7;
    const TLS: Builtin = Builtin::Crypto(SslSocket);
    const PARAMS: &str = "()Ljavax/net/ssl/SSLParameters;";
    factory(class, false, false, linker, code)?;
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Crypto(SocketFactory),
            "createSocket",
            CLIENT,
            linker,
        )?),
        W::LocalSet(SOCKET),
    ]);
    // Follow the current JDK's secure default, including on older target profiles.
    let property = static_call(
        class,
        Builtin::System,
        "getProperty",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        literal("jdk.rmi.ssl.client.enableEndpointIdentification", linker),
        literal("true", linker),
        W::Call(property),
        literal("true", linker),
        W::Call(virtual_call(
            Builtin::String,
            "equalsIgnoreCase",
            "(Ljava/lang/String;)Z",
            linker,
        )?),
        W::If(BlockType::Empty),
        W::LocalGet(SOCKET),
        W::Call(virtual_call(TLS, "getSSLParameters", PARAMS, linker)?),
        W::LocalTee(PROPERTY),
        literal("HTTPS", linker),
        W::Call(virtual_call(
            Builtin::Crypto(SslParameters),
            "setEndpointIdentificationAlgorithm",
            "(Ljava/lang/String;)V",
            linker,
        )?),
        W::LocalGet(SOCKET),
        W::LocalGet(PROPERTY),
        W::Call(virtual_call(
            TLS,
            "setSSLParameters",
            "(Ljavax/net/ssl/SSLParameters;)V",
            linker,
        )?),
        W::End,
    ]);
    let tokens = Builtin::Collections(collections::Class::StringTokenizer);
    let ty = linker.builtin_instance(tokens);
    let init = linker
        .construct(
            class,
            &MethodRef {
                class: tokens.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/lang/String;Ljava/lang/String;)V".into(),
            },
            ty,
            ty,
        )?
        .expect("StringTokenizer");
    let strings = linker.classes.load("[Ljava/lang/String;")?;
    let get = static_call(
        class,
        Builtin::System,
        "getProperty",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    for (key, method) in [
        (
            "javax.rmi.ssl.client.enabledCipherSuites",
            "setEnabledCipherSuites",
        ),
        (
            "javax.rmi.ssl.client.enabledProtocols",
            "setEnabledProtocols",
        ),
    ] {
        code.extend([
            literal(key, linker),
            W::Call(get),
            W::LocalTee(PROPERTY),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::StructNewDefault(ty),
            W::LocalTee(TOKENS),
            W::LocalGet(PROPERTY),
            literal(",", linker),
            W::Call(init),
            W::LocalGet(TOKENS),
            W::Call(virtual_call(tokens, "countTokens", "()I", linker)?),
            W::ArrayNewDefault(strings),
            W::LocalSet(ITEMS),
            W::I32Const(0),
            W::LocalSet(INDEX),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(INDEX),
            W::LocalGet(ITEMS),
            cast(strings),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(ITEMS),
            cast(strings),
            W::LocalGet(INDEX),
            W::LocalGet(TOKENS),
            W::Call(virtual_call(tokens, "nextToken", STRING, linker)?),
            W::ArraySet(strings),
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(INDEX),
            W::Br(0),
            W::End,
            W::End,
        ]);
        code.push(W::Block(BlockType::Empty));
        exceptions::open_catch(code);
        code.extend([
            W::LocalGet(SOCKET),
            W::LocalGet(ITEMS),
            W::Call(virtual_call(TLS, method, SET, linker)?),
            W::Br(2),
        ]);
        exceptions::close_catch(code);
        code.extend([
            W::LocalTee(PROPERTY),
            W::RefTestNonNull(HeapType::Concrete(
                linker.exception(Builtin::IllegalArgumentException),
            )),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(PROPERTY),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
        field(
            linker.exception(Builtin::Throwable),
            exceptions::DETAIL_FIELD,
            PROPERTY,
            code,
        );
        code.push(W::LocalSet(ITEMS));
        code.extend(exceptions::new_throwable(
            linker.exception(Builtin::IOException),
            W::LocalGet(PROPERTY),
            W::LocalGet(ITEMS),
            true,
        ));
        code.extend([W::Throw(exceptions::TAG), W::End, W::End]);
    }
    code.push(W::LocalGet(SOCKET));
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}
