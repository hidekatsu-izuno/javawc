//! Server listeners have an identity scoped to the registered MBean.
use super::*;
use crate::wasm::bytecode::documents::cast;

pub(super) const ADD: &str = "(Ljavax/management/ObjectName;Ljavax/management/NotificationListener;Ljavax/management/NotificationFilter;Ljava/lang/Object;)V";
pub(super) const ADD_NAMED: &str = "(Ljavax/management/ObjectName;Ljavax/management/ObjectName;Ljavax/management/NotificationFilter;Ljava/lang/Object;)V";
pub(super) const REMOVE: &str =
    "(Ljavax/management/ObjectName;Ljavax/management/NotificationListener;)V";
pub(super) const REMOVE_NAMED: &str =
    "(Ljavax/management/ObjectName;Ljavax/management/ObjectName;)V";

const LISTENERS: u32 = 2;
const IDENTITIES: Builtin = Builtin::Collections(collections::Class::IdentityHashMap);
const ORIGINAL: u32 = 0;
const SOURCE: u32 = 1;
const REGISTERED_NAME: u32 = 2;
const COUNT: u32 = 3;

pub(super) fn notify<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let notification = builtin(Notification);
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(virtual_call(notification, "getSource", ITEM, linker)?),
    ]);
    field(class, SOURCE, 0, code);
    code.extend([W::RefEq, W::If(BlockType::Empty), W::LocalGet(1)]);
    field(class, REGISTERED_NAME, 0, code);
    code.extend([
        W::Call(virtual_call(
            notification,
            "setSource",
            "(Ljava/lang/Object;)V",
            linker,
        )?),
        W::End,
        W::End,
    ]);
    field(class, ORIGINAL, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(virtual_call(
            builtin(NotificationListener),
            "handleNotification",
            notifications::CALLBACK,
            linker,
        )?),
    ]);
    Ok(())
}

