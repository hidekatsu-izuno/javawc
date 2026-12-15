//! Keep attribute registrations separate. Attribute changes go to the
//! attribute listeners first, then to the general notification listeners.
mod logging;
use super::super::super::notifications::{ENTRY, LISTENER};
use super::*;
use crate::wasm::archive_runtime::Import;
const GENERAL: u32 = 4;
const ATTRIBUTES: u32 = 5;
const SUPPORT: Builtin = jmx(Jmx::NotificationSupport);
const FILTER: Builtin = jmx(Jmx::ChangeFilter);
const SEND: &str = "(Ljavax/management/Notification;)V";
const CHANGE: &str = "(Ljavax/management/AttributeChangeNotification;)V";
const TEXT: &str = "()Ljava/lang/String;";
const ERROR: &str =
    "Exception occurred trying to send attribute change notification of a ModelMBean";

fn invalid<R: Read + Seek>(msg: &str, detail: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    error(
        Jmx::RuntimeOperationsException,
        Builtin::IllegalArgumentException,
        msg,
        detail,
        l,
        c,
    );
    c.push(W::End);
}
pub(super) fn emit<R: Read + Seek>(
    n: &str,
    d: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let attr = n.contains("AttributeChange");
    if !n.starts_with("send") {
        return listen(n.starts_with("add"), attr, d, class, l, c);
    }
    c.extend([W::LocalGet(1), W::RefIsNull]);
    if attr && d != CHANGE {
        return pair(class, l, c);
    }
    if d == "(Ljava/lang/String;)V" {
        invalid(
            "Exception occurred trying to send a text notification from a ModelMBean",
            "notification message must not be null",
            l,
            c,
        );
        let (ty, init) = collections::constructor(
            class,
            jmx(Jmx::Notification),
            "(Ljava/lang/String;Ljava/lang/Object;JLjava/lang/String;)V",
            l,
        )?;
        c.extend([
            W::StructNewDefault(ty),
            W::LocalTee(2),
            W::Call(word("jmx.modelmbean.generic", l)),
            W::LocalGet(0),
            W::I64Const(1),
            W::LocalGet(1),
            W::Call(init),
            W::LocalGet(0),
            W::LocalGet(2),
            W::Call(virtual_call(THIS, n, SEND, l)?),
        ]);
        return Ok(vec![PAYLOAD]);
    }
    if attr {
        invalid(
            ERROR,
            "attribute change notification object must not be null",
            l,
            c,
        );
    } else {
        invalid(
            "Exception occurred trying to send a notification from a RequiredModelMBean",
            "notification object must not be null",
            l,
            c,
        );
    }
    logging::emit(attr, class, l, c)?;
    for slot in [ATTRIBUTES, GENERAL] {
        if !attr && slot == ATTRIBUTES {
            continue;
        }
        field(class, slot, 0, c);
        c.extend([
            W::LocalTee(2),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::LocalGet(1),
            W::Call(virtual_call(SUPPORT, "sendNotification", SEND, l)?),
            W::End,
        ]);
    }
    Ok(vec![PAYLOAD; logging::LOCALS])
}

