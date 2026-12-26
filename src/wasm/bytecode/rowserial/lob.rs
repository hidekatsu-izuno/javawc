//! One-based JDBC ranges over detached byte and UTF-16 buffers.
use super::super::documents::Class::CharArrayReader;
use super::*;

fn length(a: u32, v: u32, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(v), cast(a), W::ArrayLen])
}
fn data<R: Read + Seek>(
    local: u32,
    contract: Builtin,
    chars: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(local),
        W::I64Const(1),
        W::LocalGet(local),
        call(contract, "length", "()J", l)?,
        W::I32WrapI64,
    ]);
    if chars {
        c.extend([
            call(contract, "getSubString", "(JI)Ljava/lang/String;", l)?,
            call(Builtin::String, "toCharArray", "()[C", l)?,
        ])
    } else {
        c.push(call(contract, "getBytes", "(JI)[B", l)?)
    }
    Ok(())
}
fn position_check<R: Read + Seek>(
    pos: u32,
    total: u32,
    append: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([
        W::LocalGet(pos),
        W::I64Const(1),
        W::I64Sub,
        W::LocalGet(total),
        W::I64ExtendI32U,
        if append { W::I64GtU } else { W::I64GeU },
    ]);
    fail(ERROR, l, c)
}

pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let Method { owner, name, desc } = m;
    let chars = owner == SerialClob;
    let a = l.classes.load(if chars { "[C" } else { "[B" })?;
    let contract = owner.contract().unwrap();
    let buf = match name {
        "<init>" | "truncate" | "setBinaryStream" | "setAsciiStream" | "setCharacterStream" => 2,
        "getSubString" | "getBytes" | "position" => 3,
        "setBytes" | "setString" if desc.ends_with("II)I") => 5,
        "setBytes" | "setString" => 3,
        "getCharacterStream" | "getBinaryStream" if desc.starts_with("(J") => 3,
        _ => 1,
    };
    let (total, pos, count, source, off, tmp, idx) = (
        buf + 1,
        buf + 2,
        buf + 3,
        buf + 4,
        buf + 5,
        buf + 6,
        buf + 7,
    );
    let locals = vec![PAYLOAD, INT, INT, INT, PAYLOAD, INT, PAYLOAD, INT];
    if name == "<init>" {
        if desc.starts_with("([") {
            nonnull(1, l, c);
            crypto::clone_array(a, 1, buf, total, false, c);
        } else {
            require(1, SQL, l, c);
            if chars {
                c.extend([
                    W::LocalGet(1),
                    call(contract, "getCharacterStream", "()Ljava/io/Reader;", l)?,
                    W::LocalSet(source),
                ]);
                require(source, SQL, l, c);
                c.extend([
                    W::LocalGet(1),
                    call(contract, "getAsciiStream", "()Ljava/io/InputStream;", l)?,
                    W::LocalSet(tmp),
                ]);
                require(tmp, SQL, l, c);
                c.extend([
                    W::LocalGet(tmp),
                    call(Builtin::InputStream, "close", "()V", l)?,
                    W::LocalGet(1),
                    call(contract, "length", "()J", l)?,
                    W::I32WrapI64,
                    W::LocalTee(total),
                    W::I32Const(0),
                    W::I32LtS,
                ]);
                fail(SQL, l, c);
                let reader = jdbc("java/io/Reader");
                c.extend([
                    W::LocalGet(total),
                    W::ArrayNewDefault(a),
                    W::LocalSet(buf),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(idx),
                    W::LocalGet(total),
                    W::I32GeU,
                    W::BrIf(1),
                    W::LocalGet(source),
                    W::LocalGet(buf),
                    W::LocalGet(idx),
                    W::LocalGet(total),
                    W::LocalGet(idx),
                    W::I32Sub,
                    call(reader, "read", "([CII)I", l)?,
                    W::LocalTee(count),
                    W::I32Const(0),
                    W::I32LeS,
                    W::BrIf(1),
                    W::LocalGet(count),
                    W::LocalGet(idx),
                    W::I32Add,
                    W::LocalSet(idx),
                    W::Br(0),
                    W::End,
                    W::End,
                    W::LocalGet(source),
                    call(reader, "close", "()V", l)?,
                ]);
            } else {
                data(1, contract, false, l, c)?;
                c.push(W::LocalSet(buf));
                require(buf, SQL, l, c);
                length(a, buf, c);
                c.push(W::LocalSet(total))
            }
            set(class, 1, 1, c)
        }
        set(class, 0, buf, c);
        set(class, 2, total, c);
        set(class, 3, total, c);
        return Ok(locals);
    }
    if name == "free" {
        field(class, 0, 0, c);
        c.extend([
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
            W::LocalGet(0),
            cast(class),
            NIL,
            store(class, 0),
        ]);
        field(class, 1, 0, c);
        c.extend([
            W::LocalTee(source),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(source),
            call(contract, "free", "()V", l)?,
            W::LocalGet(0),
            cast(class),
            NIL,
            store(class, 1),
            W::End,
        ]);
        return Ok(locals);
    }
    field(class, 0, 0, c);
    c.push(W::LocalSet(buf));
    require(buf, ERROR, l, c);
    field(class, 2, 0, c);
    c.push(W::LocalSet(total));
    match name {
        "length" => c.extend([W::LocalGet(total), W::I64ExtendI32U]),
        "getBytes" | "getSubString" => {
            if !chars {
                // An empty Blob still has a valid read origin at position one.
                c.extend([
                    W::LocalGet(total),
                    W::I32Eqz,
                    W::LocalGet(1),
                    W::I64Const(1),
                    W::I64Eq,
                    W::I32And,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::I32Const(0),
                    W::I32GeS,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::ArrayNewDefault(a),
                    W::Return,
                    W::End,
                    W::End,
                ]);
            }
            position_check(1, total, false, l, c);
            c.extend([
                W::LocalGet(1),
                W::I32WrapI64,
                W::I32Const(1),
                W::I32Sub,
                W::LocalSet(pos),
                W::LocalGet(2),
                W::I32Const(0),
                W::I32LtS,
            ]);
            fail(
                if chars {
                    ERROR
                } else {
                    Builtin::NegativeArraySizeException
                },
                l,
                c,
            );
            if !chars {
                c.extend([
                    W::LocalGet(2),
                    W::LocalGet(total),
                    W::I32GtU,
                    W::If(BlockType::Empty),
                    W::LocalGet(total),
                    W::LocalSet(2),
                    W::End,
                ]);
            }
            c.extend([
                W::LocalGet(2),
                W::LocalGet(total),
                W::LocalGet(pos),
                W::I32Sub,
                W::I32GtU,
            ]);
            fail(
                if chars {
                    ERROR
                } else {
                    Builtin::ArrayIndexOutOfBoundsException
                },
                l,
                c,
            );
            c.extend([
                W::LocalGet(2),
                W::ArrayNewDefault(a),
                W::LocalTee(tmp),
                cast(a),
                W::I32Const(0),
                W::LocalGet(buf),
                cast(a),
                W::LocalGet(pos),
                W::LocalGet(2),
                copy(a),
                W::LocalGet(tmp),
            ]);
            if chars {
                c.extend([cast(a), W::StructNew(l.runtime_string())])
            }
        }
        "getBinaryStream" | "getCharacterStream" => {
            let bounded = desc.starts_with("(J");
            let stream = if chars {
                Builtin::Document(CharArrayReader)
            } else {
                Builtin::ByteArrayInputStream
            };
            let (kind, ctor) = init(
                stream,
                match (chars, bounded) {
                    (true, true) => "([CII)V",
                    (true, false) => "([C)V",
                    (false, true) => "([BII)V",
                    _ => "([B)V",
                },
                l,
            )?;
            if bounded {
                position_check(1, total, false, l, c);
                c.extend([
                    W::LocalGet(2),
                    W::I64Const(1),
                    W::I64Sub,
                    W::LocalGet(total),
                    W::I64ExtendI32U,
                    W::LocalGet(1),
                    W::I64Sub,
                    W::I64GtU,
                ]);
                fail(ERROR, l, c)
            }
            c.extend([
                W::StructNewDefault(kind),
                W::LocalTee(tmp),
                W::LocalGet(buf),
            ]);
            // SerialClob passes its position straight to CharArrayReader.
            if bounded {
                c.extend([
                    W::LocalGet(1),
                    W::I32WrapI64,
                    W::I32Const(i32::from(!chars)),
                    W::I32Sub,
                    W::LocalGet(2),
                    W::I32WrapI64,
                ])
            }
            c.extend([W::Call(ctor), W::LocalGet(tmp)])
        }
        "position" => {
            c.extend([
                W::LocalGet(2),
                W::I64Const(1),
                W::I64Sub,
                W::LocalGet(total),
                W::I64ExtendI32U,
                W::I64GeU,
                W::If(BlockType::Empty),
                W::I64Const(-1),
                W::Return,
                W::End,
            ]);
            nonnull(1, l, c);
            if desc.contains("java/sql/") {
                data(1, contract, chars, l, c)?
            } else {
                c.push(W::LocalGet(1));
                if chars {
                    c.push(call(Builtin::String, "toCharArray", "()[C", l)?)
                }
            }
            c.push(W::LocalSet(source));
            length(a, source, c);
            c.extend([W::LocalTee(count), W::I32Eqz]);
            fail(Builtin::ArrayIndexOutOfBoundsException, l, c);
            c.extend([
                W::LocalGet(2),
                W::I32WrapI64,
                W::I32Const(1),
                W::I32Sub,
                W::LocalSet(pos),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(pos),
                W::LocalGet(total),
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(buf),
                cast(a),
                W::LocalGet(pos),
                W::ArrayGetU(a),
                W::LocalGet(source),
                cast(a),
                W::LocalGet(idx),
                W::ArrayGetU(a),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(idx),
                W::I32Const(1),
                W::I32Add,
                W::LocalTee(idx),
                W::LocalGet(count),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(pos),
                W::I64ExtendI32U,
                W::I64Const(2),
                W::I64Add,
                W::LocalGet(count),
                W::I64ExtendI32U,
                W::I64Sub,
                W::Return,
                W::End,
                W::End,
                W::LocalGet(pos),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(pos),
                W::Br(0),
                W::End,
                W::End,
                W::I64Const(-1),
            ])
        }
        "truncate" => {
            c.extend([
                W::LocalGet(1),
                W::LocalGet(total),
                W::I64ExtendI32U,
                W::I64GtU,
            ]);
            fail(ERROR, l, c);
            c.extend([
                W::LocalGet(1),
                W::I32WrapI64,
                W::LocalTee(count),
                W::ArrayNewDefault(a),
                W::LocalTee(tmp),
                cast(a),
                W::I32Const(0),
                W::LocalGet(buf),
                cast(a),
                W::I32Const(0),
                W::LocalGet(count),
                copy(a),
            ]);
            set(class, 0, tmp, c);
            set(class, 2, count, c)
        }
        "setString" | "setBytes" => {
            nonnull(2, l, c);
            c.push(W::LocalGet(2));
            if chars {
                c.push(call(Builtin::String, "toCharArray", "()[C", l)?)
            }
            c.push(W::LocalSet(source));
            length(a, source, c);
            c.push(W::LocalSet(idx));
            if buf == 5 {
                c.extend([
                    W::LocalGet(3),
                    W::LocalTee(off),
                    W::LocalGet(idx),
                    W::I32GtU,
                ]);
                fail(ERROR, l, c);
                c.extend([
                    W::LocalGet(4),
                    W::LocalTee(count),
                    W::LocalGet(idx),
                    W::LocalGet(off),
                    W::I32Sub,
                    W::I32GtU,
                ]);
                fail(ERROR, l, c);
            } else {
                c.extend([W::LocalGet(idx), W::LocalSet(count)])
            }
            position_check(1, total, true, l, c);
            c.extend([
                W::LocalGet(1),
                W::I32WrapI64,
                W::I32Const(1),
                W::I32Sub,
                W::LocalTee(pos),
                W::LocalGet(count),
                W::I32Add,
                W::LocalTee(idx),
                W::I32Const(0),
                W::I32LtS,
            ]);
            fail(ERROR, l, c);
            c.extend([
                W::LocalGet(idx),
                W::LocalGet(total),
                W::I32GtU,
                W::If(BlockType::Empty),
                W::LocalGet(idx),
                W::ArrayNewDefault(a),
                W::LocalTee(tmp),
                cast(a),
                W::I32Const(0),
                W::LocalGet(buf),
                cast(a),
                W::I32Const(0),
                W::LocalGet(pos),
                copy(a),
                W::LocalGet(tmp),
                W::LocalSet(buf),
            ]);
            set(class, 0, buf, c);
            set(class, 2, idx, c);
            c.extend([
                W::End,
                W::LocalGet(buf),
                cast(a),
                W::LocalGet(pos),
                W::LocalGet(source),
                cast(a),
                W::LocalGet(off),
                W::LocalGet(count),
                copy(a),
                W::LocalGet(count),
            ]);
        }
        "setCharacterStream" | "getAsciiStream" | "setAsciiStream" | "setBinaryStream" => {
            field(class, 1, 0, c);
            c.push(W::LocalSet(source));
            require(source, ERROR, l, c);
            c.push(W::LocalGet(source));
            if name.starts_with("set") {
                c.push(W::LocalGet(1))
            }
            c.push(call(contract, name, desc, l)?)
        }
        _ => unreachable!(),
    }
    Ok(locals)
}
