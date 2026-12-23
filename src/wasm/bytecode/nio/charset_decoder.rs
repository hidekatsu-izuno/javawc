//! CharsetDecoder state and decoding over the current ByteBuffer window.

mod step;

use self::step::{FLUSH, SIGNATURE};

use std::io::{Read, Seek};

use anyhow::Result;
use encoding_rs::java::iso2022::auto;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, FINAL, PUBLIC},
    wasm::archive_runtime::{Import, charset_decoder as abi, charset_encoder as coder},
};

use super::{Class as Nio, Layout, POSITION, custom_coder};
use crate::wasm::bytecode::{
    arrays::ARRAY_HEAP,
    concat::word,
    documents::{cast, field, nonnull, throw},
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::Linker,
};

const CHARSET: u32 = 0;
const REPLACEMENT: u32 = 1;
const MALFORMED: u32 = 2;
const UNMAPPABLE: u32 = 3;
const KIND: u32 = 4;
const AVERAGE: u32 = 5;
const REVISION: u32 = 6;
const PHASE: u32 = 7;
const ORDER: u32 = 8;
const MAX: u32 = 9;
const ACTION_NAME: u32 = 0;
const ACTION_CODE: u32 = 1;
const DECODER: &str = "()Ljava/nio/charset/CharsetDecoder;";
const ACTION: &str = "()Ljava/nio/charset/CodingErrorAction;";
const CHANGE: &str = "(Ljava/nio/charset/CodingErrorAction;)Ljava/nio/charset/CharsetDecoder;";
const STRING: &str = "()Ljava/lang/String;";

/// Consume a Charset and leave its decoder configured like InputStreamReader.
pub(in crate::wasm::bytecode) fn replacing_decoder<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::bytecode::documents::{Class as Document, virtual_call};
    let replace = linker.object_constant(Class::Action.builtin(), "REPLACE");
    code.extend([
        W::Call(virtual_call(
            Builtin::Document(Document::Charset),
            "newDecoder",
            "()Ljava/nio/charset/CharsetDecoder;",
            linker,
        )?),
        W::Call(linker.initialize(replace.owner)),
    ]);
    for name in ["onMalformedInput", "onUnmappableCharacter"] {
        code.extend([
            W::GlobalGet(replace.index),
            W::Call(virtual_call(
                Class::Decoder.builtin(),
                name,
                CHANGE,
                linker,
            )?),
        ]);
    }
    Ok(())
}

pub(in crate::wasm::bytecode) const ACTIONS: &[&str] = &["IGNORE", "REPLACE", "REPORT"];

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Class {
    Decoder,
    Action,
    Utf8,
    Cesu8,
    Iscii,
    IsoJp,
    IsoKr,
    JisAuto,
    IsoCn,
    Utf16,
    Utf16Be,
    Utf16Le,
    Utf16LeBom,
    Utf32,
    Ascii,
    Latin1,
    SingleByte,
    Jis,
    EucSimple,
    EucSimpleLegacy,
    JisLegacy,
    Host,
    HostLegacy,
    Gb18030,
    Gb18030Legacy,
    EucTw,
    EucTwLegacy,
    Ibm964,
    Ibm33722,
    Ibm29626C,
    EucOpen,
    EucJp,
    EucLinux,
    DoubleByte,
}

use Class::*;

