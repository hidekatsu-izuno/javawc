//! DescriptorSupport uses a token grammar with nine entities and optional
//! (class/value) data. It does not parse general XML or resolve external entities.
use super::*;
mod decode;
const STR: Builtin = Builtin::String;
const TEXT: &str = "()Ljava/lang/String;";
const TEST: &str = "(Ljava/lang/String;)Z";
const SUB: &str = "(II)Ljava/lang/String;";
const INIT: &str = "(Ljava/lang/String;)V";
const TOKENS: Builtin = Builtin::Collections(Coll::StringTokenizer);
const ERROR: Builtin = builtin(XMLParseException);
const CAUSE: u32 = 9;
const TYPE: u32 = 10;
const TOKEN: u32 = 11;
const STREAM: u32 = 12;
const IN_DESC: u32 = 13;
const IN_FIELD: u32 = 14;
const KEYWORD: u32 = 15;
const TYPED: u32 = 16;

fn entities<R: Read + Seek>(
    escape: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    // Escape ampersands first and decode them last to avoid double substitution.
    let mut pairs = [
        ("&", "&amp;"),
        (" ", "&#32;"),
        ("\"", "&quot;"),
        ("<", "&lt;"),
        (">", "&gt;"),
        ("\r", "&#13;"),
        ("\t", "&#9;"),
        ("\n", "&#10;"),
        ("\x0c", "&#12;"),
    ];
    if !escape {
        pairs.reverse();
    }
    let replace = virtual_call(
        STR,
        "replace",
        "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Ljava/lang/String;",
        l,
    )?;
    for (plain, escaped) in pairs {
        let (from, to) = if escape {
            (plain, escaped)
        } else {
            (escaped, plain)
        };
        c.extend([
            W::Call(word(from, l)),
            W::Call(word(to, l)),
            W::Call(replace),
        ]);
    }
    Ok(())
}
fn surrounded<R: Read + Seek>(
    slot: u32,
    open: &str,
    close: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    for (s, n) in [(open, "startsWith"), (close, "endsWith")] {
        c.extend([
            W::LocalGet(slot),
            W::Call(word(s, l)),
            W::Call(virtual_call(STR, n, TEST, l)?),
        ]);
    }
    c.push(W::I32And);
    Ok(())
}
fn lookup<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    let string = l.classes.load_builtin(STR);
    c.extend([
        W::Call(l.class_mirror(string).1),
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/Class;")?,
            array_size: 1,
        },
        W::Call(virtual_call(
            Builtin::Class,
            "getConstructor",
            "([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;",
            l,
        )?),
    ]);
    Ok(())
}
fn caught<R: Read + Seek>(ty: Builtin, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::Br(2));
    exceptions::close_catch(c);
    c.push(W::LocalTee(CAUSE));
    let ex = l.classes.load_builtin(ty);
    l.type_test(ex, c);
    c.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CAUSE),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
}
pub(super) fn write<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OUT: u32 = 1;
    const KEYS: u32 = 2;
    let builder = Builtin::StringBuilder;
    let (ty, init) = collections::constructor(class, builder, INIT, l)?;
    let append = virtual_call(
        builder,
        "append",
        "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
        l,
    )?;
    let names = l.classes.load("[Ljava/lang/String;")?;
    let show = virtual_call(Builtin::Object, "toString", TEXT, l)?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(OUT),
        W::Call(word("<Descriptor>", l)),
        W::Call(init),
        W::LocalGet(0),
        W::Call(virtual_call(THIS, "getFieldNames", NAMES, l)?),
        W::LocalSet(KEYS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
        W::LocalGet(KEYS),
        cast(names),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(KEYS),
        cast(names),
        W::LocalGet(I),
        W::ArrayGet(names),
        W::LocalSet(KEY),
    ]);
    field(class, 0, 0, c);
    c.extend([
        W::LocalGet(KEY),
        W::Call(virtual_call(TREE, "get", LOOKUP, l)?),
        W::LocalSet(VALUE),
        W::Block(BlockType::Empty),
        W::Call(word("(null)", l)),
        W::LocalSet(TEMP),
        W::LocalGet(VALUE),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(VALUE),
    ]);
    let string = l.classes.load_builtin(STR);
    l.type_test(string, c);
    c.push(W::If(BlockType::Empty));
    surrounded(VALUE, "(", ")", l, c)?;
    c.extend([W::I32Eqz, W::If(BlockType::Empty), W::LocalGet(VALUE)]);
    entities(true, l, c)?;
    c.extend([
        W::LocalSet(TEMP),
        W::Br(2),
        W::End,
        W::End,
        W::LocalGet(VALUE),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::LocalSet(TYPE),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(c);
    c.push(W::LocalGet(TYPE));
    lookup(l, c)?;
    c.push(W::Drop);
    caught(Builtin::NoSuchMethodException, l, c);
    c.extend([
        W::Call(word("Class ", l)),
        W::LocalGet(TYPE),
        W::Call(show),
        W::Call(word(
            " does not have a public constructor with a single string arg",
            l,
        )),
        W::Call(l.concatenate_strings(3)),
        W::LocalSet(TEMP),
        NULL,
        NULL,
        W::Call(word("Cannot make XML descriptor", l)),
        W::I32Const(0),
        NULL,
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::IllegalArgumentException),
        NULL,
        W::LocalGet(TEMP),
        false,
    ));
    c.extend([
        W::StructNew(l.exception(jmx(Jmx::RuntimeOperationsException))),
        W::Throw(exceptions::TAG),
        W::End,
        W::Call(word("(", l)),
        W::LocalGet(TYPE),
        W::Call(virtual_call(Builtin::Class, "getName", TEXT, l)?),
        W::Call(word("/", l)),
        W::LocalGet(VALUE),
        W::Call(show),
    ]);
    entities(true, l, c)?;
    c.extend([
        W::Call(word(")", l)),
        W::Call(l.concatenate_strings(5)),
        W::LocalSet(TEMP),
        W::End,
        W::LocalGet(OUT),
        W::Call(word("<field name=\"", l)),
        W::Call(append),
        W::LocalGet(KEY),
        W::Call(append),
        W::Call(word("\" value=\"", l)),
        W::Call(append),
        W::LocalGet(TEMP),
        W::Call(append),
        W::Call(word("\"></field>", l)),
        W::Call(append),
        W::Drop,
        W::LocalGet(I),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(I),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(OUT),
        W::Call(word("</Descriptor>", l)),
        W::Call(append),
        W::Call(virtual_call(builder, "toString", TEXT, l)?),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I64,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn invalid<R: Read + Seek>(
    prefix: &str,
    value: Option<(u32, &str)>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([
        W::If(BlockType::Empty),
        W::Call(word(&format!("XML Parse Exception: {prefix}"), l)),
    ]);
    if let Some((slot, end)) = value {
        c.extend([
            W::LocalGet(slot),
            W::Call(word(end, l)),
            W::Call(l.concatenate_strings(3)),
        ]);
    }
    c.push(W::LocalSet(TEMP));
    exceptions::throw_new_with_message(l.exception(ERROR), W::LocalGet(TEMP), c);
    c.push(W::End);
}

pub(super) fn read<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (ty, init) =
        collections::constructor(class, TOKENS, "(Ljava/lang/String;Ljava/lang/String;)V", l)?;
    let same = virtual_call(STR, "equalsIgnoreCase", TEST, l)?;
    let slice = virtual_call(STR, "substring", SUB, l)?;
    let tail = virtual_call(STR, "substring", "(I)Ljava/lang/String;", l)?;
    let index = virtual_call(STR, "indexOf", "(I)I", l)?;
    let length = virtual_call(STR, "length", "()I", l)?;
    c.extend([W::LocalGet(1), W::RefIsNull]);
    reject("String in parameter is null", l, c);
    c.extend([W::LocalGet(1), W::Call(length), W::I32Const(25), W::I32LtS]);
    let pair = "No <descriptor>, </descriptor> pair";
    invalid(pair, None, l, c);
    c.extend([
        W::LocalGet(1),
        W::I32Const(0),
        W::I32Const(12),
        W::Call(slice),
        W::Call(word("<descriptor>", l)),
        W::Call(same),
        W::LocalGet(1),
        W::LocalGet(1),
        W::Call(length),
        W::I32Const(13),
        W::I32Sub,
        W::Call(tail),
        W::Call(word("</descriptor>", l)),
        W::Call(same),
        W::I32And,
        W::I32Eqz,
    ]);
    invalid(pair, None, l, c);
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(STREAM),
        W::LocalGet(1),
        W::Call(word("<> \t\n\r\x0c", l)),
        W::Call(init),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(STREAM),
        W::Call(virtual_call(TOKENS, "hasMoreTokens", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(STREAM),
        W::Call(virtual_call(TOKENS, "nextToken", TEXT, l)?),
        W::LocalSet(TOKEN),
    ]);
    for (tag, flag, enter) in [
        ("descriptor", IN_DESC, true),
        ("field", IN_FIELD, true),
        ("/field", IN_FIELD, false),
        ("/descriptor", IN_DESC, false),
    ] {
        c.extend([
            W::LocalGet(TOKEN),
            W::Call(word(tag, l)),
            W::Call(same),
            W::If(BlockType::Empty),
            W::I32Const(enter as i32),
            W::LocalSet(flag),
        ]);
        if !enter {
            if flag == IN_FIELD {
                c.extend([
                    W::LocalGet(KEY),
                    W::RefIsNull,
                    W::LocalGet(VALUE),
                    W::RefIsNull,
                    W::I32Or,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(KEY),
                    W::LocalGet(KEY),
                    W::I32Const(34),
                    W::Call(index),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalGet(KEY),
                    W::I32Const(34),
                    W::Call(virtual_call(STR, "lastIndexOf", "(I)I", l)?),
                    W::Call(slice),
                    W::LocalSet(KEY),
                ]);
                decode::value(class, l, c)?;
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(KEY),
                    W::LocalGet(VALUE),
                    W::Call(virtual_call(THIS, "setField", SET, l)?),
                    W::End,
                ]);
            }
            c.extend([
                NULL,
                W::LocalSet(KEY),
                NULL,
                W::LocalSet(VALUE),
                W::I32Const(0),
                W::LocalSet(IN_FIELD),
            ]);
        }
        c.extend([W::Br(1), W::End]);
    }
    c.extend([
        W::LocalGet(IN_DESC),
        W::LocalGet(IN_FIELD),
        W::I32And,
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(TOKEN),
        W::I32Const(61),
        W::Call(index),
        W::LocalTee(POS),
        W::I32Const(0),
        W::I32LeS,
    ]);
    invalid("Expected `keyword=value', got `", Some((TOKEN, "'")), l, c);
    c.extend([
        W::LocalGet(TOKEN),
        W::I32Const(0),
        W::LocalGet(POS),
        W::Call(slice),
        W::LocalSet(KEYWORD),
    ]);
    for (name, slot) in [("name", KEY), ("value", VALUE)] {
        c.extend([
            W::LocalGet(KEYWORD),
            W::Call(word(name, l)),
            W::Call(same),
            W::If(BlockType::Empty),
            W::LocalGet(TOKEN),
            W::LocalGet(POS),
            W::I32Const(1),
            W::I32Add,
            W::Call(tail),
            W::LocalSet(slot),
            W::Br(1),
            W::End,
        ]);
    }
    c.push(W::I32Const(1));
    invalid(
        "Expected `name' or `value', got `",
        Some((TOKEN, "'")),
        l,
        c,
    );
    c.extend([W::End, W::End]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I64,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
    ])
}
