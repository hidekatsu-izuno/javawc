//! Alarm state is updated even when the corresponding notification is disabled.
use super::*;
use crate::wasm::bytecode::sam::COMPARABLE;
const RUNTIME: i32 = 8;
const MISSING: i32 = 1;
pub(super) const ATTRIBUTE_ERROR: i32 = 2;
pub(super) const TYPE_ERROR: i32 = 4;
pub(super) const THRESHOLD_ERROR: i32 = 16;
pub(super) const UNREGISTERED: &str = "The monitor must be registered in the MBean server or an MBeanServerConnection must be explicitly supplied.";
pub(super) fn error<R: Read + Seek>(
    mask: i32,
    msg: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let suffix = match mask {
        MISSING => "mbean",
        ATTRIBUTE_ERROR => "attribute",
        TYPE_ERROR => "type",
        THRESHOLD_ERROR => "threshold",
        _ => "runtime",
    };
    c.extend([
        W::I32Const(mask),
        W::LocalSet(ERROR),
        W::Call(word(&format!("jmx.monitor.error.{suffix}"), l)),
        W::LocalSet(EVENT),
        W::Call(word(msg, l)),
        W::LocalSet(MESSAGE),
    ]);
}
pub(super) fn caught<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([W::LocalSet(TEMP), W::Block(BlockType::Empty)]);
    for (kind, mask, msg) in [
        (
            super::super::super::builtin(Jmx::InstanceNotFound),
            MISSING,
            "The observed object must be accessible in the MBeanServerConnection.",
        ),
        (
            super::super::super::builtin(Jmx::AttributeNotFound),
            ATTRIBUTE_ERROR,
            "The observed attribute must be accessible in the observed object.",
        ),
        (Builtin::NullPointerException, RUNTIME, UNREGISTERED),
    ] {
        let ty = l.classes.load_builtin(kind);
        c.push(W::LocalGet(TEMP));
        l.type_test(ty, c);
        c.push(W::If(BlockType::Empty));
        error(mask, msg, l, c);
        c.extend([W::Br(1), W::End]);
    }
    let ex = l.classes.load_builtin(Builtin::Exception);
    c.push(W::LocalGet(TEMP));
    l.type_test(ex, c);
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TEMP),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    error(RUNTIME, "", l, c);
    c.extend([
        W::LocalGet(TEMP),
        W::Call(virtual_call(Builtin::Throwable, "getMessage", STR, l)?),
        W::LocalTee(TEMP),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TEMP),
        W::LocalSet(MESSAGE),
        W::End,
        W::End,
    ]);
    Ok(())
}

pub(super) fn validate<R: Read + Seek>(
    row: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(ERROR),
        W::BrIf(0),
        W::LocalGet(VALUE),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    error(TYPE_ERROR, "The observed attribute value is null.", l, c);
    c.extend([W::Br(1), W::End]);
    let get = virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", l)?;
    for kind in [CounterMonitor, GaugeMonitor, StringMonitor] {
        let ty = l.classes.load_builtin(builtin(kind));
        c.push(W::LocalGet(OWNER));
        l.type_test(ty, c);
        c.push(W::If(BlockType::Empty));
        if kind == StringMonitor {
            let string = l.classes.load_builtin(Builtin::String);
            c.push(W::LocalGet(VALUE));
            l.type_test(string, c);
        } else {
            c.push(W::I32Const(0));
            for p in [
                Primitive::Int,
                Primitive::Long,
                Primitive::Byte,
                Primitive::Short,
                Primitive::Float,
                Primitive::Double,
            ] {
                if kind == CounterMonitor && matches!(p, Primitive::Float | Primitive::Double) {
                    continue;
                }
                let wrapper = l.classes.load_builtin(Builtin::Wrapper(p));
                c.push(W::LocalGet(VALUE));
                l.type_test(wrapper, c);
                c.push(W::I32Or);
            }
        }
        c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        let comparable = l.classes.load_builtin(Builtin::Sam(COMPARABLE));
        c.push(W::LocalGet(VALUE));
        l.type_test(comparable, c);
        c.push(W::If(BlockType::Empty));
        error(
            TYPE_ERROR,
            "The observed attribute type is not valid.",
            l,
            c,
        );
        c.push(W::Else);
        error(
            TYPE_ERROR,
            "The observed attribute value does not implement the Comparable interface.",
            l,
            c,
        );
        c.extend([W::End, W::Br(2), W::End]);
        if kind != StringMonitor {
            c.extend([W::LocalGet(VALUE), W::Call(get), W::LocalSet(TEMP)]);
            if kind == CounterMonitor {
                field(row, LIMIT, ROW, c);
                c.extend([W::Call(get), W::LocalGet(TEMP), W::RefEq]);
            } else {
                c.push(W::I32Const(1));
            }
            let start = if kind == CounterMonitor {
                SECOND
            } else {
                FIRST
            };
            for slot in start..start + 2 {
                field(ty, slot, OWNER, c);
                c.extend([
                    W::LocalTee(AUX),
                    W::Call(get),
                    W::LocalGet(TEMP),
                    W::RefEq,
                    W::LocalGet(AUX),
                    W::I32Const(0),
                    W::Call(l.wrapper_factory(Primitive::Int)),
                    W::RefEq,
                    W::I32Or,
                    W::I32And,
                ]);
            }
            c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
            error(THRESHOLD_ERROR, "The threshold type is not valid.", l, c);
            c.push(W::End);
        }
        c.extend([W::Br(1), W::End]);
    }
    c.push(W::End);
    Ok(())
}

