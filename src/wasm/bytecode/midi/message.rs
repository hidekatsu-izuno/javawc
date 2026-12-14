//! MIDI packets are separate WasmGC byte arrays, never aliased to caller buffers.
use super::*;
fn copy(a: u32) -> W<'static> {
    W::ArrayCopy {
        array_type_index_dst: a,
        array_type_index_src: a,
    }
}
fn byte(id: u32, a: u32, index: i32, c: &mut Code) {
    field(id, 1, 0, c);
    c.extend([W::I32Const(index), W::I32GtS, W::If(BlockType::Result(I))]);
    field(id, 0, 0, c);
    c.extend([
        cast(a),
        W::I32Const(index),
        W::ArrayGetU(a),
        W::Else,
        W::I32Const(0),
        W::End,
    ]);
}
fn replace(id: u32, buf: u32, length: u32, c: &mut Code) {
    set(id, 0, W::LocalGet(buf), c);
    set(id, 1, W::LocalGet(length), c);
}
fn data_size<T: Read + Seek>(l: &mut Linker<T>, c: &mut Code) {
    for (min, max, count) in [
        (246, 255, 0),
        (241, 241, 1),
        (243, 243, 1),
        (242, 242, 2),
        (192, 223, 1),
        (128, 239, 2),
    ] {
        c.extend([
            W::LocalGet(1),
            W::I32Const(min),
            W::I32Sub,
            W::I32Const(max - min),
            W::I32LeU,
            W::If(E),
            W::I32Const(count),
            W::Return,
            W::End,
        ]);
    }
    throw(INVALID, l, c);
}
fn sysex_status<T: Read + Seek>(v: u32, l: &mut Linker<T>, c: &mut Code) {
    c.extend([
        W::LocalGet(v),
        W::I32Const(240),
        W::I32Ne,
        W::LocalGet(v),
        W::I32Const(247),
        W::I32Ne,
        W::I32And,
    ]);
    check(INVALID, l, c);
}
pub(super) fn emit<T: Read + Seek>(
    m: Method,
    id: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let Method(k, (n, d, _, _)) = m;
    let a = l.classes.load("[B")?;
    match (n, d) {
        ("<init>", "()V") => {
            let data: &[i32] = match k {
                ShortMessage => &[144, 64, 127],
                SysexMessage => &[240, 247],
                _ => &[255, 0],
            };
            c.extend([W::LocalGet(0), cast(id)]);
            c.extend(data.iter().map(|&v| W::I32Const(v)));
            c.extend([
                W::ArrayNewFixed {
                    array_type_index: a,
                    array_size: data.len() as u32,
                },
                put(id, 0),
            ]);
            set(id, 1, W::I32Const(data.len() as i32), c);
        }
        ("<init>", "([B)V") => {
            set(id, 0, W::LocalGet(1), c);
            c.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(E),
                W::Return,
                W::End,
                W::LocalGet(0),
                cast(id),
                W::LocalGet(1),
                cast(a),
                W::ArrayLen,
                put(id, 1),
            ]);
            if k == MetaMessage {
                // Skip the variable-width length prefix.
                c.extend([
                    W::I32Const(2),
                    W::LocalSet(2),
                    W::Block(E),
                    W::Loop(E),
                    W::LocalGet(2),
                    W::LocalGet(1),
                    cast(a),
                    W::ArrayLen,
                    W::I32GeU,
                    W::BrIf(1),
                    W::LocalGet(1),
                    cast(a),
                    W::LocalGet(2),
                    W::ArrayGetU(a),
                    W::LocalGet(2),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(2),
                    W::I32Const(128),
                    W::I32GeU,
                    W::BrIf(0),
                    W::End,
                    W::End,
                    W::LocalGet(0),
                    cast(id),
                    W::LocalGet(1),
                    cast(a),
                    W::ArrayLen,
                    W::LocalGet(2),
                    W::I32Sub,
                    put(id, 2),
                ]);
                return Ok(vec![I]);
            }
        }
        ("getDataLength", _) => data_size(l, c),
        ("getLength", _) => field(id, 1, 0, c),
        ("getStatus" | "getData1" | "getData2" | "getType" | "getCommand" | "getChannel", _) => {
            byte(
                id,
                a,
                match n {
                    "getData1" | "getType" => 1,
                    "getData2" => 2,
                    _ => 0,
                },
                c,
            );
            if matches!(n, "getChannel" | "getCommand") {
                c.extend([
                    W::I32Const(if n == "getChannel" { 15 } else { 240 }),
                    W::I32And,
                ]);
            }
        }
        ("getMessage" | "getData" | "clone", _) => {
            field(id, 1, 0, c);
            c.push(W::LocalSet(1));
            if n == "getData" {
                if k == MetaMessage {
                    field(id, 2, 0, c);
                    c.push(W::LocalSet(1));
                } else {
                    c.extend([W::LocalGet(1), W::I32Const(1), W::I32Sub, W::LocalSet(1)]);
                }
            }
            c.extend([
                W::LocalGet(1),
                W::ArrayNewDefault(a),
                W::LocalSet(2),
                W::LocalGet(1),
                W::If(E),
                W::LocalGet(2),
                cast(a),
                W::I32Const(0),
            ]);
            field(id, 0, 0, c);
            c.push(cast(a));
            field(id, 1, 0, c);
            c.extend([
                W::LocalGet(1),
                W::I32Sub,
                W::LocalGet(1),
                copy(a),
                W::End,
                W::LocalGet(2),
            ]);
            if n == "clone" {
                c.push(W::LocalGet(1));
                if k == MetaMessage {
                    field(id, 2, 0, c);
                }
                c.push(W::StructNew(l.builtin_instance(B(k))));
            }
            return Ok(vec![I, R]);
        }
        (_, "(I)V" | "(III)V" | "(IIII)V") => {
            let argc = d.len() as u32 - 3;
            let count = argc + 1;
            let buf = argc + 2;
            if argc == 4 {
                c.extend([
                    W::LocalGet(1),
                    W::I32Const(128),
                    W::I32Sub,
                    W::I32Const(111),
                    W::I32GtU,
                    W::LocalGet(2),
                    W::I32Const(15),
                    W::I32GtU,
                    W::I32Or,
                ]);
                check(INVALID, l, c);
                c.extend([
                    W::LocalGet(1),
                    W::I32Const(240),
                    W::I32And,
                    W::LocalGet(2),
                    W::I32Or,
                    W::LocalSet(1),
                ]);
            }
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::Call(
                    l.virtual_call(
                        id,
                        &MethodRef {
                            class: k.name().into(),
                            name: "getDataLength".into(),
                            descriptor: "(I)I".into(),
                        },
                        false,
                    )?
                    .0,
                ),
                W::LocalSet(count),
            ]);
            if argc == 1 {
                c.push(W::LocalGet(count));
                check(INVALID, l, c);
            } else {
                for index in [1, 2] {
                    c.extend([
                        W::LocalGet(count),
                        W::I32Const(index),
                        W::I32GeU,
                        W::LocalGet(argc - 2 + index as u32),
                        W::I32Const(127),
                        W::I32GtU,
                        W::I32And,
                    ]);
                    check(INVALID, l, c);
                }
            }
            c.extend([
                W::LocalGet(count),
                W::I32Const(1),
                W::I32Add,
                W::LocalTee(count),
                W::ArrayNewDefault(a),
                W::LocalTee(buf),
                cast(a),
                W::I32Const(0),
                W::LocalGet(1),
                W::ArraySet(a),
            ]);
            if argc > 1 {
                for index in [1, 2] {
                    c.extend([
                        W::LocalGet(count),
                        W::I32Const(index),
                        W::I32GtU,
                        W::If(E),
                        W::LocalGet(buf),
                        cast(a),
                        W::I32Const(index),
                        W::LocalGet(argc - 2 + index as u32),
                        W::ArraySet(a),
                        W::End,
                    ]);
                }
            }
            replace(id, buf, count, c);
            return Ok(vec![I, R]);
        }
        (_, "([BI)V") => {
            nonnull(1, l, c);
            if k == SysexMessage {
                c.extend([W::LocalGet(1), cast(a), W::ArrayLen, W::I32Eqz]);
                check(INVALID, l, c);
                c.extend([
                    W::LocalGet(1),
                    cast(a),
                    W::I32Const(0),
                    W::ArrayGetU(a),
                    W::LocalSet(4),
                ]);
                sysex_status(4, l, c);
            }
            c.extend([
                W::LocalGet(2),
                W::LocalGet(1),
                cast(a),
                W::ArrayLen,
                W::I32GtU,
            ]);
            check(Builtin::IndexOutOfBoundsException, l, c);
            c.extend([
                W::LocalGet(2),
                W::ArrayNewDefault(a),
                W::LocalTee(3),
                cast(a),
                W::I32Const(0),
                W::LocalGet(1),
                cast(a),
                W::I32Const(0),
                W::LocalGet(2),
                copy(a),
            ]);
            replace(id, 3, 2, c);
            return Ok(vec![R, I]);
        }
        (_, "(I[BI)V") => {
            let meta = k == MetaMessage;
            if meta {
                c.extend([W::LocalGet(1), W::I32Const(127), W::I32GtU]);
                check(INVALID, l, c);
            } else {
                sysex_status(1, l, c);
            }
            let error = if meta {
                INVALID
            } else {
                Builtin::IndexOutOfBoundsException
            };
            c.extend([W::LocalGet(3), W::I32Const(0), W::I32LtS]);
            check(error, l, c);
            if meta {
                c.extend([W::LocalGet(3), W::If(E)]);
            }
            nonnull(2, l, c);
            c.extend([
                W::LocalGet(3),
                W::LocalGet(2),
                cast(a),
                W::ArrayLen,
                W::I32GtU,
            ]);
            check(error, l, c);
            if meta {
                c.push(W::End);
            }
            // offset = header bytes + number of 7-bit groups
            c.extend([W::I32Const(if meta { 3 } else { 1 }), W::LocalSet(4)]);
            if meta {
                for shift in [7, 14, 21, 28] {
                    c.extend([
                        W::LocalGet(4),
                        W::LocalGet(3),
                        W::I32Const(1 << shift),
                        W::I32GeU,
                        W::I32Add,
                        W::LocalSet(4),
                    ]);
                }
            }
            c.extend([
                W::LocalGet(3),
                W::LocalGet(4),
                W::I32Add,
                W::LocalTee(5),
                W::ArrayNewDefault(a),
                W::LocalTee(6),
                cast(a),
                W::I32Const(0),
                if meta {
                    W::I32Const(255)
                } else {
                    W::LocalGet(1)
                },
                W::ArraySet(a),
            ]);
            if meta {
                c.extend([
                    W::LocalGet(6),
                    cast(a),
                    W::I32Const(1),
                    W::LocalGet(1),
                    W::ArraySet(a),
                ]);
                for i in 0..5 {
                    c.extend([
                        W::LocalGet(4),
                        W::I32Const(2 + i),
                        W::I32GtU,
                        W::If(E),
                        W::LocalGet(6),
                        cast(a),
                        W::LocalGet(4),
                        W::I32Const(1 + i),
                        W::I32Sub,
                        W::LocalGet(3),
                        W::I32Const(7 * i),
                        W::I32ShrU,
                        W::I32Const(127),
                        W::I32And,
                        W::I32Const(if i == 0 { 0 } else { 128 }),
                        W::I32Or,
                        W::ArraySet(a),
                        W::End,
                    ]);
                }
                set(id, 2, W::LocalGet(3), c);
            }
            c.extend([
                W::LocalGet(3),
                W::If(E),
                W::LocalGet(6),
                cast(a),
                W::LocalGet(4),
                W::LocalGet(2),
                cast(a),
                W::I32Const(0),
                W::LocalGet(3),
                copy(a),
                W::End,
            ]);
            replace(id, 6, 5, c);
            return Ok(vec![I, I, R]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}
