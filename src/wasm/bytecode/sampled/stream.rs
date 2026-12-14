use super::convert::{law, pcm};
use super::*;
const INPUT: Builtin = Builtin::InputStream;
pub(super) fn emit<T: Read + Seek>(
    n: &str,
    d: &str,
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let mut locals = vec![];
    let bytes = l.classes.load("[B")?;
    match n {
        "<init>" => {
            let fmt = l.classes.load_builtin(B(AudioFormat));
            if d.starts_with("(Ljavax") {
                nonnull(1, l, c);
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    call(
                        B(DataLine),
                        "getFormat",
                        "()Ljavax/sound/sampled/AudioFormat;",
                        l,
                    )?,
                    store(class, 0),
                ]);
                put(class, 1, W::I64Const(-1), c);
                put(class, 8, W::LocalGet(1), c);
            } else {
                nonnull(2, l, c);
                put(class, 0, W::LocalGet(2), c);
                put(class, 1, W::LocalGet(3), c);
                put(class, 4, W::LocalGet(1), c);
            }
            c.extend([W::LocalGet(0), cast(class)]);
            field(class, 0, 0, c);
            c.extend([
                cast(fmt),
                W::StructGet {
                    struct_type_index: fmt,
                    field_index: 4,
                },
                store(class, 2),
            ]);
            field(class, 2, 0, c);
            c.extend([W::I32Const(0), W::I32LeS, W::If(E)]);
            put(class, 2, W::I32Const(1), c);
            c.push(W::End);
        }
        "getFormat" => field(class, 0, 0, c),
        "getFrameLength" => field(class, 1, 0, c),
        "read" if d == "()I" => {
            locals.push(R);
            law::single(class, c);
            field(class, 2, 0, c);
            c.extend([W::I32Const(1), W::I32Ne, W::If(E)]);
            throw(Builtin::IOException, l, c);
            c.push(W::End);
            c.extend([
                W::LocalGet(0),
                W::I32Const(1),
                W::ArrayNewDefault(bytes),
                W::LocalTee(1),
                W::I32Const(0),
                W::I32Const(1),
                call(B(AudioInputStream), "read", READ, l)?,
                W::I32Const(1),
                W::I32LtS,
                W::If(E),
                W::I32Const(-1),
                W::Return,
                W::End,
                W::LocalGet(1),
                cast(bytes),
                W::I32Const(0),
                W::ArrayGetU(bytes),
            ]);
        }
        "read" if d == "([B)I" => {
            nonnull(1, l, c);
            c.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                W::I32Const(0),
                W::LocalGet(1),
                cast(bytes),
                W::ArrayLen,
                call(B(AudioInputStream), "read", READ, l)?,
            ]);
        }
        "read" => {
            locals.extend([I, I, I, I, I]);
            locals.extend(law::READ_LOCALS);
            locals.push(F);
            nonnull(1, l, c);
            field(class, 2, 0, c);
            c.push(W::LocalSet(4));
            law::read(class, bytes, l, c)?;
            // JavaSound reads only whole frames and returns 0 for smaller requests.
            c.extend([
                W::LocalGet(3),
                W::LocalGet(3),
                W::LocalGet(4),
                W::I32RemS,
                W::I32Sub,
                W::LocalTee(3),
                W::I32Eqz,
                W::If(E),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
            limit(class, 3, true, c);
            c.extend([
                W::LocalGet(3),
                W::I32Eqz,
                W::If(E),
                W::I32Const(-1),
                W::Return,
                W::End,
            ]);
            pcm::read(class, bytes, l, c)?;
            // An underlying stream may return less than one complete frame.
            // Keep an immutable tail, so reset can restore it by reference.
            let copy = static_call(
                class,
                Builtin::System,
                "arraycopy",
                "(Ljava/lang/Object;ILjava/lang/Object;II)V",
                l,
            )?;
            field(class, 6, 0, c);
            c.extend([W::RefIsNull, W::I32Eqz, W::If(E)]);
            field(class, 6, 0, c);
            c.extend([
                cast(bytes),
                W::ArrayLen,
                W::LocalTee(6),
                W::LocalGet(3),
                W::I32LeS,
                W::If(E),
            ]);
            field(class, 6, 0, c);
            c.extend([
                W::I32Const(0),
                W::LocalGet(1),
                W::LocalGet(2),
                W::LocalGet(6),
                W::Call(copy),
            ]);
            put(class, 6, NIL, c);
            c.extend([W::Else, W::I32Const(0), W::LocalSet(6), W::End, W::End]);
            field(class, 8, 0, c);
            c.extend([W::RefIsNull, W::If(BlockType::Result(I))]);
            for (index, kind) in [(4, INPUT), (8, B(TargetDataLine))] {
                field(class, index, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(6),
                    W::I32Add,
                    W::LocalGet(3),
                    W::LocalGet(6),
                    W::I32Sub,
                    call(kind, "read", READ, l)?,
                ]);
                c.push(if index == 4 { W::Else } else { W::End });
            }
            c.extend([
                W::LocalTee(5),
                W::I32Const(0),
                W::I32LtS,
                W::If(E),
                W::I32Const(-1),
                W::Return,
                W::End,
                W::LocalGet(5),
                W::LocalGet(6),
                W::I32Add,
                W::LocalTee(5),
                W::LocalGet(4),
                W::I32RemS,
                W::LocalTee(6),
                W::If(E),
                W::LocalGet(0),
                cast(class),
                W::LocalGet(6),
                W::ArrayNewDefault(bytes),
                store(class, 6),
                W::LocalGet(1),
                W::LocalGet(2),
                W::LocalGet(5),
                W::LocalGet(6),
                W::I32Sub,
                W::LocalTee(5),
                W::I32Add,
            ]);
            field(class, 6, 0, c);
            c.extend([W::I32Const(0), W::LocalGet(6), W::Call(copy), W::End]);
            super::convert::apply(class, bytes, c);
            advance(class, 5, true, c);
            c.push(W::LocalGet(5));
        }
        "available" => {
            locals.push(I);
            pcm::resample::available(class, c);
            field(class, 8, 0, c);
            c.extend([W::RefIsNull, W::If(BlockType::Result(I))]);
            field(class, 4, 0, c);
            c.extend([call(INPUT, n, d, l)?, W::Else]);
            field(class, 8, 0, c);
            c.extend([call(B(DataLine), n, d, l)?, W::End, W::LocalSet(1)]);
            pcm::scale(class, 1, true, true, c);
            limit(class, 1, true, c);
            c.push(W::LocalGet(1));
        }
        "skip" => {
            law::skip(class, l, c)?;
            c.extend([
                W::LocalGet(1),
                W::I64Const(0),
                W::I64LeS,
                W::If(E),
                W::I64Const(0),
                W::Return,
                W::End,
                W::LocalGet(1),
                W::LocalGet(1),
            ]);
            field(class, 2, 0, c);
            c.extend([W::I64ExtendI32S, W::I64RemS, W::I64Sub, W::LocalSet(1)]);
            limit(class, 1, false, c);
            field(class, 8, 0, c);
            c.extend([
                W::RefIsNull,
                W::I32Eqz,
                W::If(E),
                W::I64Const(0),
                W::Return,
                W::End,
            ]);
            locals.extend([J, R, I]);
            pcm::resample::skip(class, bytes, l, c)?;
            pcm::scale(class, 1, false, false, c);
            field(class, 4, 0, c);
            c.extend([W::LocalGet(1), call(INPUT, n, d, l)?, W::LocalSet(1)]);
            pcm::scale(class, 1, true, false, c);
            advance(class, 1, false, c);
            c.push(W::LocalGet(1));
        }
        "mark" | "reset" | "markSupported" | "close" => {
            field(class, 8, 0, c);
            c.extend([W::RefIsNull, W::I32Eqz, W::If(E)]);
            match n {
                "markSupported" => c.push(W::I32Const(0)),
                "close" => {
                    field(class, 8, 0, c);
                    c.push(call(B(Line), n, d, l)?);
                }
                "reset" => throw(Builtin::IOException, l, c),
                _ => {}
            }
            c.extend([W::Return, W::End]);
            field(class, 4, 0, c);
            if n == "mark" {
                c.push(W::LocalGet(1));
            }
            c.push(call(INPUT, n, d, l)?);
            if matches!(n, "mark" | "reset") {
                pcm::resample::mark(class, n == "mark", c);
                let (a, b) = if n == "mark" { (3, 5) } else { (5, 3) };
                c.extend([W::LocalGet(0), cast(class)]);
                field(class, a, 0, c);
                c.push(store(class, b));
                let (a, b) = if n == "mark" { (6, 7) } else { (7, 6) };
                c.extend([W::LocalGet(0), cast(class)]);
                field(class, a, 0, c);
                c.push(store(class, b));
            }
        }
        _ => unreachable!(),
    }
    Ok(locals)
}
fn remaining(class: u32, c: &mut Code) {
    field(class, 1, 0, c);
    field(class, 3, 0, c);
    c.push(W::I64Sub);
    field(class, 2, 0, c);
    c.extend([W::I64ExtendI32S, W::I64Mul]);
}
fn limit(class: u32, local: u32, int: bool, c: &mut Code) {
    field(class, 1, 0, c);
    c.extend([W::I64Const(-1), W::I64Ne, W::If(E), W::LocalGet(local)]);
    if int {
        c.push(W::I64ExtendI32S);
    }
    remaining(class, c);
    c.extend([W::I64GtS, W::If(E)]);
    remaining(class, c);
    if int {
        c.push(W::I32WrapI64);
    }
    c.extend([W::LocalSet(local), W::End, W::End]);
}
pub(super) fn advance(class: u32, local: u32, int: bool, c: &mut Code) {
    c.extend([W::LocalGet(0), cast(class)]);
    field(class, 3, 0, c);
    c.push(W::LocalGet(local));
    if int {
        c.push(W::I64ExtendI32S);
    }
    field(class, 2, 0, c);
    c.extend([W::I64ExtendI32S, W::I64DivS, W::I64Add, store(class, 3)]);
}
