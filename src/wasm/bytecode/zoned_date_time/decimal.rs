//! Immutable DecimalStyle values and formatter copies.
use super::*;
use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{Value, collections::Class as Collection, instant::static_call, text};
use wasm_encoder::{AbstractHeapType, Instruction::*};
const STYLE_TYPE: Builtin = DecimalStyle.builtin();
const SYMBOLS: Builtin = Builtin::Text(text::Class::DecimalSymbols);
const RESULT: &str = "()Ljava/time/format/DecimalStyle;";
const OF: &str = "(Ljava/util/Locale;)Ljava/time/format/DecimalStyle;";
const CHANGE: &str = "(C)Ljava/time/format/DecimalStyle;";
const EQ: &str = "(Ljava/lang/Object;)Z";
use crate::wasm::bytecode::Code;

pub(super) fn standard<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) {
    let slot = l.object_constant(STYLE_TYPE, "STANDARD");
    c.extend([Call(l.initialize(slot.owner)), GlobalGet(slot.index)]);
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Available,
    Default,
    Of,
    Read(u32),
    Change(u32),
    Equals,
    Hash,
    Text,
    Formatter(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (DecimalStyle, "getAvailableLocales", "()Ljava/util/Set;") => Self::Available,
        (DecimalStyle, "ofDefaultLocale", RESULT) => Self::Default,
        (DecimalStyle, "of", OF) => Self::Of,
        (DecimalStyle, "getZeroDigit", "()C") => Self::Read(0),
        (DecimalStyle, "getPositiveSign", "()C") => Self::Read(1),
        (DecimalStyle, "getNegativeSign", "()C") => Self::Read(2),
        (DecimalStyle, "getDecimalSeparator", "()C") => Self::Read(3),
        (DecimalStyle, "withZeroDigit", CHANGE) => Self::Change(0),
        (DecimalStyle, "withPositiveSign", CHANGE) => Self::Change(1),
        (DecimalStyle, "withNegativeSign", CHANGE) => Self::Change(2),
        (DecimalStyle, "withDecimalSeparator", CHANGE) => Self::Change(3),
        (DecimalStyle, "equals", EQ) => Self::Equals,
        (DecimalStyle, "hashCode", "()I") => Self::Hash,
        (DecimalStyle, "toString", GET_ID) => Self::Text,
        (Formatter, "getDecimalStyle", RESULT) => Self::Formatter(false),
        (Formatter, "withDecimalStyle", "(Ljava/time/format/DecimalStyle;)Ljava/time/format/DateTimeFormatter;") => Self::Formatter(true),
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Available | Self::Default | Self::Of => PUBLIC | STATIC,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Available => {
                let set = Builtin::Collections(Collection::HashSet);
                let id = l.builtin_instance(set);
                let init = l
                    .construct(
                        class,
                        &MethodRef {
                            class: set.name().into(),
                            name: "<init>".into(),
                            descriptor: "(Ljava/util/Collection;)V".into(),
                        },
                        id,
                        id,
                    )?
                    .expect("HashSet(Collection)");
                let list = l.call(
                    class,
                    &MethodRef {
                        class: "java/util/Arrays".into(),
                        name: "asList".into(),
                        descriptor: "([Ljava/lang/Object;)Ljava/util/List;".into(),
                    },
                    false,
                )?;
                c.extend([
                    StructNewDefault(id),
                    LocalTee(0),
                    Call(static_call(
                        class,
                        SYMBOLS,
                        "getAvailableLocales",
                        "()[Ljava/util/Locale;",
                        l,
                    )?),
                    Call(list),
                    Call(init),
                    LocalGet(0),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Default => c.extend([
                Call(l.format_locale()),
                Call(static_call(class, STYLE_TYPE, "of", OF, l)?),
            ]),
            Self::Of => {
                require_nonnull(0, "locale", l, c);
                let map = Builtin::Collections(Collection::HashMap);
                let id = l.builtin_instance(map);
                let cache = l.builtin_global("java/time/format/DecimalStyle/cache", Value::Ref(id));
                let init = l
                    .construct(
                        class,
                        &MethodRef {
                            class: map.name().into(),
                            name: "<init>".into(),
                            descriptor: "()V".into(),
                        },
                        id,
                        id,
                    )?
                    .expect("HashMap()");
                c.extend([
                    GlobalGet(cache),
                    RefIsNull,
                    If(BlockType::Empty),
                    StructNewDefault(id),
                    LocalTee(1),
                    Call(init),
                    LocalGet(1),
                    GlobalSet(cache),
                    End,
                    GlobalGet(cache),
                    LocalGet(0),
                    Call(virtual_call(
                        map,
                        "get",
                        "(Ljava/lang/Object;)Ljava/lang/Object;",
                        l,
                    )?),
                    LocalTee(1),
                    RefIsNull,
                    I32Eqz,
                    If(BlockType::Empty),
                    LocalGet(1),
                    Return,
                    End,
                    LocalGet(0),
                    Call(static_call(
                        class,
                        SYMBOLS,
                        "getInstance",
                        "(Ljava/util/Locale;)Ljava/text/DecimalFormatSymbols;",
                        l,
                    )?),
                    LocalSet(1),
                ]);
                for name in ["getZeroDigit", "", "getMinusSign", "getDecimalSeparator"] {
                    if name.is_empty() {
                        c.push(I32Const(43))
                    } else {
                        c.extend([LocalGet(1), Call(virtual_call(SYMBOLS, name, "()C", l)?)]);
                    }
                }
                c.extend([StructNew(class), LocalTee(1)]);
                standard(l, c);
                c.extend([
                    Call(virtual_call(STYLE_TYPE, "equals", EQ, l)?),
                    If(BlockType::Empty),
                ]);
                standard(l, c);
                c.extend([
                    LocalSet(1),
                    End,
                    GlobalGet(cache),
                    LocalGet(0),
                    LocalGet(1),
                    Call(virtual_call(
                        map,
                        "put",
                        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                        l,
                    )?),
                    Drop,
                    LocalGet(1),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Read(slot) => field(class, slot, 0, c),
            Self::Change(slot) => {
                field(class, slot, 0, c);
                c.extend([
                    LocalGet(1),
                    I32Eq,
                    If(BlockType::Empty),
                    LocalGet(0),
                    Return,
                    End,
                ]);
                for i in 0..4 {
                    if i == slot {
                        c.push(LocalGet(1))
                    } else {
                        field(class, i, 0, c)
                    }
                }
                c.push(StructNew(class));
            }
            Self::Equals => {
                c.extend([
                    LocalGet(1),
                    RefTestNonNull(HeapType::Concrete(class)),
                    I32Eqz,
                    If(BlockType::Empty),
                    I32Const(0),
                    Return,
                    End,
                ]);
                for i in 0..4 {
                    field(class, i, 0, c);
                    field(class, i, 1, c);
                    c.push(I32Eq);
                    if i != 0 {
                        c.push(I32And);
                    }
                }
            }
            Self::Hash => {
                for i in 0..4 {
                    field(class, i, 0, c);
                    if i != 0 {
                        c.push(I32Add);
                    }
                }
            }
            Self::Text => {
                c.push(Call(concat::word("DecimalStyle[", l)));
                for i in 0..4 {
                    field(class, i, 0, c);
                }
                c.extend([
                    ArrayNewFixed {
                        array_type_index: l.classes.load("[C")?,
                        array_size: 4,
                    },
                    StructNew(l.runtime_string()),
                    Call(concat::word("]", l)),
                    Call(l.concatenate_strings(3)),
                ]);
            }
            Self::Formatter(false) => field(class, formatters::DECIMAL, 0, c),
            Self::Formatter(true) => {
                require_nonnull(1, "decimalStyle", l, c);
                field(class, formatters::DECIMAL, 0, c);
                c.extend([
                    LocalGet(1),
                    Call(virtual_call(STYLE_TYPE, "equals", EQ, l)?),
                    If(BlockType::Empty),
                    LocalGet(0),
                    Return,
                    End,
                ]);
                field(class, STYLE, 0, c);
                field(class, formatters::PROGRAM, 0, c);
                field(class, STYLE, 0, c);
                formatters::locale(class, l, c);
                c.extend([
                    RefCastNonNull(HeapType::Abstract {
                        shared: false,
                        ty: AbstractHeapType::Struct,
                    }),
                    I32Const(i32::from(l.classes.target_release())),
                ]);
                let style = l.classes.load_builtin(STYLE_TYPE);
                for i in 0..4 {
                    field(style, i, 1, c);
                }
                c.push(Call(l.import(Import::ZonedPatternDecimal)));
                for i in 2..formatters::DECIMAL {
                    field(class, i, 0, c);
                }
                c.push(LocalGet(1));
                field(class, formatters::RESOLVER_FIELDS, 0, c);
                c.push(StructNew(class));
            }
        }
        Ok(vec![])
    }
}
