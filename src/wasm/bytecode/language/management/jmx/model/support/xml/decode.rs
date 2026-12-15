use super::*;

pub(super) fn value<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let length = virtual_call(STR, "length", "()I", l)?;
    let slice = virtual_call(STR, "substring", SUB, l)?;
    surrounded(VALUE, "\"", "\"", l, c)?;
    c.push(W::I32Eqz);
    invalid("Value must be quoted: <", Some((VALUE, ">")), l, c);
    c.extend([
        W::LocalGet(VALUE),
        W::Call(length),
        W::I32Const(1),
        W::I32LeS,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word("", l)),
        W::Else,
        W::LocalGet(VALUE),
        W::I32Const(1),
        W::LocalGet(VALUE),
        W::Call(length),
        W::I32Const(1),
        W::I32Sub,
        W::Call(slice),
    ]);
    entities(false, l, c)?;
    c.extend([W::End, W::LocalSet(VALUE), W::Block(BlockType::Empty)]);
    surrounded(VALUE, "(", ")", l, c)?;
    c.extend([
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(VALUE),
        W::Call(word("(null)", l)),
        W::Call(virtual_call(STR, "equalsIgnoreCase", TEST, l)?),
        W::If(BlockType::Empty),
        NULL,
        W::LocalSet(VALUE),
        W::Br(1),
        W::End,
        W::LocalGet(VALUE),
        W::I32Const(47),
        W::Call(virtual_call(STR, "indexOf", "(I)I", l)?),
        W::LocalTee(POS),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(VALUE),
        W::I32Const(1),
        W::LocalGet(VALUE),
        W::Call(length),
        W::I32Const(1),
        W::I32Sub,
        W::Call(slice),
        W::LocalSet(VALUE),
        W::Br(1),
        W::End,
        W::LocalGet(VALUE),
        W::I32Const(1),
        W::LocalGet(POS),
        W::Call(slice),
        W::LocalSet(TYPE),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(TYPE),
        W::I32Const(0),
        W::Call(l.current_thread()),
        W::Call(virtual_call(
            Builtin::Thread,
            "getContextClassLoader",
            "()Ljava/lang/ClassLoader;",
            l,
        )?),
        W::Call(static_call(
            class,
            Builtin::Class,
            "forName",
            "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
            l,
        )?),
    ]);
    lookup(l, c)?;
    c.push(W::LocalSet(TYPED));
    failure(false, l, c)?;
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(TYPED),
        W::LocalGet(VALUE),
        W::LocalGet(POS),
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(VALUE),
        W::Call(length),
        W::I32Const(1),
        W::I32Sub,
        W::Call(slice),
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/Object;")?,
            array_size: 1,
        },
        W::Call(l.invoke_string_constructor(class)?),
        W::LocalSet(VALUE),
    ]);
    failure(true, l, c)?;
    c.push(W::End);
    Ok(())
}
fn failure<R: Read + Seek>(
    construct: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    caught(Builtin::Exception, l, c);
    let (ty, init) = collections::constructor(
        l.classes.load_builtin(THIS),
        ERROR,
        "(Ljava/lang/Exception;Ljava/lang/String;)V",
        l,
    )?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(TEMP),
        W::LocalGet(CAUSE),
    ]);
    if construct {
        c.extend([
            W::Call(word("Cannot construct instance of ", l)),
            W::LocalGet(TYPE),
            W::Call(word(" with arg: <", l)),
            W::Call(l.concatenate_strings(3)),
        ]);
    } else {
        c.push(W::Call(word("Cannot parse value: <", l)));
    }
    c.extend([
        W::LocalGet(VALUE),
        W::Call(word(">", l)),
        W::Call(l.concatenate_strings(3)),
        W::Call(init),
        W::LocalGet(TEMP),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(())
}
