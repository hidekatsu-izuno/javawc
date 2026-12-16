//! Stateful CharsetEncoder methods over Java character and byte buffers.

use super::*;
use crate::wasm::archive_runtime::{Import, charset_decoder as kinds, charset_encoder as abi};
use crate::wasm::bytecode::{
    arrays::ARRAY_HEAP,
    concat::word,
    documents::{cast, field, nonnull, throw, virtual_call},
};

const CHARSET: u32 = 0;
const REPLACEMENT: u32 = 1;
const MALFORMED: u32 = 2;
const UNMAPPABLE: u32 = 3;
const KIND: u32 = 4;
const PHASE: u32 = 5;
const BOM: u32 = 6;
const AVERAGE: u32 = 7;
const MAX: u32 = 8;
const ACTION_CODE: u32 = 1;

const ENCODER: &str = "()Ljava/nio/charset/CharsetEncoder;";
const ACTION: &str = "()Ljava/nio/charset/CodingErrorAction;";
const CONFIGURE: &str = "(Ljava/nio/charset/CodingErrorAction;)Ljava/nio/charset/CharsetEncoder;";
const STEP: &str = "(Ljava/nio/CharBuffer;Ljava/nio/ByteBuffer;Z)Ljava/nio/charset/CoderResult;";
const FLUSH: &str = "(Ljava/nio/ByteBuffer;)Ljava/nio/charset/CoderResult;";

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Kind {
    Base,
    Utf8,
    Cesu8,
    Iscii,
    IsoJp,
    IsoKr,
    IsoCnGb,
    IsoCnCns,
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

impl Kind {
    pub(super) fn builtin(self) -> Builtin {
        Builtin::Nio(Encoder(self))
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Base => "java/nio/charset/CharsetEncoder",
            Self::Utf8 => "sun/nio/cs/UTF_8$Encoder",
            Self::Cesu8 => "sun/nio/cs/CESU_8$Encoder",
            Self::Iscii => "sun/nio/cs/ext/ISCII91$Encoder",
            Self::IsoJp => "sun/nio/cs/ext/ISO2022_JP$Encoder",
            Self::IsoCnGb => "sun/nio/cs/ext/ISO2022_CN_GB$Encoder",
            Self::IsoCnCns => "sun/nio/cs/ext/ISO2022_CN_CNS$Encoder",
            Self::IsoKr => "sun/nio/cs/ext/ISO2022_KR$Encoder",
            Self::Utf16 => "sun/nio/cs/UTF_16$Encoder",
            Self::Utf16Be => "sun/nio/cs/UTF_16BE$Encoder",
            Self::Utf32 => "sun/nio/cs/UTF_32Coder$Encoder",
            Self::Utf16Le => "sun/nio/cs/UTF_16LE$Encoder",
            Self::Utf16LeBom => "sun/nio/cs/UTF_16LE_BOM$Encoder",
            Self::Ascii => "sun/nio/cs/US_ASCII$Encoder",
            Self::Latin1 => "sun/nio/cs/ISO_8859_1$Encoder",
            Self::SingleByte => "sun/nio/cs/SingleByte$Encoder",
            Self::Jis => "sun/nio/cs/DoubleByte$Encoder_DBCSONLY",
            Self::Gb18030 => "sun/nio/cs/GB18030$Encoder",
            Self::EucSimple => "sun/nio/cs/DoubleByte$Encoder_EUC_SIM",
            Self::EucSimpleLegacy => "sun/nio/cs/ext/DoubleByte$Encoder_EUC_SIM",
            Self::Host => "sun/nio/cs/DoubleByte$Encoder_EBCDIC",
            Self::HostLegacy => "sun/nio/cs/ext/DoubleByte$Encoder_EBCDIC",
            Self::JisLegacy => "sun/nio/cs/ext/DoubleByte$Encoder_DBCSONLY",
            Self::Gb18030Legacy => "sun/nio/cs/ext/GB18030$Encoder",
            Self::EucTw => "sun/nio/cs/EUC_TW$Encoder",
            Self::EucTwLegacy => "sun/nio/cs/ext/EUC_TW$Encoder",
            Self::Ibm964 => "sun/nio/cs/ext/IBM964$Encoder",
            Self::Ibm33722 => "sun/nio/cs/ext/IBM33722$Encoder",
            Self::Ibm29626C => "sun/nio/cs/ext/IBM29626C$Encoder",
            Self::EucOpen => "sun/nio/cs/ext/EUC_JP_Open$Encoder",
            Self::EucJp => "sun/nio/cs/EUC_JP$Encoder",
            Self::EucLinux => "sun/nio/cs/EUC_JP_LINUX$Encoder",
            Self::DoubleByte => "sun/nio/cs/DoubleByte$Encoder",
        }
    }

    pub(super) fn parent(self) -> Builtin {
        if self == Self::Base {
            Builtin::Object
        } else {
            Self::Base.builtin()
        }
    }

    pub(super) fn access(self) -> u16 {
        if self == Self::Base {
            PUBLIC | ABSTRACT
        } else {
            FINAL
        }
    }

    pub(super) fn fields(self) -> &'static [ValType] {
        if self == Self::Base {
            &[
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                ValType::I32,
                ValType::F32,
                ValType::F32,
            ]
        } else {
            &[]
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Read(u32),
    Configure(u32),
    Replacement,
    Replace,
    Legal(bool),
    CanEncode(bool),
    Reset,
    Encode,
    EncodeComplete,
    Flush,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Encoder(Kind::Base), "charset", "()Ljava/nio/charset/Charset;") => Self::Read(CHARSET),
        (Encoder(Kind::Base), "malformedInputAction", ACTION) => Self::Read(MALFORMED),
        (Encoder(Kind::Base), "unmappableCharacterAction", ACTION) => Self::Read(UNMAPPABLE),
        (Encoder(Kind::Base), "onMalformedInput", CONFIGURE) => Self::Configure(MALFORMED),
        (Encoder(Kind::Base), "onUnmappableCharacter", CONFIGURE) => Self::Configure(UNMAPPABLE),
        (Encoder(Kind::Base), "averageBytesPerChar", "()F") => Self::Read(AVERAGE),
        (Encoder(Kind::Base), "maxBytesPerChar", "()F") => Self::Read(MAX),
        (Encoder(Kind::Base), "replacement", "()[B") => Self::Replacement,
        (Encoder(Kind::Base | Kind::Utf8 | Kind::Cesu8 | Kind::Iscii | Kind::IsoJp | Kind::IsoKr | Kind::IsoCnGb | Kind::IsoCnCns | Kind::Ascii | Kind::Latin1 | Kind::SingleByte | Kind::DoubleByte | Kind::EucTw | Kind::EucTwLegacy | Kind::Ibm964 | Kind::Ibm33722 | Kind::Ibm29626C | Kind::EucJp | Kind::EucOpen | Kind::EucLinux | Kind::Gb18030 | Kind::Gb18030Legacy | Kind::Jis | Kind::JisLegacy | Kind::Host | Kind::HostLegacy | Kind::EucSimple | Kind::EucSimpleLegacy), "isLegalReplacement", "([B)Z") => Self::Legal(class == Encoder(Kind::Latin1)),
        (Encoder(Kind::Base | Kind::Utf8 | Kind::Cesu8 | Kind::Iscii | Kind::IsoJp | Kind::IsoKr | Kind::IsoCnGb | Kind::IsoCnCns | Kind::Ascii | Kind::Latin1 | Kind::SingleByte | Kind::DoubleByte | Kind::EucTw | Kind::EucTwLegacy | Kind::Ibm964 | Kind::Ibm33722 | Kind::Ibm29626C | Kind::EucJp | Kind::EucOpen | Kind::EucLinux | Kind::Gb18030 | Kind::Gb18030Legacy | Kind::Jis | Kind::JisLegacy | Kind::Host | Kind::HostLegacy | Kind::EucSimple | Kind::EucSimpleLegacy), "canEncode", "(C)Z") => Self::CanEncode(false),
        (Encoder(Kind::Base), "canEncode", "(Ljava/lang/CharSequence;)Z") => Self::CanEncode(true),
        (Encoder(Kind::Base), "replaceWith", "([B)Ljava/nio/charset/CharsetEncoder;") => Self::Replace,
        (Encoder(Kind::Base), "reset", ENCODER) => Self::Reset,
        (Encoder(Kind::Base), "encode", STEP) => Self::Encode,
        (Encoder(Kind::Base), "encode", "(Ljava/nio/CharBuffer;)Ljava/nio/ByteBuffer;") => Self::EncodeComplete,
        (Encoder(Kind::Base), "flush", FLUSH) => Self::Flush,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Legal(_) | Self::CanEncode(_) | Self::Read(MALFORMED | UNMAPPABLE) => 0,
            _ => FINAL,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Read(slot) => field(class, slot, 0, code),
            Self::Configure(slot) => {
                code.extend([W::LocalGet(1), W::RefIsNull]);
                reject(
                    Builtin::IllegalArgumentException,
                    "Null action",
                    linker,
                    code,
                );
                set_field(class, slot, code, |code| code.push(W::LocalGet(1)));
                custom_coder::hook(class, slot, linker, code)?;
                code.push(W::LocalGet(0));
            }
            Self::Replacement => {
                field(class, REPLACEMENT, 0, code);
                code.push(W::LocalSet(1));
                clone_bytes(1, 2, linker, code)?;
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Replace => {
                code.extend([W::LocalGet(1), W::RefIsNull]);
                reject(
                    Builtin::IllegalArgumentException,
                    "Null replacement",
                    linker,
                    code,
                );
                let bytes = linker.classes.load("[B")?;
                code.extend([
                    W::LocalGet(1),
                    cast(bytes),
                    W::ArrayLen,
                    W::LocalTee(2),
                    W::I32Eqz,
                ]);
                reject(
                    Builtin::IllegalArgumentException,
                    "Empty replacement",
                    linker,
                    code,
                );
                code.extend([W::LocalGet(2), W::F32ConvertI32U]);
                field(class, MAX, 0, code);
                code.push(W::F32Gt);
                reject(
                    Builtin::IllegalArgumentException,
                    "Replacement too long",
                    linker,
                    code,
                );
                let legal =
                    virtual_call(Kind::Base.builtin(), "isLegalReplacement", "([B)Z", linker)?;
                code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(legal), W::I32Eqz]);
                reject(
                    Builtin::IllegalArgumentException,
                    "Illegal replacement",
                    linker,
                    code,
                );
                clone_bytes(1, 3, linker, code)?;
                code.push(W::LocalSet(1));
                set_field(class, REPLACEMENT, code, |code| code.push(W::LocalGet(1)));
                custom_coder::hook(class, REPLACEMENT, linker, code)?;
                code.push(W::LocalGet(0));
                return Ok(vec![ValType::I32, PAYLOAD]);
            }
            Self::Legal(true) => code.push(W::I32Const(1)),
            Self::Legal(false) => {
                custom_coder::legal(class, linker, code)?;
                nonnull(1, linker, code);
                field(class, KIND, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::RefCastNonNull(ARRAY_HEAP),
                    W::Call(linker.import(Import::CharsetEncoderLegalReplacement)),
                ]);
            }
            Self::CanEncode(sequence) => return can_encode(class, sequence, linker, code),
            Self::Reset => {
                custom_coder::hook(class, 0, linker, code)?;
                set_field(class, PHASE, code, |code| {
                    code.push(W::I32Const(abi::RESET))
                });
                set_field(class, BOM, code, |code| code.push(W::I32Const(0)));
                code.push(W::LocalGet(0));
            }
            Self::Encode => return encode_step(class, linker, code),
            Self::EncodeComplete => return complete(class, false, linker, code),
            Self::Flush => {
                field(class, PHASE, 0, code);
                code.extend([
                    W::I32Const(abi::END),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                    W::I32Const(abi::FLUSHED),
                    W::LocalSet(2),
                ]);
                state_error(class, PHASE, 2, 3, linker, code);
                code.push(W::End);
                custom_coder::flush(class, PHASE, linker, code)?;
                // State values greater than 255 are pending JIS X 0213 byte pairs.
                field(class, BOM, 0, code);
                code.extend([W::I32Const(255), W::I32GtU, W::If(BlockType::Empty)]);
                Layout::load(linker)?.remaining(1, code);
                code.extend([W::I32Const(2), W::I32LtU, W::If(BlockType::Empty)]);
                coder_result::common(abi::OVERFLOW as usize, linker, code);
                code.extend([W::Return, W::End]);
                let put = virtual_call(
                    Builtin::Nio(ByteBuffer),
                    "put",
                    "(B)Ljava/nio/ByteBuffer;",
                    linker,
                )?;
                for shift in [8, 0] {
                    code.push(W::LocalGet(1));
                    field(class, BOM, 0, code);
                    code.extend([
                        W::I32Const(shift),
                        W::I32ShrU,
                        W::I32Extend8S,
                        W::Call(put),
                        W::Drop,
                    ]);
                }
                set_field(class, BOM, code, |code| code.push(W::I32Const(0)));
                code.push(W::End);
                field(class, KIND, 0, code);
                use encoding_rs::java::iso2022 as iso;
                code.extend([
                    W::I32Const(iso::JP),
                    W::I32Sub,
                    W::I32Const(iso::MS21 - iso::JP),
                    W::I32LeU,
                ]);
                field(class, BOM, 0, code);
                code.extend([W::I32Eqz, W::I32Eqz, W::I32And, W::If(BlockType::Empty)]);
                Layout::load(linker)?.remaining(1, code);
                code.extend([W::I32Const(3), W::I32LtU, W::If(BlockType::Empty)]);
                coder_result::common(abi::OVERFLOW as usize, linker, code);
                code.extend([W::Return, W::End]);
                for &byte in iso::RESET {
                    code.extend([
                        W::LocalGet(1),
                        W::I32Const(byte.into()),
                        W::Call(put),
                        W::Drop,
                    ]);
                }
                set_field(class, BOM, code, |code| code.push(W::I32Const(0)));
                code.push(W::End);
                // A mixed EBCDIC encoder can have a pending shift-in byte.
                field(class, KIND, 0, code);
                code.extend([
                    W::I32Const(encoding_rs::java::host::MIXED),
                    W::I32Sub,
                    W::I32Const(encoding_rs::java::host::LAST - encoding_rs::java::host::MIXED),
                    W::I32LeU,
                ]);
                field(class, BOM, 0, code);
                code.extend([W::I32And, W::If(BlockType::Empty)]);
                Layout::load(linker)?.remaining(1, code);
                code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                coder_result::common(abi::OVERFLOW as usize, linker, code);
                code.extend([
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::I32Const(encoding_rs::java::host::SI.into()),
                    W::Call(virtual_call(
                        Builtin::Nio(ByteBuffer),
                        "put",
                        "(B)Ljava/nio/ByteBuffer;",
                        linker,
                    )?),
                    W::Drop,
                ]);
                set_field(class, BOM, code, |code| code.push(W::I32Const(0)));
                code.push(W::End);
                set_field(class, PHASE, code, |code| {
                    code.push(W::I32Const(abi::FLUSHED))
                });
                coder_result::common(abi::UNDERFLOW as usize, linker, code);
                return Ok(vec![ValType::I32, PAYLOAD]);
            }
        }
        Ok(Vec::new())
    }
}

