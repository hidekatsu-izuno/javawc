use super::super::super::remote::check_keys;
use super::*;
use crate::wasm::bytecode::base64;
const URL: Builtin = jmx(Jmx::ServiceUrl);
const BASE: Builtin = jmx(Jmx::ConnectorServer);
const ADDRESS: u32 = super::super::super::notifications::SUPPORT_FIELDS.len() as u32 + 3;
const ENV: u32 = ADDRESS + 1;
const IMPL: u32 = ENV + 1;
const STATE: u32 = IMPL + 1;
const BOUND: u32 = STATE + 1;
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
            ]);
            check_keys(2, n + 1, n + 2, l, c)?;
            c.extend([LocalGet(2), End, set(class, ENV)]);
            return Ok(vec![PAYLOAD; 2]);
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
            field(class, ENV, 0, c);
            c.push(LocalSet(7));
            filter_attributes(class, l, c)?;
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
            return Ok(vec![PAYLOAD; 7]);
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
            // Merge into a private map before applying the effective visibility rules.
            let (map, copy) = collections::constructor(
                class,
                Builtin::Collections(Coll::HashMap),
                "(Ljava/util/Map;)V",
                l,
            )?;
            c.extend([StructNewDefault(map), LocalTee(7)]);
            field(class, ENV, 0, c);
            c.extend([
                Call(copy),
                LocalGet(1),
                RefIsNull,
                I32Eqz,
                If(BlockType::Empty),
            ]);
            check_keys(1, 2, 3, l, c)?;
            c.extend([
                LocalGet(7),
                LocalGet(1),
                Call(virtual_call(MAP, "putAll", "(Ljava/util/Map;)V", l)?),
                End,
                StructNewDefault(map),
                LocalTee(1),
                LocalGet(7),
                Call(copy),
            ]);
            filter_attributes(class, l, c)?;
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
            return Ok(vec![PAYLOAD; 6]);
        }
        Stop => return stop(class, l, c),
        Start => return start(class, l, c),
        _ => unreachable!(),
    }
    Ok(vec![])
}