impl Class {
    pub(super) fn name(self) -> &'static str {
        match self {
            Decoder => "java/nio/charset/CharsetDecoder",
            Action => "java/nio/charset/CodingErrorAction",
            Utf8 => "sun/nio/cs/UTF_8$Decoder",
            Cesu8 => "sun/nio/cs/CESU_8$Decoder",
            Iscii => "sun/nio/cs/ext/ISCII91$Decoder",
            IsoJp => "sun/nio/cs/ext/ISO2022_JP$Decoder",
            JisAuto => "sun/nio/cs/ext/JISAutoDetect$Decoder",
            IsoCn => "sun/nio/cs/ext/ISO2022_CN$Decoder",
            IsoKr => "sun/nio/cs/ext/ISO2022_KR$Decoder",
            Utf16 => "sun/nio/cs/UTF_16$Decoder",
            Utf16Be => "sun/nio/cs/UTF_16BE$Decoder",
            Utf32 => "sun/nio/cs/UTF_32Coder$Decoder",
            Utf16Le => "sun/nio/cs/UTF_16LE$Decoder",
            Utf16LeBom => "sun/nio/cs/UTF_16LE_BOM$Decoder",
            Ascii => "sun/nio/cs/US_ASCII$Decoder",
            Latin1 => "sun/nio/cs/ISO_8859_1$Decoder",
            SingleByte => "sun/nio/cs/SingleByte$Decoder",
            Jis => "sun/nio/cs/DoubleByte$Decoder_DBCSONLY",
            Gb18030 => "sun/nio/cs/GB18030$Decoder",
            EucSimple => "sun/nio/cs/DoubleByte$Decoder_EUC_SIM",
            EucSimpleLegacy => "sun/nio/cs/ext/DoubleByte$Decoder_EUC_SIM",
            Host => "sun/nio/cs/DoubleByte$Decoder_EBCDIC",
            HostLegacy => "sun/nio/cs/ext/DoubleByte$Decoder_EBCDIC",
            JisLegacy => "sun/nio/cs/ext/DoubleByte$Decoder_DBCSONLY",
            Gb18030Legacy => "sun/nio/cs/ext/GB18030$Decoder",
            EucTw => "sun/nio/cs/EUC_TW$Decoder",
            EucTwLegacy => "sun/nio/cs/ext/EUC_TW$Decoder",
            Ibm964 => "sun/nio/cs/ext/IBM964$Decoder",
            Ibm33722 => "sun/nio/cs/ext/IBM33722$Decoder",
            Ibm29626C => "sun/nio/cs/ext/IBM29626C$Decoder",
            EucOpen => "sun/nio/cs/ext/EUC_JP_Open$Decoder",
            EucJp => "sun/nio/cs/EUC_JP$Decoder",
            EucLinux => "sun/nio/cs/EUC_JP_LINUX$Decoder",
            DoubleByte => "sun/nio/cs/DoubleByte$Decoder",
        }
    }

    const fn builtin(self) -> Builtin {
        Builtin::Nio(Nio::Decoder(self))
    }

    pub(super) fn parent(self) -> Builtin {
        match self {
            Decoder | Action => Builtin::Object,
            _ => Decoder.builtin(),
        }
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Decoder => PUBLIC | ABSTRACT,
            Action => PUBLIC | FINAL,
            _ => FINAL,
        }
    }

    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            Decoder => &[
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::F32,
                ValType::I32,
                ValType::I32,
                ValType::I32,
                ValType::F32,
            ],
            Action => &[PAYLOAD, ValType::I32],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    ActionName,
    Field(u32),
    Configure(u32),
    Replacement,
    Decode,
    DecodeStep,
    Flush,
    Max,
    Reset,
    AutoDetect,
    Detected(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, desc => Self;
        (Action, "toString", STRING) => Self::ActionName,
        (Decoder, "charset", "()Ljava/nio/charset/Charset;") => Self::Field(CHARSET),
        (Decoder, "replacement", STRING) => Self::Field(REPLACEMENT),
        (Decoder, "malformedInputAction", ACTION) => Self::Field(MALFORMED),
        (Decoder, "unmappableCharacterAction", ACTION) => Self::Field(UNMAPPABLE),
        (Decoder, "onMalformedInput", CHANGE) => Self::Configure(MALFORMED),
        (Decoder, "onUnmappableCharacter", CHANGE) => Self::Configure(UNMAPPABLE),
        (Decoder, "replaceWith", "(Ljava/lang/String;)Ljava/nio/charset/CharsetDecoder;") => Self::Replacement,
        (Decoder, "averageCharsPerByte", "()F") => Self::Field(AVERAGE),
        (Decoder, "maxCharsPerByte", "()F") => Self::Max,
        (Decoder, "reset", DECODER) => Self::Reset,
        (Decoder, "isAutoDetecting", "()Z") => Self::AutoDetect,
        (Decoder, "isCharsetDetected", "()Z") => Self::Detected(false),
        (Decoder, "detectedCharset", "()Ljava/nio/charset/Charset;") => Self::Detected(true),
        (Decoder, "decode", "(Ljava/nio/ByteBuffer;)Ljava/nio/CharBuffer;") => Self::Decode,
        (Decoder, "decode", SIGNATURE) => Self::DecodeStep,
        (Decoder, "flush", FLUSH) => Self::Flush,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::ActionName
            | Self::Field(MALFORMED)
            | Self::Field(UNMAPPABLE)
            | Self::AutoDetect
            | Self::Detected(_) => 0,
            _ => FINAL,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        layout: Layout,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::ActionName => field(class, ACTION_NAME, 0, code),
            Self::Field(slot) => field(class, slot, 0, code),
            Self::Configure(slot) => {
                code.extend([W::LocalGet(1), W::RefIsNull]);
                reject(
                    Builtin::IllegalArgumentException,
                    "Null action",
                    linker,
                    code,
                );
                put_field(class, slot, code);
                custom_coder::hook(class, slot, linker, code)?;
            }
            Self::Replacement => {
                code.extend([W::LocalGet(1), W::RefIsNull]);
                reject(
                    Builtin::IllegalArgumentException,
                    "Null replacement",
                    linker,
                    code,
                );
                chars(1, linker, code);
                code.extend([W::ArrayLen, W::I32Eqz]);
                reject(
                    Builtin::IllegalArgumentException,
                    "Empty replacement",
                    linker,
                    code,
                );
                chars(1, linker, code);
                code.extend([W::ArrayLen, W::F32ConvertI32U]);
                field(class, MAX, 0, code);
                code.push(W::F32Gt);
                reject(
                    Builtin::IllegalArgumentException,
                    "Replacement too long",
                    linker,
                    code,
                );
                put_field(class, REPLACEMENT, code);
                custom_coder::hook(class, REPLACEMENT, linker, code)?;
            }
            Self::Decode => return decode(class, layout, linker, code),
            Self::DecodeStep => return step::decode(class, layout, linker, code),
            Self::Flush => return step::flush(class, linker, code),
            Self::Reset => {
                custom_coder::hook(class, 0, linker, code)?;
                reset(class, code);
                code.push(W::LocalGet(0));
            }
            Self::Max => field(class, MAX, 0, code),
            Self::AutoDetect => {
                field(class, KIND, 0, code);
                code.extend([W::I32Const(auto::AUTO), W::I32Eq]);
            }
            Self::Detected(name) => {
                field(class, KIND, 0, code);
                code.extend([W::I32Const(auto::AUTO), W::I32Ne, W::If(BlockType::Empty)]);
                throw(Builtin::UnsupportedOperationException, linker, code);
                code.push(W::End);
                field(class, ORDER, 0, code);
                code.push(W::I32Eqz);
                if !name {
                    code.push(W::I32Eqz);
                } else {
                    reject(
                        Builtin::IllegalStateException,
                        "charset not yet detected",
                        linker,
                        code,
                    );
                    // The running host records the platform-specific Shift_JIS
                    // variant. A precompiled Wasm can run on another OS.
                    code.push(W::Block(BlockType::Result(PAYLOAD)));
                    for (tag, label) in [
                        (auto::WINDOWS, "windows-31j"),
                        (auto::SJIS, "Shift_JIS"),
                        (auto::EUC, "EUC-JP"),
                    ] {
                        field(class, ORDER, 0, code);
                        code.extend([
                            W::I32Const(i32::from(tag)),
                            W::I32Eq,
                            W::If(BlockType::Empty),
                            W::Call(word(label, linker)),
                            W::Br(1),
                            W::End,
                        ]);
                    }
                    code.extend([
                        W::Call(word("ISO-2022-JP", linker)),
                        W::End,
                        W::Call(static_call(
                            class,
                            Builtin::Document(crate::wasm::bytecode::documents::Class::Charset),
                            "forName",
                            "(Ljava/lang/String;)Ljava/nio/charset/Charset;",
                            linker,
                        )?),
                    ]);
                }
            }
        }
        Ok(Vec::new())
    }
}