pub(in crate::wasm::bytecode) fn create<R: Read + Seek>(
    charset: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const KIND_LOCAL: u32 = 1;
    const REPORT: u32 = 2;
    let string = linker.runtime_string();
    field(charset, 0, 0, code);
    code.extend([
        cast(string),
        W::StructGet {
            struct_type_index: string,
            field_index: 0,
        },
        W::RefCastNonNull(ARRAY_HEAP),
    ]);
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::CharsetKindFor)),
        W::LocalSet(KIND_LOCAL),
    ]);
    code.extend([
        W::LocalGet(KIND_LOCAL),
        W::I32Const(encoding_rs::java::iso2022::CN),
        W::I32Eq,
        W::LocalGet(KIND_LOCAL),
        W::I32Const(encoding_rs::java::iso2022::AUTO),
        W::I32Eq,
        W::I32Or,
        W::LocalGet(KIND_LOCAL),
        W::I32Const(encoding_rs::java::iso2022::AUTO),
        W::I32Eq,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::UnsupportedOperationException, linker, code);
    code.push(W::End);
    let action = linker.object_constant(
        Builtin::Nio(Decoder(charset_decoder::Class::Action)),
        "REPORT",
    );
    code.extend([
        W::Call(linker.initialize(action.owner)),
        W::GlobalGet(action.index),
        W::LocalSet(REPORT),
    ]);
    let bytes = linker.classes.load("[B")?;
    for (kind, encoder) in [
        (kinds::UTF8, Kind::Utf8),
        (kinds::CESU8, Kind::Cesu8),
        (kinds::ISCII, Kind::Iscii),
        (encoding_rs::java::iso2022::JP, Kind::IsoJp),
        (encoding_rs::java::iso2022::JP2, Kind::IsoJp),
        (encoding_rs::java::iso2022::WIN, Kind::IsoJp),
        (encoding_rs::java::iso2022::WIN8, Kind::IsoJp),
        (encoding_rs::java::iso2022::MS20, Kind::IsoJp),
        (encoding_rs::java::iso2022::MS21, Kind::IsoJp),
        (encoding_rs::java::iso2022::CN_GB, Kind::IsoCnGb),
        (encoding_rs::java::iso2022::CN_CNS, Kind::IsoCnCns),
        (encoding_rs::java::iso2022::KR, Kind::IsoKr),
        (kinds::UTF16, Kind::Utf16),
        (kinds::UTF16_BE, Kind::Utf16Be),
        (kinds::UTF32, Kind::Utf32),
        (kinds::UTF32_BE, Kind::Utf32),
        (kinds::UTF32_LE, Kind::Utf32),
        (kinds::UTF32_LE_BOM, Kind::Utf32),
        (kinds::UTF32_BE_BOM, Kind::Utf32),
        (kinds::UTF16_LE, Kind::Utf16Le),
        (kinds::UTF16_LE_BOM, Kind::Utf16LeBom),
        (kinds::ASCII, Kind::Ascii),
        (kinds::LATIN1, Kind::Latin1),
        (
            if linker.classes.target_release() == 8 {
                encoding_rs::java::host::FIRST + 1
            } else {
                encoding_rs::java::host::IBM834
            },
            if linker.classes.target_release() == 8 {
                Kind::JisLegacy
            } else {
                Kind::Jis
            },
        ),
        (
            if linker.classes.target_release() == 8 {
                encoding_rs::java::host::FIRST
            } else {
                encoding_rs::java::host::IBM300
            },
            if linker.classes.target_release() == 8 {
                Kind::JisLegacy
            } else {
                Kind::Jis
            },
        ),
        (
            encoding_rs::java::host::MIXED,
            if linker.classes.target_release() == 8 {
                Kind::HostLegacy
            } else {
                Kind::Host
            },
        ),
        (kinds::JIS0208, Kind::Jis),
        (kinds::IBM970_8, Kind::EucSimpleLegacy),
        (kinds::IBM970, Kind::EucSimple),
        (kinds::IBM1383_8, Kind::EucSimpleLegacy),
        (kinds::IBM1383, Kind::EucSimple),
        (kinds::JIS0208_8, Kind::JisLegacy),
        (kinds::JIS0212, Kind::Jis),
        (kinds::JIS0212_8, Kind::JisLegacy),
        (
            kinds::GB18030,
            if linker.classes.target_release() == 8 {
                Kind::Gb18030Legacy
            } else {
                Kind::Gb18030
            },
        ),
        (
            kinds::EUC_TW,
            if linker.classes.target_release() == 8 {
                Kind::EucTwLegacy
            } else {
                Kind::EucTw
            },
        ),
        (kinds::IBM964, Kind::Ibm964),
        (kinds::IBM33722, Kind::Ibm33722),
        (kinds::IBM29626C, Kind::Ibm29626C),
        (kinds::hkscs::FIRST, Kind::DoubleByte),
        (kinds::EUC_OPEN, Kind::EucOpen),
        (kinds::EUC_JP, Kind::EucJp),
        (kinds::EUC_LINUX, Kind::EucLinux),
        (kinds::DOUBLE_BYTE, Kind::DoubleByte),
        (kinds::WINDOWS_1252, Kind::SingleByte),
    ] {
        let replacement = abi::replacement(kind);
        let (average, max) = abi::widths(kind);
        code.extend([
            W::LocalGet(KIND_LOCAL),
            W::I32Const(kind),
            if matches!(
                kind,
                kinds::DOUBLE_BYTE
                    | kinds::EUC_OPEN
                    | kinds::hkscs::FIRST
                    | encoding_rs::java::host::MIXED
            ) {
                W::I32GeS
            } else {
                W::I32Eq
            },
        ]);
        if kind == encoding_rs::java::host::MIXED {
            code.extend([
                W::LocalGet(KIND_LOCAL),
                W::I32Const(encoding_rs::java::host::LAST),
                W::I32LeS,
                W::I32And,
            ]);
        }
        if kind == kinds::WINDOWS_1252 {
            code.extend([
                W::LocalGet(KIND_LOCAL),
                W::I32Const(kinds::SINGLE_BYTE),
                W::I32GeS,
                W::I32Or,
            ]);
        }
        code.extend([W::If(BlockType::Empty), W::LocalGet(0)]);
        code.extend(replacement.iter().map(|&byte| W::I32Const(i32::from(byte))));
        code.extend([
            W::ArrayNewFixed {
                array_type_index: bytes,
                array_size: replacement.len() as u32,
            },
            W::LocalGet(REPORT),
            W::LocalGet(REPORT),
            W::LocalGet(KIND_LOCAL),
            W::I32Const(abi::RESET),
            W::I32Const(0),
            W::F32Const(average.into()),
            W::F32Const(max.into()),
            W::StructNew(linker.builtin_instance(encoder.builtin())),
            W::Return,
            W::End,
        ]);
    }
    throw(Builtin::UnsupportedOperationException, linker, code);
    Ok(vec![ValType::I32, PAYLOAD])
}

