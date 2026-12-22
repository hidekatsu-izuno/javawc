//! One replay buffer per RMIServerImpl, with per-connection subscriptions. Store each source event once, then fan it
//! out to matching listener IDs when the client requests a sequence range.
use super::*;
const CLOSED: u32 = 3;
const SOURCES: u32 = 4;
const ATTACHED: u32 = 6;
const RING: u32 = 7;
const FIRST: u32 = 8;
const NEXT: u32 = 9;
pub(super) const SERIAL: u32 = 10;
const SIZE: &str = "jmx.remote.x.notification.buffer.size";
const E: BlockType = BlockType::Empty;
const SINK: Builtin = wire(NotificationSink);
const MBEANS: Builtin = jmx(Jmx::Server);
const ORDERED: Builtin = Builtin::Collections(Coll::LinkedHashMap);
const ITER: Builtin = Builtin::Collections(Coll::Iterator);
const ADD: &str = "(Ljavax/management/ObjectName;Ljavax/management/NotificationListener;Ljavax/management/NotificationFilter;Ljava/lang/Object;)V";
const REMOVE: &str = "(Ljavax/management/ObjectName;Ljavax/management/NotificationListener;)V";
const GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const OBJECTS: &str = "[Ljava/lang/Object;";
const IDS: &str = "[Ljava/lang/Integer;";
const TARGETS: &str = "[Ljavax/management/remote/TargetedNotification;";
const DELEGATION: &str = "Subject Delegation has been removed.";

fn reject<R: Read + Seek>(err: Builtin, msg: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(If(E));
    exceptions::throw_new_with_message(l.exception(err), Call(word(msg, l)), c);
    c.push(End);
}

// EnvHelp reads the system property as a decimal int, then the server
// environment as Number.longValue() or a decimal long. Invalid attributes
// retain the previous default. An explicit zero reaches the buffer constructor.
fn capacity<R: Read + Seek>(
    class: u32,
    tmp: u32,
    size: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let candidate = size + 1;
    let key = word(SIZE, l);
    let server = l.classes.load_builtin(SERVER);
    let number = l.classes.load_builtin(Builtin::Number);
    let string = l.classes.load_builtin(Builtin::String);
    let runtime = l.classes.load_builtin(Builtin::RuntimeException);
    c.extend([I32Const(1000), LocalSet(size)]);
    for env in [false, true] {
        c.push(Block(E));
        exceptions::open_catch(c);
        if env {
            field(class, 0, 0, c);
            c.push(LocalSet(tmp));
            field(server, 2, tmp, c);
            c.extend([
                Call(key),
                Call(virtual_call(MAP, "get", GET, l)?),
                LocalTee(tmp),
            ]);
            l.type_test(number, c);
            c.extend([
                If(BlockType::Result(ValType::I64)),
                LocalGet(tmp),
                Call(virtual_call(Builtin::Number, "longValue", "()J", l)?),
                Else,
                LocalGet(tmp),
            ]);
            l.type_test(string, c);
            c.extend([
                I32Eqz,
                BrIf(3),
                LocalGet(tmp),
                Call(static_call(
                    class,
                    Builtin::Wrapper(Primitive::Long),
                    "parseLong",
                    "(Ljava/lang/String;)J",
                    l,
                )?),
                End,
                LocalTee(candidate),
                I64Const(i32::MAX as i64),
                I64GtU,
                BrIf(2),
                LocalGet(candidate),
                I32WrapI64,
            ]);
        } else {
            c.extend([
                Call(key),
                Call(static_call(
                    class,
                    Builtin::System,
                    "getProperty",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    l,
                )?),
                LocalTee(tmp),
                RefIsNull,
                BrIf(2),
                LocalGet(tmp),
                Call(static_call(
                    class,
                    Builtin::Wrapper(Primitive::Int),
                    "parseInt",
                    "(Ljava/lang/String;)I",
                    l,
                )?),
            ]);
        }
        c.extend([LocalSet(size), Br(2)]);
        exceptions::close_catch(c);
        c.push(LocalTee(tmp));
        l.type_test(runtime, c);
        c.extend([BrIf(0), LocalGet(tmp), Throw(exceptions::TAG), End]);
    }
    c.extend([LocalGet(size), I32Const(1), I32LtS]);
    reject(Builtin::IllegalArgumentException, "Bad args", l, c);
    // Each ring position stores both a source and a notification.
    c.extend([LocalGet(size), I32Const(i32::MAX / 2), I32GtU, If(E)]);
    throw(Builtin::OutOfMemoryError, l, c);
    c.push(End);
    Ok(())
}

