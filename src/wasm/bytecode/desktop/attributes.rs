//! AWT print attributes and canonical, immutable attribute values.
use super::*;
use crate::wasm::bytecode::documents::{cast, field, throw};

pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
];

// Primary names are ordered by AttributeValue.hashCode. Alias fields share
// the same global, including the abbreviated ISO and envelope names.
const MEDIA: &[&str] = &[
    "ISO_4A0",
    "ISO_2A0",
    "ISO_A0",
    "ISO_A1",
    "ISO_A2",
    "ISO_A3",
    "ISO_A4",
    "ISO_A5",
    "ISO_A6",
    "ISO_A7",
    "ISO_A8",
    "ISO_A9",
    "ISO_A10",
    "ISO_B0",
    "ISO_B1",
    "ISO_B2",
    "ISO_B3",
    "ISO_B4",
    "ISO_B5",
    "ISO_B6",
    "ISO_B7",
    "ISO_B8",
    "ISO_B9",
    "ISO_B10",
    "JIS_B0",
    "JIS_B1",
    "JIS_B2",
    "JIS_B3",
    "JIS_B4",
    "JIS_B5",
    "JIS_B6",
    "JIS_B7",
    "JIS_B8",
    "JIS_B9",
    "JIS_B10",
    "ISO_C0",
    "ISO_C1",
    "ISO_C2",
    "ISO_C3",
    "ISO_C4",
    "ISO_C5",
    "ISO_C6",
    "ISO_C7",
    "ISO_C8",
    "ISO_C9",
    "ISO_C10",
    "ISO_DESIGNATED_LONG",
    "EXECUTIVE",
    "FOLIO",
    "INVOICE",
    "LEDGER",
    "NA_LETTER",
    "NA_LEGAL",
    "QUARTO",
    "A",
    "B",
    "C",
    "D",
    "E",
    "NA_10X15_ENVELOPE",
    "NA_10X14_ENVELOPE",
    "NA_10X13_ENVELOPE",
    "NA_9X12_ENVELOPE",
    "NA_9X11_ENVELOPE",
    "NA_7X9_ENVELOPE",
    "NA_6X9_ENVELOPE",
    "NA_NUMBER_9_ENVELOPE",
    "NA_NUMBER_10_ENVELOPE",
    "NA_NUMBER_11_ENVELOPE",
    "NA_NUMBER_12_ENVELOPE",
    "NA_NUMBER_14_ENVELOPE",
    "INVITE_ENVELOPE",
    "ITALY_ENVELOPE",
    "MONARCH_ENVELOPE",
    "PERSONAL_ENVELOPE",
    "A0",
    "A1",
    "A2",
    "A3",
    "A4",
    "A5",
    "A6",
    "A7",
    "A8",
    "A9",
    "A10",
    "B0",
    "B1",
    "B2",
    "B3",
    "B4",
    "ISO_B4_ENVELOPE",
    "B5",
    "ISO_B5_ENVELOPE",
    "B6",
    "B7",
    "B8",
    "B9",
    "B10",
    "C0",
    "ISO_C0_ENVELOPE",
    "C1",
    "ISO_C1_ENVELOPE",
    "C2",
    "ISO_C2_ENVELOPE",
    "C3",
    "ISO_C3_ENVELOPE",
    "C4",
    "ISO_C4_ENVELOPE",
    "C5",
    "ISO_C5_ENVELOPE",
    "C6",
    "ISO_C6_ENVELOPE",
    "C7",
    "ISO_C7_ENVELOPE",
    "C8",
    "ISO_C8_ENVELOPE",
    "C9",
    "ISO_C9_ENVELOPE",
    "C10",
    "ISO_C10_ENVELOPE",
    "ISO_DESIGNATED_LONG_ENVELOPE",
    "STATEMENT",
    "TABLOID",
    "LETTER",
    "NOTE",
    "LEGAL",
    "ENV_10X15",
    "ENV_10X14",
    "ENV_10X13",
    "ENV_9X12",
    "ENV_9X11",
    "ENV_7X9",
    "ENV_6X9",
    "ENV_9",
    "ENV_10",
    "ENV_11",
    "ENV_12",
    "ENV_14",
    "ENV_INVITE",
    "ENV_ITALY",
    "ENV_MONARCH",
    "ENV_PERSONAL",
    "INVITE",
    "ITALY",
    "MONARCH",
    "PERSONAL",
];