fn encode_step<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const INPUT: u32 = 1;
    const OUTPUT: u32 = 2;
    const LAST: u32 = 3;
    const STATE: u32 = 4;
    const CHARS: u32 = 5;
    const CHAR_START: u32 = 6;
    const BYTES: u32 = 7;
    const CONSUMED: u32 = 8;
    const STATUS: u32 = 9;
    const LENGTH: u32 = 10;
    const WROTE_BOM: u32 = 11;
    let chars = Layout::for_storage(CharBuffer, linker)?;
    let bytes = Layout::load(linker)?;

    code.extend([
        W::I32Const(abi::END),
        W::I32Const(abi::CODING),
        W::LocalGet(LAST),
        W::Select,
        W::LocalSet(STATE),
    ]);
    field(class, PHASE, 0, code);
    code.extend([W::I32Const(abi::CODING), W::I32GtU]);
    field(class, PHASE, 0, code);
    code.extend([
        W::LocalGet(STATE),
        W::I32Ne,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    state_error(class, PHASE, STATE, CHARS, linker, code);
    code.push(W::End);
    set_field(class, PHASE, code, |code| code.push(W::LocalGet(STATE)));
    custom_coder::step(class, false, linker, code)?;
    nonnull(INPUT, linker, code);
    nonnull(OUTPUT, linker, code);

    character_window(chars, INPUT, CHARS, CHAR_START, linker, code);
    code.extend([
        W::LocalGet(CHARS),
        W::RefCastNonNull(ARRAY_HEAP),
        W::LocalGet(CHAR_START),
    ]);
    chars.remaining(INPUT, code);
    bytes.remaining(OUTPUT, code);
    field(class, KIND, 0, code);
    field(class, BOM, 0, code);
    code.extend([
        W::I32Const(abi::BOM_WRITTEN),
        W::I32Mul,
        W::LocalGet(LAST),
        W::I32Const(abi::END_OF_INPUT),
        W::I32And,
        W::I32Or,
    ]);
    field(class, KIND, 0, code);
    code.extend([
        W::I32Const(kinds::LATIN1),
        W::I32Eq,
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(
            linker.builtin_instance(Kind::SingleByte.builtin()),
        )),
        W::I32Or,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(INPUT),
        W::Call(virtual_call(
            Builtin::Nio(CharBuffer),
            "hasArray",
            "()Z",
            linker,
        )?),
        W::LocalGet(OUTPUT),
        W::Call(virtual_call(
            Builtin::Nio(ByteBuffer),
            "hasArray",
            "()Z",
            linker,
        )?),
        W::I32And,
        W::I32Const(abi::SINGLE_BYTE_ARRAY),
        W::I32Mul,
        W::Else,
        W::I32Const(0),
        W::End,
        W::I32Or,
    ]);
    field(class, REPLACEMENT, 0, code);
    code.push(W::RefCastNonNull(ARRAY_HEAP));
    let action = linker
        .classes
        .load_builtin(Builtin::Nio(Decoder(charset_decoder::Class::Action)));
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
    code.extend([
        W::Call(linker.import(Import::CharsetEncoderStep)),
        W::LocalSet(WROTE_BOM),
        W::LocalSet(LENGTH),
        W::LocalSet(STATUS),
        W::LocalSet(CONSUMED),
        W::LocalTee(BYTES),
        W::RefCastNonNull(ARRAY_HEAP),
        W::ArrayLen,
        W::If(BlockType::Empty),
        W::LocalGet(OUTPUT),
        W::LocalGet(BYTES),
        W::I32Const(0),
        W::LocalGet(BYTES),
        W::RefCastNonNull(ARRAY_HEAP),
        W::ArrayLen,
        W::Call(virtual_call(
            Builtin::Nio(ByteBuffer),
            "put",
            "([BII)Ljava/nio/ByteBuffer;",
            linker,
        )?),
        W::Drop,
        W::End,
    ]);
    chars.set(INPUT, POSITION, code, |code| {
        chars.get(INPUT, POSITION, code);
        code.extend([W::LocalGet(CONSUMED), W::I32Add]);
    });
    set_field(class, BOM, code, |code| code.push(W::LocalGet(WROTE_BOM)));
    coder_result::from_step(class, STATUS, LENGTH, linker, code)?;
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ])
}

