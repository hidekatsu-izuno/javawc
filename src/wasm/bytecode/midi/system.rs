//! Headless software devices. No native MIDI ports or audio output device.
use super::*;
fn info<T: Read + Seek>(synth: bool, l: &mut Linker<T>, c: &mut Code) {
    for text in if synth {
        ["Gervill", "OpenJDK", "Software MIDI Synthesizer", "1.0"]
    } else {
        [
            "Real Time Sequencer",
            "Oracle Corporation",
            "Software sequencer",
            "Version 1.0",
        ]
    } {
        c.push(W::Call(word(text, l)));
    }
    c.push(W::StructNew(l.builtin_instance(B(Info))));
}
fn device<T: Read + Seek>(synth: bool, l: &mut Linker<T>, c: &mut Code) {
    c.extend([W::I32Const(0), NIL, W::I64Const(0)]);
    if !synth {
        c.extend([
            W::F32Const((-1f32).into()),
            W::F32Const(1f32.into()),
            W::I64Const(0),
            W::I64Const(-1),
            W::I32Const(0),
        ]);
    }
    c.extend([NIL, NIL]);
    c.extend([W::StructNew(l.builtin_instance(B(if synth {
        SoftwareSynth
    } else {
        SoftwareSequencer
    })))]);
}
fn unavailable<T: Read + Seek>(l: &mut Linker<T>, c: &mut Code) {
    let msg = W::Call(word("Can not open line", l));
    super::super::exceptions::throw_new_with_message(l.exception(UNAVAILABLE), msg, c);
}
pub(super) fn emit<T: Read + Seek>(
    m: Method,
    id: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let Method(k, (n, d, _, _)) = m;
    let synth = k == SoftwareSynth;
    match (k, n) {
        (MidiSystem, "getMidiDeviceInfo") => {
            info(true, l, c);
            info(false, l, c);
            c.push(W::ArrayNewFixed {
                array_type_index: l.classes.load("[Ljavax/sound/midi/MidiDevice$Info;")?,
                array_size: 2,
            });
        }
        (MidiSystem, "getMidiDevice") => {
            nonnull(0, l, c);
            for synth in [true, false] {
                c.extend([
                    W::LocalGet(0),
                    W::Call(call(B(Info), "getName", "()Ljava/lang/String;", l)?),
                    W::Call(word(
                        if synth {
                            "Gervill"
                        } else {
                            "Real Time Sequencer"
                        },
                        l,
                    )),
                    W::Call(call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?),
                    W::If(E),
                    W::LocalGet(0),
                ]);
                device(synth, l, c);
                c.extend([W::Return, W::End]);
            }
            throw(Builtin::IllegalArgumentException, l, c);
        }
        (MidiSystem, "getSynthesizer") => {
            info(true, l, c);
            device(true, l, c);
        }
        (MidiSystem, "getSequencer") => {
            if d.starts_with("(Z") {
                c.extend([W::LocalGet(0), W::If(E)]);
                unavailable(l, c);
                c.push(W::End);
            } else {
                unavailable(l, c);
                return Ok(vec![]);
            }
            info(false, l, c);
            device(false, l, c);
        }
        (MidiSystem, "getMidiFileTypes" | "isFileTypeSupported") => {
            let array = l.classes.load("[I")?;
            let types = n == "getMidiFileTypes";
            if d.contains("Sequence") {
                let local = if types { 0 } else { 1 };
                nonnull(local, l, c);
                c.extend([
                    W::LocalGet(local),
                    W::Call(call(
                        B(Sequence),
                        "getTracks",
                        "()[Ljavax/sound/midi/Track;",
                        l,
                    )?),
                    cast(l.classes.load("[Ljavax/sound/midi/Track;")?),
                    W::ArrayLen,
                    W::I32Const(1),
                    W::I32Ne,
                    W::If(E),
                ]);
                if types {
                    c.extend([
                        W::I32Const(1),
                        W::ArrayNewFixed {
                            array_type_index: array,
                            array_size: 1,
                        },
                    ]);
                } else {
                    c.extend([W::LocalGet(0), W::I32Const(1), W::I32Eq]);
                }
                c.extend([W::Return, W::End]);
            }
            if types {
                c.extend([
                    W::I32Const(0),
                    W::I32Const(1),
                    W::ArrayNewFixed {
                        array_type_index: array,
                        array_size: 2,
                    },
                ]);
            } else {
                c.extend([W::LocalGet(0), W::I32Const(1), W::I32LeU]);
            }
        }
        (MidiDeviceProvider | MidiFileWriter, _) => {
            let devices = k == MidiDeviceProvider;
            let sequence = d.contains("Sequence");
            let (name, desc, arr) = if devices {
                (
                    "getDeviceInfo",
                    "()[Ljavax/sound/midi/MidiDevice$Info;",
                    "[Ljavax/sound/midi/MidiDevice$Info;",
                )
            } else if sequence {
                ("getMidiFileTypes", "(Ljavax/sound/midi/Sequence;)[I", "[I")
            } else {
                ("getMidiFileTypes", "()[I", "[I")
            };
            let a = l.classes.load(arr)?;
            let local = if sequence { 3 } else { 2 };
            c.push(W::LocalGet(0));
            if sequence {
                c.push(W::LocalGet(2));
            }
            c.extend([
                W::Call(call(B(k), name, desc, l)?),
                W::LocalSet(local),
                W::Block(E),
                W::Loop(E),
                W::LocalGet(local + 1),
                W::LocalGet(local),
                cast(a),
                W::ArrayLen,
                W::I32GeU,
                W::BrIf(1),
                W::LocalGet(local),
                cast(a),
                W::LocalGet(local + 1),
                W::ArrayGet(a),
                W::LocalGet(1),
                if devices { W::RefEq } else { W::I32Eq },
                W::If(E),
                W::I32Const(1),
                W::Return,
                W::End,
                W::LocalGet(local + 1),
                W::I32Const(1),
                W::I32Add,
                W::LocalSet(local + 1),
                W::Br(0),
                W::End,
                W::End,
                W::I32Const(0),
            ]);
            return Ok(vec![R, I]);
        }
        (_, "getDeviceInfo") => field(id, 0, 0, c),
        (_, "open") if synth => unavailable(l, c),
        (_, "open") => {
            field(id, 1, 0, c);
            c.extend([W::If(E), W::Return, W::End]);
            set(id, 1, W::I32Const(1), c);
            field(id, 2, 0, c);
            c.extend([W::RefIsNull, W::I32Eqz, W::If(E)]);
            set(id, 4, W::F32Const(0f32.into()), c);
            set(id, 5, W::F32Const(1f32.into()), c);
            c.push(W::End);
        }
        (_, "close") => {
            if !synth {
                field(id, 1, 0, c);
                c.push(W::If(E));
                ports::disconnect(id, l, c)?;
                set(id, 2, NIL, c);
                set(id, 3, W::I64Const(0), c);
                set(id, 4, W::F32Const((-1f32).into()), c);
                set(id, 5, W::F32Const(1f32.into()), c);
                reset_loop(id, c);
                c.push(W::End);
            }
            set(id, 1, W::I32Const(0), c)
        }
        (_, "isOpen") => field(id, 1, 0, c),
        (_, "getMaxReceivers") => c.push(W::I32Const(-1)),
        (_, "getMaxTransmitters") => c.push(W::I32Const(if synth { 0 } else { -1 })),
        (MidiSystem, "getTransmitter") => throw(UNAVAILABLE, l, c),
        (SoftwareSynth, "getTransmitter") => {
            let msg = W::Call(word("No transmitter available", l));
            super::super::exceptions::throw_new_with_message(l.exception(UNAVAILABLE), msg, c);
        }
        (MidiSystem, "getReceiver") => unavailable(l, c),
        (_, "getReceiver" | "getTransmitter" | "getReceivers" | "getTransmitters") => {
            return ports::acquire(synth, n, id, l, c);
        }
        (_, "getMaxPolyphony") => c.push(W::I32Const(64)),
        (_, "getLatency") => c.push(W::I64Const(200000)),
        (_, "getMicrosecondPosition") if synth => c.push(W::I64Const(0)),
        (_, "getMicrosecondPosition") => {
            return sequence::duration(l.builtin_instance(B(Sequence)), Some(id), false, l, c);
        }
        (_, "getSequence") => field(id, 2, 0, c),
        (_, "setMasterSyncMode" | "setSlaveSyncMode") => {}
        (
            _,
            "getMasterSyncMode" | "getSlaveSyncMode" | "getMasterSyncModes" | "getSlaveSyncModes",
        ) => {
            let name = if n.starts_with("getMaster") {
                "INTERNAL_CLOCK"
            } else {
                "NO_SYNC"
            };
            let mode = l.classes.load_builtin(B(SyncMode));
            c.extend([
                W::Call(l.initialize(mode)),
                W::GlobalGet(l.object_constant(B(SyncMode), name).index),
            ]);
            if n.ends_with('s') {
                c.push(W::ArrayNewFixed {
                    array_type_index: l.classes.load("[Ljavax/sound/midi/Sequencer$SyncMode;")?,
                    array_size: 1,
                });
            }
        }
        (_, "setSequence") => {
            if d == "(Ljava/io/InputStream;)V" {
                c.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(E),
                    W::LocalGet(1),
                    W::Call(static_call(
                        id,
                        B(MidiSystem),
                        "getSequence",
                        "(Ljava/io/InputStream;)Ljavax/sound/midi/Sequence;",
                        l,
                    )?),
                    W::LocalSet(1),
                    W::End,
                ]);
            }
            field(id, 2, 0, c);
            c.extend([
                W::LocalGet(1),
                W::RefEq,
                W::If(E),
                W::Return,
                W::End,
                W::LocalGet(1),
                W::RefIsNull,
                W::If(E),
            ]);
            field(id, 1, 0, c);
            c.push(W::I32Eqz);
            check(Builtin::IllegalStateException, l, c);
            // Detaching the sequence caches the tempo at the last position.
            c.extend([
                W::LocalGet(0),
                cast(id),
                W::LocalGet(0),
                W::Call(call(B(Sequencer), "getTempoInMPQ", "()F", l)?),
                put(id, 4),
            ]);
            reset_loop(id, c);
            c.push(W::End);
            set(id, 2, W::LocalGet(1), c);
            set(id, 3, W::I64Const(0), c);
        }
        (_, "getTickPosition") => field(id, 3, 0, c),
        (_, "setTickPosition") => {
            field(id, 1, 0, c);
            field(id, 2, 0, c);
            c.extend([
                W::RefIsNull,
                W::I32Eqz,
                W::I32And,
                W::LocalGet(1),
                W::I64Const(0),
                W::I64GeS,
                W::I32And,
                W::If(E),
            ]);
            set(id, 3, W::LocalGet(1), c);
            set(id, 4, W::F32Const((-1f32).into()), c);
            c.push(W::End);
        }
        (_, "getTickLength" | "getMicrosecondLength") => {
            field(id, 2, 0, c);
            c.extend([W::RefIsNull, W::If(E), W::I64Const(0), W::Return, W::End]);
            field(id, 2, 0, c);
            c.push(W::Call(call(B(Sequence), n, d, l)?));
        }
        (_, "getTempoInBPM") => {
            c.extend([
                W::F32Const(60000000f32.into()),
                W::LocalGet(0),
                W::Call(call(B(Sequencer), "getTempoInMPQ", "()F", l)?),
                W::LocalTee(1),
                W::F32Const(0f32.into()),
                W::F32Le,
                W::If(BlockType::Result(F)),
                W::F32Const(1f32.into()),
                W::Else,
                W::LocalGet(1),
                W::End,
                W::F32Div,
            ]);
            return Ok(vec![F]);
        }
        (_, "getTempoInMPQ") => {
            field(id, 4, 0, c);
            c.extend([W::F32Const((-1f32).into()), W::F32Ne, W::If(E)]);
            field(id, 4, 0, c);
            c.extend([W::Return, W::End]);
            return sequence::duration(l.builtin_instance(B(Sequence)), Some(id), true, l, c);
        }
        (_, "getTempoFactor") => field(id, 5, 0, c),
        (_, "setTempoInBPM" | "setTempoInMPQ" | "setTempoFactor") => {
            c.extend([W::LocalGet(1), W::F32Const(0f32.into()), W::F32Le, W::If(E)]);
            if n == "setTempoFactor" {
                c.push(W::Return);
            } else {
                c.extend([W::F32Const(1f32.into()), W::LocalSet(1)]);
            }
            c.push(W::End);
            if n == "setTempoInBPM" {
                c.extend([
                    W::F32Const(60000000f32.into()),
                    W::LocalGet(1),
                    W::F32Div,
                    W::LocalSet(1),
                ]);
            }
            set(
                id,
                if n == "setTempoFactor" { 5 } else { 4 },
                W::LocalGet(1),
                c,
            );
        }
        (_, "getLoopStartPoint") => field(id, 6, 0, c),
        (_, "getLoopEndPoint") => field(id, 7, 0, c),
        (_, "getLoopCount") => field(id, 8, 0, c),
        (_, "setLoopCount") => {
            c.extend([W::LocalGet(1), W::I32Const(-1), W::I32LtS]);
            check(Builtin::IllegalArgumentException, l, c);
            set(id, 8, W::LocalGet(1), c);
        }
        (_, "setLoopStartPoint" | "setLoopEndPoint") => {
            let start = n == "setLoopStartPoint";
            c.extend([
                W::LocalGet(1),
                W::LocalGet(0),
                W::Call(call(B(Sequencer), "getTickLength", "()J", l)?),
                W::I64GtS,
                W::LocalGet(1),
                W::I64Const(if start { 0 } else { -1 }),
                W::I64LtS,
                W::I32Or,
            ]);
            field(id, if start { 7 } else { 6 }, 0, c);
            c.extend([W::LocalGet(1), if start { W::I64LtS } else { W::I64GtS }]);
            if start {
                field(id, 7, 0, c);
            } else {
                c.push(W::LocalGet(1));
            }
            c.extend([W::I64Const(-1), W::I64Ne, W::I32And, W::I32Or]);
            check(Builtin::IllegalArgumentException, l, c);
            set(id, if start { 6 } else { 7 }, W::LocalGet(1), c);
        }
        (_, "isRunning" | "isRecording") => c.push(W::I32Const(0)),
        _ => unreachable!("MIDI system method {n}"),
    }
    Ok(vec![])
}

fn reset_loop(id: u32, c: &mut Code) {
    set(id, 6, W::I64Const(0), c);
    set(id, 7, W::I64Const(-1), c);
    set(id, 8, W::I32Const(0), c);
}