pub(in crate::wasm::bytecode) fn media_name(name: &str) -> &str {
    match name {
        "A0" => "ISO_A0",
        "A1" => "ISO_A1",
        "A2" => "ISO_A2",
        "A3" => "ISO_A3",
        "A4" => "ISO_A4",
        "A5" => "ISO_A5",
        "A6" => "ISO_A6",
        "A7" => "ISO_A7",
        "A8" => "ISO_A8",
        "A9" => "ISO_A9",
        "A10" => "ISO_A10",
        "B0" => "ISO_B0",
        "B1" => "ISO_B1",
        "B2" => "ISO_B2",
        "B3" => "ISO_B3",
        "B4" | "ISO_B4_ENVELOPE" => "ISO_B4",
        "B5" | "ISO_B5_ENVELOPE" => "ISO_B5",
        "B6" => "ISO_B6",
        "B7" => "ISO_B7",
        "B8" => "ISO_B8",
        "B9" => "ISO_B9",
        "B10" => "ISO_B10",
        "C0" | "ISO_C0_ENVELOPE" => "ISO_C0",
        "C1" | "ISO_C1_ENVELOPE" => "ISO_C1",
        "C2" | "ISO_C2_ENVELOPE" => "ISO_C2",
        "C3" | "ISO_C3_ENVELOPE" => "ISO_C3",
        "C4" | "ISO_C4_ENVELOPE" => "ISO_C4",
        "C5" | "ISO_C5_ENVELOPE" => "ISO_C5",
        "C6" | "ISO_C6_ENVELOPE" => "ISO_C6",
        "C7" | "ISO_C7_ENVELOPE" => "ISO_C7",
        "C8" | "ISO_C8_ENVELOPE" => "ISO_C8",
        "C9" | "ISO_C9_ENVELOPE" => "ISO_C9",
        "C10" | "ISO_C10_ENVELOPE" => "ISO_C10",
        "ISO_DESIGNATED_LONG_ENVELOPE" => "ISO_DESIGNATED_LONG",
        "STATEMENT" => "INVOICE",
        "TABLOID" => "LEDGER",
        "LETTER" | "NOTE" => "NA_LETTER",
        "LEGAL" => "NA_LEGAL",
        "ENV_10X15" => "NA_10X15_ENVELOPE",
        "ENV_10X14" => "NA_10X14_ENVELOPE",
        "ENV_10X13" => "NA_10X13_ENVELOPE",
        "ENV_9X12" => "NA_9X12_ENVELOPE",
        "ENV_9X11" => "NA_9X11_ENVELOPE",
        "ENV_7X9" => "NA_7X9_ENVELOPE",
        "ENV_6X9" => "NA_6X9_ENVELOPE",
        "ENV_9" => "NA_NUMBER_9_ENVELOPE",
        "ENV_10" => "NA_NUMBER_10_ENVELOPE",
        "ENV_11" => "NA_NUMBER_11_ENVELOPE",
        "ENV_12" => "NA_NUMBER_12_ENVELOPE",
        "ENV_14" => "NA_NUMBER_14_ENVELOPE",
        "ENV_INVITE" | "INVITE" => "INVITE_ENVELOPE",
        "ENV_ITALY" | "ITALY" => "ITALY_ENVELOPE",
        "ENV_MONARCH" | "MONARCH" => "MONARCH_ENVELOPE",
        "ENV_PERSONAL" | "PERSONAL" => "PERSONAL_ENVELOPE",
        _ => name,
    }
}

pub(in crate::wasm::bytecode) fn constants(kind: Class) -> Option<&'static [&'static str]> {
    Some(match kind {
        FlipContents => &["UNDEFINED", "BACKGROUND", "PRIOR", "COPIED"],
        PageColorType => &["COLOR", "MONOCHROME"],
        PageMediaType => MEDIA,
        PageOrientationRequestedType => &["PORTRAIT", "LANDSCAPE"],
        PageOriginType => &["PHYSICAL", "PRINTABLE"],
        PagePrintQualityType => &["HIGH", "NORMAL", "DRAFT"],
        _ => return super::job::constants(kind),
    })
}

