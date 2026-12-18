//! Notification logging uses Java streams so the same WASI mounts, encoding
//! and append semantics apply as for application file writes.
use super::*;
use crate::wasm::bytecode::{filesystem::path, instant::static_call};
const NOTIFY: Builtin = jmx(Jmx::Notification);
const CHANGE_EVENT: Builtin = jmx(Jmx::ChangeNotification);
const FILE: Builtin = Builtin::NioPath(path::Class::FileOutput);
const DESCRIPTOR: u32 = 2;
const BEAN: u32 = 3;
const OPTION: u32 = 4;
const TEMP: u32 = 5;
const LINE: u32 = 6;
const STREAM: u32 = 7;
const PRINT: u32 = 8;
const OLD: u32 = 9;
const NEW: u32 = 10;
pub(super) const LOCALS: usize = 9;

fn option<R: Read + Seek>(name: &str, get: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let key = word(name, l);
    c.extend([
        W::LocalGet(DESCRIPTOR),
        W::Call(key),
        W::Call(get),
        W::LocalTee(OPTION),
        W::RefIsNull,
        W::LocalGet(BEAN),
        W::RefIsNull,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(BEAN),
        W::Call(key),
        W::Call(get),
        W::LocalSet(OPTION),
        W::End,
        W::LocalGet(OPTION),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(OPTION),
    ]);
    let string = l.classes.load_builtin(Builtin::String);
    l.checked_cast(string, TEMP, c);
    c.push(W::Drop);
}

pub(super) fn emit<R: Read + Seek>(
    attr: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if attr {
        for (name, slot) in [("getOldValue", OLD), ("getNewValue", NEW)] {
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(CHANGE_EVENT, name, "()Ljava/lang/Object;", l)?),
                W::LocalSet(slot),
            ]);
        }
    }
    let get = virtual_call(
        jmx(Jmx::Descriptor),
        "getFieldValue",
        "(Ljava/lang/String;)Ljava/lang/Object;",
        l,
    )?;
    let kind = virtual_call(NOTIFY, "getType", TEXT, l)?;
    c.push(W::Block(BlockType::Empty));
    field(class, INFO, 0, c);
    c.extend([
        W::LocalGet(1),
        W::Call(kind),
        W::Call(word("notification", l)),
        W::Call(virtual_call(
            API,
            "getDescriptor",
            "(Ljava/lang/String;Ljava/lang/String;)Ljavax/management/Descriptor;",
            l,
        )?),
        W::LocalSet(DESCRIPTOR),
    ]);
    field(class, INFO, 0, c);
    c.extend([
        W::Call(virtual_call(
            API,
            "getMBeanDescriptor",
            "()Ljavax/management/Descriptor;",
            l,
        )?),
        W::LocalSet(BEAN),
        W::LocalGet(DESCRIPTOR),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    option("log", get, l, c);
    let eq = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        l,
    )?;
    for flag in ["t", "true"] {
        c.extend([W::LocalGet(OPTION), W::Call(word(flag, l)), W::Call(eq)]);
    }
    c.extend([W::I32Or, W::I32Eqz, W::BrIf(0)]);
    option("logfile", get, l, c);

    // Descriptor lookup errors propagate. Formatting and I/O exceptions
    // must not prevent the delivery of the notification.
    exceptions::open_catch(c);
    let string = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(Ljava/lang/Object;)Ljava/lang/String;",
        l,
    )?;
    c.extend([
        W::Call(word("LogMsg: ", l)),
        W::LocalGet(1),
        W::Call(virtual_call(NOTIFY, "getTimeStamp", "()J", l)?),
        crate::wasm::bytecode::date::EMPTY_PENDING,
        W::StructNew(l.builtin_instance(Builtin::Date)),
        W::Call(virtual_call(Builtin::Date, "toString", TEXT, l)?),
        W::Call(word(" ", l)),
        W::LocalGet(1),
        W::Call(kind),
        W::Call(string),
        W::Call(word(" ", l)),
        W::LocalGet(1),
        W::Call(virtual_call(NOTIFY, "getMessage", TEXT, l)?),
        W::Call(string),
    ]);
    if attr {
        c.extend([
            W::Call(word(" Name = ", l)),
            W::LocalGet(1),
            W::Call(virtual_call(CHANGE_EVENT, "getAttributeName", TEXT, l)?),
            W::Call(string),
            W::Call(word(" Old value = ", l)),
            W::LocalGet(OLD),
            W::Call(string),
            W::Call(word(" New value = ", l)),
            W::LocalGet(NEW),
            W::Call(string),
            W::Call(l.concatenate_strings(12)),
        ]);
    } else {
        c.extend([
            W::Call(word(" Severity = ", l)),
            W::LocalGet(DESCRIPTOR),
            W::Call(word("severity", l)),
            W::Call(get),
        ]);
        let ty = l.classes.load_builtin(Builtin::String);
        l.checked_cast(ty, TEMP, c);
        c.extend([W::Call(string), W::Call(l.concatenate_strings(8))]);
    }
    c.push(W::LocalSet(LINE));
    append(class, l, c)?;
    c.push(W::Br(2));
    exceptions::close_catch(c);
    c.push(W::LocalTee(TEMP));
    let ex = l.classes.load_builtin(Builtin::Exception);
    l.type_test(ex, c);
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TEMP),
        W::Throw(exceptions::TAG),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn append<R: Read + Seek>(class: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let (file, open) = collections::constructor(class, FILE, "(Ljava/lang/String;Z)V", l)?;
    let (stream, init) =
        collections::constructor(class, Builtin::PrintStream, "(Ljava/io/OutputStream;)V", l)?;
    let close = virtual_call(FILE, "close", "()V", l)?;
    c.extend([
        W::StructNewDefault(file),
        W::LocalTee(STREAM),
        W::LocalGet(OPTION),
        W::I32Const(1),
        W::Call(open),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(c);
    c.extend([
        W::StructNewDefault(stream),
        W::LocalTee(PRINT),
        W::LocalGet(STREAM),
        W::Call(init),
        W::LocalGet(PRINT),
        W::LocalGet(LINE),
        W::Call(virtual_call(
            Builtin::PrintStream,
            "println",
            "(Ljava/lang/String;)V",
            l,
        )?),
        W::LocalGet(PRINT),
        W::Call(virtual_call(Builtin::PrintStream, "close", "()V", l)?),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalSet(TEMP),
        W::LocalGet(STREAM),
        W::Call(close),
        W::LocalGet(TEMP),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(())
}