// Probe the actual serialized graph, since a Serializable root can still
// contain an unserializable field. Reuse the stream until a write fails.
// The original map (7) supplies stable keys while its copy (1) is pruned.
fn purge_unserializable<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    const E: BlockType = BlockType::Empty;
    const STREAM: u32 = 2;
    const ITER: u32 = 3;
    const KEY: u32 = 4;
    const VALUE: u32 = 5;
    const ERROR: u32 = 6;
    let iter = Builtin::Collections(Coll::Iterator);
    let output = Builtin::ObjectOutputStream;
    let (ty, init) = collections::constructor(class, output, "(Ljava/io/OutputStream;)V", l)?;
    let sink = l.builtin_instance(Builtin::NullOutputStream);
    let string = l.classes.load_builtin(Builtin::String);
    let io = l.classes.load_builtin(Builtin::IOException);
    c.extend([
        RefNull(NULL_REF),
        LocalSet(STREAM),
        LocalGet(7),
        Call(virtual_call(MAP, "keySet", "()Ljava/util/Set;", l)?),
        Call(virtual_call(
            Builtin::Collections(Coll::Set),
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        LocalSet(ITER),
        Block(E),
        Loop(E),
        LocalGet(ITER),
        Call(virtual_call(iter, "hasNext", "()Z", l)?),
        I32Eqz,
        BrIf(1),
        LocalGet(1),
        LocalGet(ITER),
        Call(virtual_call(iter, "next", "()Ljava/lang/Object;", l)?),
        LocalTee(KEY),
        Call(virtual_call(
            MAP,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        LocalTee(VALUE),
        RefIsNull,
        BrIf(0),
        LocalGet(VALUE),
    ]);
    l.type_test(string, c);
    c.push(BrIf(0));
    exceptions::open_catch(c);
    c.extend([
        LocalGet(STREAM),
        RefIsNull,
        If(E),
        StructNewDefault(ty),
        LocalTee(STREAM),
        StructNewDefault(sink),
        Call(init),
        End,
        LocalGet(STREAM),
        LocalGet(VALUE),
        Call(virtual_call(
            output,
            "writeObject",
            "(Ljava/lang/Object;)V",
            l,
        )?),
        Br(2),
    ]);
    exceptions::close_catch(c);
    c.push(LocalTee(ERROR));
    l.type_test(io, c);
    c.extend([
        I32Eqz,
        If(E),
        LocalGet(ERROR),
        Throw(exceptions::TAG),
        End,
        RefNull(NULL_REF),
        LocalSet(STREAM),
        LocalGet(1),
        LocalGet(KEY),
        Call(virtual_call(
            MAP,
            "remove",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        Drop,
        Br(0),
        End,
        End,
    ]);
    Ok(())
}

// Iterate the source environment (local 7) and remove matches only from its copy (local 1).
// A leading '=' replaces the defaults. Otherwise user patterns extend them.
fn filter_attributes<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    const E: BlockType = BlockType::Empty;
    const DEFAULTS: &str = concat!(
        " java.naming.security.* jmx.remote.authenticator jmx.remote.context ",
        "jmx.remote.default.class.loader jmx.remote.message.connection.server ",
        "jmx.remote.object.wrapping jmx.remote.rmi.client.socket.factory ",
        "jmx.remote.rmi.server.socket.factory jmx.remote.sasl.callback.handler ",
        "jmx.remote.tls.socket.factory jmx.remote.x.access.file jmx.remote.x.password.file"
    );
    const PATTERNS: u32 = 2;
    const ITER: u32 = 3;
    const KEY: u32 = 4;
    const TOKENS: u32 = 5;
    const RULE: u32 = 6;
    let token = Builtin::Collections(Coll::StringTokenizer);
    let iter = Builtin::Collections(Coll::Iterator);
    let string = Builtin::String;
    let (ty, init) = collections::constructor(class, token, "(Ljava/lang/String;)V", l)?;
    let starts = virtual_call(string, "startsWith", STARTS, l)?;
    purge_unserializable(class, l, c)?;
    c.extend([
        LocalGet(1),
        Call(word("jmx.remote.x.hidden.attributes", l)),
        Call(virtual_call(
            MAP,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
    ]);
    let string_id = l.classes.load_builtin(string);
    l.checked_cast(string_id, PATTERNS, c);
    c.extend([
        LocalTee(PATTERNS),
        RefIsNull,
        If(BlockType::Result(PAYLOAD)),
        Call(word(DEFAULTS, l)),
        Else,
        LocalGet(PATTERNS),
        Call(word("=", l)),
        Call(starts),
        If(BlockType::Result(PAYLOAD)),
        LocalGet(PATTERNS),
        I32Const(1),
        Call(virtual_call(
            string,
            "substring",
            "(I)Ljava/lang/String;",
            l,
        )?),
        Else,
        LocalGet(PATTERNS),
        Call(word(DEFAULTS, l)),
        Call(l.concatenate_strings(2)),
        End,
        End,
        LocalSet(PATTERNS),
    ]);
    c.extend([
        LocalGet(7),
        Call(virtual_call(MAP, "keySet", "()Ljava/util/Set;", l)?),
        Call(virtual_call(
            Builtin::Collections(Coll::Set),
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        LocalSet(ITER),
        Block(E),
        Loop(E),
        LocalGet(ITER),
        Call(virtual_call(iter, "hasNext", "()Z", l)?),
        I32Eqz,
        BrIf(1),
        LocalGet(ITER),
        Call(virtual_call(iter, "next", "()Ljava/lang/Object;", l)?),
        LocalSet(KEY),
        StructNewDefault(ty),
        LocalTee(TOKENS),
        LocalGet(PATTERNS),
        Call(init),
        Loop(E),
        LocalGet(TOKENS),
        Call(virtual_call(token, "hasMoreTokens", "()Z", l)?),
        I32Eqz,
        BrIf(1),
        LocalGet(TOKENS),
        Call(virtual_call(token, "nextToken", STR, l)?),
        LocalTee(RULE),
        Call(word("*", l)),
        Call(virtual_call(string, "endsWith", STARTS, l)?),
        If(BlockType::Result(ValType::I32)),
        LocalGet(KEY),
        LocalGet(RULE),
        I32Const(0),
        LocalGet(RULE),
        Call(virtual_call(string, "length", "()I", l)?),
        I32Const(1),
        I32Sub,
        Call(virtual_call(
            string,
            "substring",
            "(II)Ljava/lang/String;",
            l,
        )?),
        Call(starts),
        Else,
        LocalGet(KEY),
        LocalGet(RULE),
        Call(virtual_call(string, "equals", EQUALS, l)?),
        End,
        I32Eqz,
        BrIf(0),
        LocalGet(1),
        LocalGet(KEY),
        Call(virtual_call(
            MAP,
            "remove",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        Drop,
        Br(1),
        End,
        End,
        End,
    ]);
    // Preserve the runtime's additional credential redactions.
    for key in [
        "java.naming.security.credentials",
        "jmx.remote.credentials",
        "jmx.remote.x.login.config",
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
    Ok(())
}

fn active(class: u32, c: &mut Vec<W<'static>>) {
    field(class, STATE, 0, c);
    c.extend([I32Const(1), I32Eq]);
}

// Resolve before exporting any endpoint. Local 1 is the MBeanServer,
// 6 is the resolved loader and 7 is the optional registered name.
fn server_loader<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    const E: BlockType = BlockType::Empty;
    attribute(class, ENV, "jmx.remote.default.class.loader", l, c)?;
    c.push(LocalSet(6));
    attribute(class, ENV, "jmx.remote.default.class.loader.name", l, c)?;
    c.extend([
        LocalTee(7),
        RefIsNull,
        I32Eqz,
        LocalGet(6),
        RefIsNull,
        I32Eqz,
        I32And,
    ]);
    reject(
        Builtin::IllegalArgumentException,
        "Only one of jmx.remote.default.class.loader or jmx.remote.default.class.loader.name should be specified.",
        l,
        c,
    );
    for (local, kind, message) in [
        (
            6,
            Builtin::ClassLoader,
            "ClassLoader object is not an instance of java.lang.ClassLoader : ",
        ),
        (
            7,
            Builtin::by_name("javax/management/ObjectName").unwrap(),
            "ClassLoader name is not an instance of javax.management.ObjectName : ",
        ),
    ] {
        c.extend([LocalGet(local), RefIsNull, I32Eqz, If(E), LocalGet(local)]);
        let ty = l.classes.load_builtin(kind);
        l.type_test(ty, c);
        c.extend([I32Eqz, If(E)]);
        exceptions::throw_new_with_detail(
            l.exception(Builtin::IllegalArgumentException),
            [
                Call(word(message, l)),
                LocalGet(local),
                Call(virtual_call(
                    Builtin::Object,
                    "getClass",
                    "()Ljava/lang/Class;",
                    l,
                )?),
                Call(virtual_call(Builtin::Class, "getName", STR, l)?),
                Call(l.concatenate_strings(2)),
            ],
            c,
        );
        c.extend([End, End]);
    }
    c.extend([
        LocalGet(6),
        RefIsNull,
        If(E),
        LocalGet(7),
        RefIsNull,
        If(E),
        Call(static_call(
            class,
            Builtin::Thread,
            "currentThread",
            "()Ljava/lang/Thread;",
            l,
        )?),
        Call(virtual_call(
            Builtin::Thread,
            "getContextClassLoader",
            GET_LOADER,
            l,
        )?),
        LocalSet(6),
        Else,
        Block(E),
    ]);
    exceptions::open_catch(c);
    c.extend([
        LocalGet(1),
        LocalGet(7),
        Call(virtual_call(
            jmx(Jmx::Server),
            "getClassLoader",
            "(Ljavax/management/ObjectName;)Ljava/lang/ClassLoader;",
            l,
        )?),
        LocalSet(6),
        Br(2),
    ]);
    exceptions::close_catch(c);
    rethrow_unless(jmx(Jmx::InstanceNotFound), 7, l, c);
    c.extend([
        Call(word("ClassLoader not found: ", l)),
        LocalGet(7),
        Call(l.object_to_string()?),
        Call(l.concatenate_strings(2)),
        LocalSet(6),
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::IllegalArgumentException),
        LocalGet(7),
        LocalGet(6),
        true,
    ));
    c.extend([Throw(exceptions::TAG), End, End, End]);
    Ok(())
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
    c.push(LocalSet(2));
    for key in [
        "jmx.remote.x.access.file",
        "jmx.remote.x.password.file",
        "jmx.remote.x.login.config",
    ] {
        attribute(class, ENV, key, l, c)?;
        c.extend([RefIsNull, I32Eqz]);
        reject(Builtin::UnsupportedOperationException, key, l, c);
    }
    server_loader(class, l, c)?;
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
    c.extend([
        LocalGet(6),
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
    // Directory operations reuse locals 2 and 3. Keep the exported server
    // in 1 until registration succeeds, so a retry can create a fresh server.
    c.extend([LocalGet(3), LocalSet(1)]);
    exceptions::open_catch(c);
    const STUB: u32 = 8;
    const REBIND: u32 = 9;
    c.extend([
        LocalGet(3),
        Call(virtual_call(SERVER, "toStub", "()Ljava/rmi/Remote;", l)?),
        LocalSet(STUB),
    ]);
    directory::check_server(STUB, l, c);
    c.extend([
        LocalGet(2),
        Call(virtual_call(URL, "getURLPath", STR, l)?),
        LocalTee(directory::NAME),
        Call(word("/jndi/", l)),
        Call(virtual_call(Builtin::String, "startsWith", STARTS, l)?),
        If(BlockType::Empty),
        LocalGet(directory::NAME),
        I32Const(6),
        Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            l,
        )?),
        LocalSet(directory::NAME),
    ]);
    attribute(class, ENV, "jmx.remote.jndi.rebind", l, c)?;
    directory::boolean(l, c)?;
    c.push(LocalSet(REBIND));
    directory::perform(
        class,
        ENV,
        directory::Action::Bind {
            stub: STUB,
            rebind: REBIND,
        },
        l,
        c,
    )?;
    put(class, BOUND, directory::NAME, c);
    c.push(Else);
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
        LocalGet(STUB),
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
    c.push(End);
    put(class, IMPL, 1, c);
    c.extend([
        LocalGet(0),
        cast(class),
        I32Const(1),
        set(class, STATE),
        Return,
    ]);
    exceptions::close_catch(c);
    // Preserve the original registration failure if cleanup also fails.
    c.extend([LocalSet(4), Block(BlockType::Empty)]);
    exceptions::open_catch(c);
    c.extend([
        LocalGet(1),
        Call(virtual_call(SERVER, "close", "()V", l)?),
        Br(2),
    ]);
    exceptions::close_catch(c);
    rethrow_unless(Builtin::Exception, 3, l, c);
    c.extend([End, LocalGet(4), Throw(exceptions::TAG)]);
    let mut locals = vec![PAYLOAD; 8];
    locals.push(ValType::I32);
    Ok(locals)
}

fn rethrow_unless<R: Read + Seek>(
    kind: Builtin,
    local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.push(LocalTee(local));
    let ty = l.classes.load_builtin(kind);
    l.type_test(ty, c);
    c.extend([
        I32Eqz,
        If(BlockType::Empty),
        LocalGet(local),
        Throw(exceptions::TAG),
        End,
    ]);
}

fn stop<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const E: BlockType = BlockType::Empty;
    field(class, STATE, 0, c);
    c.extend([
        I32Const(2),
        I32Eq,
        If(E),
        Return,
        End,
        LocalGet(0),
        cast(class),
        I32Const(2),
        set(class, STATE),
    ]);
    // Stop is final even if close or unbind fails. Preserve the first IOException.
    field(class, IMPL, 0, c);
    c.extend([LocalTee(3), RefIsNull, I32Eqz, If(E), Block(E)]);
    exceptions::open_catch(c);
    c.extend([
        LocalGet(3),
        Call(virtual_call(SERVER, "close", "()V", l)?),
        Br(2),
    ]);
    exceptions::close_catch(c);
    rethrow_unless(Builtin::IOException, 1, l, c);
    c.extend([End, End]);
    field(class, BOUND, 0, c);
    c.extend([
        LocalTee(directory::NAME),
        RefIsNull,
        I32Eqz,
        If(E),
        Block(E),
    ]);
    exceptions::open_catch(c);
    directory::perform(class, ENV, directory::Action::Unbind, l, c)?;
    c.push(Br(2));
    exceptions::close_catch(c);
    rethrow_unless(Builtin::IOException, 2, l, c);
    c.extend([
        LocalGet(1),
        RefIsNull,
        If(E),
        LocalGet(2),
        LocalSet(1),
        End,
        End,
        End,
        LocalGet(1),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(1),
        Throw(exceptions::TAG),
        End,
    ]);
    Ok(vec![PAYLOAD; 7])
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
    buffer::close(class, l, c)?;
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