// A successful read clears all error bits. Until then suppress each error
// independently so an inaccessible bean does not hide a later type mismatch.
pub(super) fn failure(row: u32, c: &mut Vec<W<'static>>) {
    field(row, ERRORS, ROW, c);
    c.extend([
        W::LocalGet(ERROR),
        W::I32And,
        W::BrIf(1),
        W::LocalGet(ROW),
        cast(row),
    ]);
    field(row, ERRORS, ROW, c);
    c.extend([W::LocalGet(ERROR), W::I32Or, store(row, ERRORS)]);
    set_row(row, PRIOR, NULL, c);
    set_row(row, STATUS, W::I32Const(0), c);
    set_row(row, EXCEEDED, NULL, c);
    c.extend([NULL, W::LocalSet(VALUE)]);
}

pub(super) fn transition<R: Read + Seek>(
    kind: Class,
    ty: u32,
    row: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = kind == StringMonitor;
    if !string {
        for p in [Primitive::Float, Primitive::Double] {
            let wrapper = l.classes.load_builtin(Builtin::Wrapper(p));
            c.push(W::LocalGet(VALUE));
            l.type_test(wrapper, c);
        }
        c.extend([W::I32Or, W::LocalSet(ERROR)]);
    }
    c.push(W::Block(BlockType::Empty));
    for high in [true, false] {
        let status = if high { 1 } else { 2 };
        let threshold = if string || high { FIRST } else { SECOND };
        field(row, STATUS, ROW, c);
        c.extend([W::I32Const(status), W::I32Ne]);
        if string {
            c.push(W::LocalGet(VALUE));
            field(ty, FIRST, OWNER, c);
            c.push(W::Call(l.string_equals()));
            if !high {
                c.push(W::I32Eqz);
            }
        } else {
            c.extend([W::LocalGet(ERROR), W::If(BlockType::Result(INT))]);
            for float in [true, false] {
                let conv = if float {
                    virtual_call(Builtin::Number, "doubleValue", "()D", l)?
                } else {
                    virtual_call(Builtin::Number, "longValue", "()J", l)?
                };
                c.extend([W::LocalGet(VALUE), W::Call(conv)]);
                field(ty, threshold, OWNER, c);
                c.extend([
                    W::Call(conv),
                    match (float, high) {
                        (true, true) => W::F64Ge,
                        (true, false) => W::F64Le,
                        (false, true) => W::I64GeS,
                        (false, false) => W::I64LeS,
                    },
                    if float { W::Else } else { W::End },
                ]);
            }
        }
        c.extend([W::I32And, W::If(BlockType::Empty)]);
        set_row(row, STATUS, W::I32Const(status), c);
        let (slot, suffix) = match (string, high) {
            (true, true) => (SECOND, "string.matches"),
            (true, false) => (THIRD, "string.differs"),
            (false, true) => (THIRD, "gauge.high"),
            (false, false) => (FOURTH, "gauge.low"),
        };
        field(ty, slot, OWNER, c);
        c.push(W::If(BlockType::Empty));
        field(ty, threshold, OWNER, c);
        c.extend([
            W::LocalSet(TRIGGER),
            W::Call(word(&format!("jmx.monitor.{suffix}"), l)),
            W::LocalSet(EVENT),
            W::End,
            W::Br(1),
            W::End,
        ]);
    }
    c.push(W::End);
    Ok(())
}

pub(super) fn send<R: Read + Seek>(
    base: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(EVENT),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(OWNER),
        W::LocalGet(OWNER),
        W::LocalGet(EVENT),
    ]);
    field(base, SEQUENCE, OWNER, c);
    now(l, c);
    // EventObject.source, Notification fields (including its serialized source),
    // followed by the four MonitorNotification fields.
    c.extend([
        NULL,
        W::LocalGet(MESSAGE),
        W::LocalGet(OWNER),
        W::LocalGet(NAME),
        W::LocalGet(ATTR),
        W::LocalGet(VALUE),
        W::LocalGet(TRIGGER),
        W::StructNew(l.builtin_instance(builtin(MonitorNotification))),
        W::LocalGet(OWNER),
        cast(base),
    ]);
    field(base, SEQUENCE, OWNER, c);
    c.extend([
        W::I64Const(1),
        W::I64Add,
        store(base, SEQUENCE),
        W::Call(virtual_call(
            SUPPORT,
            "sendNotification",
            "(Ljavax/management/Notification;)V",
            l,
        )?),
    ]);
    Ok(())
}