fn character_window<R: Read + Seek>(
    layout: Layout,
    input: u32,
    chars: u32,
    start: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let string = linker.runtime_string();
    layout.backing(input, code);
    code.extend([
        W::LocalTee(chars),
        W::RefTestNonNull(HeapType::Concrete(layout.array)),
        W::If(BlockType::Empty),
    ]);
    layout.position_address(input, code);
    code.extend([
        W::LocalSet(start),
        W::Else,
        W::LocalGet(chars),
        W::RefTestNonNull(HeapType::Concrete(string)),
        W::If(BlockType::Empty),
    ]);
    field(string, 0, chars, code);
    code.push(W::LocalSet(chars));
    layout.position_address(input, code);
    code.extend([W::LocalSet(start), W::Else]);
    layout.remaining(input, code);
    code.extend([
        W::ArrayNewDefault(layout.array),
        W::LocalTee(chars),
        W::I32Const(0),
        W::LocalGet(input),
    ]);
    layout.get(input, POSITION, code);
    layout.remaining(input, code);
    code.extend([
        W::Call(linker.char_buffer_helper(char_buffer::Helper::Copy)),
        W::End,
        W::End,
    ]);
}

// Probe with REPORT even when the caller configured IGNORE or REPLACE.
// Restore both actions and reset the encoder on every exit from encode.
fn probe_encoding<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const INPUT: u32 = 2;
    const NEXT: u32 = 4;
    const OLD_MALFORMED: u32 = 5;
    const OLD_UNMAPPABLE: u32 = 6;
    const FAILURE: u32 = 7;
    let encoder = Kind::Base.builtin();
    let reset = virtual_call(encoder, "reset", ENCODER, linker)?;
    field(class, PHASE, 0, code);
    code.extend([
        W::LocalTee(NEXT),
        W::I32Const(abi::FLUSHED),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(reset),
        W::Drop,
        W::Else,
        W::LocalGet(NEXT),
        W::I32Const(abi::RESET),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::I32Const(abi::CODING),
        W::LocalSet(NEXT),
    ]);
    state_error(class, PHASE, NEXT, FAILURE, linker, code);
    code.extend([W::End, W::End]);
    field(class, MALFORMED, 0, code);
    code.push(W::LocalSet(OLD_MALFORMED));
    field(class, UNMAPPABLE, 0, code);
    code.push(W::LocalSet(OLD_UNMAPPABLE));
    let report = linker.object_constant(
        Builtin::Nio(Decoder(charset_decoder::Class::Action)),
        "REPORT",
    );
    let setters = [
        (
            virtual_call(encoder, "onMalformedInput", CONFIGURE, linker)?,
            OLD_MALFORMED,
        ),
        (
            virtual_call(encoder, "onUnmappableCharacter", CONFIGURE, linker)?,
            OLD_UNMAPPABLE,
        ),
    ];
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    for (setter, _) in setters {
        code.extend([
            W::LocalGet(0),
            W::GlobalGet(report.index),
            W::Call(setter),
            W::Drop,
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(INPUT),
        W::Call(virtual_call(
            encoder,
            "encode",
            "(Ljava/nio/CharBuffer;)Ljava/nio/ByteBuffer;",
            linker,
        )?),
        W::Drop,
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([W::LocalSet(FAILURE), W::End]);
    for (setter, old) in setters {
        code.extend([W::LocalGet(0), W::LocalGet(old), W::Call(setter), W::Drop]);
    }
    let coding = linker.exception(Builtin::IoException(exceptions::io::Class::CharacterCoding));
    code.extend([
        W::LocalGet(0),
        W::Call(reset),
        W::Drop,
        W::LocalGet(FAILURE),
        W::RefTestNullable(HeapType::Concrete(coding)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(FAILURE),
        W::RefIsNull,
        W::Return,
    ]);
    Ok(())
}

fn can_encode<R: Read + Seek>(
    class: u32,
    sequence: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::{instant::static_call, language};
    let operation = linker.import(Import::CharsetEncoderCanEncode);
    let layout = Layout::for_storage(CharBuffer, linker)?;
    let locals = vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ];
    let buffer = Builtin::Nio(CharBuffer);
    if !sequence {
        custom_coder::begin(class, code);
        code.extend([
            W::LocalGet(1),
            W::ArrayNewFixed {
                array_type_index: layout.array,
                array_size: 1,
            },
            W::Call(static_call(
                class,
                buffer,
                "wrap",
                "([C)Ljava/nio/CharBuffer;",
                linker,
            )?),
            W::LocalSet(2),
        ]);
        probe_encoding(class, linker, code)?;
        code.push(W::End);
        field(class, KIND, 0, code);
        code.extend([
            W::LocalGet(1),
            W::ArrayNewFixed {
                array_type_index: layout.array,
                array_size: 1,
            },
            W::I32Const(0),
            W::I32Const(1),
            W::Call(operation),
        ]);
        return Ok(locals);
    }

    const INPUT: u32 = 1;
    const CHARS: u32 = 2;
    const START: u32 = 3;
    const NEXT: u32 = 4;
    let buffer_class = linker.classes.load_builtin(buffer);
    let text = virtual_call(
        Builtin::Language(language::Class::CharSequence),
        "toString",
        "()Ljava/lang/String;",
        linker,
    )?;
    let wrap = static_call(
        class,
        buffer,
        "wrap",
        "(Ljava/lang/CharSequence;)Ljava/nio/CharBuffer;",
        linker,
    )?;
    nonnull(INPUT, linker, code);
    code.extend([
        W::LocalGet(INPUT),
        W::RefTestNonNull(HeapType::Concrete(buffer_class)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(INPUT),
        W::Call(text),
        W::Call(wrap),
        W::LocalSet(INPUT),
        W::End,
    ]);
    custom_coder::begin(class, code);
    code.extend([
        W::LocalGet(INPUT),
        W::Call(virtual_call(
            buffer,
            "duplicate",
            "()Ljava/nio/CharBuffer;",
            linker,
        )?),
        W::LocalSet(CHARS),
    ]);
    probe_encoding(class, linker, code)?;
    code.push(W::End);
    field(class, PHASE, 0, code);
    code.extend([
        W::LocalTee(NEXT),
        W::I32Const(abi::RESET),
        W::I32Ne,
        W::LocalGet(NEXT),
        W::I32Const(abi::FLUSHED),
        W::I32Ne,
        W::I32And,
        W::If(BlockType::Empty),
        W::I32Const(abi::CODING),
        W::LocalSet(NEXT),
    ]);
    state_error(class, PHASE, NEXT, CHARS, linker, code);
    code.push(W::End);
    set_field(class, PHASE, code, |code| {
        code.push(W::I32Const(abi::RESET))
    });
    set_field(class, BOM, code, |code| code.push(W::I32Const(0)));
    character_window(layout, INPUT, CHARS, START, linker, code);
    field(class, KIND, 0, code);
    code.extend([
        W::LocalGet(CHARS),
        W::RefCastNonNull(ARRAY_HEAP),
        W::LocalGet(START),
    ]);
    layout.remaining(INPUT, code);
    code.push(W::Call(operation));
    Ok(locals)
}

fn clone_bytes<R: Read + Seek>(
    source: u32,
    duplicate: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let layout = Layout::load(linker)?;
    let array = layout.array;
    code.extend([
        W::LocalGet(source),
        cast(array),
        W::ArrayLen,
        W::ArrayNewDefault(array),
        W::LocalTee(duplicate),
        cast(array),
        W::I32Const(0),
        W::LocalGet(source),
        cast(array),
        W::I32Const(0),
        W::LocalGet(source),
        cast(array),
        W::ArrayLen,
        layout.copy(),
        W::LocalGet(duplicate),
    ]);
    Ok(())
}

pub(super) fn complete<R: Read + Seek>(
    class: u32,
    decode: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::instant::static_call;
    const INPUT: u32 = 1;
    let output = if decode { 7 } else { 2 };
    let result = output + 1;
    let capacity = output + 2;
    let new_output = output + 3;
    let (
        input_layout,
        output_layout,
        owner,
        buffer,
        average,
        allocate_sig,
        reset_sig,
        method,
        step_sig,
        flush_sig,
        put_sig,
    ) = if decode {
        (
            Layout::load(linker)?,
            Layout::for_storage(CharBuffer, linker)?,
            Builtin::Nio(Decoder(charset_decoder::Class::Decoder)),
            Builtin::Nio(CharBuffer),
            5,
            "(I)Ljava/nio/CharBuffer;",
            "()Ljava/nio/charset/CharsetDecoder;",
            "decode",
            "(Ljava/nio/ByteBuffer;Ljava/nio/CharBuffer;Z)Ljava/nio/charset/CoderResult;",
            "(Ljava/nio/CharBuffer;)Ljava/nio/charset/CoderResult;",
            "(Ljava/nio/CharBuffer;)Ljava/nio/CharBuffer;",
        )
    } else {
        (
            Layout::for_storage(CharBuffer, linker)?,
            Layout::load(linker)?,
            Kind::Base.builtin(),
            Builtin::Nio(ByteBuffer),
            AVERAGE,
            "(I)Ljava/nio/ByteBuffer;",
            ENCODER,
            "encode",
            STEP,
            FLUSH,
            "(Ljava/nio/ByteBuffer;)Ljava/nio/ByteBuffer;",
        )
    };
    let allocate = static_call(class, buffer, "allocate", allocate_sig, linker)?;
    let reset = virtual_call(owner, "reset", reset_sig, linker)?;
    let encode = virtual_call(owner, method, step_sig, linker)?;
    let flush = virtual_call(owner, "flush", flush_sig, linker)?;
    let put = virtual_call(buffer, "put", put_sig, linker)?;
    let fail = virtual_call(coder_result::BUILTIN, "throwException", "()V", linker)?;
    let result_class = linker.classes.load_builtin(coder_result::BUILTIN);

    nonnull(INPUT, linker, code);
    input_layout.remaining(INPUT, code);
    code.push(W::F32ConvertI32U);
    field(class, average, 0, code);
    code.extend([
        W::F32Mul,
        W::I32TruncSatF32S,
        W::LocalTee(capacity),
        W::Call(allocate),
        W::LocalSet(output),
    ]);
    input_layout.remaining(INPUT, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(output),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(reset),
        W::Drop,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(INPUT),
        W::LocalGet(output),
        W::I32Const(1),
        W::Call(encode),
        W::LocalSet(result),
    ]);
    field(result_class, coder_result::KIND, result, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(output),
        W::Call(flush),
        W::LocalSet(result),
        W::End,
    ]);
    field(result_class, coder_result::KIND, result, code);
    code.extend([W::I32Eqz, W::BrIf(1)]);
    field(result_class, coder_result::KIND, result, code);
    code.extend([
        W::I32Const(abi::OVERFLOW),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(result),
        W::Call(fail),
        W::Unreachable,
        W::End,
        W::LocalGet(capacity),
        W::I32Const(1),
        W::I32Shl,
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(capacity),
        W::Call(allocate),
        W::LocalSet(new_output),
    ]);
    flip_output(output_layout, output, code);
    code.extend([
        W::LocalGet(new_output),
        W::LocalGet(output),
        W::Call(put),
        W::LocalSet(output),
        W::Br(0),
        W::End,
        W::End,
    ]);
    flip_output(output_layout, output, code);
    code.push(W::LocalGet(output));
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}

fn flip_output(layout: Layout, output: u32, code: &mut Vec<W<'static>>) {
    layout.set(output, LIMIT, code, |code| {
        layout.get(output, POSITION, code)
    });
    layout.set(output, POSITION, code, |code| code.push(W::I32Const(0)));
}

pub(super) fn set_field(
    class: u32,
    slot: u32,
    code: &mut Vec<W<'static>>,
    value: impl FnOnce(&mut Vec<W<'static>>),
) {
    code.extend([W::LocalGet(0), cast(class)]);
    value(code);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: slot,
    });
}