fn pair<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    c.extend([W::LocalGet(2), W::RefIsNull, W::I32Or]);
    invalid(ERROR, "Attribute object must not be null", l, c);
    let name = virtual_call(jmx(Jmx::Attribute), "getName", TEXT, l)?;
    let value = virtual_call(jmx(Jmx::Attribute), "getValue", "()Ljava/lang/Object;", l)?;
    c.extend([
        W::LocalGet(1),
        W::Call(name),
        W::LocalGet(2),
        W::Call(name),
        W::Call(l.string_equals()),
        W::I32Eqz,
    ]);
    invalid(ERROR, "Attribute names are not the same", l, c);
    c.extend([W::Call(word("unknown", l)), W::LocalSet(3)]);
    // The old value's actual class takes precedence when both are non-null.
    for arg in [2, 1] {
        c.extend([
            W::LocalGet(arg),
            W::Call(value),
            W::LocalTee(4),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(4),
            W::Call(virtual_call(
                Builtin::Object,
                "getClass",
                "()Ljava/lang/Class;",
                l,
            )?),
            W::Call(virtual_call(Builtin::Class, "getName", TEXT, l)?),
            W::LocalSet(3),
            W::End,
        ]);
    }
    let (ty, init) = collections::constructor(
        class,
        jmx(Jmx::ChangeNotification),
        "(Ljava/lang/Object;JJLjava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/Object;Ljava/lang/Object;)V",
        l,
    )?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(4),
        W::LocalGet(0),
        W::I64Const(1),
        W::I32Const(0),
        W::Call(l.import(Import::SystemTime)),
        W::Call(word("AttributeChangeDetected", l)),
        W::LocalGet(1),
        W::Call(name),
        W::LocalGet(3),
        W::LocalGet(1),
        W::Call(value),
        W::LocalGet(2),
        W::Call(value),
        W::Call(init),
        W::LocalGet(0),
        W::LocalGet(4),
        W::Call(virtual_call(
            THIS,
            "sendAttributeChangeNotification",
            CHANGE,
            l,
        )?),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD])
}
fn listen<R: Read + Seek>(
    add: bool,
    attr: bool,
    d: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let slot = if attr { ATTRIBUTES } else { GENERAL };
    let missing = jmx(Jmx::ListenerNotFound);
    c.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    let msg = if !add {
        "Notification listener is null"
    } else if attr {
        "Listener to be registered must not be null"
    } else {
        "notification listener must not be null"
    };
    exceptions::throw_new_with_message(
        l.exception(if add {
            Builtin::IllegalArgumentException
        } else {
            missing
        }),
        W::Call(word(msg, l)),
        c,
    );
    c.push(W::End);
    field(class, slot, 0, c);
    c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    if add {
        let (ty, init) = collections::constructor(class, SUPPORT, "()V", l)?;
        c.extend([
            W::StructNewDefault(ty),
            W::LocalTee(4),
            W::Call(init),
            W::LocalGet(0),
            cast(class),
            W::LocalGet(4),
            put(class, slot),
        ]);
    } else {
        let msg = if attr {
            "No attribute change notification listeners registered"
        } else {
            "No notification listeners registered"
        };
        exceptions::throw_new_with_message(l.exception(missing), W::Call(word(msg, l)), c);
    }
    c.push(W::End);
    if attr {
        select(add, class, l, c)?;
    }
    field(class, slot, 0, c);
    c.push(W::LocalGet(1));
    let full = add || d == ENTRY;
    if full {
        c.extend([W::LocalGet(if attr { 4 } else { 2 }), W::LocalGet(3)]);
    }
    c.push(W::Call(virtual_call(
        SUPPORT,
        if add {
            "addNotificationListener"
        } else {
            "removeNotificationListener"
        },
        if full { ENTRY } else { LISTENER },
        l,
    )?));
    Ok(if attr {
        let mut locals = vec![PAYLOAD; if add { 3 } else { 4 }];
        locals.extend([ValType::I32, ValType::I32]);
        locals
    } else if add {
        vec![PAYLOAD]
    } else {
        vec![]
    })
}

// A null selection snapshots all attribute names at registration time.
fn select<R: Read + Seek>(
    add: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if add {
        let (ty, init) = collections::constructor(class, FILTER, "()V", l)?;
        c.extend([W::StructNewDefault(ty), W::LocalTee(4), W::Call(init)]);
    }
    field(class, INFO, 0, c);
    let array = reference_array(l)?;
    c.extend([
        W::Call(virtual_call(
            API,
            "getAttributes",
            "()[Ljavax/management/MBeanAttributeInfo;",
            l,
        )?),
        W::LocalSet(5),
        W::Block(BlockType::Empty),
        W::LocalGet(5),
        W::RefIsNull,
        W::BrIf(0),
        W::Loop(BlockType::Empty),
        W::LocalGet(7),
        W::LocalGet(5),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(5),
        cast(array),
        W::LocalGet(7),
        W::ArrayGet(array),
        W::LocalSet(6),
        W::LocalGet(7),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(7),
    ]);
    nonnull(6, l, c);
    c.extend([
        W::LocalGet(6),
        W::Call(virtual_call(jmx(Jmx::Feature), "getName", TEXT, l)?),
        W::LocalTee(6),
        W::LocalGet(2),
        W::Call(l.string_equals()),
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Or,
        W::I32Eqz,
        W::BrIf(0),
    ]);
    if add {
        c.extend([
            W::LocalGet(4),
            W::LocalGet(6),
            W::Call(virtual_call(
                FILTER,
                "enableAttribute",
                "(Ljava/lang/String;)V",
                l,
            )?),
        ]);
    }
    c.extend([
        W::I32Const(1),
        W::LocalSet(8),
        W::LocalGet(2),
        W::RefIsNull,
        W::BrIf(0),
        W::End,
        W::End,
        W::LocalGet(8),
        W::LocalGet(2),
        W::RefIsNull,
        W::I32Or,
        W::I32Eqz,
    ]);
    if add {
        invalid(
            "Exception occurred trying to add an AttributeChangeNotification listener",
            "The attribute name does not exist",
            l,
            c,
        );
    } else {
        invalid(
            "Exception occurred trying to remove attribute change notification listener",
            "Invalid attribute name",
            l,
            c,
        );
    }
    Ok(())
}
