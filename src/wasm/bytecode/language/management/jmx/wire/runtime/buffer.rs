//! Per-connection replay buffer. Store each source event once, then fan it
//! out to matching listener IDs when the client requests a sequence range.
use super::*;
const CLOSED: u32 = 3;
const SOURCES: u32 = 4;
const RING: u32 = 5;
const FIRST: u32 = 6;
const NEXT: u32 = 7;
const SERIAL: u32 = 8;
const CAPACITY: i64 = 1000;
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

fn initialize<R: Read + Seek>(
    class: u32,
    tmp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = collections::constructor(class, ORDERED, "()V", l)?;
    field(class, SOURCES, 0, c);
    c.extend([
        RefIsNull,
        If(E),
        StructNewDefault(ty),
        LocalTee(tmp),
        Call(init),
    ]);
    put(class, SOURCES, tmp, c);
    c.extend([
        LocalGet(0),
        cast(class),
        I32Const(2 * CAPACITY as i32),
        ArrayNewDefault(l.classes.load(OBJECTS)?),
        set(class, RING),
        LocalGet(0),
        cast(class),
        Call(static_call(
            class,
            Builtin::System,
            "currentTimeMillis",
            "()J",
            l,
        )?),
        set(class, FIRST),
        LocalGet(0),
        cast(class),
    ]);
    field(class, FIRST, 0, c);
    c.extend([set(class, NEXT), End]);
    Ok(())
}

fn begin_keys<R: Read + Seek>(iter: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        Call(virtual_call(MAP, "keySet", "()Ljava/util/Set;", l)?),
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

fn detach<R: Read + Seek>(
    class: u32,
    name: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    // The source may already have been unregistered.
    c.push(Block(E));
    exceptions::open_catch(c);
    field(class, 2, 0, c);
    c.push(LocalGet(name));
    field(class, SOURCES, 0, c);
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
    field(class, SOURCES, 0, c);
    c.extend([RefIsNull, I32Eqz, If(E)]);
    field(class, SOURCES, 0, c);
    begin_keys(1, l, c)?;
    c.push(LocalSet(2));
    detach(class, 2, l, c)?;
    c.extend([Br(0), End, End]);
    for f in [SOURCES, RING] {
        c.extend([LocalGet(0), cast(class), RefNull(NULL_REF), set(class, f)]);
    }
    c.push(End);
    Ok(())
}

fn slot(seq: u32, offset: i32, c: &mut Vec<W<'static>>) {
    c.extend([
        LocalGet(seq),
        I64Const(CAPACITY),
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
    let conn = l.classes.load_builtin(CONNECTION);
    let array = l.classes.load(OBJECTS)?;
    field(class, 0, 0, c);
    c.push(LocalSet(3));
    field(conn, CLOSED, 3, c);
    c.extend([If(E), Return, End]);
    field(conn, NEXT, 3, c);
    c.push(LocalSet(4));
    for (offset, local) in [(0, 0), (1, 1)] {
        field(conn, RING, 3, c);
        c.push(cast(array));
        slot(4, offset, c);
        c.extend([LocalGet(local), ArraySet(array)]);
    }
    c.extend([
        LocalGet(3),
        cast(conn),
        LocalGet(4),
        I64Const(1),
        I64Add,
        set(conn, NEXT),
        LocalGet(4),
    ]);
    field(conn, FIRST, 3, c);
    c.extend([
        I64Sub,
        I64Const(CAPACITY),
        I64GeU,
        If(E),
        LocalGet(3),
        cast(conn),
        LocalGet(4),
        I64Const(CAPACITY - 1),
        I64Sub,
        set(conn, FIRST),
        End,
    ]);
    Ok(vec![PAYLOAD, ValType::I64])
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
    let ty = l.classes.load_builtin(SINK);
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
    field(ty, 1, sink, c);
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
    field(ty, 1, sink, c);
    c.extend([
        LocalGet(id),
        Call(virtual_call(MAP, "remove", GET, l)?),
        Drop,
    ]);
    field(ty, 1, sink, c);
    c.extend([Call(virtual_call(MAP, "isEmpty", "()Z", l)?), If(E)]);
    detach(class, name, l, c)?;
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
    initialize(class, tmp, l, c)?;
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
    field(class, SOURCES, 0, c);
    c.extend([
        LocalGet(name),
        Call(virtual_call(MAP, "get", GET, l)?),
        LocalTee(sink),
        RefIsNull,
        If(E),
    ]);
    let (ty, init) = collections::constructor(class, ORDERED, "()V", l)?;
    let listener = l.builtin_instance(SINK);
    c.extend([
        StructNewDefault(ty),
        LocalTee(tmp),
        Call(init),
        LocalGet(0),
        LocalGet(tmp),
        StructNew(listener),
        LocalSet(sink),
    ]);
    field(class, 2, 0, c);
    c.extend([
        LocalGet(name),
        LocalGet(sink),
        RefNull(NULL_REF),
        RefNull(NULL_REF),
        Call(virtual_call(MBEANS, "addNotificationListener", ADD, l)?),
    ]);
    field(class, SOURCES, 0, c);
    c.extend([
        LocalGet(name),
        LocalGet(sink),
        Call(virtual_call(MAP, "put", PUT, l)?),
        Drop,
        End,
    ]);
    field(class, SERIAL, 0, c);
    c.extend([
        Call(static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "valueOf",
            "(I)Ljava/lang/Integer;",
            l,
        )?),
        LocalSet(id),
        LocalGet(0),
        cast(class),
    ]);
    field(class, SERIAL, 0, c);
    c.extend([I32Const(1), I32Add, set(class, SERIAL)]);
    field(listener, 1, sink, c);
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
    locals.push(ValType::I32);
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
    initialize(class, 4, l, c)?;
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
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}

pub(super) fn fetch<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (out, sink, event, iter, id, filter, tmp, matched, start) = (4, 5, 6, 7, 8, 9, 10, 11, 12);
    let objects = l.classes.load(OBJECTS)?;
    let targets = l.classes.load(TARGETS)?;
    let listener = l.classes.load_builtin(SINK);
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
    initialize(class, tmp, l, c)?;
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
    field(class, NEXT, 0, c);
    c.extend([LocalSet(1), Br(1), End, LocalGet(1)]);
    field(class, NEXT, 0, c);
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
    field(class, FIRST, 0, c);
    c.extend([I64LtS, If(E)]);
    field(class, FIRST, 0, c);
    c.extend([LocalSet(1), End, LocalGet(1)]);
    field(class, NEXT, 0, c);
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
        field(class, RING, 0, c);
        c.push(cast(objects));
        slot(1, offset, c);
        c.extend([ArrayGet(objects), LocalSet(dst)]);
    }
    c.extend([I32Const(0), LocalSet(matched)]);
    field(listener, 1, sink, c);
    begin_keys(iter, l, c)?;
    c.push(LocalSet(id));
    field(listener, 1, sink, c);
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
        BrIf(3),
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
    field(class, FIRST, 0, c);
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
    locals.extend([ValType::I32, ValType::I64]);
    Ok(locals)
}