fn attach<R: Read + Seek>(
    server: u32,
    owner: u32,
    name: u32,
    sink: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    // The emitter stays attached until the endpoint closes, even between subscriptions.
    field(server, ATTACHED, owner, c);
    let listener = l.builtin_instance(SINK);
    c.extend([
        LocalGet(name),
        Call(virtual_call(MAP, "get", GET, l)?),
        RefIsNull,
        If(E),
        LocalGet(owner),
        LocalGet(name),
    ]);
    is_delegate(name, l, c)?;
    c.extend([StructNew(listener), LocalSet(sink)]);
    field(server, 1, owner, c);
    c.extend([
        LocalGet(name),
        LocalGet(sink),
        RefNull(NULL_REF),
        RefNull(NULL_REF),
        Call(virtual_call(MBEANS, "addNotificationListener", ADD, l)?),
    ]);
    field(server, ATTACHED, owner, c);
    c.extend([
        LocalGet(name),
        LocalGet(sink),
        Call(virtual_call(MAP, "put", PUT, l)?),
        Drop,
        End,
    ]);
    Ok(())
}

const DELEGATE: &str = "JMImplementation:type=MBeanServerDelegate";

fn is_delegate<R: Read + Seek>(
    name: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        Call(word(DELEGATE, l)),
        LocalGet(name),
        Call(virtual_call(Builtin::Object, "toString", STR, l)?),
        Call(virtual_call(
            Builtin::String,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
    ]);
    Ok(())
}

// Discovery is best effort. A disappearing MBean must not abort initialization.
// Explicit subscriptions still propagate registration errors to the caller.
fn discover<R: Read + Seek>(
    server: u32,
    owner: u32,
    name: u32,
    sink: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.push(Block(E));
    exceptions::open_catch(c);
    is_delegate(name, l, c)?;
    c.extend([I32Eqz, If(E)]);
    field(server, 1, owner, c);
    c.extend([
        LocalGet(name),
        Call(word("javax.management.NotificationBroadcaster", l)),
        Call(virtual_call(
            MBEANS,
            "isInstanceOf",
            "(Ljavax/management/ObjectName;Ljava/lang/String;)Z",
            l,
        )?),
        I32Eqz,
        BrIf(3),
        End,
    ]);
    attach(server, owner, name, sink, l, c)?;
    c.push(Br(2));
    exceptions::close_catch(c);
    c.extend([
        LocalTee(sink),
        RefTestNonNull(wasm_encoder::HeapType::Concrete(
            l.classes.load_builtin(Builtin::Exception),
        )),
        I32Eqz,
        If(E),
        LocalGet(sink),
        Throw(exceptions::TAG),
        End,
        End,
    ]);
    Ok(())
}

