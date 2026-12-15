use super::*;
use Method::*;

fn fail<R: Read + Seek>(message: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let cause = if message == "Descriptor is read-only" {
        Builtin::UnsupportedOperationException
    } else {
        Builtin::IllegalArgumentException
    };
    c.extend([NULL, NULL, NULL, W::I32Const(0), NULL]);
    c.extend(exceptions::new_throwable(
        l.exception(cause),
        NULL,
        W::Call(word(message, l)),
        false,
    ));
    c.extend([
        W::StructNew(l.exception(builtin(RuntimeOperationsException))),
        W::Throw(exceptions::TAG),
    ]);
}
pub(super) fn emit<R: Read + Seek>(
    op: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let names = l.classes.load(NAMES)?;
    let values = l.classes.load(VALUES)?;
    if matches!(op, Get | Remove | Set) {
        return single(op, class, names, values, l, c);
    }
    const OUT: u32 = 3;
    const ITEM: u32 = 4;
    const I: u32 = 5;
    match op {
        Values => {
            c.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
            field(class, 1, 0, c);
            c.extend([
                W::Call(l.object_clone()),
                W::Return,
                W::End,
                W::LocalGet(1),
                cast(names),
                W::ArrayLen,
                W::ArrayNewDefault(values),
                W::LocalSet(OUT),
            ]);
        }
        SetAll => {
            c.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::LocalGet(2),
                W::RefIsNull,
                W::I32Or,
                W::If(BlockType::Empty),
            ]);
            fail("Null argument", l, c);
            c.extend([
                W::End,
                W::LocalGet(1),
                cast(names),
                W::ArrayLen,
                W::LocalGet(2),
                cast(values),
                W::ArrayLen,
                W::I32Ne,
                W::If(BlockType::Empty),
            ]);
            fail("Different array sizes", l, c);
            c.push(W::End);
        }
        Fields => {
            field(class, 0, 0, c);
            c.extend([
                W::LocalTee(1),
                cast(names),
                W::ArrayLen,
                W::ArrayNewDefault(names),
                W::LocalSet(OUT),
            ]);
            field(class, 1, 0, c);
            c.push(W::LocalSet(2));
        }
        _ => unreachable!(),
    }
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
        W::LocalGet(1),
        cast(names),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        cast(names),
        W::LocalGet(I),
        W::ArrayGet(names),
        W::LocalSet(ITEM),
    ]);
    match op {
        Values => {
            invalid_name(ITEM, l, c)?;
            c.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(OUT),
                cast(values),
                W::LocalGet(I),
                W::LocalGet(0),
                W::LocalGet(ITEM),
                W::Call(virtual_call(IMMUTABLE_DESCRIPTOR, "getFieldValue", GET, l)?),
                W::ArraySet(values),
                W::End,
            ]);
        }
        SetAll => c.extend([
            W::LocalGet(0),
            W::LocalGet(ITEM),
            W::LocalGet(2),
            cast(values),
            W::LocalGet(I),
            W::ArrayGet(values),
            W::Call(virtual_call(IMMUTABLE_DESCRIPTOR, "setField", SET, l)?),
        ]),
        Fields => {
            c.extend([
                W::LocalGet(OUT),
                cast(names),
                W::LocalGet(I),
                W::LocalGet(ITEM),
                W::Call(word("=", l)),
                W::LocalGet(2),
                cast(values),
                W::LocalGet(I),
                W::ArrayGet(values),
                W::LocalTee(ITEM),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::Call(word("", l)),
                W::Else,
                W::LocalGet(ITEM),
            ]);
            let string = l.classes.load_builtin(Builtin::String);
            l.type_test(string, c);
            c.extend([
                W::If(BlockType::Result(PAYLOAD)),
                W::LocalGet(ITEM),
                W::Else,
                W::Call(word("(", l)),
                W::LocalGet(ITEM),
                W::Call(l.object_to_string()?),
                W::Call(word(")", l)),
                W::Call(l.concatenate_strings(3)),
                W::End,
                W::End,
                W::Call(l.concatenate_strings(3)),
                W::ArraySet(names),
            ]);
        }
        _ => unreachable!(),
    }
    increment(I, c);
    c.extend([W::Br(0), W::End, W::End]);
    if !matches!(op, SetAll) {
        c.push(W::LocalGet(OUT));
    }
    let mut locals = vec![
        PAYLOAD;
        match op {
            Fields => 4,
            Values => 3,
            _ => 2,
        }
    ];
    locals.push(ValType::I32);
    Ok(locals)
}
fn single<R: Read + Seek>(
    op: Method,
    class: u32,
    names: u32,
    values: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ITEM: u32 = 3;
    const I: u32 = 4;
    invalid_name(1, l, c)?;
    c.push(W::If(BlockType::Empty));
    if matches!(op, Remove) {
        c.push(W::Return);
    } else {
        fail("Null or empty field name", l, c);
    }
    c.extend([
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
    ]);
    field(class, 0, 0, c);
    c.extend([
        cast(names),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
    ]);
    field(class, 0, 0, c);
    c.extend([
        cast(names),
        W::LocalGet(I),
        W::ArrayGet(names),
        W::Call(virtual_call(
            Builtin::String,
            "equalsIgnoreCase",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::If(BlockType::Empty),
    ]);
    if matches!(op, Remove) {
        fail("Descriptor is read-only", l, c);
    } else {
        field(class, 1, 0, c);
        c.extend([
            cast(values),
            W::LocalGet(I),
            W::ArrayGet(values),
            W::LocalTee(ITEM),
        ]);
        if matches!(op, Get) {
            c.extend([
                W::RefTestNonNull(ARRAY_HEAP),
                W::If(BlockType::Empty),
                W::LocalGet(ITEM),
                W::Call(l.object_clone()),
                W::Return,
                W::End,
                W::LocalGet(ITEM),
                W::Return,
            ]);
        } else {
            c.extend([
                W::RefIsNull,
                W::If(BlockType::Result(ValType::I32)),
                W::LocalGet(2),
                W::RefIsNull,
                W::Else,
                W::LocalGet(ITEM),
                W::LocalGet(2),
                W::Call(virtual_call(
                    Builtin::Object,
                    "equals",
                    "(Ljava/lang/Object;)Z",
                    l,
                )?),
                W::End,
                W::If(BlockType::Empty),
                W::Return,
                W::End,
                W::Br(2),
            ]);
        }
    }
    c.push(W::End);
    increment(I, c);
    c.extend([W::Br(0), W::End, W::End]);
    match op {
        Get => c.push(NULL),
        Set => fail("Descriptor is read-only", l, c),
        _ => {}
    }
    let mut locals = vec![PAYLOAD; if matches!(op, Set) { 1 } else { 2 }];
    locals.push(ValType::I32);
    Ok(locals)
}