pub(in crate::wasm::bytecode) fn create<R: Read + Seek>(
    charset: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    let string = linker.runtime_string();
    field(charset, 0, 0, code);
    string_chars(string, code);
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::CharsetKindFor)),
        W::LocalSet(1),
    ]);
    let report = linker.object_constant(Action.builtin(), "REPORT");
    code.extend([
        W::Call(linker.initialize(report.owner)),
        W::GlobalGet(report.index),
        W::LocalSet(2),
    ]);
    let replacement = word("\u{fffd}", linker);
    for (kind, class) in [
        (abi::UTF8, Utf8),
        (abi::CESU8, Cesu8),
        (abi::ISCII, Iscii),
        (encoding_rs::java::iso2022::JP, IsoJp),
        (encoding_rs::java::iso2022::JP2, IsoJp),
        (encoding_rs::java::iso2022::WIN, IsoJp),
        (encoding_rs::java::iso2022::WIN8, IsoJp),
        (encoding_rs::java::iso2022::MS20, IsoJp),
        (encoding_rs::java::iso2022::MS21, IsoJp),
        (auto::AUTO, JisAuto),
        (encoding_rs::java::iso2022::CN, IsoCn),
        (encoding_rs::java::iso2022::CN_GB, IsoCn),
        (encoding_rs::java::iso2022::CN_CNS, IsoCn),
        (encoding_rs::java::iso2022::KR, IsoKr),
        (abi::UTF16, Utf16),
        (abi::UTF16_BE, Utf16Be),
        (abi::UTF32, Utf32),
        (abi::UTF32_BE, Utf32),
        (abi::UTF32_LE, Utf32),
        (abi::UTF32_LE_BOM, Utf32),
        (abi::UTF32_BE_BOM, Utf32),
        (abi::UTF16_LE, Utf16Le),
        (abi::UTF16_LE_BOM, Utf16LeBom),
        (abi::ASCII, Ascii),
        (abi::LATIN1, Latin1),
        (
            encoding_rs::java::host::FIRST,
            if linker.classes.target_release() == 8 {
                JisLegacy
            } else {
                Jis
            },
        ),
        (
            encoding_rs::java::host::MIXED,
            if linker.classes.target_release() == 8 {
                HostLegacy
            } else {
                Host
            },
        ),
        (abi::JIS0208, Jis),
        (abi::IBM970_8, EucSimpleLegacy),
        (abi::IBM970, EucSimple),
        (abi::IBM1383_8, EucSimpleLegacy),
        (abi::IBM1383, EucSimple),
        (abi::JIS0208_8, JisLegacy),
        (abi::JIS0212, Jis),
        (abi::JIS0212_8, JisLegacy),
        (
            abi::GB18030,
            if linker.classes.target_release() == 8 {
                Gb18030Legacy
            } else {
                Gb18030
            },
        ),
        (
            abi::EUC_TW,
            if linker.classes.target_release() == 8 {
                EucTwLegacy
            } else {
                EucTw
            },
        ),
        (abi::IBM964, Ibm964),
        (abi::IBM33722, Ibm33722),
        (abi::IBM29626C, Ibm29626C),
        (abi::hkscs::FIRST, DoubleByte),
        (abi::EUC_OPEN, EucOpen),
        (abi::EUC_JP, EucJp),
        (abi::EUC_LINUX, EucLinux),
        (abi::DOUBLE_BYTE, DoubleByte),
        (abi::WINDOWS_1252, SingleByte),
    ] {
        code.extend([
            W::LocalGet(1),
            W::I32Const(kind),
            if matches!(
                kind,
                encoding_rs::java::host::FIRST | encoding_rs::java::host::MIXED
            ) {
                W::I32GeS
            } else if matches!(kind, abi::DOUBLE_BYTE | abi::EUC_OPEN | abi::hkscs::FIRST) {
                W::I32GeS
            } else {
                W::I32Eq
            },
        ]);
        if matches!(
            kind,
            encoding_rs::java::host::FIRST | encoding_rs::java::host::MIXED
        ) {
            let end = if kind == encoding_rs::java::host::FIRST {
                encoding_rs::java::host::MIXED - 1
            } else {
                encoding_rs::java::host::LAST
            };
            code.extend([W::LocalGet(1), W::I32Const(end), W::I32LeS, W::I32And]);
        }
        if kind == abi::WINDOWS_1252 {
            code.extend([
                W::LocalGet(1),
                W::I32Const(abi::SINGLE_BYTE),
                W::I32GeS,
                W::I32Or,
            ]);
        }
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(replacement),
            W::LocalGet(2),
            W::LocalGet(2),
            W::LocalGet(1),
            W::F32Const(abi::average(kind).into()),
            W::I32Const(0),
            W::I32Const(coder::RESET),
            W::I32Const(0),
            W::F32Const(
                if matches!(kind, abi::GB18030 | abi::EUC_TW) {
                    2.0
                } else {
                    1.0
                }
                .into(),
            ),
            W::StructNew(linker.builtin_instance(class.builtin())),
            W::Return,
            W::End,
        ]);
    }
    throw(Builtin::UnsupportedOperationException, linker, code);
    vec![ValType::I32, PAYLOAD]
}

