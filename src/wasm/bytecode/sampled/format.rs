use super::*;
pub(super) fn emit<T: Read + Seek>(
    k: Class,
    n: &str,
    d: &str,
    class: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let mut locals = vec![];
    let slot = if k == AudioFormat { 7 } else { 4 };
    match (k, n) {
        (AudioFormatEncoding | AudioFileFormatType, "<init>") => {
            put(class, 0, W::LocalGet(1), c);
            if k == FT {
                put(class, 1, W::LocalGet(2), c);
            }
        }
        (AudioFormatEncoding | AudioFileFormatType, "equals") => {
            c.push(W::LocalGet(1));
            l.type_test(class, c);
            c.extend([W::I32Eqz, W::If(E), W::I32Const(0), W::Return, W::End]);
            field(class, 0, 0, c);
            field(class, 0, 1, c);
            c.push(W::Call(static_call(
                class,
                contract("java/util/Objects"),
                "equals",
                "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                l,
            )?));
        }
        (_, "hashCode") => {
            field(class, 0, 0, c);
            c.push(W::Call(static_call(
                class,
                contract("java/util/Objects"),
                "hashCode",
                "(Ljava/lang/Object;)I",
                l,
            )?));
        }
        (AudioFormatEncoding | AudioFileFormatType, "toString")
        | (_, "getType" | "getEncoding") => field(class, 0, 0, c),
        (_, "getExtension" | "getSampleRate" | "getByteLength") => field(class, 1, 0, c),
        (_, "getFormat" | "getSampleSizeInBits") => field(class, 2, 0, c),
        (_, "getChannels" | "getFrameLength") => field(class, 3, 0, c),
        (_, "getFrameSize") => field(class, 4, 0, c),
        (_, "getFrameRate") => field(class, 5, 0, c),
        (_, "isBigEndian") => field(class, 6, 0, c),
        (_, "<init>") => {
            if k == AudioFormat {
                if d.starts_with("(F") {
                    c.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(4),
                        W::If(BlockType::Result(R)),
                    ]);
                    constant(ENC, "PCM_SIGNED", l, c);
                    c.push(W::Else);
                    constant(ENC, "PCM_UNSIGNED", l, c);
                    c.extend([W::End, store(class, 0)]);
                    for (i, arg) in [(1, 1), (2, 2), (3, 3), (5, 1), (6, 5)] {
                        put(class, i, W::LocalGet(arg), c);
                    }
                    c.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(2),
                        W::I32Const(-1),
                        W::I32Eq,
                        W::LocalGet(3),
                        W::I32Const(-1),
                        W::I32Eq,
                        W::I32Or,
                        W::If(BlockType::Result(I)),
                        W::I32Const(-1),
                        W::Else,
                        W::LocalGet(2),
                        W::I32Const(7),
                        W::I32Add,
                        W::I32Const(8),
                        W::I32DivS,
                        W::LocalGet(3),
                        W::I32Mul,
                        W::End,
                        store(class, 4),
                    ]);
                } else {
                    put_args(class, &[1, 2, 3, 4, 5, 6, 7], c);
                }
            } else if d.contains(";ILjavax") {
                put_args(class, &[1, 2, 3, 4], c)
            } else {
                put(class, 0, W::LocalGet(1), c);
                put(class, 1, W::I32Const(-1), c);
                put(class, 2, W::LocalGet(2), c);
                put(class, 3, W::LocalGet(3), c);
            }
            if d.contains("Ljava/util/Map;") {
                let map = contract("java/util/HashMap");
                let id = l.builtin_instance(map);
                let arg = if k == AudioFormat { 8 } else { 4 };
                nonnull(arg, l, c);
                locals.push(R);
                c.extend([
                    W::StructNewDefault(id),
                    W::LocalTee(arg + 1),
                    W::LocalGet(arg),
                    ctor(map, id, "(Ljava/util/Map;)V", l)?,
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(arg + 1),
                    W::Call(static_call(
                        class,
                        contract("java/util/Collections"),
                        "unmodifiableMap",
                        "(Ljava/util/Map;)Ljava/util/Map;",
                        l,
                    )?),
                    store(class, slot),
                ]);
            }
        }
        (_, "properties" | "getProperty") => {
            field(class, slot, 0, c);
            c.extend([W::RefIsNull, W::If(E)]);
            if n == "properties" {
                c.push(W::Call(static_call(
                    class,
                    contract("java/util/Collections"),
                    "emptyMap",
                    "()Ljava/util/Map;",
                    l,
                )?));
            } else {
                c.push(NIL);
            }
            c.extend([W::Return, W::End]);
            field(class, slot, 0, c);
            if n == "getProperty" {
                c.extend([
                    W::LocalGet(1),
                    call(
                        contract("java/util/Map"),
                        "get",
                        "(Ljava/lang/Object;)Ljava/lang/Object;",
                        l,
                    )?,
                ]);
            }
        }
        (AudioFormat, "matches") => {
            nonnull(1, l, c);
            field(class, 0, 1, c);
            field(class, 0, 0, c);
            c.push(call(B(ENC), "equals", EQ, l)?);
            for i in 1..=5 {
                let float = matches!(i, 1 | 5);
                let equals = if float { W::F32Eq } else { W::I32Eq };
                field(class, i, 1, c);
                c.push(if float {
                    W::F32Const((-1f32).into())
                } else {
                    W::I32Const(-1)
                });
                c.push(equals.clone());
                field(class, i, 0, c);
                field(class, i, 1, c);
                c.extend([equals, W::I32Or, W::I32And]);
            }
            field(class, 2, 0, c);
            c.extend([W::I32Const(8), W::I32LeS]);
            field(class, 6, 0, c);
            field(class, 6, 1, c);
            c.extend([W::I32Eq, W::I32Or, W::I32And]);
        }
        (AudioFormat, "toString") => {
            let float = static_call(
                class,
                Builtin::String,
                "valueOf",
                "(F)Ljava/lang/String;",
                l,
            )?;
            let int = static_call(
                class,
                Builtin::String,
                "valueOf",
                "(I)Ljava/lang/String;",
                l,
            )?;
            field(class, 0, 0, c);
            c.push(call(B(ENC), "toString", TEXT, l)?);
            c.push(lit(" ", l));
            for (i, unknown, suffix) in [
                (1, "unknown sample rate", " Hz"),
                (2, "unknown bits per sample", " bit"),
                (3, "unknown number of channels", " channels"),
                (4, "unknown frame size", " bytes/frame"),
            ] {
                if i != 1 {
                    c.push(lit(", ", l));
                }
                field(class, i, 0, c);
                if i == 1 {
                    c.extend([W::F32Const((-1f32).into()), W::F32Eq]);
                } else {
                    c.extend([W::I32Const(-1), W::I32Eq]);
                }
                c.extend([W::If(BlockType::Result(R)), lit(unknown, l), W::Else]);
                if i == 3 {
                    for (num, label) in [(1, "mono"), (2, "stereo")] {
                        field(class, 3, 0, c);
                        c.extend([
                            W::I32Const(num),
                            W::I32Eq,
                            W::If(BlockType::Result(R)),
                            lit(label, l),
                            W::Else,
                        ]);
                    }
                }
                field(class, i, 0, c);
                c.extend([
                    W::Call(if i == 1 { float } else { int }),
                    lit(suffix, l),
                    W::Call(l.concatenate_strings(2)),
                    W::End,
                ]);
                if i == 3 {
                    c.extend([W::End, W::End]);
                }
            }
            c.push(W::Call(l.concatenate_strings(9)));
            c.push(W::LocalSet(1));
            locals.push(R);
            field(class, 5, 0, c);
            c.extend([W::F32Const((-1f32).into()), W::F32Ne]);
            field(class, 1, 0, c);
            field(class, 5, 0, c);
            c.extend([
                W::F32Sub,
                W::F32Abs,
                W::F32Const(0.00001f32.into()),
                W::F32Gt,
                W::I32And,
                W::If(E),
                W::LocalGet(1),
                lit(", ", l),
            ]);
            field(class, 5, 0, c);
            c.extend([
                W::Call(float),
                lit(" frames/second", l),
                W::Call(l.concatenate_strings(4)),
                W::LocalSet(1),
                W::End,
            ]);
            for name in &ENCODINGS[..2] {
                field(class, 0, 0, c);
                constant(ENC, name, l, c);
                c.push(call(B(ENC), "equals", EQ, l)?);
            }
            c.push(W::I32Or);
            field(class, 2, 0, c);
            c.extend([W::I32Const(8), W::I32GtS]);
            field(class, 2, 0, c);
            c.extend([
                W::I32Const(-1),
                W::I32Eq,
                W::I32Or,
                W::I32And,
                W::If(E),
                W::LocalGet(1),
            ]);
            field(class, 6, 0, c);
            c.extend([
                W::If(BlockType::Result(R)),
                lit(", big-endian", l),
                W::Else,
                lit(", little-endian", l),
                W::End,
                W::Call(l.concatenate_strings(2)),
                W::LocalSet(1),
                W::End,
                W::LocalGet(1),
            ]);
        }
        (AudioFileFormat, "toString") => {
            let int = static_call(
                class,
                Builtin::String,
                "valueOf",
                "(I)Ljava/lang/String;",
                l,
            )?;
            field(class, 0, 0, c);
            c.extend([call(B(FT), "toString", TEXT, l)?, lit(" (.", l)]);
            field(class, 0, 0, c);
            c.extend([
                call(B(FT), "getExtension", TEXT, l)?,
                lit(") file", l),
                W::Call(l.concatenate_strings(4)),
                W::LocalSet(1),
            ]);
            locals.push(R);
            for (i, s) in [
                (1, ", byte length: "),
                (2, ", data format: "),
                (3, ", frame length: "),
            ] {
                if i != 2 {
                    field(class, i, 0, c);
                    c.extend([W::I32Const(-1), W::I32Ne, W::If(E)]);
                }
                c.extend([W::LocalGet(1), lit(s, l)]);
                field(class, i, 0, c);
                c.push(if i == 2 {
                    call(B(AudioFormat), "toString", TEXT, l)?
                } else {
                    W::Call(int)
                });
                c.extend([W::Call(l.concatenate_strings(3)), W::LocalSet(1)]);
                if i != 2 {
                    c.push(W::End);
                }
            }
            c.push(W::LocalGet(1));
        }
        _ => unreachable!(),
    }
    Ok(locals)
}
