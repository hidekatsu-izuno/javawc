use super::*;

pub(super) fn resolve<R: Read + Seek>(
    h: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let eq = virtual_call(STR, "equals", EQUALS, l)?;
    for ty in Primitive::VALUES.into_iter().chain([Primitive::Void]) {
        c.extend([
            W::LocalGet(1),
            W::Call(word(ty.name(), l)),
            W::Call(eq),
            EMPTY,
            W::Call(l.primitive_mirror(ty).1),
            W::Return,
            W::End,
        ]);
    }
    c.extend([W::LocalGet(1), W::I32Const(0)]);
    c.extend(get(h, LOADER, 0));
    c.extend([
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(call(
            h,
            Builtin::ClassLoader,
            "getSystemClassLoader",
            "()Ljava/lang/ClassLoader;",
            l,
        )?),
        W::Else,
    ]);
    c.extend(get(h, LOADER, 0));
    c.extend([
        W::End,
        W::Call(call(
            h,
            Builtin::Class,
            "forName",
            "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
            l,
        )?),
    ]);
    Ok(())
}

// Bind identities as soon as the receiver exists, before executing nested
// statements. A bean can point back to itself through an idref.
pub(super) fn evaluate<R: Read + Seek>(
    h: u32,
    f: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    c.extend(get(f, DONE, 1));
    c.push(EMPTY);
    c.extend(get(f, RESULT, 1));
    c.extend([W::Return, W::End]);
    c.extend([
        W::LocalGet(1),
        cast(f),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(helper(h, "compute", EVAL, l)?),
        W::LocalTee(2),
        put(f, RESULT),
        W::LocalGet(1),
        cast(f),
        W::I32Const(1),
        put(f, DONE),
    ]);
    c.extend(get(f, ID, 1));
    c.extend([W::LocalTee(3), W::RefIsNull, W::I32Eqz, EMPTY]);
    c.extend(get(h, IDS, 0));
    c.extend([
        W::LocalGet(3),
        W::LocalGet(2),
        W::Call(virtual_call(
            MAP,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::Drop,
        W::End,
        W::LocalGet(2),
    ]);
    Ok(vec![PAYLOAD; 2])
}

const KIND: u32 = 2;
const CONTENT: u32 = 3;
const TARGET: u32 = 4;
const NAME: u32 = 5;
const PARAMS: u32 = 6;
const TMP: u32 = 7;
const N: u32 = 8;
const I: u32 = 9;
fn tag<R: Read + Seek>(name: &str, eq: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(KIND), W::Call(word(name, l)), W::Call(eq)]);
}
fn attr(f: u32, slot: u32, tmp: u32, c: &mut Vec<W<'static>>) {
    c.extend(get(f, slot, 1));
    c.extend([W::LocalTee(tmp), W::RefIsNull, W::I32Eqz, EMPTY]);
}
pub(super) fn compute<R: Read + Seek>(
    h: u32,
    f: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let eq = virtual_call(STR, "equals", EQUALS, l)?;
    let resolve = helper(h, "resolve", RESOLVE, l)?;
    let int = Builtin::Wrapper(Primitive::Int);
    let parse = call(h, int, "parseInt", "(Ljava/lang/String;)I", l)?;
    c.extend(get(f, TAG, 1));
    c.push(W::LocalSet(KIND));
    c.extend(get(f, TEXT, 1));
    c.push(W::LocalSet(CONTENT));
    tag("java", eq, l, c);
    c.push(EMPTY);
    c.extend(get(h, ROOT, 0));
    c.push(W::LocalSet(TARGET));
    attr(f, TYPE, TMP, c);
    c.extend([
        W::LocalGet(0),
        W::LocalGet(TMP),
        W::Call(resolve),
        W::LocalSet(TMP),
    ]);
    // A typed root can designate the decoder or the supplied application owner.
    let is_instance = virtual_call(Builtin::Class, "isInstance", EQUALS, l)?;
    for attempt in 0..2 {
        c.extend([
            W::LocalGet(TARGET),
            W::RefIsNull,
            W::LocalGet(TMP),
            W::LocalGet(TARGET),
            W::Call(is_instance),
            W::I32Or,
            EMPTY,
            W::LocalGet(TARGET),
            W::Return,
            W::End,
        ]);
        if attempt == 0 {
            c.extend([
                W::LocalGet(TARGET),
                W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(DECODER))),
                EMPTY,
                W::LocalGet(TARGET),
                W::Call(virtual_call(DECODER, "getOwner", GET_OBJECT, l)?),
                W::LocalSet(TARGET),
                W::End,
            ]);
        }
    }
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalStateException),
    ));
    c.extend([W::End, W::LocalGet(TARGET), W::Return, W::End]);
    tag("null", eq, l, c);
    c.extend([EMPTY, NULL, W::Return, W::End]);
    tag("string", eq, l, c);
    c.extend([EMPTY, W::LocalGet(CONTENT), W::Return, W::End]);
    tag("class", eq, l, c);
    c.extend([
        EMPTY,
        W::LocalGet(0),
        W::LocalGet(CONTENT),
        W::Call(resolve),
        W::Return,
        W::End,
    ]);
    for p in Primitive::VALUES {
        tag(p.name(), eq, l, c);
        c.push(EMPTY);
        if p == Primitive::Char {
            attr(f, CODE, TMP, c);
            c.extend([
                W::LocalGet(TMP),
                W::Call(call(
                    h,
                    int,
                    "decode",
                    "(Ljava/lang/String;)Ljava/lang/Integer;",
                    l,
                )?),
                W::Call(virtual_call(int, "intValue", "()I", l)?),
                W::I32Const(65535),
                W::I32And,
                W::Call(l.wrapper_factory(p)),
                W::Return,
                W::End,
            ]);
            c.extend([
                W::LocalGet(CONTENT),
                W::Call(virtual_call(STR, "length", "()I", l)?),
                W::I32Const(1),
                W::I32Ne,
                EMPTY,
            ]);
            c.extend(exceptions::throw_new(
                l.exception(Builtin::IllegalArgumentException),
            ));
            c.extend([
                W::End,
                W::LocalGet(CONTENT),
                W::I32Const(0),
                W::Call(virtual_call(STR, "charAt", "(I)C", l)?),
                W::Call(l.wrapper_factory(p)),
            ]);
        } else {
            let method = if matches!(
                p,
                Primitive::Int | Primitive::Long | Primitive::Short | Primitive::Byte
            ) {
                "decode"
            } else {
                "valueOf"
            };
            let desc = format!("(Ljava/lang/String;)L{};", p.wrapper());
            c.extend([
                W::LocalGet(CONTENT),
                W::Call(call(h, Builtin::Wrapper(p), method, &desc, l)?),
            ]);
        }
        c.extend([W::Return, W::End]);
    }
    attr(f, REF, TMP, c);
    c.extend(get(h, IDS, 0));
    c.extend([
        W::LocalGet(TMP),
        W::Call(virtual_call(MAP, "containsKey", EQUALS, l)?),
        W::I32Eqz,
        EMPTY,
    ]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalArgumentException),
    ));
    c.push(W::End);
    c.extend(get(h, IDS, 0));
    c.extend([
        W::LocalGet(TMP),
        W::Call(virtual_call(
            MAP,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::Return,
        W::End,
    ]);
    tag("array", eq, l, c);
    tag("object", eq, l, c);
    c.push(W::I32Or);
    tag("void", eq, l, c);
    c.extend([W::I32Or, W::I32Eqz, EMPTY]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::IllegalArgumentException),
    ));
    c.push(W::End);
    c.extend(get(f, ARGS, 1));
    c.extend([
        W::LocalTee(PARAMS),
        W::Call(virtual_call(LIST, "size", "()I", l)?),
        W::LocalSet(N),
    ]);
    tag("array", eq, l, c);
    c.push(EMPTY);
    c.extend(get(f, TYPE, 1));
    c.extend([
        W::LocalTee(TMP),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(l.class_mirror(OBJECT).1),
        W::Else,
        W::LocalGet(0),
        W::LocalGet(TMP),
        W::Call(resolve),
        W::End,
    ]);
    c.extend(get(f, LENGTH, 1));
    c.extend([
        W::LocalTee(TMP),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(N),
        W::Else,
        W::LocalGet(TMP),
        W::Call(parse),
        W::End,
        W::Call(call(
            h,
            Builtin::ReflectArray,
            "newInstance",
            "(Ljava/lang/Class;I)Ljava/lang/Object;",
            l,
        )?),
        W::LocalSet(TARGET),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
        W::LocalGet(N),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(TARGET),
        W::LocalGet(I),
        W::LocalGet(PARAMS),
        W::LocalGet(I),
        W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
        W::Call(call(
            h,
            Builtin::ReflectArray,
            "set",
            "(Ljava/lang/Object;ILjava/lang/Object;)V",
            l,
        )?),
        W::LocalGet(I),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(I),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(TARGET),
        W::Return,
        W::End,
    ]);
    attr(f, TYPE, TMP, c);
    c.extend([
        W::LocalGet(0),
        W::LocalGet(TMP),
        W::Call(resolve),
        W::LocalSet(TARGET),
    ]);
    attr(f, FIELD, TMP, c);
    c.extend([
        W::LocalGet(TARGET),
        W::LocalGet(TMP),
        W::Call(virtual_call(
            Builtin::Class,
            "getField",
            "(Ljava/lang/String;)Ljava/lang/reflect/Field;",
            l,
        )?),
        NULL,
        W::Call(virtual_call(
            Builtin::Field,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::Return,
        W::End,
        W::Else,
    ]);
    c.extend(get(f, PARENT, 1));
    c.extend([W::LocalTee(TMP), W::RefIsNull, EMPTY]);
    c.extend(get(h, ROOT, 0));
    c.extend([
        W::LocalSet(TARGET),
        W::Else,
        W::LocalGet(0),
        W::LocalGet(TMP),
        W::Call(helper(h, "evaluate", EVAL, l)?),
        W::LocalSet(TARGET),
        W::End,
        W::End,
    ]);
    c.extend(get(f, METHOD, 1));
    c.extend([W::LocalTee(NAME), W::RefIsNull, EMPTY]);
    attr(f, PROPERTY, TMP, c);
    c.extend([W::LocalGet(N), W::I32Eqz, W::If(BlockType::Result(PAYLOAD))]);
    lookup::prefixed_name("get", TMP, l, c)?;
    c.push(W::Else);
    lookup::prefixed_name("set", TMP, l, c)?;
    c.extend([W::End, W::LocalSet(NAME), W::Else]);
    attr(f, INDEX, TMP, c);
    c.extend([
        W::LocalGet(PARAMS),
        W::I32Const(0),
        W::LocalGet(TMP),
        W::Call(parse),
        W::Call(l.wrapper_factory(Primitive::Int)),
        W::Call(virtual_call(LIST, "add", "(ILjava/lang/Object;)V", l)?),
        W::LocalGet(N),
        W::I32Eqz,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word("get", l)),
        W::Else,
        W::Call(word("set", l)),
        W::End,
        W::LocalSet(NAME),
        W::Else,
        W::Call(word("new", l)),
        W::LocalSet(NAME),
        W::End,
        W::End,
        W::End,
    ]);
    let expr = Builtin::Beans(Expression);
    let (ty, init) = collections::constructor(
        h,
        expr,
        "(Ljava/lang/Object;Ljava/lang/String;[Ljava/lang/Object;)V",
        l,
    )?;
    c.extend([
        l.new_object(ty),
        W::LocalTee(TMP),
        W::LocalGet(TARGET),
        W::LocalGet(NAME),
        W::LocalGet(PARAMS),
        W::Call(virtual_call(LIST, "toArray", "()[Ljava/lang/Object;", l)?),
        W::Call(init),
        W::LocalGet(TMP),
        W::Call(virtual_call(expr, "getValue", GET_OBJECT, l)?),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
    ])
}
