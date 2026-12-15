//! Standard Model MBean field constraints. Application-specific fields are free-form.
use super::*;

fn matches_any<R: Read + Seek>(
    local: u32,
    choices: &[&str],
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let eq = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        l,
    )?;
    for (idx, name) in choices.iter().enumerate() {
        c.extend([W::Call(word(name, l)), W::LocalGet(local), W::Call(eq)]);
        if idx != 0 {
            c.push(W::I32Or);
        }
    }
    Ok(())
}

fn instance<R: Read + Seek>(ty: Builtin, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::LocalGet(2));
    let id = l.classes.load_builtin(ty);
    l.type_test(id, c);
}

pub(super) fn validate<R: Read + Seek>(
    class: u32,
    throwing: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    // Inside each case, branch to the outer block on success and the inner
    // block on validation failure. A failed check always precedes Map.put.
    c.extend([W::Block(BlockType::Empty), W::Block(BlockType::Empty)]);
    for (keys, required) in [
        (&["name", "descriptorType"][..], true),
        (&["setMethod", "getMethod", "role", "class"][..], false),
    ] {
        matches_any(1, keys, l, c)?;
        c.push(W::If(BlockType::Empty));
        instance(Builtin::String, l, c);
        c.extend([W::I32Eqz, W::BrIf(1)]);
        if required {
            c.extend([
                W::LocalGet(2),
                W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
                W::BrIf(1),
            ]);
        }
        c.extend([W::Br(2), W::End]);
    }
    for (key, allowed) in [
        ("log", &["t", "true", "f", "false"][..]),
        (
            "persistPolicy",
            &[
                "OnUpdate",
                "OnTimer",
                "NoMoreOftenThan",
                "Always",
                "Never",
                "OnUnregister",
            ][..],
        ),
    ] {
        matches_any(1, &[key], l, c)?;
        c.push(W::If(BlockType::Empty));
        if key == "log" {
            instance(Builtin::Wrapper(Primitive::Boolean), l, c);
            c.push(W::BrIf(2));
        }
        instance(Builtin::String, l, c);
        c.extend([W::I32Eqz, W::BrIf(1)]);
        matches_any(2, allowed, l, c)?;
        c.extend([W::BrIf(2), W::Br(1), W::End]);
    }
    for (keys, min, max) in [
        (&["visibility"][..], 1, Some(4)),
        (&["severity"][..], 0, Some(6)),
        (
            &[
                "persistPeriod",
                "currencyTimeLimit",
                "lastUpdatedTimeStamp",
                "lastReturnedTimeStamp",
            ][..],
            -1,
            None,
        ),
    ] {
        matches_any(1, keys, l, c)?;
        c.push(W::If(BlockType::Empty));
        instance(Builtin::String, l, c);
        c.push(W::If(BlockType::Empty));
        c.push(W::Block(BlockType::Empty));
        exceptions::open_catch(c);
        c.extend([
            W::LocalGet(2),
            W::Call(static_call(
                class,
                Builtin::Wrapper(Primitive::Long),
                "parseLong",
                "(Ljava/lang/String;)J",
                l,
            )?),
            W::LocalSet(NUM),
            W::Br(2),
        ]);
        exceptions::close_catch(c);
        c.push(W::LocalTee(TEMP));
        let number_error = l.classes.load_builtin(Builtin::NumberFormatException);
        l.type_test(number_error, c);
        c.extend([
            W::BrIf(3),
            W::LocalGet(TEMP),
            W::Throw(exceptions::TAG),
            W::End,
            W::Else,
        ]);
        instance(
            if max.is_some() {
                Builtin::Wrapper(Primitive::Int)
            } else {
                Builtin::Number
            },
            l,
            c,
        );
        c.extend([
            W::I32Eqz,
            W::BrIf(2),
            W::LocalGet(2),
            W::Call(virtual_call(Builtin::Number, "longValue", "()J", l)?),
            W::LocalSet(NUM),
            W::End,
            W::LocalGet(NUM),
            W::I64Const(min),
            W::I64LtS,
            W::BrIf(1),
        ]);
        if let Some(max) = max {
            c.extend([W::LocalGet(NUM), W::I64Const(max), W::I64GtS, W::BrIf(1)]);
        }
        c.extend([W::Br(2), W::End]);
    }
    c.extend([W::Br(1), W::End]);
    if !throwing {
        c.extend([W::I32Const(0), W::Return, W::End]);
        return Ok(());
    }
    c.extend([
        W::Call(word("Field value invalid: ", l)),
        W::LocalGet(1),
        W::Call(word("=", l)),
        W::LocalGet(2),
        W::Call(static_call(
            class,
            Builtin::String,
            "valueOf",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            l,
        )?),
        W::Call(l.concatenate_strings(4)),
        W::LocalSet(TEMP),
    ]);
    fail(W::LocalGet(TEMP), l, c);
    c.push(W::End);
    Ok(())
}