pub(super) fn reject<R: Read + Seek>(
    error: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let text = word(message, linker);
    code.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(linker.exception(error), W::Call(text), code);
    code.push(W::End);
}

pub(super) fn state_error<R: Read + Seek>(
    class: u32,
    phase: u32,
    next: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let error = linker.exception(Builtin::IllegalStateException);
    code.push(W::Call(word("Current state = ", linker)));
    state_name(linker, code, |code| field(class, phase, 0, code));
    code.push(W::Call(word(", new state = ", linker)));
    state_name(linker, code, |code| code.push(W::LocalGet(next)));
    code.push(W::Call(linker.concatenate_strings(4)));
    code.push(W::LocalSet(scratch));
    exceptions::throw_new_with_message(error, W::LocalGet(scratch), code);
}

fn state_name<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
    state: impl Fn(&mut Vec<W<'static>>),
) {
    for (index, name) in ["RESET", "CODING", "CODING_END", "FLUSHED"]
        .into_iter()
        .enumerate()
    {
        if index != 3 {
            state(code);
            code.extend([
                W::I32Const(index as i32),
                W::I32Eq,
                W::If(BlockType::Result(PAYLOAD)),
            ]);
            code.extend([W::Call(word(name, linker)), W::Else]);
        } else {
            code.push(W::Call(word(name, linker)));
        }
    }
    code.extend([W::End, W::End, W::End]);
}