pub(in crate::wasm::bytecode) fn initialize<R: Read + Seek>(
    kind: Class,
    name: &str,
    ordinal: usize,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let text = name.to_ascii_lowercase().replace('_', "-");
    c.extend([
        W::I32Const(ordinal as i32),
        literal(&text, l),
        W::StructNew(l.builtin_instance(Builtin::Desktop(kind))),
    ]);
}
pub(super) fn constant<R: Read + Seek>(
    kind: Class,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let ty = Builtin::Desktop(kind);
    let owner = l.classes.load_builtin(ty);
    c.extend([
        W::Call(l.initialize(owner)),
        W::GlobalGet(l.object_constant(ty, name).index),
    ]);
    Ok(())
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Defaults,
    Init,
    Copy,
    Clone,
    Get(u32),
    Set(u32),
    Default(u32),
    Numeric(u32),
    Equal,
    Hash,
    Text,
}

const TYPES: [Class; 5] = [
    PageColorType,
    PageMediaType,
    PageOrientationRequestedType,
    PageOriginType,
    PagePrintQualityType,
];
const ATTR: [&str; 6] = [
    "color",
    "media",
    "orientationRequested",
    "origin",
    "printQuality",
    "printerResolution",
];

fn set(class: u32, i: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: i,
    }
}

fn reject<R: Read + Seek>(slot: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    let msg = format!("Invalid value for attribute {}", ATTR[slot as usize]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        literal(&msg, l),
        c,
    );
    c.push(W::End);
}
fn default_value<R: Read + Seek>(
    class: u32,
    i: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if i == 5 {
        for (offset, value) in [72, 72, 3].into_iter().enumerate() {
            c.extend([
                W::LocalGet(0),
                cast(class),
                W::I32Const(value),
                set(class, 5 + offset as u32),
            ]);
        }
    } else {
        c.extend([W::LocalGet(0), cast(class)]);
        let kind = TYPES[i as usize];
        if i == 1 {
            let locale = Builtin::Collections(crate::wasm::bytecode::collections::Class::Locale);
            let default = static_call(class, locale, "getDefault", "()Ljava/util/Locale;", l)?;
            let country = virtual_call(locale, "getCountry", STRING, l)?;
            let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", l)?;
            for code in ["US", "CA"] {
                c.extend([
                    W::Call(default),
                    W::Call(country),
                    literal(code, l),
                    W::Call(equals),
                ]);
            }
            c.extend([W::I32Or, W::If(BlockType::Result(PAYLOAD))]);
            constant(kind, "NA_LETTER", l, c)?;
            c.push(W::Else);
            constant(kind, "ISO_A4", l, c)?;
            c.push(W::End);
        } else {
            constant(
                kind,
                ["MONOCHROME", "", "PORTRAIT", "PHYSICAL", "NORMAL"][i as usize],
                l,
                c,
            )?;
        }
        c.push(set(class, i));
    }
    Ok(())
}

