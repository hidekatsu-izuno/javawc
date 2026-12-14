use super::*;
pub(super) fn emit<R: Read + Seek>(
    name: &str,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    check(class, l, c);
    match name {
        "readBits" => {
            c.extend([W::LocalGet(1), W::I32Const(64), W::I32GtU]);
            reject(BAD, l, c);
            scalar::start(2, 1, c);
            c.extend([
                W::LocalGet(3),
                W::I64Const(1),
                W::I64Shl,
                W::LocalGet(0),
                call(INPUT, "readBit", "()I", l)?,
                W::I64ExtendI32U,
                W::I64Or,
                W::LocalSet(3),
            ]);
            scalar::end(2, c);
            c.push(W::LocalGet(3));
            Ok(vec![INT, LONG])
        }
        "writeBits" => {
            c.extend([W::LocalGet(2), W::I32Const(64), W::I32GtU]);
            reject(BAD, l, c);
            c.extend([
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(2),
                W::I32Eqz,
                W::BrIf(1),
                W::LocalGet(0),
                W::LocalGet(1),
                W::LocalGet(2),
                W::I32Const(1),
                W::I32Sub,
                W::LocalTee(2),
                W::I64ExtendI32U,
                W::I64ShrU,
                W::I32WrapI64,
                call(OUTPUT, "writeBit", "(I)V", l)?,
                W::Br(0),
                W::End,
                W::End,
            ]);
            Ok(vec![])
        }
        "readBit" => {
            field(class, BIT, 0, c);
            c.extend([
                W::LocalSet(1),
                W::LocalGet(0),
                call(INPUT, "read", "()I", l)?,
                W::LocalTee(2),
                W::I32Const(0),
                W::I32LtS,
            ]);
            reject(Builtin::EOFException, l, c);
            c.extend([
                W::LocalGet(1),
                W::I32Const(7),
                W::I32Ne,
                W::If(BlockType::Empty),
                W::LocalGet(0),
            ]);
            field(class, POS, 0, c);
            c.extend([
                W::I64Const(1),
                W::I64Sub,
                call(INPUT, "seek", "(J)V", l)?,
                W::LocalGet(0),
                cast(class),
                W::LocalGet(1),
                W::I32Const(1),
                W::I32Add,
                store(class, BIT),
                W::End,
                W::LocalGet(2),
                W::I32Const(7),
                W::LocalGet(1),
                W::I32Sub,
                W::I32ShrU,
                W::I32Const(1),
                W::I32And,
            ]);
            Ok(vec![INT, INT])
        }
        _ => {
            let flush = name == "flushBits";
            let off = if flush { 1 } else { 2 };
            let pos = off + 1;
            let byte = off + 2;
            field(class, BIT, 0, c);
            c.push(W::LocalSet(off));
            if flush {
                c.extend([
                    W::LocalGet(off),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ])
            }
            field(class, POS, 0, c);
            c.extend([
                W::LocalSet(pos),
                W::LocalGet(0),
                call(INPUT, "read", "()I", l)?,
                W::LocalTee(byte),
                W::I32Const(-1),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::LocalSet(byte),
                W::End,
                W::LocalGet(0),
                W::LocalGet(pos),
                call(INPUT, "seek", "(J)V", l)?,
                W::LocalGet(0),
                W::LocalGet(byte),
            ]);
            if flush {
                c.extend([
                    W::I32Const(-1),
                    W::I32Const(8),
                    W::LocalGet(off),
                    W::I32Sub,
                    W::I32Shl,
                    W::I32And,
                ])
            } else {
                c.extend([
                    W::I32Const(128),
                    W::LocalGet(off),
                    W::I32ShrU,
                    W::I32Const(-1),
                    W::I32Xor,
                    W::I32And,
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::I32And,
                    W::I32Const(7),
                    W::LocalGet(off),
                    W::I32Sub,
                    W::I32Shl,
                    W::I32Or,
                ])
            }
            c.push(call(OUTPUT, "write", "(I)V", l)?);
            if !flush {
                c.extend([
                    W::LocalGet(off),
                    W::I32Const(7),
                    W::I32Ne,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::LocalGet(pos),
                    call(INPUT, "seek", "(J)V", l)?,
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(off),
                    W::I32Const(1),
                    W::I32Add,
                    store(class, BIT),
                    W::End,
                ])
            }
            Ok(vec![INT, LONG, INT])
        }
    }
}