fn initialize<R: Read + Seek>(
    class: u32,
    tmp: u32,
    size: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = collections::constructor(class, ORDERED, "()V", l)?;
    let server = l.classes.load_builtin(SERVER);
    let owner = size + 2;
    field(class, 0, 0, c);
    c.push(LocalSet(owner));
    field(server, RING, owner, c);
    c.extend([RefIsNull, If(E)]);
    capacity(class, tmp, size, l, c)?;
    c.extend([
        StructNewDefault(ty),
        LocalTee(tmp),
        Call(init),
        LocalGet(owner),
        cast(server),
        LocalGet(tmp),
        set(server, ATTACHED),
        LocalGet(owner),
        cast(server),
        LocalGet(size),
        I32Const(2),
        I32Mul,
        ArrayNewDefault(l.classes.load(OBJECTS)?),
        set(server, RING),
        LocalGet(owner),
        cast(server),
        Call(static_call(
            class,
            Builtin::System,
            "currentTimeMillis",
            "()J",
            l,
        )?),
        set(server, FIRST),
        LocalGet(owner),
        cast(server),
    ]);
    field(server, FIRST, owner, c);
    c.push(set(server, NEXT));
    let (iter, name) = (owner + 1, owner + 2);
    field(server, 1, owner, c);
    c.extend([
        RefNull(NULL_REF),
        RefNull(NULL_REF),
        Call(virtual_call(
            MBEANS,
            "queryNames",
            "(Ljavax/management/ObjectName;Ljavax/management/QueryExp;)Ljava/util/Set;",
            l,
        )?),
    ]);
    begin_set(iter, l, c)?;
    c.push(LocalSet(name));
    discover(server, owner, name, tmp, l, c)?;
    c.extend([Br(0), End, End, End]);
    field(class, SOURCES, 0, c);
    c.extend([
        RefIsNull,
        If(E),
        StructNewDefault(ty),
        LocalTee(tmp),
        Call(init),
    ]);
    put(class, SOURCES, tmp, c);
    c.push(End);
    Ok(())
}

fn begin_keys<R: Read + Seek>(iter: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.push(Call(virtual_call(MAP, "keySet", "()Ljava/util/Set;", l)?));
    begin_set(iter, l, c)
}

fn begin_set<R: Read + Seek>(iter: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        Call(virtual_call(
            Builtin::Collections(Coll::Set),
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        LocalSet(iter),
        Block(E),
        Loop(E),
        LocalGet(iter),
        Call(virtual_call(ITER, "hasNext", "()Z", l)?),
        I32Eqz,
        BrIf(1),
        LocalGet(iter),
        Call(virtual_call(ITER, "next", "()Ljava/lang/Object;", l)?),
    ]);
    Ok(())
}

pub(super) fn disconnect(class: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        LocalGet(0),
        cast(class),
        RefNull(NULL_REF),
        set(class, SOURCES),
    ]);
}

fn detach<R: Read + Seek>(
    class: u32,
    name: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    // The source may already have been unregistered.
    c.push(Block(E));
    exceptions::open_catch(c);
    field(class, 1, 0, c);
    c.push(LocalGet(name));
    field(class, ATTACHED, 0, c);
    c.extend([
        LocalGet(name),
        Call(virtual_call(MAP, "get", GET, l)?),
        Call(virtual_call(
            MBEANS,
            "removeNotificationListener",
            REMOVE,
            l,
        )?),
        Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([Drop, End]);
    Ok(())
}

pub(super) fn close<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, ATTACHED, 0, c);
    c.extend([RefIsNull, I32Eqz, If(E)]);
    field(class, ATTACHED, 0, c);
    begin_keys(1, l, c)?;
    c.push(LocalSet(2));
    detach(class, 2, l, c)?;
    c.extend([Br(0), End, End]);
    for f in [ATTACHED, RING] {
        c.extend([LocalGet(0), cast(class), RefNull(NULL_REF), set(class, f)]);
    }
    c.push(End);
    Ok(())
}

fn ring_size(class: u32, local: u32, array: u32, size: u32, c: &mut Vec<W<'static>>) {
    field(class, RING, local, c);
    c.extend([
        cast(array),
        ArrayLen,
        I32Const(1),
        I32ShrU,
        I64ExtendI32U,
        LocalSet(size),
    ]);
}

fn slot(seq: u32, size: u32, offset: i32, c: &mut Vec<W<'static>>) {
    c.extend([
        LocalGet(seq),
        LocalGet(size),
        I64RemU,
        I32WrapI64,
        I32Const(2),
        I32Mul,
        I32Const(offset),
        I32Add,
    ]);
}

