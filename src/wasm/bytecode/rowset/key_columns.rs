//! CachedRowSet copies the key array in both directions. Neither the original
//! argument nor a previously returned array may change later write-back keys.
use super::*;

pub(super) fn emit<R: Read + Seek>(
    getter: bool,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let ints = l.classes.load("[I")?;
    // Slot 1 is the argument on set and a local snapshot on get.
    if getter {
        field(class, KEYS, 0, c);
        c.extend([
            W::LocalTee(1),
            W::RefIsNull,
            W::If(BlockType::Empty),
            NIL,
            W::Return,
            W::End,
        ]);
    } else {
        nonnull(1, l, c);
    }
    c.extend([W::LocalGet(1), cast(ints), W::ArrayLen, W::LocalSet(2)]);
    if !getter {
        // Keys can be supplied before metadata is available.
        field(class, META, 0, c);
        c.extend([
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(2),
        ]);
        count(class, l, c)?;
        c.extend([W::LocalTee(4), W::I32GtS]);
        reject(l, c);
        // Validate all one-based indices before publishing the new keys.
        // Unsigned (key - 1) also rejects zero and negative keys.
        c.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(5),
            W::LocalGet(2),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(1),
            cast(ints),
            W::LocalGet(5),
            W::ArrayGet(ints),
            W::I32Const(1),
            W::I32Sub,
            W::LocalGet(4),
            W::I32GeU,
        ]);
        reject(l, c);
        c.extend([
            W::LocalGet(5),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(5),
            W::Br(0),
            W::End,
            W::End,
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(2),
        W::ArrayNewDefault(ints),
        W::LocalTee(3),
        cast(ints),
        W::I32Const(0),
        W::LocalGet(1),
        cast(ints),
        W::I32Const(0),
        W::LocalGet(2),
        W::ArrayCopy {
            array_type_index_src: ints,
            array_type_index_dst: ints,
        },
    ]);
    if getter {
        c.push(W::LocalGet(3));
        Ok(vec![PAYLOAD, I, PAYLOAD])
    } else {
        threads::store(class, 0, KEYS, W::LocalGet(3), c);
        Ok(vec![I, PAYLOAD, I, I])
    }
}
