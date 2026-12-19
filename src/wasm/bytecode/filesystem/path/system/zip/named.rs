//! Named attributes in ZipFS and JRT use insertion order. A sole wildcard
//! expands in provider order. Explicit names keep their first position.
use super::*;

const ORDERED: Builtin = Builtin::Collections(collections::Class::LinkedHashMap);

// Both provider methods have the same signature. Locals 4..9 are shared.
pub(super) const DATA: u32 = 4;
const RESULT: u32 = 5;
const KEYS: u32 = 6;
const KEY_NAME: u32 = 7;
pub(super) const EXTENDED: u32 = 8;
const INDEX_IN_KEYS: u32 = 9;

pub(super) fn collect<R: Read + Seek>(
    names: &[&'static str],
    reject_unknown: bool,
    value: impl Fn(&'static str, &mut Linker<R>, &mut Vec<W<'static>>) -> Result<()>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let strings = l.classes.load("[Ljava/lang/String;")?;
    let (map, new) = constructor(ORDERED, "()V", l)?;
    let put = virtual_call(
        ORDERED,
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        l,
    )?;
    c.extend([
        W::StructNewDefault(map),
        W::LocalTee(RESULT),
        W::Call(new),
        W::LocalGet(2),
        W::Call(concat::word("*", l)),
        W::Call(l.string_equals()),
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    for &name in names {
        c.push(W::Call(concat::word(name, l)));
    }
    c.extend([
        W::ArrayNewFixed {
            array_type_index: strings,
            array_size: names.len() as u32,
        },
        W::Else,
        W::LocalGet(2),
        W::Call(concat::word(",", l)),
        W::Call(virtual_call(
            Builtin::String,
            "split",
            "(Ljava/lang/String;)[Ljava/lang/String;",
            l,
        )?),
        W::End,
        W::LocalSet(KEYS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX_IN_KEYS),
        W::LocalGet(KEYS),
        cast(strings),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(KEYS),
        cast(strings),
        W::LocalGet(INDEX_IN_KEYS),
        W::ArrayGet(strings),
        W::LocalSet(KEY_NAME),
        W::Block(BlockType::Empty),
        W::LocalGet(RESULT),
        W::LocalGet(KEY_NAME),
        W::Block(BlockType::Result(PAYLOAD)),
    ]);
    for &name in names {
        c.extend([
            W::LocalGet(KEY_NAME),
            W::Call(concat::word(name, l)),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
        ]);
        value(name, l, c)?;
        c.extend([W::Br(1), W::End]);
    }
    if reject_unknown {
        throw(Builtin::IllegalArgumentException, l, c);
    } else {
        c.push(W::Br(1));
    }
    c.extend([
        W::End,
        W::Call(put),
        W::Drop,
        W::End,
        W::LocalGet(INDEX_IN_KEYS),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX_IN_KEYS),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(RESULT),
    ]);
    Ok(())
}