pub(super) fn receive<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let server = l.classes.load_builtin(SERVER);
    let array = l.classes.load(OBJECTS)?;
    field(class, 0, 0, c);
    c.extend([LocalTee(3), RefIsNull, If(E), Return, End]);
    field(server, RING, 3, c);
    c.extend([RefIsNull, If(E), Return, End]);
    field(server, NEXT, 3, c);
    c.push(LocalSet(4));
    let size = 5;
    ring_size(server, 3, array, size, c);
    for (offset, local) in [(0, 0), (1, 1)] {
        field(server, RING, 3, c);
        c.push(cast(array));
        slot(4, size, offset, c);
        if offset == 0 {
            field(class, 1, 0, c);
        } else {
            c.push(LocalGet(local));
        }
        c.push(ArraySet(array));
    }
    c.extend([
        LocalGet(3),
        cast(server),
        LocalGet(4),
        I64Const(1),
        I64Add,
        set(server, NEXT),
        LocalGet(4),
    ]);
    field(server, FIRST, 3, c);
    c.extend([
        I64Sub,
        LocalGet(size),
        I64GeU,
        If(E),
        LocalGet(3),
        cast(server),
        LocalGet(4),
        LocalGet(size),
        I64Sub,
        I64Const(1),
        I64Add,
        set(server, FIRST),
        End,
    ]);
    // Only the delegate may change the set of observed broadcasters.
    field(class, 2, 0, c);
    c.extend([I32Eqz, If(E), Return, End, LocalGet(1)]);
    let notice = jmx(Jmx::ServerNotification);
    let ty = l.classes.load_builtin(notice);
    l.type_test(ty, c);
    c.extend([
        If(E),
        LocalGet(1),
        Call(virtual_call(
            notice,
            "getMBeanName",
            "()Ljavax/management/ObjectName;",
            l,
        )?),
        LocalSet(6),
    ]);
    for (kind, registered) in [
        ("JMX.mbean.registered", true),
        ("JMX.mbean.unregistered", false),
    ] {
        c.extend([
            Call(word(kind, l)),
            LocalGet(1),
            Call(virtual_call(jmx(Jmx::Notification), "getType", STR, l)?),
            Call(virtual_call(
                Builtin::String,
                "equals",
                "(Ljava/lang/Object;)Z",
                l,
            )?),
            If(E),
        ]);
        if registered {
            discover(server, 3, 6, 7, l, c)?;
        } else {
            field(server, ATTACHED, 3, c);
            c.extend([
                LocalGet(6),
                Call(virtual_call(MAP, "remove", GET, l)?),
                LocalTee(7),
                RefIsNull,
                I32Eqz,
                If(E),
                LocalGet(7),
                cast(class),
                RefNull(NULL_REF),
                set(class, 0),
                End,
            ]);
        }
        c.push(End);
    }
    c.push(End);
    Ok(vec![PAYLOAD, ValType::I64, ValType::I64, PAYLOAD, PAYLOAD])
}

fn validate_array<R: Read + Seek>(
    arr: u32,
    ty: u32,
    index: u32,
    err: Builtin,
    msg: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([
        I32Const(0),
        LocalSet(index),
        Block(E),
        Loop(E),
        LocalGet(index),
        LocalGet(arr),
        cast(ty),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(arr),
        cast(ty),
        LocalGet(index),
        ArrayGet(ty),
        RefIsNull,
    ]);
    if err == Builtin::UnsupportedOperationException {
        c.push(I32Eqz);
    }
    reject(err, msg, l, c);
    c.extend([
        LocalGet(index),
        I32Const(1),
        I32Add,
        LocalSet(index),
        Br(0),
        End,
        End,
    ]);
}