fn decode<R: Read + Seek>(
    class: u32,
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OUTPUT: u32 = 2;
    const CONSUMED: u32 = 3;
    const STATUS: u32 = 4;
    const WRITTEN: u32 = 5;
    const THROWABLE: u32 = 6;
    let release = linker.classes.target_release();
    if release >= 17 {
        let name = if release == 17 { "<parameter1>" } else { "in" };
        code.extend([W::LocalGet(1), W::RefIsNull]);
        reject(
            Builtin::NullPointerException,
            &format!(
                "Cannot invoke \"java.nio.ByteBuffer.remaining()\" because \"{name}\" is null"
            ),
            linker,
            code,
        );
    } else {
        nonnull(1, linker, code);
    }
    // JISAutoDetect exposes the selected codec after one-shot decoding.
    // ISCII may still hold context after reset. Use the incremental
    // decoder and flush even for a single decode(ByteBuffer) call.
    field(class, KIND, 0, code);
    code.extend([W::I32Const(custom_coder::CUSTOM), W::I32Eq]);
    field(class, KIND, 0, code);
    code.extend([W::I32Const(abi::ISCII), W::I32Eq, W::I32Or]);
    field(class, KIND, 0, code);
    code.extend([
        W::I32Const(auto::AUTO),
        W::I32Eq,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    let extra = super::charset_encoder::complete(class, true, linker, code)?;
    code.extend([W::Return, W::End]);
    layout.remaining(1, code);
    code.push(W::If(BlockType::Empty));
    reset(class, code);
    set_slot(class, PHASE, W::I32Const(coder::END), code);
    code.push(W::End);
    layout.positioned_contents(1, code);
    layout.remaining(1, code);
    field(class, KIND, 0, code);
    let string = linker.runtime_string();
    field(class, REPLACEMENT, 0, code);
    string_chars(string, code);
    action_codes(class, linker, code);
    code.extend([
        W::Call(linker.import(Import::CharsetDecoderDecode)),
        W::LocalSet(WRITTEN),
        W::LocalSet(STATUS),
        W::LocalSet(CONSUMED),
        W::LocalSet(OUTPUT),
    ]);
    layout.set(1, POSITION, code, |code| {
        layout.get(1, POSITION, code);
        code.extend([W::LocalGet(CONSUMED), W::I32Add]);
    });
    code.extend([W::LocalGet(STATUS), W::If(BlockType::Empty)]);
    exceptions::io::coding_error(class, STATUS, THROWABLE, linker, code)?;
    code.extend([W::End, W::LocalGet(CONSUMED), W::If(BlockType::Empty)]);
    set_slot(class, PHASE, W::I32Const(coder::FLUSHED), code);
    code.extend([
        W::End,
        W::LocalGet(OUTPUT),
        W::I32Const(0),
        W::LocalGet(WRITTEN),
        W::Call(static_call(
            class,
            Builtin::Nio(Nio::CharBuffer),
            "wrap",
            "([CII)Ljava/nio/CharBuffer;",
            linker,
        )?),
    ]);
    let mut locals = vec![
        ValType::Ref(wasm_encoder::RefType {
            nullable: true,
            heap_type: ARRAY_HEAP,
        }),
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ];
    locals.extend(extra);
    Ok(locals)
}

fn put_field(class: u32, slot: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(1),
        W::StructSet {
            struct_type_index: class,
            field_index: slot,
        },
        W::LocalGet(0),
    ]);
}