fn named_listener<R: Read + Seek>(
    class: u32,
    record: u32,
    scratch: u32,
    add: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    values::checked_null(2, linker, code);
    normalize(class, 2, linker, code)?;
    lookup(class, 2, linker, code)?;
    code.extend([W::LocalTee(scratch), W::RefIsNull, W::If(BlockType::Empty)]);
    if add {
        throw_named(InstanceNotFound, 2, linker, code)?;
    } else {
        code.extend([
            W::LocalGet(2),
            W::Call(virtual_call(NAME, "toString", STR, linker)?),
            W::LocalSet(2),
        ]);
        code.extend(exceptions::new_throwable(
            linker.exception(builtin(InstanceNotFound)),
            W::RefNull(NULL_REF),
            W::LocalGet(2),
            true,
        ));
        code.push(W::LocalSet(scratch));
        code.extend(exceptions::new_throwable(
            linker.exception(builtin(ListenerNotFound)),
            W::LocalGet(scratch),
            W::LocalGet(2),
            true,
        ));
        code.push(W::Throw(TAG));
    }
    code.push(W::End);
    field(record, RECEIVER, scratch, code);
    code.push(W::LocalTee(2));
    let listener = linker.classes.load_builtin(builtin(NotificationListener));
    linker.type_test(listener, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    values::invalid_operation(linker, code);
    code.push(W::End);
    Ok(())
}

pub(super) fn change<R: Read + Seek>(
    class: u32,
    add: bool,
    named: bool,
    exact: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let entry = if add || exact { 5 } else { 3 };
    let source = entry + 1;
    let map = entry + 2;
    let listener = entry + 3;
    let record = linker.classes.load_builtin(builtin(Record));
    let wrapper = linker.builtin_instance(builtin(ServerListener));
    if named {
        named_listener(class, record, entry, add, linker, code)?;
    }
    require_record(class, entry, linker, code)?;
    let target = builtin(if exact {
        NotificationEmitter
    } else {
        NotificationBroadcaster
    });
    let required = linker.classes.load_builtin(target);
    // The delegate adapter provides attributes. Allocate a broadcaster only
    // when the first listener is registered against its ObjectName.
    code.push(W::LocalGet(1));
    factory::name_value(class, factory::DELEGATE, linker, code)?;
    code.extend([
        W::Call(virtual_call(
            NAME,
            "equals",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(class, DELEGATE_SUPPORT, 0, code);
    code.extend([W::LocalTee(source), W::RefIsNull, W::If(BlockType::Empty)]);
    if add {
        code.extend([W::LocalGet(0), cast(class)]);
        allocate(
            class,
            builtin(NotificationSupport),
            "()V",
            &[],
            source,
            linker,
            code,
        )?;
        code.push(W::StructSet {
            struct_type_index: class,
            field_index: DELEGATE_SUPPORT,
        });
    } else {
        unknown(linker, code);
    }
    code.extend([W::End, W::LocalGet(source), W::Else]);
    field(record, RECEIVER, entry, code);
    code.extend([W::End, W::LocalTee(source)]);
    linker.type_test(required, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    values::invalid_operation(linker, code);
    code.push(W::End);
    if add {
        values::checked_null(2, linker, code);
    }
    field(record, LISTENERS, entry, code);
    code.extend([W::LocalTee(map), W::RefIsNull, W::If(BlockType::Empty)]);
    if add {
        code.extend([W::LocalGet(entry), cast(record)]);
        allocate(class, IDENTITIES, "()V", &[], map, linker, code)?;
        code.push(W::StructSet {
            struct_type_index: record,
            field_index: LISTENERS,
        });
    } else {
        unknown(linker, code);
    }
    code.extend([
        W::End,
        W::LocalGet(map),
        W::LocalGet(2),
        W::Call(virtual_call(IDENTITIES, "get", LOOKUP, linker)?),
        W::LocalTee(listener),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    if add {
        code.extend([
            W::LocalGet(2),
            W::LocalGet(source),
            W::LocalGet(1),
            W::I32Const(0),
            W::StructNew(wrapper),
            W::LocalSet(listener),
        ]);
    } else {
        unknown(linker, code);
    }
    code.extend([W::End, W::LocalGet(source), W::LocalGet(listener)]);
    let descriptor = if add || exact {
        code.extend([W::LocalGet(3), W::LocalGet(4)]);
        notifications::ENTRY
    } else {
        notifications::LISTENER
    };
    let method = if add {
        "addNotificationListener"
    } else {
        "removeNotificationListener"
    };
    code.push(W::Call(virtual_call(target, method, descriptor, linker)?));
    // Update only after the broadcaster accepted the operation. A failed
    // exact removal leaves the other registrations for this listener intact.
    if add || exact {
        code.extend([W::LocalGet(listener), cast(wrapper)]);
        field(wrapper, COUNT, listener, code);
        code.extend([
            W::I32Const(if add { 1 } else { -1 }),
            W::I32Add,
            W::StructSet {
                struct_type_index: wrapper,
                field_index: COUNT,
            },
        ]);
    }
    if exact {
        field(wrapper, COUNT, listener, code);
        code.extend([W::If(BlockType::Empty), W::Return, W::End]);
    }
    code.extend([W::LocalGet(map), W::LocalGet(2)]);
    if add {
        code.extend([
            W::LocalGet(listener),
            W::Call(virtual_call(IDENTITIES, "put", PUT, linker)?),
        ]);
    } else {
        code.push(W::Call(virtual_call(IDENTITIES, "remove", LOOKUP, linker)?));
    }
    code.push(W::Drop);
    if !add {
        // Stop constructing lifecycle events once the final delegate
        // listener has gone, including exact filter/handback removals.
        field(class, DELEGATE_SUPPORT, 0, code);
        code.extend([
            W::LocalGet(source),
            W::RefEq,
            // An explicitly supplied delegate may still have direct listeners.
            W::LocalGet(source),
            W::RefTestNonNull(wasm_encoder::HeapType::Concrete(
                linker.classes.load_builtin(builtin(ServerDelegate)),
            )),
            W::I32Eqz,
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(map),
            W::Call(virtual_call(IDENTITIES, "isEmpty", "()Z", linker)?),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            cast(class),
            W::RefNull(NULL_REF),
            W::StructSet {
                struct_type_index: class,
                field_index: DELEGATE_SUPPORT,
            },
            W::LocalGet(entry),
            cast(record),
            W::RefNull(NULL_REF),
            W::StructSet {
                struct_type_index: record,
                field_index: LISTENERS,
            },
            W::End,
            W::End,
        ]);
    }
    Ok(vec![PAYLOAD; 4])
}

fn unknown<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    exceptions::throw_new_with_message(
        linker.exception(builtin(ListenerNotFound)),
        W::Call(word("Unknown listener", linker)),
        code,
    );
}

pub(super) fn registration<R: Read + Seek>(
    class: u32,
    add: bool,
    name: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([W::LocalGet(0), cast(class)]);
    field(class, DELEGATE_SEQUENCE, 0, c);
    c.extend([
        W::I64Const(1),
        W::I64Add,
        W::StructSet {
            struct_type_index: class,
            field_index: DELEGATE_SEQUENCE,
        },
    ]);
    field(class, DELEGATE_SUPPORT, 0, c);
    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    field(class, DELEGATE_SUPPORT, 0, c);
    c.push(W::RefTestNonNull(wasm_encoder::HeapType::Concrete(
        l.classes.load_builtin(builtin(ServerDelegate)),
    )));
    c.push(W::If(BlockType::Empty));
    field(class, DELEGATE_SUPPORT, 0, c);
    emit_event(class, add, name, temp, true, l, c)?;
    c.push(W::Else);
    field(class, DELEGATE_SUPPORT, 0, c);
    emit_event(class, add, name, temp, false, l, c)?;
    c.extend([W::End, W::End]);
    Ok(())
}

pub(super) fn delegate_event<R: Read + Seek>(
    class: u32,
    delegate: u32,
    add: bool,
    name: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.push(W::LocalGet(delegate));
    emit_event(class, add, name, temp, true, l, c)
}

// The event receiver is already on the operand stack. A delegate assigns
// sequence numbers itself so direct and server-generated events interleave.
fn emit_event<R: Read + Seek>(
    class: u32,
    add: bool,
    name: u32,
    temp: u32,
    delegate: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, init) = collections::constructor(
        class,
        builtin(ServerNotification),
        notifications::SERVER_INIT,
        l,
    )?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(temp),
        W::Call(word(
            if add {
                "JMX.mbean.registered"
            } else {
                "JMX.mbean.unregistered"
            },
            l,
        )),
    ]);
    factory::name_value(class, factory::DELEGATE, l, c)?;
    if delegate {
        c.push(W::I64Const(0));
    } else {
        field(class, DELEGATE_SEQUENCE, 0, c);
    }
    c.extend([
        W::LocalGet(name),
        W::Call(init),
        W::LocalGet(temp),
        W::Call(virtual_call(
            builtin(if delegate {
                ServerDelegate
            } else {
                NotificationSupport
            }),
            "sendNotification",
            "(Ljavax/management/Notification;)V",
            l,
        )?),
    ]);
    Ok(())
}