// Remove a subscription and detach the source listener only after its last ID.
fn remove<R: Read + Seek>(
    class: u32,
    name: u32,
    id: u32,
    sink: u32,
    failed: Option<u32>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, SOURCES, 0, c);
    c.extend([
        LocalGet(name),
        Call(virtual_call(MAP, "get", GET, l)?),
        LocalTee(sink),
        RefIsNull,
        If(BlockType::Result(ValType::I32)),
        I32Const(0),
        Else,
    ]);
    c.push(LocalGet(sink));
    c.extend([
        LocalGet(id),
        Call(virtual_call(
            MAP,
            "containsKey",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        End,
        If(E),
    ]);
    c.push(LocalGet(sink));
    c.extend([
        LocalGet(id),
        Call(virtual_call(MAP, "remove", GET, l)?),
        Drop,
    ]);
    c.push(LocalGet(sink));
    c.extend([Call(virtual_call(MAP, "isEmpty", "()Z", l)?), If(E)]);
    field(class, SOURCES, 0, c);
    c.extend([
        LocalGet(name),
        Call(virtual_call(MAP, "remove", GET, l)?),
        Drop,
        End,
    ]);
    if let Some(flag) = failed {
        c.extend([Else, I32Const(1), LocalSet(flag)]);
    }
    c.push(End);
    Ok(())
}

pub(super) fn subscribe<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (out, name, filter, sink, id, tmp, error, i) = (4, 5, 6, 7, 8, 9, 10, 11);
    let names = l.classes.load("[Ljavax/management/ObjectName;")?;
    let filters = l.classes.load("[Ljava/rmi/MarshalledObject;")?;
    let subjects = l.classes.load("[Ljavax/security/auth/Subject;")?;
    let ids = l.classes.load(IDS)?;
    let invalid = Builtin::IllegalArgumentException;
    c.extend([LocalGet(1), RefIsNull, LocalGet(2), RefIsNull, I32Or]);
    reject(invalid, "Got null arguments.", l, c);
    c.extend([LocalGet(3), RefIsNull, I32Eqz, If(E)]);
    validate_array(
        3,
        subjects,
        i,
        Builtin::UnsupportedOperationException,
        DELEGATION,
        l,
        c,
    );
    c.extend([
        End,
        LocalGet(1),
        cast(names),
        ArrayLen,
        LocalGet(2),
        cast(filters),
        ArrayLen,
        I32Ne,
    ]);
    reject(
        invalid,
        "The lengths of names and filters parameters are not same.",
        l,
        c,
    );
    validate_array(1, names, i, invalid, "Null Object name.", l, c);
    field(class, CLOSED, 0, c);
    reject(
        Builtin::IOException,
        "The connection has been terminated.",
        l,
        c,
    );
    initialize(class, tmp, 12, l, c)?;
    c.extend([
        LocalGet(1),
        cast(names),
        ArrayLen,
        ArrayNewDefault(ids),
        LocalSet(out),
        I32Const(0),
        LocalSet(i),
    ]);
    exceptions::open_catch(c);
    c.extend([
        Block(E),
        Loop(E),
        LocalGet(i),
        LocalGet(out),
        cast(ids),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(1),
        cast(names),
        LocalGet(i),
        ArrayGet(names),
        LocalSet(name),
        LocalGet(2),
        cast(filters),
        LocalGet(i),
        ArrayGet(filters),
        LocalTee(filter),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(filter),
        Call(virtual_call(
            rmi::builtin(rmi::Class::Marshalled),
            "get",
            "()Ljava/lang/Object;",
            l,
        )?),
    ]);
    let ft = l.classes.load_builtin(jmx(Jmx::NotificationFilter));
    l.checked_cast(ft, tmp, c);
    c.extend([LocalSet(filter), End]);
    let server = l.classes.load_builtin(SERVER);
    let owner = 14;
    attach(server, owner, name, sink, l, c)?;
    field(class, SOURCES, 0, c);
    let (ty, init) = collections::constructor(class, ORDERED, "()V", l)?;
    c.extend([
        LocalGet(name),
        Call(virtual_call(MAP, "get", GET, l)?),
        LocalTee(sink),
        RefIsNull,
        If(E),
        StructNewDefault(ty),
        LocalTee(sink),
        Call(init),
    ]);
    field(class, SOURCES, 0, c);
    c.extend([
        LocalGet(name),
        LocalGet(sink),
        Call(virtual_call(MAP, "put", PUT, l)?),
        Drop,
        End,
    ]);
    field(server, SERIAL, owner, c);
    c.extend([
        Call(static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "valueOf",
            "(I)Ljava/lang/Integer;",
            l,
        )?),
        LocalSet(id),
        LocalGet(owner),
        cast(server),
    ]);
    field(server, SERIAL, owner, c);
    c.extend([I32Const(1), I32Add, set(server, SERIAL)]);
    c.push(LocalGet(sink));
    c.extend([
        LocalGet(id),
        LocalGet(filter),
        Call(virtual_call(MAP, "put", PUT, l)?),
        Drop,
        LocalGet(out),
        cast(ids),
        LocalGet(i),
        LocalGet(id),
        ArraySet(ids),
        LocalGet(i),
        I32Const(1),
        I32Add,
        LocalSet(i),
        Br(0),
        End,
        End,
        LocalGet(out),
        Return,
    ]);
    exceptions::close_catch(c);
    c.extend([
        LocalSet(error),
        Block(E),
        Loop(E),
        LocalGet(i),
        I32Eqz,
        BrIf(1),
        LocalGet(i),
        I32Const(1),
        I32Sub,
        LocalSet(i),
        LocalGet(1),
        cast(names),
        LocalGet(i),
        ArrayGet(names),
        LocalSet(name),
        LocalGet(out),
        cast(ids),
        LocalGet(i),
        ArrayGet(ids),
        LocalSet(id),
    ]);
    remove(class, name, id, sink, None, l, c)?;
    c.extend([Br(0), End, End, LocalGet(error), Throw(exceptions::TAG)]);
    let mut locals = vec![PAYLOAD; 7];
    locals.extend([
        ValType::I32,
        ValType::I32,
        ValType::I64,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ]);
    Ok(locals)
}