pub(in crate::wasm::bytecode) fn is_auto_reader<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let decoder = linker.classes.load_builtin(Decoder.builtin());
    field(decoder, KIND, local, code);
    code.extend([W::I32Const(auto::AUTO), W::I32Eq]);
}

pub(in crate::wasm::bytecode) fn begin_custom_reader<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let decoder = linker.classes.load_builtin(Decoder.builtin());
    field(decoder, KIND, local, code);
    code.extend([W::I32Const(custom_coder::CUSTOM), W::I32Eq]);
    is_auto_reader(local, linker, code);
    code.extend([W::I32Or, W::If(BlockType::Empty)]);
}

pub(in crate::wasm::bytecode) fn reader_charset<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let decoder = linker.classes.load_builtin(Decoder.builtin());
    field(decoder, CHARSET, local, code);
}

fn reset(class: u32, code: &mut Vec<W<'static>>) {
    set_slot(class, PHASE, W::I32Const(coder::RESET), code);
    // ISCII91 clears its context in implFlush, but inherits the empty
    // implReset. This is observable between a base letter and a nukta.
    field(class, KIND, 0, code);
    code.extend([W::I32Const(abi::ISCII), W::I32Ne, W::If(BlockType::Empty)]);
    set_slot(class, ORDER, W::I32Const(0), code);
    code.push(W::End);
    code.extend([W::LocalGet(0), cast(class)]);
    field(class, REVISION, 0, code);
    code.extend([
        W::I32Const(1),
        W::I32Add,
        W::StructSet {
            struct_type_index: class,
            field_index: REVISION,
        },
    ]);
}

