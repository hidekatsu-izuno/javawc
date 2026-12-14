//! Device-independent Java Sound MIDI messages, tracks and timing.
mod api;
mod bank;
mod message;
mod ports;
mod sequence;
mod smf;
mod system;
mod write;
use super::{
    Body, beans, collections,
    concat::word,
    documents::{cast, field, nonnull, throw, virtual_call as call},
    exceptions::{Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
};
use crate::java::classfile::{ABSTRACT, MethodRef};
use Builtin::Midi as B;
use Class::*;
use anyhow::{Context, Result};
pub(super) use api::Class;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
type Code = Vec<W<'static>>;
type Entry = (&'static str, &'static str, u16, &'static [&'static str]);
const R: ValType = PAYLOAD;
const I: ValType = ValType::I32;
const J: ValType = ValType::I64;
const F: ValType = ValType::F32;
const E: BlockType = BlockType::Empty;
const NIL: W<'static> = W::RefNull(NULL_REF);
const VECTOR: Builtin = Builtin::Collections(collections::Class::Vector);
const INVALID: Builtin = B(InvalidMidiDataException);
const UNAVAILABLE: Builtin = B(MidiUnavailableException);
impl Class {
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            MidiMessage => &[R, I],
            MetaMessage => &[I],
            MidiEvent => &[R, J],
            VoiceStatus => &[I; 6],
            Patch => &[I, I],
            SyncMode => &[R],
            Info => &[R; 4],
            Sequence => &[F, I, R],
            Track => &[R, R],
            MidiFileFormat => &[I, F, I, I, J, R],
            SfBank => &[R; 6],
            SfInstrument => &[I],
            SfResource => &[R, I, I, I],
            SoundbankResource => &[R; 3],
            Instrument => &[R],
            SoftwareReceiver => &[R, R, I],
            SoftwareTransmitter => &[R, R, R],
            SoftwareSynth => &[R, I, R, J, R, R],
            // Info, open, sequence, tick, tempo (MPQ), tempo factor, loop start/end/count, receivers and transmitters.
            SoftwareSequencer => &[R, I, R, J, F, F, J, J, I, R, R],
            _ => &[],
        }
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        match self {
            MidiMessage => vec![Builtin::Cloneable],
            MidiDevice | Receiver | Transmitter => vec![Builtin::AutoCloseable],
            MidiDeviceReceiver => vec![B(Receiver)],
            MidiDeviceTransmitter => vec![B(Transmitter)],
            Synthesizer | Sequencer => vec![B(MidiDevice)],
            SfBank => vec![B(Soundbank)],
            SoftwareReceiver => vec![B(MidiDeviceReceiver)],
            SoftwareTransmitter => vec![B(MidiDeviceTransmitter)],
            SoftwareSynth => vec![B(Synthesizer)],
            SoftwareSequencer => vec![B(Sequencer)],
            ControllerEventListener | MetaEventListener => {
                vec![Builtin::Beans(beans::Class::EventListener)]
            }
            _ => vec![],
        }
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            ShortMessage | MetaMessage | SysexMessage => B(MidiMessage),
            Instrument | SfResource => B(SoundbankResource),
            SfInstrument => B(Instrument),
            SfDrumPatch => B(Patch),
            MidiUnavailableException | InvalidMidiDataException => Builtin::Exception,
            _ => Builtin::Object,
        }
    }
}
pub(super) fn object_constants(k: Class) -> Option<&'static [&'static str]> {
    if k == SyncMode {
        Some(&["INTERNAL_CLOCK", "MIDI_SYNC", "MIDI_TIME_CODE", "NO_SYNC"])
    } else {
        None
    }
}
pub(super) fn emit_constant<T: Read + Seek>(
    k: Class,
    n: &str,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<()> {
    let value = match n {
        "INTERNAL_CLOCK" => "Internal Clock",
        "MIDI_SYNC" => "MIDI Sync",
        "MIDI_TIME_CODE" => "MIDI Time Code",
        "NO_SYNC" => "No Timing",
        _ => unreachable!(),
    };
    c.extend([
        W::Call(word(value, l)),
        W::StructNew(l.builtin_instance(B(k))),
    ]);
    Ok(())
}
pub(super) fn method_exceptions(owner: &str, n: &str, d: &str) -> &'static [&'static str] {
    Class::ALL
        .iter()
        .find(|k| k.name() == owner)
        .and_then(|k| Method::find(*k, n, d))
        .map_or(&[], |m| m.1.3)
}
#[derive(Clone, Copy)]
pub(super) struct Method(Class, Entry);
impl Method {
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        self.1.2
    }
    pub(super) fn signatures(owner: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        owner.api().iter().map(|e| (e.0, e.1))
    }
    pub(super) fn find(k: Class, n: &str, d: &str) -> Option<Self> {
        Some(Self(k, *k.api().iter().find(|e| e.0 == n && e.1 == d)?))
    }
    pub(super) fn emit<T: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<T>,
        mut code: Code,
    ) -> Result<Body> {
        let Self(k, (n, d, flags, _)) = self;
        let c = &mut code;
        let mut locals = vec![];
        match (k, n) {
            _ if flags & ABSTRACT != 0 => c.push(W::Unreachable),
            (ShortMessage | SysexMessage | MidiMessage | MetaMessage, _) => {
                locals = message::emit(self, id, l, c)?
            }
            (MidiSystem, "getSoundbank") | (SfBank | SfInstrument | SfResource, _) => {
                locals = bank::emit(self, id, l, c)?
            }
            (MidiSystem, "write") => locals = write::emit(self, id, l, c)?,
            (MidiSystem, "getSequence" | "getMidiFileFormat") => {
                locals = smf::read(self, id, l, c)?
            }
            (SoftwareReceiver | SoftwareTransmitter, _) => ports::endpoint(k, n, id, l, c)?,
            (Sequence | Track, _) => locals = sequence::emit(self, id, l, c)?,
            (
                MidiSystem | SoftwareSequencer | SoftwareSynth | MidiDeviceProvider
                | MidiFileWriter,
                _,
            ) if n != "<init>" => locals = system::emit(self, id, l, c)?,
            (MidiUnavailableException | InvalidMidiDataException, "<init>") => {
                let parent = l.classes.load_builtin(Builtin::Exception);
                c.push(W::LocalGet(0));
                if d != "()V" {
                    c.push(W::LocalGet(1));
                }
                c.push(ctor(id, parent, id, Builtin::Exception, d, l)?);
            }
            (MidiFileFormat, "<init>") => {
                for i in 0..5 {
                    set(id, i, W::LocalGet(i + 1), c);
                }
                let map = Builtin::by_name("java/util/HashMap").unwrap();
                let hash = l.builtin_instance(map);
                set(id, 5, W::StructNewDefault(hash), c);
                field(id, 5, 0, c);
                c.push(ctor(id, hash, hash, map, "()V", l)?);
                if d.contains("Map;") {
                    nonnull(6, l, c);
                    field(id, 5, 0, c);
                    c.extend([
                        W::LocalGet(6),
                        W::Call(call(map, "putAll", "(Ljava/util/Map;)V", l)?),
                    ]);
                }
            }
            (MidiFileFormat, "getProperty") => {
                field(id, 5, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(call(
                        Builtin::by_name("java/util/Map").unwrap(),
                        "get",
                        "(Ljava/lang/Object;)Ljava/lang/Object;",
                        l,
                    )?),
                ]);
            }
            (MidiFileFormat, "properties") => {
                field(id, 5, 0, c);
                c.push(W::Call(static_call(
                    id,
                    Builtin::by_name("java/util/Collections").unwrap(),
                    "unmodifiableMap",
                    "(Ljava/util/Map;)Ljava/util/Map;",
                    l,
                )?));
            }
            (MidiFileFormat, _) => field(
                id,
                match n {
                    "getType" => 0,
                    "getDivisionType" => 1,
                    "getResolution" => 2,
                    "getByteLength" => 3,
                    _ => 4,
                },
                0,
                c,
            ),
            (Info | SyncMode, "hashCode") => {
                let (method, _) = l.special_call(
                    id,
                    &MethodRef {
                        class: "java/lang/Object".into(),
                        name: n.into(),
                        descriptor: d.into(),
                    },
                    false,
                )?;
                c.extend([W::LocalGet(0), W::Call(method)]);
            }
            (Info | SyncMode, "equals") => c.extend([W::LocalGet(0), W::LocalGet(1), W::RefEq]),
            (Instrument, "<init>") => {
                for (i, p) in [1, 3, 4, 2].into_iter().enumerate() {
                    set(id, i as u32, W::LocalGet(p), c);
                }
            }
            (_, "<init>") => {
                for i in 0..k.fields().len() as u32 {
                    set(
                        id,
                        i,
                        if k == VoiceStatus {
                            W::I32Const(0)
                        } else {
                            W::LocalGet(i + 1)
                        },
                        c,
                    );
                }
            }
            (MidiEvent, "setTick") => set(id, 1, W::LocalGet(1), c),
            (MidiEvent, _) => field(id, u32::from(n == "getTick"), 0, c),
            (Patch, _) => field(id, u32::from(n == "getProgram"), 0, c),
            (Info | SyncMode, _) => field(
                id,
                match n {
                    "getVendor" => 1,
                    "getDescription" => 2,
                    "getVersion" => 3,
                    _ => 0,
                },
                0,
                c,
            ),
            (SoundbankResource, _) => field(
                id,
                match n {
                    "getName" => 1,
                    "getDataClass" => 2,
                    _ => 0,
                },
                0,
                c,
            ),
            (Instrument, "getPatch") => field(id, 3, 0, c),
            _ => unreachable!("unhandled MIDI {}.{n}", k.name()),
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn ctor<T: Read + Seek>(
    from: u32,
    id: u32,
    receiver: u32,
    b: Builtin,
    d: &str,
    l: &mut Linker<T>,
) -> Result<W<'static>> {
    Ok(W::Call(
        l.construct(
            from,
            &MethodRef {
                class: b.name().into(),
                name: "<init>".into(),
                descriptor: d.into(),
            },
            id,
            receiver,
        )?
        .context("MIDI constructor")?,
    ))
}
fn set(id: u32, f: u32, value: W<'static>, c: &mut Code) {
    c.extend([W::LocalGet(0), cast(id), value, put(id, f)]);
}
fn put(id: u32, f: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: id,
        field_index: f,
    }
}
fn check<T: Read + Seek>(b: Builtin, l: &mut Linker<T>, c: &mut Code) {
    c.push(W::If(E));
    throw(b, l, c);
    c.push(W::End);
}
fn vector<T: Read + Seek>(n: &str, d: &str, l: &mut Linker<T>) -> Result<W<'static>> {
    Ok(W::Call(call(VECTOR, n, d, l)?))
}
