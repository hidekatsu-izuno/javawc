//! The MBeanServerConnection view keeps the connector, never the actual MBeanServer.
//! All requests therefore pass through the supplied RMIConnection, including guest stubs.
use super::*;
const ENDPOINT: u32 = 1;
const ENV: u32 = 2;
const SESSION: u32 = 3;
const VIEW: u32 = 4;
const ID: u32 = 5;
const BROADCASTER: u32 = 6;
const CLOSED: u32 = 7;
const E: BlockType = BlockType::Empty;
const CLIENT: Builtin = wire(RMIConnector);
const CHANNEL: Builtin = wire(RMIConnection);
const SUPPORT: Builtin = jmx(Jmx::NotificationSupport);
const LISTEN: &str = "(Ljavax/management/NotificationListener;Ljavax/management/NotificationFilter;Ljava/lang/Object;)V";

fn reject<R: Read + Seek>(message: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(If(E));
    exceptions::throw_new_with_message(
        l.exception(Builtin::IOException),
        Call(word(message, l)),
        c,
    );
    c.push(End);
}

fn notify<R: Read + Seek>(
    class: u32,
    opened: bool,
    local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = collections::constructor(
        class,
        jmx(Jmx::ConnectionNotification),
        "(Ljava/lang/String;Ljava/lang/Object;Ljava/lang/String;JLjava/lang/String;Ljava/lang/Object;)V",
        l,
    )?;
    let (name, message, seq) = if opened {
        ("jmx.remote.connection.opened", "Successful connection", 0)
    } else {
        ("jmx.remote.connection.closed", "Client has been closed", 1)
    };
    field(class, BROADCASTER, 0, c);
    c.extend([
        RefIsNull,
        I32Eqz,
        If(E),
        StructNewDefault(ty),
        LocalTee(local),
        Call(word(name, l)),
        LocalGet(0),
    ]);
    field(class, ID, 0, c);
    c.extend([
        I64Const(seq),
        Call(word(message, l)),
        RefNull(NULL_REF),
        Call(init),
    ]);
    field(class, BROADCASTER, 0, c);
    c.extend([
        LocalGet(local),
        Call(virtual_call(
            SUPPORT,
            "sendNotification",
            "(Ljavax/management/Notification;)V",
            l,
        )?),
        End,
    ]);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    op: Op,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use Op::*;
    match op {
        Connect(false) => c.extend([
            LocalGet(0),
            RefNull(NULL_REF),
            Call(virtual_call(CLIENT, "connect", "(Ljava/util/Map;)V", l)?),
        ]),
        Connect(true) => {
            field(class, CLOSED, 0, c);
            reject("Connector closed", l, c);
            field(class, SESSION, 0, c);
            c.extend([RefIsNull, I32Eqz, If(E), Return, End]);
            c.extend([LocalGet(1), RefIsNull, I32Eqz, If(E)]);
            super::super::super::remote::check_keys(1, 2, 3, l, c)?;
            c.push(End);
            field(class, ENDPOINT, 0, c);
            c.push(RefIsNull);
            reject("RMI service URL discovery unavailable", l, c);
            // Connect-time overrides include an explicit null credentials entry.
            field(class, ENV, 0, c);
            c.extend([
                LocalSet(2),
                LocalGet(1),
                RefIsNull,
                I32Eqz,
                If(E),
                LocalGet(1),
                Call(word("jmx.remote.credentials", l)),
                Call(virtual_call(
                    MAP,
                    "containsKey",
                    "(Ljava/lang/Object;)Z",
                    l,
                )?),
                If(E),
                LocalGet(1),
                LocalSet(2),
                End,
                End,
            ]);
            field(class, ENDPOINT, 0, c);
            c.extend([
                LocalGet(2),
                RefIsNull,
                If(BlockType::Result(PAYLOAD)),
                RefNull(NULL_REF),
                Else,
                LocalGet(2),
                Call(word("jmx.remote.credentials", l)),
                Call(virtual_call(
                    MAP,
                    "get",
                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                    l,
                )?),
                End,
                Call(virtual_call(
                    wire(RMIServer),
                    "newClient",
                    "(Ljava/lang/Object;)Ljavax/management/remote/rmi/RMIConnection;",
                    l,
                )?),
                LocalTee(2),
                RefIsNull,
            ]);
            reject("No client connection", l, c);
            c.extend([
                LocalGet(2),
                Call(virtual_call(CHANNEL, "getConnectionId", STR, l)?),
                LocalSet(3),
            ]);
            put(class, ID, 3, c);
            put(class, SESSION, 2, c);
            let view = l.builtin_instance(wire(ClientView));
            c.extend([
                LocalGet(0),
                cast(class),
                LocalGet(0),
                StructNew(view),
                set(class, VIEW),
            ]);
            notify(class, true, 2, l, c)?;
            return Ok(vec![PAYLOAD; 2]);
        }
        ClientId | ClientViewGet => {
            if matches!(op, ClientViewGet) {
                field(class, CLOSED, 0, c);
                reject("Connection closed", l, c);
            }
            field(class, SESSION, 0, c);
            c.push(RefIsNull);
            reject("Not connected", l, c);
            if matches!(op, ClientId) {
                field(class, SESSION, 0, c);
                c.push(Call(virtual_call(CHANNEL, "getConnectionId", STR, l)?));
            } else {
                field(class, VIEW, 0, c);
            }
        }
        ClientClose => {
            field(class, CLOSED, 0, c);
            c.extend([
                If(E),
                Return,
                End,
                LocalGet(0),
                cast(class),
                I32Const(1),
                set(class, CLOSED),
            ]);
            field(class, SESSION, 0, c);
            c.extend([
                LocalTee(1),
                RefIsNull,
                If(E),
                Return,
                End,
                LocalGet(0),
                cast(class),
                RefNull(NULL_REF),
                set(class, SESSION),
                LocalGet(1),
                Call(virtual_call(CHANNEL, "close", "()V", l)?),
            ]);
            notify(class, false, 1, l, c)?;
            return Ok(vec![PAYLOAD]);
        }
        Listen(add, exact) => {
            c.extend([LocalGet(1), RefIsNull, If(E)]);
            exceptions::throw_new_with_message(
                l.exception(Builtin::NullPointerException),
                Call(word("listener", l)),
                c,
            );
            c.push(End);
            let tmp = if exact { 4 } else { 2 };
            let (ty, init) = collections::constructor(class, SUPPORT, "()V", l)?;
            field(class, BROADCASTER, 0, c);
            c.extend([
                RefIsNull,
                If(E),
                StructNewDefault(ty),
                LocalTee(tmp),
                Call(init),
            ]);
            put(class, BROADCASTER, tmp, c);
            c.push(End);
            field(class, BROADCASTER, 0, c);
            c.push(LocalGet(1));
            if exact {
                c.extend([LocalGet(2), LocalGet(3)]);
            }
            c.push(Call(virtual_call(
                SUPPORT,
                if add {
                    "addNotificationListener"
                } else {
                    "removeNotificationListener"
                },
                if exact {
                    LISTEN
                } else {
                    "(Ljavax/management/NotificationListener;)V"
                },
                l,
            )?));
            return Ok(vec![PAYLOAD]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

pub(super) fn forward<R: Read + Seek>(
    class: u32,
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if desc.contains("Ljavax/management/NotificationListener;") {
        // Client-side callbacks need an RMI notification fetch loop.
        throw(Builtin::UnsupportedOperationException, l, c);
        return Ok(vec![]);
    }
    let (args, result) = desc[1..]
        .split_once(')')
        .context("MBeanServerConnection descriptor")?;
    let tmp = args.matches(';').count() as u32 + 1;
    let owner = l.classes.load_builtin(CLIENT);
    field(class, 0, 0, c);
    c.push(LocalSet(tmp));
    field(owner, CLOSED, tmp, c);
    reject("Connection closed", l, c);
    field(owner, SESSION, tmp, c);
    let mut remote = String::from("(");
    for (i, ty) in args.split_inclusive(';').enumerate() {
        let arg = LocalGet(i as u32 + 1);
        if matches!(
            ty,
            "[Ljava/lang/Object;"
                | "Ljavax/management/QueryExp;"
                | "Ljavax/management/Attribute;"
                | "Ljavax/management/AttributeList;"
                | "Ljavax/management/NotificationFilter;"
                | "Ljava/lang/Object;"
        ) {
            let (wrapper, init) = collections::constructor(
                class,
                rmi::builtin(rmi::Class::Marshalled),
                "(Ljava/lang/Object;)V",
                l,
            )?;
            c.extend([
                StructNewDefault(wrapper),
                LocalTee(tmp),
                arg,
                Call(init),
                LocalGet(tmp),
            ]);
            remote.push_str("Ljava/rmi/MarshalledObject;");
        } else {
            remote.push_str(ty);
            c.push(arg);
        }
    }
    remote.push_str("Ljavax/security/auth/Subject;)");
    remote.push_str(result);
    c.extend([
        RefNull(NULL_REF),
        Call(virtual_call(CHANNEL, name, &remote, l)?),
    ]);
    Ok(vec![PAYLOAD])
}
