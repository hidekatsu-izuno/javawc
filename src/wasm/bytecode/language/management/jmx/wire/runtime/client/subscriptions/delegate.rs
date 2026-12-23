//! Follow MBean removals on the same RMI channel as the user's subscriptions.
//! A server that denies delegate access must not prevent ordinary listeners.
use super::*;
const WATCH: u32 = 7;
const TYPE: &str = "JMX.mbean.unregistered";
const NAME: Builtin = crate::wasm::bytecode::language::management::NAME;

pub(super) fn watch<R: Read + Seek>(
    owner: u32,
    client: u32,
    reader: u32,
    tmp: u32,
    scratch: u32,
    add: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let task = l.classes.load_builtin(wire(ClientPoll));
    c.push(Block(E));
    exceptions::open_catch(c);
    if !add {
        field(task, WATCH, reader, c);
        c.extend([RefIsNull, BrIf(2)]);
    }
    c.extend([
        Call(word("JMImplementation:type=MBeanServerDelegate", l)),
        Call(static_call(
            owner,
            NAME,
            "getInstance",
            "(Ljava/lang/String;)Ljavax/management/ObjectName;",
            l,
        )?),
        LocalSet(tmp),
    ]);
    if add {
        let filter = jmx(Jmx::FilterSupport);
        let (ty, init) = collections::constructor(owner, filter, "()V", l)?;
        let (wrapper, wrap) = collections::constructor(
            owner,
            rmi::builtin(rmi::Class::Marshalled),
            "(Ljava/lang/Object;)V",
            l,
        )?;
        c.extend([
            StructNewDefault(ty),
            LocalTee(scratch),
            Call(init),
            LocalGet(scratch),
            Call(word(TYPE, l)),
            Call(virtual_call(
                filter,
                "enableType",
                "(Ljava/lang/String;)V",
                l,
            )?),
        ]);
        c.extend([LocalGet(reader), cast(task)]);
        field(owner, SESSION, client, c);
        c.extend([
            LocalGet(tmp),
            array(l.classes.load("[Ljavax/management/ObjectName;")?, 1),
            StructNewDefault(wrapper),
            LocalTee(tmp),
            LocalGet(scratch),
            Call(wrap),
            LocalGet(tmp),
            array(l.classes.load("[Ljava/rmi/MarshalledObject;")?, 1),
            NULL,
            Call(virtual_call(CHANNEL, "addNotificationListeners", ADD, l)?),
            LocalTee(scratch),
            RefIsNull,
            BrIf(2),
            LocalGet(scratch),
            cast(l.classes.load(IDS)?),
            ArrayLen,
            I32Const(1),
            I32Ne,
            BrIf(2),
            LocalGet(scratch),
            set(task, WATCH),
        ]);
    } else {
        field(owner, SESSION, client, c);
        c.push(LocalGet(tmp));
        field(task, WATCH, reader, c);
        c.extend([
            NULL,
            Call(virtual_call(
                CHANNEL,
                "removeNotificationListeners",
                REMOVE,
                l,
            )?),
        ]);
    }
    c.push(Br(2));
    exceptions::close_catch(c);
    c.push(LocalTee(scratch));
    let exception = l.classes.load_builtin(Builtin::Exception);
    l.type_test(exception, c);
    c.extend([BrIf(0), LocalGet(scratch), Throw(exceptions::TAG), End]);
    Ok(())
}

// Only a notification addressed to our own delegate subscription may
// invalidate registrations. An application broadcaster can use the same type.
pub(super) fn unregister<R: Read + Seek>(
    task: u32,
    target: u32,
    id: u32,
    name: u32,
    iter: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let iterator = Builtin::Collections(Coll::Iterator);
    let equals = virtual_call(Builtin::Object, "equals", "(Ljava/lang/Object;)Z", l)?;
    let server = jmx(Jmx::ServerNotification);
    c.push(Block(E));
    field(task, WATCH, 0, c);
    c.extend([RefIsNull, BrIf(0), LocalGet(id)]);
    field(task, WATCH, 0, c);
    c.extend([
        cast(l.classes.load(IDS)?),
        I32Const(0),
        ArrayGet(l.classes.load(IDS)?),
        Call(equals),
        I32Eqz,
        BrIf(0),
        LocalGet(target),
        Call(virtual_call(
            TARGET,
            "getNotification",
            "()Ljavax/management/Notification;",
            l,
        )?),
        LocalTee(name),
    ]);
    let ty = l.classes.load_builtin(server);
    l.type_test(ty, c);
    c.extend([
        I32Eqz,
        BrIf(0),
        Call(word(TYPE, l)),
        LocalGet(name),
        Call(virtual_call(jmx(Jmx::Notification), "getType", STR, l)?),
        Call(l.string_equals()),
        I32Eqz,
        BrIf(0),
        LocalGet(name),
        Call(virtual_call(
            server,
            "getMBeanName",
            "()Ljavax/management/ObjectName;",
            l,
        )?),
        LocalSet(name),
    ]);
    field(task, ENTRIES, 0, c);
    c.extend([
        Call(virtual_call(MAP, "values", "()Ljava/util/Collection;", l)?),
        Call(virtual_call(
            Builtin::Collections(Coll::Collection),
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        LocalSet(iter),
        Loop(E),
        LocalGet(iter),
        Call(virtual_call(iterator, "hasNext", "()Z", l)?),
        I32Eqz,
        BrIf(1),
        LocalGet(iter),
        Call(virtual_call(iterator, "next", "()Ljava/lang/Object;", l)?),
        cast(l.classes.load(OBJECTS)?),
        I32Const(0),
        ArrayGet(l.classes.load(OBJECTS)?),
        LocalGet(name),
        Call(equals),
        If(E),
        LocalGet(iter),
        Call(virtual_call(iterator, "remove", "()V", l)?),
        End,
        Br(0),
        End,
        End,
    ]);
    Ok(())
}
