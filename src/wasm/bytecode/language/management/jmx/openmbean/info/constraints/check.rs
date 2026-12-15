//! Preserve the order of Open MBean diagnostics. Omit checks for constraints
//! that cannot be supplied through the selected constructor.
use super::*;

fn fail_message<R: Read + Seek>(n: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([W::Call(l.concatenate_strings(n)), W::LocalSet(TEMP)]);
    exceptions::throw_new_with_message(l.exception(ERROR), W::LocalGet(TEMP), c);
    c.push(W::End);
}
fn restricted<R: Read + Seek>(msg: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::LocalGet(3),
        W::Call(virtual_call(TYPE, "isArray", "()Z", l)?),
        W::LocalGet(3),
    ]);
    let tabular = l.classes.load_builtin(builtin(TabularType));
    l.type_test(tabular, c);
    c.push(W::I32Or);
    data::fail(ERROR, msg, l, c);
    Ok(())
}
fn type_check<R: Read + Seek>(slot: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let (left, middle, right) = match slot {
        DEFAULT => (
            "Argument defaultValue's class [\"",
            "\"] does not match the one defined in openType[\"",
            "\"]",
        ),
        MIN => ("Type of minValue [", "] does not match OpenType [", "]"),
        _ => ("Type of maxValue [", "] does not match OpenType [", "]"),
    };
    c.extend([
        W::LocalGet(3),
        W::LocalGet(slot),
        W::Call(virtual_call(TYPE, "isValue", TEST, l)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(word(left, l)),
        W::LocalGet(slot),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::Call(virtual_call(Builtin::Class, "getName", TEXT, l)?),
        W::Call(word(middle, l)),
        W::LocalGet(3),
        W::Call(virtual_call(TYPE, "getClassName", TEXT, l)?),
        W::Call(word(right, l)),
    ]);
    fail_message(5, l, c);
    Ok(())
}
fn bounds<R: Read + Seek>(
    a: u32,
    b: u32,
    msg: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    present(a, c);
    present(b, c);
    c.extend([
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(a),
        W::LocalGet(b),
        W::Call(compare(l)?),
        W::I32Const(0),
        if a == MAX { W::I32LtS } else { W::I32GtS },
    ]);
    data::fail(ERROR, msg, l, c);
    c.push(W::End);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    form: Form,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([W::LocalGet(3), W::RefIsNull]);
    data::fail(INVALID, "OpenType cannot be null", l, c);
    for (local, name) in [(1, "Name"), (2, "Description")] {
        c.extend([
            W::LocalGet(local),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(1),
            W::Else,
            W::LocalGet(local),
            W::Call(virtual_call(Builtin::String, "trim", TEXT, l)?),
            W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
            W::End,
        ]);
        data::fail(INVALID, &format!("{name} cannot be null or empty"), l, c);
    }
    if form == Form::Plain {
        return Ok(());
    }
    let legal = matches!(form, Form::Legal | Form::Descriptor);
    let range = matches!(form, Form::Range | Form::Descriptor);
    present(DEFAULT, c);
    c.push(W::If(BlockType::Empty));
    restricted(
        "Default value not supported for ArrayType and TabularType",
        l,
        c,
    )?;
    type_check(DEFAULT, l, c)?;
    c.push(W::End);
    if legal && range {
        present(LEGAL, c);
        present(MIN, c);
        present(MAX, c);
        c.extend([W::I32Or, W::I32And]);
        data::fail(
            ERROR,
            "cannot have both legalValue and minValue or maxValue",
            l,
            c,
        );
    }
    if range {
        for slot in [MIN, MAX] {
            present(slot, c);
            c.push(W::If(BlockType::Empty));
            type_check(slot, l, c)?;
            c.push(W::End);
        }
    }
    if legal {
        present(DEFAULT, c);
        present(LEGAL, c);
        c.extend([
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(LEGAL),
            W::LocalGet(DEFAULT),
            W::Call(virtual_call(SET, "contains", TEST, l)?),
            W::I32Eqz,
        ]);
        data::fail(ERROR, "defaultValue is not contained in legalValues", l, c);
        c.push(W::End);
    }
    if range {
        bounds(
            MIN,
            DEFAULT,
            "minValue cannot be greater than defaultValue",
            l,
            c,
        )?;
        bounds(
            MAX,
            DEFAULT,
            "maxValue cannot be less than defaultValue",
            l,
            c,
        )?;
    }
    if legal {
        present(LEGAL, c);
        c.push(W::If(BlockType::Empty));
        restricted(
            "Legal values not supported for TabularType and arrays",
            l,
            c,
        )?;
        c.extend([
            W::LocalGet(LEGAL),
            W::Call(virtual_call(SET, "iterator", "()Ljava/util/Iterator;", l)?),
            W::LocalSet(CURSOR),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(CURSOR),
            W::Call(virtual_call(ITER, "hasNext", "()Z", l)?),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(3),
            W::LocalGet(CURSOR),
            W::Call(virtual_call(ITER, "next", OBJECT, l)?),
            W::LocalTee(ITEM),
            W::Call(virtual_call(TYPE, "isValue", TEST, l)?),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::Call(word("Element of legalValues [", l)),
            W::LocalGet(ITEM),
            W::Call(show(class, l)?),
            W::Call(word(
                "] is not a valid value for the specified openType [",
                l,
            )),
            W::LocalGet(3),
            W::Call(virtual_call(TYPE, "toString", TEXT, l)?),
            W::Call(word("]", l)),
        ]);
        fail_message(5, l, c);
        c.extend([W::Br(0), W::End, W::End, W::End]);
    }
    if range {
        bounds(MIN, MAX, "minValue cannot be greater than maxValue", l, c)?;
    }
    Ok(())
}