fn assign<R: Read + Seek>(
    class: u32,
    i: u32,
    arg: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([W::LocalGet(arg), W::RefIsNull]);
    reject(i, l, c);
    if i < 5 {
        c.extend([W::LocalGet(0), cast(class), W::LocalGet(arg), set(class, i)]);
        return Ok(());
    }
    let ints = l.classes.load("[I")?;
    c.extend([
        W::LocalGet(arg),
        cast(ints),
        W::ArrayLen,
        W::I32Const(3),
        W::I32Ne,
    ]);
    reject(5, l, c);
    // Validate all three entries before committing any mutation.
    let read = |k| {
        [
            W::LocalGet(arg),
            cast(ints),
            W::I32Const(k),
            W::ArrayGet(ints),
        ]
    };
    for k in 0..3 {
        c.extend(read(k));
        if k == 2 {
            c.extend([W::I32Const(3), W::I32Sub, W::I32Const(1), W::I32GtU]);
        } else {
            c.extend([W::I32Const(0), W::I32LeS]);
        }
        reject(5, l, c);
    }
    for k in 0..3 {
        c.extend([W::LocalGet(0), cast(class)]);
        c.extend(read(k));
        c.push(set(class, 5 + k as u32));
    }
    Ok(())
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor => Self;
        (AttributeValue|FlipContents|PageColorType|PageMediaType|PageOrientationRequestedType|PageOriginType|PagePrintQualityType|JobDefaultSelectionType|JobDestinationType|JobDialogType|JobMultipleDocumentHandlingType|JobSidesType,"hashCode","()I")=>Self::Get(0),
        (AttributeValue|FlipContents|PageColorType|PageMediaType|PageOrientationRequestedType|PageOriginType|PagePrintQualityType|JobDefaultSelectionType|JobDestinationType|JobDialogType|JobMultipleDocumentHandlingType|JobSidesType,"toString",STRING)=>Self::Get(1),
        (PageAttributes,"<init>","()V")=>Self::Defaults,
        (PageAttributes,"<init>","(Ljava/awt/PageAttributes$ColorType;Ljava/awt/PageAttributes$MediaType;Ljava/awt/PageAttributes$OrientationRequestedType;Ljava/awt/PageAttributes$OriginType;Ljava/awt/PageAttributes$PrintQualityType;[I)V")=>Self::Init,
        (PageAttributes,"<init>"|"set","(Ljava/awt/PageAttributes;)V")=>Self::Copy,
        (PageAttributes,"clone","()Ljava/lang/Object;")=>Self::Clone,
        (PageAttributes,"equals","(Ljava/lang/Object;)Z")=>Self::Equal,
        (PageAttributes,"hashCode","()I")=>Self::Hash,
        (PageAttributes,"toString",STRING)=>Self::Text,
        (PageAttributes,"getColor","()Ljava/awt/PageAttributes$ColorType;")=>Self::Get(0),
        (PageAttributes,"setColor","(Ljava/awt/PageAttributes$ColorType;)V")=>Self::Set(0),
        (PageAttributes,"getMedia","()Ljava/awt/PageAttributes$MediaType;")=>Self::Get(1),
        (PageAttributes,"setMedia","(Ljava/awt/PageAttributes$MediaType;)V")=>Self::Set(1),
        (PageAttributes,"setMediaToDefault","()V")=>Self::Default(1),
        (PageAttributes,"getOrientationRequested","()Ljava/awt/PageAttributes$OrientationRequestedType;")=>Self::Get(2),
        (PageAttributes,"setOrientationRequested","(Ljava/awt/PageAttributes$OrientationRequestedType;)V")=>Self::Set(2),
        (PageAttributes,"setOrientationRequestedToDefault","()V")=>Self::Default(2),
        (PageAttributes,"setOrientationRequested","(I)V")=>Self::Numeric(2),
        (PageAttributes,"getOrigin","()Ljava/awt/PageAttributes$OriginType;")=>Self::Get(3),
        (PageAttributes,"setOrigin","(Ljava/awt/PageAttributes$OriginType;)V")=>Self::Set(3),
        (PageAttributes,"getPrintQuality","()Ljava/awt/PageAttributes$PrintQualityType;")=>Self::Get(4),
        (PageAttributes,"setPrintQuality","(Ljava/awt/PageAttributes$PrintQualityType;)V")=>Self::Set(4),
        (PageAttributes,"setPrintQualityToDefault","()V")=>Self::Default(4),
        (PageAttributes,"setPrintQuality","(I)V")=>Self::Numeric(4),
        (PageAttributes,"getPrinterResolution","()[I")=>Self::Get(5),
        (PageAttributes,"setPrinterResolution","([I)V")=>Self::Set(5),
        (PageAttributes,"setPrinterResolutionToDefault","()V")=>Self::Default(5),
        (PageAttributes,"setPrinterResolution","(I)V")=>Self::Numeric(5),
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Defaults => {
                for i in 0..=5 {
                    default_value(class, i, l, c)?;
                }
            }
            Self::Default(i) => default_value(class, i, l, c)?,
            Self::Init => {
                for i in 0..=5 {
                    assign(class, i, i + 1, l, c)?;
                }
            }
            Self::Set(i) => assign(class, i, 1, l, c)?,
            Self::Get(5) => {
                for slot in 5..8 {
                    field(class, slot, 0, c);
                }
                c.push(W::ArrayNewFixed {
                    array_type_index: l.classes.load("[I")?,
                    array_size: 3,
                });
            }
            Self::Get(i) => field(class, i, 0, c),
            Self::Numeric(5) => {
                c.extend([W::LocalGet(1), W::I32Const(0), W::I32LeS]);
                reject(5, l, c);
                for i in 5..8 {
                    c.extend([
                        W::LocalGet(0),
                        cast(class),
                        if i == 7 {
                            W::I32Const(3)
                        } else {
                            W::LocalGet(1)
                        },
                        set(class, i),
                    ]);
                }
            }
            Self::Numeric(i) => {
                let kind = TYPES[i as usize];
                let choices: &[&str] = if i == 2 {
                    &["PORTRAIT", "LANDSCAPE"]
                } else {
                    &["DRAFT", "NORMAL", "HIGH"]
                };
                for (index, name) in choices.iter().enumerate() {
                    c.extend([
                        W::LocalGet(1),
                        W::I32Const(3 + index as i32),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        cast(class),
                    ]);
                    constant(kind, name, l, c)?;
                    c.extend([set(class, i), W::Return, W::End]);
                }
                c.push(W::I32Const(1));
                reject(i, l, c);
            }
            Self::Clone => {
                for i in 0..8 {
                    field(class, i, 0, c);
                }
                c.push(W::StructNew(
                    l.builtin_instance(Builtin::Desktop(PageAttributes)),
                ));
            }
            Self::Copy => {
                c.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
                throw(Builtin::NullPointerException, l, c);
                c.push(W::End);
                for i in 0..8 {
                    c.extend([W::LocalGet(0), cast(class)]);
                    field(class, i, 1, c);
                    c.push(set(class, i));
                }
            }
            Self::Equal => {
                c.extend([
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(class)),
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(1),
                ]);
                for i in 0..8 {
                    field(class, i, 0, c);
                    field(class, i, 1, c);
                    c.extend([if i < 5 { W::RefEq } else { W::I32Eq }, W::I32And]);
                }
                c.extend([W::Else, W::I32Const(0), W::End]);
            }
            Self::Hash => {
                let value = l.classes.load_builtin(Builtin::Desktop(AttributeValue));
                field(class, 5, 0, c);
                for (slot, shift) in [
                    (0, 31),
                    (1, 24),
                    (2, 23),
                    (3, 22),
                    (4, 20),
                    (7, 19),
                    (6, 10),
                ] {
                    field(class, slot, 0, c);
                    if slot < 5 {
                        c.extend([
                            cast(value),
                            W::StructGet {
                                struct_type_index: value,
                                field_index: 0,
                            },
                        ]);
                    }
                    if slot == 7 {
                        c.extend([W::I32Const(2), W::I32ShrS]);
                    }
                    c.extend([W::I32Const(shift), W::I32Shl, W::I32Xor]);
                }
            }
            Self::Text => {
                let value = l.classes.load_builtin(Builtin::Desktop(AttributeValue));
                let number = static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    "(I)Ljava/lang/String;",
                    l,
                )?;
                for (slot, label) in [
                    "color=",
                    ",media=",
                    ",orientation-requested=",
                    ",origin=",
                    ",print-quality=",
                    ",printer-resolution=[",
                    ",",
                    ",",
                ]
                .iter()
                .enumerate()
                {
                    c.push(literal(label, l));
                    field(class, slot as u32, 0, c);
                    if slot < 5 {
                        c.extend([
                            cast(value),
                            W::StructGet {
                                struct_type_index: value,
                                field_index: 1,
                            },
                        ]);
                    } else {
                        c.push(W::Call(number));
                    }
                }
                c.extend([literal("]", l), W::Call(l.concatenate_strings(17))]);
            }
        }
        Ok(vec![])
    }
}
