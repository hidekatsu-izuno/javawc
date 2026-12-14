use super::super::resource::data_input;
use super::*;
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let Method(_, n, d, _) = m;
    if d.starts_with("([") {
        return array(n, d, l, c);
    }
    match n {
        "readBytes" => {
            nonnull(1, l, c);
            c.extend([W::LocalGet(2), W::I32Const(0), W::I32LtS]);
            reject(BAD, l, c);
            let bytes = l.classes.load("[B")?;
            c.extend([
                W::LocalGet(0),
                W::LocalGet(2),
                l.new_array(bytes),
                W::LocalTee(3),
                W::I32Const(0),
                W::LocalGet(2),
                call(INPUT, "read", "([BII)I", l)?,
                W::LocalSet(2),
                W::LocalGet(1),
                W::LocalGet(3),
                call(BUFFER, "setData", "([B)V", l)?,
                W::LocalGet(1),
                W::I32Const(0),
                call(BUFFER, "setOffset", "(I)V", l)?,
                W::LocalGet(1),
                W::LocalGet(2),
                call(BUFFER, "setLength", "(I)V", l)?,
            ]);
            return Ok(vec![PAYLOAD]);
        }
        "readBoolean" | "readByte" | "readUnsignedByte" => {
            use data_input::Scalar::*;
            return data_input::scalar(
                class,
                INPUT,
                None,
                SCRATCH,
                match n {
                    "readBoolean" => Boolean,
                    "readByte" => Byte,
                    _ => UnsignedByte,
                },
                true,
                l,
                c,
            );
        }
        "readUTF" => {
            field(class, ORDER, 0, c);
            c.extend([W::LocalSet(1), W::LocalGet(0), cast(class)]);
            order(l, c);
            c.extend([store(class, ORDER), W::Block(BlockType::Empty)]);
            super::super::exceptions::open_catch(c);
            c.extend([
                W::LocalGet(0),
                W::Call(static_call(
                    class,
                    Builtin::DataInputStream,
                    "readUTF",
                    "(Ljava/io/DataInput;)Ljava/lang/String;",
                    l,
                )?),
                W::LocalSet(2),
                W::Br(2),
            ]);
            super::super::exceptions::close_catch(c);
            set(class, ORDER, W::LocalGet(1), c);
            c.extend([W::Throw(super::super::exceptions::TAG), W::End]);
            set(class, ORDER, W::LocalGet(1), c);
            c.push(W::LocalGet(2));
            return Ok(vec![PAYLOAD; 2]);
        }
        "readLine" => return line(class, l, c),
        "writeUTF" => return data_output::write_utf(class, l, c),
        "writeByte" | "writeBoolean" => c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            call(OUTPUT, "write", "(I)V", l)?,
        ]),
        "writeBytes" | "writeChars" => {
            nonnull(1, l, c);
            c.extend([
                W::LocalGet(1),
                call(Builtin::String, "length", "()I", l)?,
                W::LocalSet(3),
            ]);
            start(2, 3, c);
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::LocalGet(2),
                call(Builtin::String, "charAt", "(I)C", l)?,
                call(
                    OUTPUT,
                    if n == "writeChars" {
                        "writeChar"
                    } else {
                        "write"
                    },
                    "(I)V",
                    l,
                )?,
            ]);
            end(2, c);
            return Ok(vec![INT, INT]);
        }
        _ if n.starts_with("read") => {
            let width = match n {
                "readChar" | "readShort" | "readUnsignedShort" => 2,
                "readInt" | "readUnsignedInt" | "readFloat" => 4,
                _ => 8,
            };
            c.push(W::LocalGet(0));
            field(class, SCRATCH, 0, c);
            c.extend([
                W::LocalTee(1),
                W::I32Const(0),
                W::I32Const(width),
                call(INPUT, "readFully", "([BII)V", l)?,
            ]);
            let bytes = l.classes.load("[B")?;
            field(class, ORDER, 0, c);
            order(l, c);
            c.extend([W::RefEq, W::LocalSet(2)]);
            for i in 0..width {
                c.extend([
                    W::LocalGet(1),
                    cast(bytes),
                    W::I32Const(i),
                    W::I32Const(width - 1 - i),
                    W::LocalGet(2),
                    W::Select,
                    W::ArrayGetU(bytes),
                    W::I64ExtendI32U,
                    W::I64Const(((width - 1 - i) * 8) as i64),
                    W::I64Shl,
                ]);
                if i != 0 {
                    c.push(W::I64Or)
                }
            }
            if !matches!(n, "readLong" | "readUnsignedInt" | "readDouble") {
                c.push(W::I32WrapI64)
            }
            match n {
                "readShort" => c.push(W::I32Extend16S),
                "readFloat" => c.push(W::F32ReinterpretI32),
                "readDouble" => c.push(W::F64ReinterpretI64),
                _ => {}
            }
            return Ok(vec![PAYLOAD, INT]);
        }
        _ => {
            use data_output::Scalar::*;
            let width = data_output::scalar_bits(
                class,
                match n {
                    "writeShort" | "writeChar" => Short,
                    "writeInt" => Int,
                    "writeLong" => Long,
                    "writeFloat" => Float,
                    "writeDouble" => Double,
                    _ => unreachable!("{n}"),
                },
                l,
                c,
            )?;
            let bytes = l.classes.load("[B")?;
            field(class, ORDER, 0, c);
            order(l, c);
            c.extend([W::RefEq, W::LocalSet(3)]);
            for i in 0..width {
                field(class, SCRATCH, 0, c);
                c.extend([
                    cast(bytes),
                    W::I32Const(i as i32),
                    W::I32Const((width - 1 - i) as i32),
                    W::LocalGet(3),
                    W::Select,
                ]);
                data_output::packed_byte(width, i, 2, c);
                c.push(W::ArraySet(bytes))
            }
            c.push(W::LocalGet(0));
            field(class, SCRATCH, 0, c);
            c.extend([
                W::I32Const(0),
                W::I32Const(width as i32),
                call(OUTPUT, "write", "([BII)V", l)?,
            ]);
            return Ok(vec![LONG, INT]);
        }
    }
    Ok(vec![])
}
pub(super) fn bounds<R: Read + Seek>(a: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    nonnull(1, l, c);
    c.extend([
        W::LocalGet(2),
        W::LocalGet(3),
        W::I32Or,
        W::I32Const(0),
        W::I32LtS,
        W::LocalGet(2),
        W::LocalGet(3),
        W::I32Add,
        W::LocalGet(1),
        cast(a),
        W::ArrayLen,
        W::I32GtU,
        W::I32Or,
    ]);
    reject(BOUNDS, l, c);
}
pub(super) fn start(i: u32, n: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(i),
        W::LocalGet(n),
        W::I32GeU,
        W::BrIf(1),
    ])
}
pub(super) fn end(i: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(i),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(i),
        W::Br(0),
        W::End,
        W::End,
    ])
}
fn array<R: Read + Seek>(
    n: &str,
    d: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let a = l.classes.load(&d[1..3])?;
    if d == "([B)V" {
        nonnull(1, l, c);
        c.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::I32Const(0),
            W::LocalGet(1),
            cast(a),
            W::ArrayLen,
            call(INPUT, n, "([BII)V", l)?,
        ]);
        return Ok(vec![]);
    }
    bounds(a, l, c);
    if d == "([BII)V" {
        c.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(3),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(2),
            W::LocalGet(3),
            call(INPUT, "read", "([BII)I", l)?,
            W::LocalTee(4),
            W::I32Const(0),
            W::I32LeS,
        ]);
        reject(Builtin::EOFException, l, c);
        c.extend([
            W::LocalGet(2),
            W::LocalGet(4),
            W::I32Add,
            W::LocalSet(2),
            W::LocalGet(3),
            W::LocalGet(4),
            W::I32Sub,
            W::LocalSet(3),
            W::Br(0),
            W::End,
            W::End,
        ]);
        return Ok(vec![INT]);
    }
    let (suffix, reader, writer) = match d.as_bytes()[2] {
        b'S' => ("Short", "()S", "(I)V"),
        b'C' => ("Char", "()C", "(I)V"),
        b'I' => ("Int", "()I", "(I)V"),
        b'J' => ("Long", "()J", "(J)V"),
        b'F' => ("Float", "()F", "(F)V"),
        b'D' => ("Double", "()D", "(D)V"),
        _ => unreachable!(),
    };
    let read = n == "readFully";
    start(4, 3, c);
    if !read {
        c.push(W::LocalGet(0))
    }
    c.extend([
        W::LocalGet(1),
        cast(a),
        W::LocalGet(2),
        W::LocalGet(4),
        W::I32Add,
    ]);
    if read {
        c.extend([
            W::LocalGet(0),
            call(INPUT, &format!("read{suffix}"), reader, l)?,
            W::ArraySet(a),
        ])
    } else {
        c.extend([
            if matches!(suffix, "Short" | "Char") {
                W::ArrayGetU(a)
            } else {
                W::ArrayGet(a)
            },
            call(OUTPUT, &format!("write{suffix}"), writer, l)?,
        ])
    }
    end(4, c);
    Ok(vec![INT])
}
fn line<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let builder = contract("java/lang/StringBuilder");
    let (t, init) = collections::constructor(class, builder, "()V", l)?;
    let read = virtual_call(INPUT, "read", "()I", l)?;
    c.extend([
        W::StructNewDefault(t),
        W::LocalTee(1),
        W::Call(init),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
        W::Call(read),
        W::LocalTee(2),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        call(builder, "length", "()I", l)?,
        W::BrIf(2),
        NIL,
        W::Return,
        W::End,
        W::LocalGet(2),
        W::I32Const(10),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(2),
        W::I32Const(13),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    field(class, POS, 0, c);
    c.extend([
        W::LocalSet(3),
        W::LocalGet(0),
        W::Call(read),
        W::I32Const(10),
        W::I32Eq,
        W::BrIf(2),
        W::LocalGet(0),
        W::LocalGet(3),
        call(INPUT, "seek", "(J)V", l)?,
        W::Br(2),
        W::End,
        W::LocalGet(1),
        W::LocalGet(2),
        call(builder, "append", "(C)Ljava/lang/StringBuilder;", l)?,
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(1),
        call(builder, "toString", "()Ljava/lang/String;", l)?,
    ]);
    Ok(vec![PAYLOAD, INT, LONG])
}