pub(super) fn unsubscribe<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let ids = l.classes.load(IDS)?;
    c.extend([LocalGet(1), RefIsNull, LocalGet(2), RefIsNull, I32Or]);
    reject(
        Builtin::IllegalArgumentException,
        "Illegal null parameter",
        l,
        c,
    );
    validate_array(
        2,
        ids,
        6,
        Builtin::IllegalArgumentException,
        "Null listener ID",
        l,
        c,
    );
    c.extend([LocalGet(3), RefIsNull, I32Eqz]);
    reject(Builtin::UnsupportedOperationException, DELEGATION, l, c);
    field(class, CLOSED, 0, c);
    reject(
        Builtin::IOException,
        "The connection has been terminated.",
        l,
        c,
    );
    initialize(class, 4, 8, l, c)?;
    field(class, 2, 0, c);
    c.extend([
        LocalGet(1),
        Call(virtual_call(
            MBEANS,
            "isRegistered",
            "(Ljavax/management/ObjectName;)Z",
            l,
        )?),
        I32Eqz,
        If(E),
    ]);
    throw(jmx(Jmx::InstanceNotFound), l, c);
    c.extend([
        End,
        I32Const(0),
        LocalSet(6),
        Block(E),
        Loop(E),
        LocalGet(6),
        LocalGet(2),
        cast(ids),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(2),
        cast(ids),
        LocalGet(6),
        ArrayGet(ids),
        LocalSet(4),
    ]);
    remove(class, 1, 4, 5, Some(7), l, c)?;
    c.extend([
        LocalGet(6),
        I32Const(1),
        I32Add,
        LocalSet(6),
        Br(0),
        End,
        End,
        LocalGet(7),
    ]);
    reject(jmx(Jmx::ListenerNotFound), "Listener not found", l, c);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I64,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

