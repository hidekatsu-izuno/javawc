//! Java-visible identity and diagnostic strings for composite formats.
use super::*;
use crate::wasm::bytecode::{collections, instant::static_call, streams};

pub(super) fn describe<R: Read + Seek>(
    kind: Class,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use W::*;
    let sb = Builtin::StringBuilder;
    let (ty, init) = collections::constructor(class, sb, "()V", l)?;
    let append = virtual_call(
        sb,
        "append",
        "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
        l,
    )?;
    c.extend([StructNewDefault(ty), LocalTee(1), Call(init), LocalGet(1)]);
    let literal = |text: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>| {
        c.extend([Call(concat::word(text, l)), Call(append)])
    };
    let locale = |l: &mut Linker<R>, c: &mut Vec<W<'static>>| -> Result<()> {
        c.extend([
            LocalGet(0),
            Call(virtual_call(kind.builtin(), "getLocale", LOCALE, l)?),
            LocalTee(2),
            RefIsNull,
            If(BlockType::Result(PAYLOAD)),
            Call(concat::word("null", l)),
            Else,
            Call(concat::word("\"", l)),
            LocalGet(2),
            Call(virtual_call(
                Builtin::Collections(collections::Class::Locale),
                "getDisplayName",
                STRING,
                l,
            )?),
            Call(virtual_call(
                Builtin::String,
                "concat",
                "(Ljava/lang/String;)Ljava/lang/String;",
                l,
            )?),
            Call(concat::word("\"", l)),
            Call(virtual_call(
                Builtin::String,
                "concat",
                "(Ljava/lang/String;)Ljava/lang/String;",
                l,
            )?),
            End,
            Call(append),
        ]);
        Ok(())
    };
    match kind {
        ChoiceFormat | MessageFormat => {
            if kind == MessageFormat {
                literal("MessageFormat [locale: ", l, c);
                locale(l, c)?;
                literal(", pattern: \"", l, c);
            } else {
                literal("ChoiceFormat [pattern: \"", l, c);
            }
            c.extend([
                LocalGet(0),
                Call(virtual_call(kind.builtin(), "toPattern", STRING, l)?),
                Call(append),
            ]);
        }
        ListFormat => {
            literal("ListFormat [locale: ", l, c);
            locale(l, c)?;
            for (index, label) in [
                ", start: \"",
                "\", middle: \"",
                "\", end: \"",
                "\", two: \"",
                "\", three: \"",
            ]
            .iter()
            .enumerate()
            {
                literal(label, l, c);
                list::pattern(class, 0, index as i32, l, c)?;
                c.push(Call(append));
            }
        }
        _ => unreachable!(),
    }
    literal("\"]\n", l, c);
    c.push(Call(virtual_call(sb, "toString", STRING, l)?));
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn message<R: Read + Seek>(
    class: u32,
    hash: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use W::*;
    if hash {
        read(class, 0, message::PROGRAM, c);
        c.extend([RefAsNonNull, Call(l.import(Import::MessageLiteralHash))]);
        return Ok(vec![]);
    }
    c.extend([
        LocalGet(0),
        LocalGet(1),
        RefEq,
        If(BlockType::Empty),
        I32Const(1),
        Return,
        End,
    ]);
    collator::exact_class(l, c)?;
    for slot in 0..2 {
        read(class, slot, message::PROGRAM, c);
        c.push(RefAsNonNull);
    }
    c.extend([
        Call(l.import(Import::MessageShapeEqual)),
        I32Eqz,
        If(BlockType::Empty),
        I32Const(0),
        Return,
        End,
    ]);
    let locale = virtual_call(MessageFormat.builtin(), "getLocale", LOCALE, l)?;
    c.extend([
        LocalGet(0),
        Call(locale),
        LocalTee(2),
        LocalGet(1),
        Call(locale),
        LocalTee(3),
        RefEq,
        I32Eqz,
        If(BlockType::Empty),
        LocalGet(2),
        RefIsNull,
        If(BlockType::Empty),
        I32Const(0),
        Return,
        End,
        LocalGet(2),
        LocalGet(3),
        Call(virtual_call(
            Builtin::Object,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        I32Eqz,
        If(BlockType::Empty),
        I32Const(0),
        Return,
        End,
        End,
    ]);
    let formats = virtual_call(
        MessageFormat.builtin(),
        "getFormats",
        "()[Ljava/text/Format;",
        l,
    )?;
    c.extend([
        LocalGet(0),
        Call(formats),
        LocalGet(1),
        Call(formats),
        Call(static_call(
            class,
            Builtin::Streams(streams::Class::Arrays),
            "equals",
            "([Ljava/lang/Object;[Ljava/lang/Object;)Z",
            l,
        )?),
    ]);
    Ok(vec![PAYLOAD; 2])
}
