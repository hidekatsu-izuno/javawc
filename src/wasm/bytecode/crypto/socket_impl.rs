//! Base classes for application-provided socket implementations.
use super::*;
use crate::java::classfile::{MethodRef, PROTECTED};
use crate::wasm::bytecode::{
    boxing::Primitive, collections, concat, instant::static_call, link::NULL_REF,
};

pub(super) const FD: u32 = 0;
pub(super) const ADDRESS: u32 = 1;
pub(super) const REMOTE_PORT: u32 = 2;
pub(super) const LOCAL_PORT: u32 = 3;
const DATAGRAM_PORT: u32 = 1;
const INET: &str = "()Ljava/net/InetAddress;";
const OPTIONS: &str = "()Ljava/util/Set;";

impl Class {
    pub fn socket_impl_fields(self) -> &'static [(u32, u16, &'static str, &'static str)] {
        match self {
            HttpsConnection => &[(super::jsse::VERIFIER, PROTECTED, "hostnameVerifier", "Ljavax/net/ssl/HostnameVerifier;")],
            SocketImpl => &[
                (FD, PROTECTED, "fd", "Ljava/io/FileDescriptor;"),
                (ADDRESS, PROTECTED, "address", "Ljava/net/InetAddress;"),
                (REMOTE_PORT, PROTECTED, "port", "I"),
                (LOCAL_PORT, PROTECTED, "localport", "I"),
            ],
            DatagramSocketImpl => &[
                (DATAGRAM_PORT, PROTECTED, "localPort", "I"),
                (FD, PROTECTED, "fd", "Ljava/io/FileDescriptor;"),
            ],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init,
    Factory,
    Abstract,
    Field(u32),
    Performance,
    Urgent,
    Shutdown,
    Option,
    Supported,
    Connect,
    Disconnect,
    Text,
}
impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (SocketImplFactory,"createSocketImpl","()Ljava/net/SocketImpl;")=>Self::Factory,
        (DatagramSocketImplFactory,"createDatagramSocketImpl","()Ljava/net/DatagramSocketImpl;")=>Self::Factory,
        (SocketImpl | DatagramSocketImpl,"<init>","()V")=>Self::Init,
        (SocketImpl | DatagramSocketImpl,"close","()V")=>Self::Abstract,
        (SocketImpl | DatagramSocketImpl,"getFileDescriptor","()Ljava/io/FileDescriptor;")=>Self::Field(FD),
        (SocketImpl | DatagramSocketImpl,"getLocalPort","()I")=>Self::Field(if class==SocketImpl{LOCAL_PORT}else{DATAGRAM_PORT}),
        (SocketImpl | DatagramSocketImpl,"supportedOptions",OPTIONS)=>Self::Supported,
        (SocketImpl | DatagramSocketImpl,"getOption","(Ljava/net/SocketOption;)Ljava/lang/Object;")=>Self::Option,
        (SocketImpl | DatagramSocketImpl,"setOption","(Ljava/net/SocketOption;Ljava/lang/Object;)V")=>Self::Option,
        (SocketImpl,"create","(Z)V")=>Self::Abstract,
        (SocketImpl,"connect","(Ljava/lang/String;I)V"|"(Ljava/net/SocketAddress;I)V")=>Self::Abstract,
        (SocketImpl,"connect"|"bind","(Ljava/net/InetAddress;I)V")=>Self::Abstract,
        (SocketImpl,"listen"|"sendUrgentData","(I)V")=>Self::Abstract,
        (SocketImpl,"accept","(Ljava/net/SocketImpl;)V")=>Self::Abstract,
        (SocketImpl,"getInputStream","()Ljava/io/InputStream;")=>Self::Abstract,
        (SocketImpl,"getOutputStream","()Ljava/io/OutputStream;")=>Self::Abstract,
        (SocketImpl,"available","()I")=>Self::Abstract,
        (SocketImpl,"shutdownInput"|"shutdownOutput","()V")=>Self::Shutdown,
        (SocketImpl,"getInetAddress",INET)=>Self::Field(ADDRESS),
        (SocketImpl,"getPort","()I")=>Self::Field(REMOTE_PORT),
        (SocketImpl,"supportsUrgentData","()Z")=>Self::Urgent,
        (SocketImpl,"toString",STRING)=>Self::Text,
        (SocketImpl,"setPerformancePreferences","(III)V")=>Self::Performance,
        (DatagramSocketImpl,"create","()V")=>Self::Abstract,
        (DatagramSocketImpl,"bind","(ILjava/net/InetAddress;)V")=>Self::Abstract,
        (DatagramSocketImpl,"send"|"receive","(Ljava/net/DatagramPacket;)V")=>Self::Abstract,
        (DatagramSocketImpl,"connect","(Ljava/net/InetAddress;I)V")=>Self::Connect,
        (DatagramSocketImpl,"disconnect","()V")=>Self::Disconnect,
        (DatagramSocketImpl,"peek","(Ljava/net/InetAddress;)I")=>Self::Abstract,
        (DatagramSocketImpl,"peekData","(Ljava/net/DatagramPacket;)I")=>Self::Abstract,
        (DatagramSocketImpl,"setTTL","(B)V")=>Self::Abstract,
        (DatagramSocketImpl,"getTTL","()B")=>Self::Abstract,
        (DatagramSocketImpl,"setTimeToLive","(I)V")=>Self::Abstract,
        (DatagramSocketImpl,"getTimeToLive","()I")=>Self::Abstract,
        (DatagramSocketImpl,"join"|"leave","(Ljava/net/InetAddress;)V")=>Self::Abstract,
        (DatagramSocketImpl,"joinGroup"|"leaveGroup","(Ljava/net/SocketAddress;Ljava/net/NetworkInterface;)V")=>Self::Abstract,
    }
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Init | Self::Text => PUBLIC,
            Self::Factory => PUBLIC | ABSTRACT,
            Self::Abstract => PROTECTED | ABSTRACT,
            _ => PROTECTED,
        }
    }
    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::Option | Self::Supported) {
            9
        } else {
            8
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let mut locals = vec![];
        match self {
            Self::Init | Self::Performance => {}
            Self::Factory | Self::Abstract => c.push(W::Unreachable),
            Self::Field(index) => field(class, index, 0, c),
            Self::Urgent => c.push(W::I32Const(0)),
            Self::Shutdown => exceptions::throw_new_with_message(
                l.exception(Builtin::IOException),
                literal("Method not implemented!", l),
                c,
            ),
            Self::Connect => exceptions::throw_new_with_message(
                l.exception(Builtin::Crypto(SocketException)),
                literal("connect not implemented", l),
                c,
            ),
            Self::Disconnect => {
                c.extend(exceptions::new_throwable(
                    l.exception(Builtin::Crypto(SocketException)),
                    W::RefNull(NULL_REF),
                    literal("disconnect not implemented", l),
                    true,
                ));
                c.push(W::LocalSet(1));
                exceptions::wrap_cause(l.exception(Builtin::UncheckedIOException), 1, l, c)?;
                c.push(W::Throw(exceptions::TAG));
                locals.push(PAYLOAD);
            }
            Self::Option => {
                nonnull(1, l, c);
                c.push(literal("'", l));
                concat::object_string(1, l, c)?;
                c.extend([
                    literal("' not supported", l),
                    W::Call(l.concatenate_strings(3)),
                    W::LocalSet(1),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::UnsupportedOperationException),
                    W::LocalGet(1),
                    c,
                );
            }
            Self::Supported => {
                c.push(W::Call(static_call(
                    class,
                    Builtin::Collections(collections::Class::Collections),
                    "emptySet",
                    OPTIONS,
                    l,
                )?));
            }
            Self::Text => {
                // SocketImpl.toString accesses protected methods on this. Preserve
                // virtual dispatch for getters overridden by the application.
                let owner = l.classes.load_builtin(Builtin::Crypto(SocketImpl));
                let getter = |l: &mut Linker<R>, name: &str, descriptor: &str| -> Result<u32> {
                    let target = MethodRef {
                        class: SocketImpl.name().into(),
                        name: name.into(),
                        descriptor: descriptor.into(),
                    };
                    Ok(l.virtual_call(owner, &target, false)?.0)
                };
                let chars = l.classes.load("[C")?;
                let string = l.runtime_string();
                c.extend([
                    literal("Socket[addr=", l),
                    W::LocalGet(0),
                    W::Call(getter(l, "getInetAddress", INET)?),
                    W::LocalSet(1),
                ]);
                concat::object_string(1, l, c)?;
                for (label, get) in [(",port=", "getPort"), (",localport=", "getLocalPort")] {
                    c.extend([
                        literal(label, l),
                        W::LocalGet(0),
                        W::Call(getter(l, get, "()I")?),
                        W::LocalSet(2),
                    ]);
                    concat::argument_chars(
                        concat::Argument::Primitive(Primitive::Int),
                        2,
                        string,
                        chars,
                        l,
                        c,
                    )?;
                    c.push(W::StructNew(string));
                }
                c.extend([literal("]", l), W::Call(l.concatenate_strings(7))]);
                locals.extend([PAYLOAD, ValType::I32]);
            }
        }
        Ok(locals)
    }
}