pub(super) fn fetch<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (out, sink, event, iter, id, filter, tmp, matched, start) = (4, 5, 6, 7, 8, 9, 10, 11, 12);
    let objects = l.classes.load(OBJECTS)?;
    let targets = l.classes.load(TARGETS)?;
    let server = l.classes.load_builtin(SERVER);
    let owner = 15;
    let clock = static_call(class, Builtin::System, "currentTimeMillis", "()J", l)?;
    let (list, init) = collections::constructor(class, CLIENTS, "()V", l)?;
    let (target, new_target) = collections::constructor(
        class,
        jmx(Jmx::TargetedNotification),
        "(Ljavax/management/Notification;Ljava/lang/Integer;)V",
        l,
    )?;
    let (result, new_result) = collections::constructor(
        class,
        jmx(Jmx::NotificationResult),
        "(JJ[Ljavax/management/remote/TargetedNotification;)V",
        l,
    )?;
    c.extend([
        LocalGet(2),
        I32Const(0),
        I32LtS,
        LocalGet(3),
        I64Const(0),
        I64LtS,
        I32Or,
    ]);
    reject(
        Builtin::IllegalArgumentException,
        "Illegal negative argument",
        l,
        c,
    );
    field(class, CLOSED, 0, c);
    c.extend([If(E), RefNull(NULL_REF), Return, End]);
    initialize(class, tmp, 13, l, c)?;
    ring_size(server, owner, objects, 14, c);
    c.extend([
        StructNewDefault(list),
        LocalTee(out),
        Call(init),
        Call(clock),
        LocalSet(start),
        Block(E),
        LocalGet(1),
        I64Const(0),
        I64LtS,
        If(E),
    ]);
    field(server, NEXT, owner, c);
    c.extend([LocalSet(1), Br(1), End, LocalGet(1)]);
    field(server, NEXT, owner, c);
    c.push(I64GtS);
    reject(
        Builtin::IllegalArgumentException,
        "Start sequence number too big",
        l,
        c,
    );
    c.push(Loop(E));
    field(class, CLOSED, 0, c);
    c.extend([If(E), RefNull(NULL_REF), Return, End, LocalGet(1)]);
    field(server, FIRST, owner, c);
    c.extend([I64LtS, If(E)]);
    field(server, FIRST, owner, c);
    c.extend([LocalSet(1), End, LocalGet(1)]);
    field(server, NEXT, owner, c);
    c.extend([
        I64GeS,
        If(E),
        LocalGet(out),
        Call(virtual_call(CLIENTS, "isEmpty", "()Z", l)?),
        I32Eqz,
        BrIf(2),
        Call(clock),
        LocalGet(start),
        I64Sub,
        LocalGet(3),
        I64GeS,
        BrIf(2),
        I64Const(1),
        Call(static_call(class, Builtin::Thread, "sleep", "(J)V", l)?),
        Br(1),
        End,
    ]);
    for (offset, dst) in [(0, sink), (1, event)] {
        field(server, RING, owner, c);
        c.push(cast(objects));
        slot(1, 14, offset, c);
        c.extend([ArrayGet(objects), LocalSet(dst)]);
    }
    c.extend([I32Const(0), LocalSet(matched)]);
    field(class, SOURCES, 0, c);
    c.extend([
        LocalGet(sink),
        Call(virtual_call(MAP, "get", GET, l)?),
        LocalTee(sink),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(sink),
    ]);
    begin_keys(iter, l, c)?;
    c.push(LocalSet(id));
    c.push(LocalGet(sink));
    c.extend([
        LocalGet(id),
        Call(virtual_call(MAP, "get", GET, l)?),
        LocalTee(filter),
        RefIsNull,
        I32Eqz,
        If(E),
        LocalGet(filter),
        LocalGet(event),
        Call(virtual_call(
            jmx(Jmx::NotificationFilter),
            "isNotificationEnabled",
            "(Ljavax/management/Notification;)Z",
            l,
        )?),
        I32Eqz,
        BrIf(1),
        End,
        // A full batch stops before the next *matching* event. No ID is split across pages.
        LocalGet(2),
        I32Eqz,
        BrIf(4),
        I32Const(1),
        LocalSet(matched),
        StructNewDefault(target),
        LocalTee(tmp),
        LocalGet(event),
        LocalGet(id),
        Call(new_target),
        LocalGet(out),
        LocalGet(tmp),
        Call(virtual_call(CLIENTS, "add", "(Ljava/lang/Object;)Z", l)?),
        Drop,
        Br(0),
        End,
        End,
        End,
        LocalGet(2),
        LocalGet(matched),
        I32Sub,
        LocalSet(2),
        LocalGet(1),
        I64Const(1),
        I64Add,
        LocalSet(1),
        Br(0),
        End,
        End,
        StructNewDefault(result),
        LocalTee(tmp),
    ]);
    field(server, FIRST, owner, c);
    c.extend([
        LocalGet(1),
        LocalGet(out),
        I32Const(0),
        ArrayNewDefault(targets),
        Call(virtual_call(
            CLIENTS,
            "toArray",
            "([Ljava/lang/Object;)[Ljava/lang/Object;",
            l,
        )?),
        Call(new_result),
        LocalGet(tmp),
    ]);
    let mut locals = vec![PAYLOAD; 7];
    locals.extend([
        ValType::I32,
        ValType::I64,
        ValType::I32,
        ValType::I64,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ]);
    Ok(locals)
}
