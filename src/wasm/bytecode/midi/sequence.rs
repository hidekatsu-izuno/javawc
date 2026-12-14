use super::*;
const ADD: &str = "(Ljava/lang/Object;)Z";
const GET: &str = "(I)Ljava/lang/Object;";
fn create<T: Read + Seek>(id: u32, idx: u32, l: &mut Linker<T>, c: &mut Code) -> Result<()> {
    let v = l.builtin_instance(VECTOR);
    let t = l.builtin_instance(B(Track));
    let e = l.builtin_instance(B(MidiEvent));
    let meta = l.builtin_instance(B(MetaMessage));
    let a = l.classes.load("[B")?;
    c.extend([
        W::StructNewDefault(v),
        W::LocalTee(idx),
        ctor(id, v, v, VECTOR, "()V", l)?,
        W::I32Const(255),
        W::I32Const(47),
        W::I32Const(0),
        W::ArrayNewFixed {
            array_type_index: a,
            array_size: 3,
        },
        W::I32Const(3),
        W::I32Const(0),
        W::StructNew(meta),
        W::I64Const(0),
        W::StructNew(e),
        W::LocalSet(idx + 1),
        W::LocalGet(idx),
        W::LocalGet(idx + 1),
        vector("add", ADD, l)?,
        W::Drop,
    ]);
    field(id, 2, 0, c);
    c.extend([
        W::LocalGet(idx),
        W::LocalGet(idx + 1),
        W::StructNew(t),
        W::LocalTee(idx),
        vector("add", ADD, l)?,
        W::Drop,
    ]);
    Ok(())
}
pub(super) fn emit<T: Read + Seek>(
    m: Method,
    id: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let Method(k, (n, d, _, _)) = m;
    if k == Track {
        return track(n, id, l, c);
    }
    match n {
        "<init>" => {
            for (i, value) in [0f32, 24., 25., 29.97, 30.].into_iter().enumerate() {
                c.extend([W::LocalGet(1), W::F32Const(value.into()), W::F32Ne]);
                if i != 0 {
                    c.push(W::I32And);
                }
            }
            check(INVALID, l, c);
            set(id, 0, W::LocalGet(1), c);
            set(id, 1, W::LocalGet(2), c);
            let v = l.builtin_instance(VECTOR);
            set(id, 2, W::StructNewDefault(v), c);
            field(id, 2, 0, c);
            c.push(ctor(id, v, v, VECTOR, "()V", l)?);
            if d == "(FII)V" {
                c.extend([
                    W::Block(E),
                    W::Loop(E),
                    W::LocalGet(3),
                    W::I32Const(0),
                    W::I32LeS,
                    W::BrIf(1),
                ]);
                create(id, 4, l, c)?;
                c.extend([
                    W::LocalGet(3),
                    W::I32Const(1),
                    W::I32Sub,
                    W::LocalSet(3),
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
                return Ok(vec![R, R]);
            }
        }
        "getDivisionType" => field(id, 0, 0, c),
        "getResolution" => field(id, 1, 0, c),
        "createTrack" => {
            create(id, 1, l, c)?;
            c.push(W::LocalGet(1));
            return Ok(vec![R, R]);
        }
        "deleteTrack" => {
            field(id, 2, 0, c);
            c.extend([W::LocalGet(1), vector("remove", ADD, l)?]);
        }
        "getPatchList" => c.extend([
            W::I32Const(0),
            W::ArrayNewDefault(l.classes.load("[Ljavax/sound/midi/Patch;")?),
        ]),
        "getTracks" => {
            field(id, 2, 0, c);
            c.extend([
                W::I32Const(0),
                W::ArrayNewDefault(l.classes.load("[Ljavax/sound/midi/Track;")?),
                vector("toArray", "([Ljava/lang/Object;)[Ljava/lang/Object;", l)?,
            ]);
        }
        "getTickLength" => {
            c.extend([W::Block(E), W::Loop(E), W::LocalGet(1)]);
            field(id, 2, 0, c);
            c.extend([vector("size", "()I", l)?, W::I32GeU, W::BrIf(1)]);
            field(id, 2, 0, c);
            c.extend([
                W::LocalGet(1),
                vector("get", GET, l)?,
                W::Call(call(B(Track), "ticks", "()J", l)?),
                W::LocalTee(3),
                W::LocalGet(2),
                W::I64GtS,
                W::If(E),
                W::LocalGet(3),
                W::LocalSet(2),
                W::End,
                W::LocalGet(1),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(1),
                W::Br(0),
                W::End,
                W::End,
                W::LocalGet(2),
            ]);
            return Ok(vec![I, J, J]);
        }
        "getMicrosecondLength" => return duration(id, None, false, l, c),
        _ => unreachable!(),
    }
    Ok(vec![])
}
fn track<T: Read + Seek>(
    n: &str,
    id: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let tick = call(B(MidiEvent), "getTick", "()J", l)?;
    let size = vector("size", "()I", l)?;
    match n {
        "size" => {
            field(id, 0, 0, c);
            c.push(size);
        }
        "get" => {
            field(id, 0, 0, c);
            c.extend([W::LocalGet(1), vector("get", GET, l)?]);
        }
        "remove" => {
            field(id, 0, 0, c);
            c.extend([W::LocalGet(1), vector("remove", ADD, l)?]);
        }
        "ticks" => {
            field(id, 0, 0, c);
            c.extend([
                size,
                W::LocalTee(1),
                W::I32Eqz,
                W::If(E),
                W::I64Const(0),
                W::Return,
                W::End,
            ]);
            field(id, 0, 0, c);
            c.extend([
                W::LocalGet(1),
                W::I32Const(1),
                W::I32Sub,
                vector("get", GET, l)?,
                W::Call(tick),
            ]);
            return Ok(vec![I]);
        }
        "add" => {
            c.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(E),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
            field(id, 0, 0, c);
            c.extend([
                W::LocalGet(1),
                vector("contains", ADD, l)?,
                W::If(E),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
            // Repair a removed end marker before inserting in stable tick order.
            field(id, 0, 0, c);
            field(id, 1, 0, c);
            c.extend([vector("contains", ADD, l)?, W::I32Eqz, W::If(E)]);
            field(id, 0, 0, c);
            field(id, 1, 0, c);
            c.extend([
                vector("add", ADD, l)?,
                W::Drop,
                W::End,
                W::LocalGet(1),
                W::Call(tick),
                W::LocalSet(3),
            ]);
            field(id, 1, 0, c);
            c.extend([W::Call(tick), W::LocalGet(3), W::I64LtS, W::If(E)]);
            field(id, 1, 0, c);
            c.extend([
                W::LocalGet(3),
                W::Call(call(B(MidiEvent), "setTick", "(J)V", l)?),
                W::End,
            ]);
            // An explicit End of Track changes the timestamp of the existing marker.
            let a = l.classes.load("[B")?;
            c.extend([
                W::LocalGet(1),
                W::Call(call(
                    B(MidiEvent),
                    "getMessage",
                    "()Ljavax/sound/midi/MidiMessage;",
                    l,
                )?),
                W::LocalTee(4),
                W::RefIsNull,
                W::I32Eqz,
                W::If(E),
                W::LocalGet(4),
                W::Call(call(B(MidiMessage), "getMessage", "()[B", l)?),
                W::LocalTee(4),
                cast(a),
                W::ArrayLen,
                W::I32Const(3),
                W::I32Eq,
                W::If(E),
            ]);
            for (i, b) in [255, 47, 0].into_iter().enumerate() {
                c.extend([
                    W::LocalGet(4),
                    cast(a),
                    W::I32Const(i as i32),
                    W::ArrayGetU(a),
                    W::I32Const(b),
                    W::I32Eq,
                ]);
                if i > 0 {
                    c.push(W::I32And);
                }
            }
            c.extend([W::If(E), W::I32Const(1), W::Return, W::End, W::End, W::End]);
            field(id, 0, 0, c);
            c.extend([
                size,
                W::I32Const(1),
                W::I32Sub,
                W::LocalSet(2),
                W::Block(E),
                W::Loop(E),
                W::LocalGet(2),
                W::I32Eqz,
                W::BrIf(1),
            ]);
            field(id, 0, 0, c);
            c.extend([
                W::LocalGet(2),
                W::I32Const(1),
                W::I32Sub,
                vector("get", GET, l)?,
                W::Call(tick),
                W::LocalGet(3),
                W::I64LeS,
                W::BrIf(1),
                W::LocalGet(2),
                W::I32Const(1),
                W::I32Sub,
                W::LocalSet(2),
                W::Br(0),
                W::End,
                W::End,
            ]);
            field(id, 0, 0, c);
            c.extend([
                W::LocalGet(2),
                W::LocalGet(1),
                vector("add", "(ILjava/lang/Object;)V", l)?,
                W::I32Const(1),
            ]);
            return Ok(vec![I, J, R]);
        }
        _ => unreachable!(),
    }
    Ok(vec![])
}

// SMPTE time bases have a fixed rate. With PPQ, only the first track
// supplies tempo changes. Each interval is truncated separately as on the JDK.
pub(super) fn duration<T: Read + Seek>(
    id: u32,
    sequencer: Option<u32>,
    tempo_only: bool,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    const END: u32 = 1;
    const TEMPO: u32 = 2;
    const LAST: u32 = 3;
    const MICROS: u32 = 4;
    const FIRST: u32 = 5;
    const INDEX: u32 = 6;
    const MSG: u32 = 7;
    const TICK: u32 = 8;
    let a = l.classes.load("[B")?;
    let seq = if let Some(device) = sequencer {
        field(device, 2, 0, c);
        c.extend([
            W::LocalTee(9),
            W::RefIsNull,
            W::If(E),
            if tempo_only {
                W::F32Const(500000f32.into())
            } else {
                W::I64Const(0)
            },
            W::Return,
            W::End,
        ]);
        field(device, 3, 0, c);
        c.push(W::LocalSet(END));
        9
    } else {
        c.extend([
            W::LocalGet(0),
            W::Call(call(B(Sequence), "getTickLength", "()J", l)?),
            W::LocalSet(END),
        ]);
        0
    };
    if !tempo_only {
        field(id, 0, seq, c);
        c.extend([
            W::F32Const(0f32.into()),
            W::F32Ne,
            W::If(E),
            W::LocalGet(END),
            W::F64ConvertI64S,
        ]);
        field(id, 0, seq, c);
        field(id, 1, seq, c);
        c.extend([
            W::F32ConvertI32S,
            W::F32Mul,
            W::F64PromoteF32,
            W::F64Div,
            W::F64Const(1e6f64.into()),
            W::F64Mul,
            W::I64TruncSatF64S,
            W::Return,
            W::End,
        ]);
    }
    c.extend([W::I32Const(500000), W::LocalSet(TEMPO)]);
    let interval = |to, c: &mut Code| {
        c.extend([
            W::LocalGet(MICROS),
            W::LocalGet(to),
            W::LocalGet(LAST),
            W::I64Sub,
            W::F64ConvertI64S,
            W::LocalGet(TEMPO),
            W::F64ConvertI32S,
            W::F64Mul,
        ]);
        field(id, 1, seq, c);
        c.extend([W::F64ConvertI32S, W::F64Div, W::I64TruncSatF64S, W::I64Add]);
    };
    field(id, 2, seq, c);
    c.extend([vector("size", "()I", l)?, W::If(E)]);
    field(id, 2, seq, c);
    c.extend([
        W::I32Const(0),
        vector("get", GET, l)?,
        W::LocalSet(FIRST),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(INDEX),
        W::LocalGet(FIRST),
        W::Call(call(B(Track), "size", "()I", l)?),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(FIRST),
        W::LocalGet(INDEX),
        W::Call(call(B(Track), "get", "(I)Ljavax/sound/midi/MidiEvent;", l)?),
        W::LocalTee(MSG),
        W::Call(call(B(MidiEvent), "getTick", "()J", l)?),
        W::LocalTee(TICK),
        W::LocalGet(END),
        W::I64GtS,
        W::BrIf(1),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::LocalGet(MSG),
        W::Call(call(
            B(MidiEvent),
            "getMessage",
            "()Ljavax/sound/midi/MidiMessage;",
            l,
        )?),
        W::LocalTee(MSG),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(MSG),
        W::Call(call(B(MidiMessage), "getLength", "()I", l)?),
        W::I32Const(6),
        W::I32Ne,
        W::BrIf(0),
        W::LocalGet(MSG),
        W::Call(call(B(MidiMessage), "getMessage", "()[B", l)?),
        W::LocalTee(MSG),
        cast(a),
        W::ArrayLen,
        W::I32Const(6),
        W::I32Ne,
        W::BrIf(0),
    ]);
    for (i, expect) in [255, 81, 3].into_iter().enumerate() {
        c.extend([
            W::LocalGet(MSG),
            cast(a),
            W::I32Const(i as i32),
            W::ArrayGetU(a),
            W::I32Const(expect),
            W::I32Ne,
            W::BrIf(0),
        ]);
    }
    interval(TICK, c);
    c.extend([
        W::I32WrapI64,
        W::I64ExtendI32S,
        W::LocalSet(MICROS),
        W::LocalGet(TICK),
        W::LocalSet(LAST),
    ]);
    for i in 3..6 {
        c.extend([
            W::LocalGet(MSG),
            cast(a),
            W::I32Const(i),
            W::ArrayGetU(a),
            W::I32Const((5 - i) * 8),
            W::I32Shl,
        ]);
        if i > 3 {
            c.push(W::I32Or);
        }
    }
    c.extend([W::LocalSet(TEMPO), W::Br(0), W::End, W::End, W::End]);
    if tempo_only {
        c.extend([W::LocalGet(TEMPO), W::F32ConvertI32S]);
    } else {
        interval(END, c);
    }
    let mut locals = vec![J, I, J, J, R, I, R, J];
    if sequencer.is_some() {
        locals.push(R);
    }
    Ok(locals)
}