fn set_slot(class: u32, field: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: field,
        },
    ]);
}

fn action_codes<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let action = linker.classes.load_builtin(Action.builtin());
    for slot in [MALFORMED, UNMAPPABLE] {
        field(class, slot, 0, code);
        code.extend([
            cast(action),
            W::StructGet {
                struct_type_index: action,
                field_index: ACTION_CODE,
            },
        ]);
    }
}

pub(in crate::wasm::bytecode) fn reader_settings<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let decoder = linker.classes.load_builtin(Decoder.builtin());
    let action = linker.classes.load_builtin(Action.builtin());
    let chars = linker.classes.load("[C")?;
    for (slot, default) in [
        (MALFORMED, abi::REPLACE),
        (UNMAPPABLE, abi::REPLACE),
        (REPLACEMENT, 0xfffd),
        (REVISION, 0),
    ] {
        code.extend([W::LocalGet(local), W::RefIsNull]);
        if slot == REPLACEMENT {
            code.extend([
                W::If(BlockType::Result(ValType::Ref(
                    wasm_encoder::RefType::ARRAYREF,
                ))),
                W::RefNull(ARRAY_HEAP),
            ]);
        } else {
            code.extend([W::If(BlockType::Result(ValType::I32)), W::I32Const(default)]);
        }
        code.push(W::Else);
        field(decoder, slot, local, code);
        if slot == REPLACEMENT {
            string_chars(linker.runtime_string(), code);
            code.push(cast(chars));
        } else if slot != REVISION {
            code.extend([
                cast(action),
                W::StructGet {
                    struct_type_index: action,
                    field_index: ACTION_CODE,
                },
            ]);
        }
        code.push(W::End);
    }
    Ok(())
}

fn reject<R: Read + Seek>(
    exception: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    let message = word(message, linker);
    exceptions::throw_new_with_message(linker.exception(exception), W::Call(message), code);
    code.push(W::End);
}

fn chars<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let string = linker.runtime_string();
    code.push(W::LocalGet(local));
    string_chars(string, code);
}

fn string_chars(string: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::RefCastNonNull(HeapType::Concrete(string)),
        W::StructGet {
            struct_type_index: string,
            field_index: 0,
        },
        W::RefCastNonNull(ARRAY_HEAP),
    ]);
}
