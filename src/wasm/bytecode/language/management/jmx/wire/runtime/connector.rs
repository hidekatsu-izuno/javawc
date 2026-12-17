use super::*;
use crate::wasm::bytecode::base64;
const URL: Builtin = jmx(Jmx::ServiceUrl);
const BASE: Builtin = jmx(Jmx::ConnectorServer);
const ADDRESS: u32 = super::super::super::notifications::SUPPORT_FIELDS.len() as u32 + 3;
const ENV: u32 = ADDRESS + 1;
const IMPL: u32 = ENV + 1;
const STATE: u32 = IMPL + 1;
const EQUALS: &str = "(Ljava/lang/Object;)Z";
const STARTS: &str = "(Ljava/lang/String;)Z";
const JRMP_INIT: &str = "(ILjava/rmi/server/RMIClientSocketFactory;Ljava/rmi/server/RMIServerSocketFactory;Ljava/util/Map;)V";
pub(super) const EVENT: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/Object;)V";

fn reject<R: Read + Seek>(err: Builtin, message: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(If(BlockType::Empty));
    exceptions::throw_new_with_message(l.exception(err), Call(word(message, l)), c);
    c.push(End);
}

pub(super) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use Op::*;
    match op {
        Forwarder => {
            let method = MethodRef {
                class: BASE.name().into(),
                name: "setMBeanServerForwarder".into(),
                descriptor: "(Ljavax/management/remote/MBeanServerForwarder;)V".into(),
            };
            let (install, _) = l.special_call(class, &method, false)?;
            c.extend([LocalGet(0), LocalGet(1), Call(install)]);
            field(class, IMPL, 0, c);
            c.extend([RefIsNull, I32Eqz, If(BlockType::Empty)]);
            field(class, IMPL, 0, c);
            c.extend([
                LocalGet(0),
                Call(virtual_call(BASE, "getMBeanServer", MBEAN, l)?),
                Call(virtual_call(
                    SERVER,
                    "setMBeanServer",
                    "(Ljavax/management/MBeanServer;)V",
                    l,
                )?),
                End,
            ]);
        }
        Event(name) => {
            // These overrides expose the protected superclass hooks to RMIServerImpl in this package.
            let target = MethodRef {
                class: BASE.name().into(),
                name: name.into(),
                descriptor: EVENT.into(),
            };
            let (call, _) = l.special_call(class, &target, false)?;
            c.extend([
                LocalGet(0),
                LocalGet(1),
                LocalGet(2),
                LocalGet(3),
                Call(call),
            ]);
        }
        InitConnector(n) => {
            let parent = l.classes.load_builtin(BASE);
            let init = l
                .construct(
                    class,
                    &MethodRef {
                        class: BASE.name().into(),
                        name: "<init>".into(),
                        descriptor: "(Ljavax/management/MBeanServer;)V".into(),
                    },
                    parent,
                    class,
                )?
                .context("JMXConnectorServer initializer")?;
            c.extend([
                LocalGet(0),
                if n == 2 {
                    RefNull(NULL_REF)
                } else {
                    LocalGet(n)
                },
                Call(init),
                LocalGet(1),
                RefIsNull,
            ]);
            reject(
                Builtin::IllegalArgumentException,
                "Null JMXServiceURL",
                l,
                c,
            );
            if n == 4 {
                put(class, IMPL, 3, c);
                c.extend([LocalGet(3), RefIsNull, If(BlockType::Empty)]);
            }
            let equals = virtual_call(Builtin::String, "equals", EQUALS, l)?;
            c.extend([
                LocalGet(1),
                Call(virtual_call(URL, "getProtocol", STR, l)?),
                Call(word("rmi", l)),
                Call(equals),
                I32Eqz,
            ]);
            reject(
                Builtin::MalformedURLException,
                "Invalid protocol type",
                l,
                c,
            );
            let path = n + 1;
            c.extend([
                LocalGet(1),
                Call(virtual_call(URL, "getURLPath", STR, l)?),
                LocalTee(path),
                Call(word("", l)),
                Call(equals),
                LocalGet(path),
                Call(word("/", l)),
                Call(equals),
                I32Or,
                LocalGet(path),
                Call(word("/jndi/", l)),
                Call(virtual_call(Builtin::String, "startsWith", STARTS, l)?),
                I32Or,
                I32Eqz,
            ]);
            reject(
                Builtin::MalformedURLException,
                "URL path must be empty or start with /jndi/",
                l,
                c,
            );
            if n == 4 {
                c.push(End);
            }
            put(class, ADDRESS, 1, c);
            c.extend([
                LocalGet(0),
                cast(class),
                LocalGet(2),
                RefIsNull,
                If(BlockType::Result(PAYLOAD)),
                Call(static_call(
                    class,
                    COLLECTIONS,
                    "emptyMap",
                    "()Ljava/util/Map;",
                    l,
                )?),
                Else,
                LocalGet(2),
                End,
                set(class, ENV),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        Address => {
            active(class, c);
            c.push(If(BlockType::Result(PAYLOAD)));
            field(class, ADDRESS, 0, c);
            c.extend([Else, RefNull(NULL_REF), End]);
        }
        Active => active(class, c),
        Attributes => {
            let (map, init) = collections::constructor(
                class,
                Builtin::Collections(Coll::HashMap),
                "(Ljava/util/Map;)V",
                l,
            )?;
            c.extend([StructNewDefault(map), LocalTee(1)]);
            field(class, ENV, 0, c);
            c.push(Call(init));
            // Keep credentials, authenticators and server configuration private.
            for key in [
                "jmx.remote.authenticator",
                "jmx.remote.credentials",
                "jmx.remote.default.class.loader",
                "jmx.remote.x.password.file",
                "jmx.remote.x.access.file",
                "jmx.remote.x.login.config",
                "jmx.remote.rmi.server.socket.factory",
                "jmx.remote.rmi.client.socket.factory",
                "java.naming.security.credentials",
                "jmx.remote.x.server.credentials",
                "jmx.remote.x.hidden.attributes",
            ] {
                c.extend([
                    LocalGet(1),
                    Call(word(key, l)),
                    Call(virtual_call(
                        MAP,
                        "remove",
                        "(Ljava/lang/Object;)Ljava/lang/Object;",
                        l,
                    )?),
                    Drop,
                ]);
            }
            c.extend([
                LocalGet(1),
                Call(static_call(
                    class,
                    COLLECTIONS,
                    "unmodifiableMap",
                    "(Ljava/util/Map;)Ljava/util/Map;",
                    l,
                )?),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        Connector => {
            active(class, c);
            c.push(I32Eqz);
            reject(
                Builtin::IllegalStateException,
                "Connector is not active",
                l,
                c,
            );
            let (ty, init) = collections::constructor(
                class,
                wire(RMIConnector),
                "(Ljavax/management/remote/rmi/RMIServer;Ljava/util/Map;)V",
                l,
            )?;
            c.extend([StructNewDefault(ty), LocalTee(2)]);
            field(class, IMPL, 0, c);
            c.extend([
                Call(virtual_call(SERVER, "toStub", "()Ljava/rmi/Remote;", l)?),
                LocalGet(1),
                Call(init),
                LocalGet(2),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        Stop => {
            field(class, STATE, 0, c);
            c.extend([
                LocalSet(1),
                LocalGet(0),
                cast(class),
                I32Const(2),
                set(class, STATE),
                LocalGet(1),
                I32Const(1),
                I32Eq,
                If(BlockType::Empty),
            ]);
            field(class, IMPL, 0, c);
            c.extend([Call(virtual_call(SERVER, "close", "()V", l)?), End]);
            return Ok(vec![ValType::I32]);
        }
        Start => return start(class, l, c),
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn active(class: u32, c: &mut Vec<W<'static>>) {
    field(class, STATE, 0, c);
    c.extend([I32Const(1), I32Eq]);
}

fn start<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    active(class, c);
    c.extend([If(BlockType::Empty), Return, End]);
    field(class, STATE, 0, c);
    reject(Builtin::IOException, "The server has been stopped.", l, c);
    c.extend([
        LocalGet(0),
        Call(virtual_call(BASE, "getMBeanServer", MBEAN, l)?),
        LocalTee(1),
        RefIsNull,
    ]);
    reject(
        Builtin::IllegalStateException,
        "This connector server is not attached to an MBean server",
        l,
        c,
    );
    field(class, ADDRESS, 0, c);
    c.extend([
        LocalTee(2),
        Call(virtual_call(URL, "getURLPath", STR, l)?),
        Call(word("/jndi/", l)),
        Call(virtual_call(Builtin::String, "startsWith", STARTS, l)?),
    ]);
    reject(
        Builtin::IOException,
        "JMX RMI directory binding is unavailable",
        l,
        c,
    );
    for key in [
        "jmx.remote.x.access.file",
        "jmx.remote.x.password.file",
        "jmx.remote.x.login.config",
        "jmx.remote.default.class.loader.name",
    ] {
        attribute(class, ENV, key, l, c)?;
        c.extend([RefIsNull, I32Eqz]);
        reject(Builtin::UnsupportedOperationException, key, l, c);
    }
    field(class, IMPL, 0, c);
    c.extend([LocalTee(3), RefIsNull, If(BlockType::Empty)]);
    let (jrmp, init) = collections::constructor(class, wire(RMIJRMPServerImpl), JRMP_INIT, l)?;
    c.extend([
        StructNewDefault(jrmp),
        LocalTee(3),
        LocalGet(2),
        Call(virtual_call(URL, "getPort", "()I", l)?),
    ]);
    for key in [
        "jmx.remote.rmi.client.socket.factory",
        "jmx.remote.rmi.server.socket.factory",
    ] {
        attribute(class, ENV, key, l, c)?;
    }
    field(class, ENV, 0, c);
    c.push(Call(init));
    put(class, IMPL, 3, c);
    let server = l.classes.load_builtin(SERVER);
    c.extend([
        End,
        LocalGet(3),
        LocalGet(1),
        Call(virtual_call(
            SERVER,
            "setMBeanServer",
            "(Ljavax/management/MBeanServer;)V",
            l,
        )?),
        LocalGet(3),
    ]);
    attribute(class, ENV, "jmx.remote.default.class.loader", l, c)?;
    c.extend([
        Call(virtual_call(
            SERVER,
            "setDefaultClassLoader",
            "(Ljava/lang/ClassLoader;)V",
            l,
        )?),
        LocalGet(3),
        cast(server),
        LocalGet(0),
        set(server, 3),
        LocalGet(3),
        Call(virtual_call_from(class, SERVER, "export", "()V", l)?),
    ]);
    exceptions::open_catch(c);
    let bytes = Builtin::by_name("java/io/ByteArrayOutputStream").unwrap();
    let output = Builtin::ObjectOutputStream;
    let (bt, binit) = collections::constructor(class, bytes, "()V", l)?;
    let (ot, oinit) = collections::constructor(class, output, "(Ljava/io/OutputStream;)V", l)?;
    c.extend([
        StructNewDefault(bt),
        LocalTee(4),
        Call(binit),
        StructNewDefault(ot),
        LocalTee(5),
        LocalGet(4),
        Call(oinit),
        LocalGet(5),
        LocalGet(3),
        Call(virtual_call(SERVER, "toStub", "()Ljava/rmi/Remote;", l)?),
        Call(virtual_call(
            output,
            "writeObject",
            "(Ljava/lang/Object;)V",
            l,
        )?),
        LocalGet(5),
        Call(virtual_call(output, "flush", "()V", l)?),
    ]);
    let (url, init) = collections::constructor(
        class,
        URL,
        "(Ljava/lang/String;Ljava/lang/String;ILjava/lang/String;)V",
        l,
    )?;
    c.extend([
        StructNewDefault(url),
        LocalTee(6),
        LocalGet(2),
        Call(virtual_call(URL, "getProtocol", STR, l)?),
        LocalGet(2),
        Call(virtual_call(URL, "getHost", STR, l)?),
        LocalGet(2),
        Call(virtual_call(URL, "getPort", "()I", l)?),
        Call(word("/stub/", l)),
        Call(static_call(
            class,
            Builtin::Base64(base64::Class::Base64),
            "getEncoder",
            "()Ljava/util/Base64$Encoder;",
            l,
        )?),
        LocalGet(4),
        Call(virtual_call(bytes, "toByteArray", "()[B", l)?),
        Call(virtual_call(
            Builtin::Base64(base64::Class::Encoder),
            "encodeToString",
            "([B)Ljava/lang/String;",
            l,
        )?),
        Call(l.concatenate_strings(2)),
        Call(init),
    ]);
    put(class, ADDRESS, 6, c);
    c.extend([
        LocalGet(0),
        cast(class),
        I32Const(1),
        set(class, STATE),
        Return,
    ]);
    exceptions::close_catch(c);
    c.extend([
        LocalSet(4),
        LocalGet(3),
        Call(virtual_call(SERVER, "close", "()V", l)?),
        LocalGet(4),
        Throw(exceptions::TAG),
    ]);
    Ok(vec![PAYLOAD; 6])
}

pub(super) fn new_client<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    c.extend([
        LocalGet(0),
        Call(virtual_call(SERVER, "getMBeanServer", MBEAN, l)?),
        RefIsNull,
    ]);
    reject(
        Builtin::IllegalStateException,
        "Not attached to an MBean server",
        l,
        c,
    );
    for key in [
        "jmx.remote.x.password.file",
        "jmx.remote.x.login.config",
        "jmx.remote.x.access.file",
    ] {
        attribute(class, 2, key, l, c)?;
        c.extend([RefIsNull, I32Eqz]);
        reject(Builtin::UnsupportedOperationException, key, l, c);
    }
    attribute(class, 2, "jmx.remote.authenticator", l, c)?;
    c.extend([
        LocalTee(2),
        RefIsNull,
        I32Eqz,
        If(BlockType::Empty),
        LocalGet(2),
        LocalGet(1),
        Call(virtual_call(
            jmx(Jmx::Authenticator),
            "authenticate",
            "(Ljava/lang/Object;)Ljavax/security/auth/Subject;",
            l,
        )?),
        LocalSet(2),
        End,
    ]);
    field(class, 3, 0, c);
    c.push(LocalSet(3));
    nonnull(3, l, c);
    c.extend([LocalGet(0), cast(class)]);
    field(class, 4, 0, c);
    c.extend([
        I32Const(1),
        I32Add,
        set(class, 4),
        LocalGet(0),
        Call(virtual_call_from(class, SERVER, "getProtocol", STR, l)?),
        Call(word(":  ", l)),
    ]);
    field(class, 4, 0, c);
    c.extend([
        Call(static_call(
            class,
            Builtin::String,
            "valueOf",
            "(I)Ljava/lang/String;",
            l,
        )?),
        Call(l.concatenate_strings(3)),
        LocalSet(4),
        LocalGet(0),
        LocalGet(4),
        LocalGet(2),
        Call(virtual_call_from(class, SERVER, "makeClient", MAKE, l)?),
        LocalSet(5),
    ]);
    let (list, init) = collections::constructor(class, CLIENTS, "()V", l)?;
    field(class, 5, 0, c);
    c.extend([
        LocalTee(6),
        RefIsNull,
        If(BlockType::Empty),
        StructNewDefault(list),
        LocalTee(6),
        Call(init),
    ]);
    put(class, 5, 6, c);
    c.extend([
        End,
        LocalGet(6),
        LocalGet(5),
        Call(virtual_call(CLIENTS, "add", "(Ljava/lang/Object;)Z", l)?),
        Drop,
        LocalGet(3),
        LocalGet(4),
        Call(word("Connection opened", l)),
        RefNull(NULL_REF),
        Call(virtual_call_from(
            class,
            wire(RMIConnectorServer),
            "connectionOpened",
            EVENT,
            l,
        )?),
        LocalGet(5),
    ]);
    c.extend([
        LocalGet(6),
        LocalGet(5),
        Call(virtual_call(
            CLIENTS,
            "contains",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        I32Eqz,
    ]);
    reject(Builtin::IOException, "The connection is refused.", l, c);
    Ok(vec![PAYLOAD; 5])
}

// Keep the first IOException while attempting to close every client.
pub(super) fn close_server<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let io = l.exception(Builtin::IOException);
    for client in [false, true] {
        if client {
            field(class, 5, 0, c);
            c.extend([
                LocalTee(1),
                RefIsNull,
                I32Eqz,
                If(BlockType::Empty),
                Block(BlockType::Empty),
                Loop(BlockType::Empty),
                LocalGet(1),
                Call(virtual_call(CLIENTS, "isEmpty", "()Z", l)?),
                BrIf(1),
            ]);
        }
        c.push(Block(BlockType::Empty));
        exceptions::open_catch(c);
        if client {
            c.extend([
                LocalGet(1),
                I32Const(0),
                Call(virtual_call(CLIENTS, "remove", "(I)Ljava/lang/Object;", l)?),
                Call(virtual_call(wire(RMIConnection), "close", "()V", l)?),
            ]);
        } else {
            c.extend([
                LocalGet(0),
                Call(virtual_call_from(class, SERVER, "closeServer", "()V", l)?),
            ]);
        }
        c.push(Br(2));
        exceptions::close_catch(c);
        c.extend([
            LocalTee(2),
            RefTestNonNull(wasm_encoder::HeapType::Concrete(io)),
            I32Eqz,
            If(BlockType::Empty),
            LocalGet(2),
            Throw(exceptions::TAG),
            End,
            LocalGet(3),
            RefIsNull,
            If(BlockType::Empty),
            LocalGet(2),
            LocalSet(3),
            End,
            End,
        ]);
        if client {
            c.extend([Br(0), End, End, End]);
        }
    }
    c.extend([
        LocalGet(3),
        RefIsNull,
        I32Eqz,
        If(BlockType::Empty),
        LocalGet(3),
        Throw(exceptions::TAG),
        End,
    ]);
    Ok(vec![PAYLOAD; 3])
}
