//! Guest DecimalFormatSymbols objects over mutable locale symbol tables.

use super::*;
use crate::wasm::archive_runtime::decimal_format as abi;
use wasm_encoder::AbstractHeapType;

pub(super) const FIELDS: &[ValType] = &[EXTERN];
const LOCALE_ARG: &str = "(Ljava/util/Locale;)V";
const SYMBOLS: &str = "()Ljava/text/DecimalFormatSymbols;";
const LOCALIZED_SYMBOLS: &str = "(Ljava/util/Locale;)Ljava/text/DecimalFormatSymbols;";
const CHARACTER: &str = "()C";
const SET_CHARACTER: &str = "(C)V";
const SET_STRING: &str = "(Ljava/lang/String;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Currency(bool),
    New(bool),
    Factory(bool),
    Clone,
    Locale,
    Compare(bool),
    Character(i32, bool),
    Text(i32, bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (DecimalSymbols, "<init>", "()V" | LOCALE_ARG) => Self::New(descriptor == LOCALE_ARG),
        (DecimalSymbols, "getInstance", SYMBOLS | LOCALIZED_SYMBOLS) => Self::Factory(descriptor == LOCALIZED_SYMBOLS),
        (DecimalSymbols, "clone", "()Ljava/lang/Object;") => Self::Clone,
        (DecimalSymbols,"setInternationalCurrencySymbol",SET_STRING)=>Self::Text(abi::INTERNATIONAL_CURRENCY,true),
        (DecimalSymbols,"getLocale",LOCALE)=>Self::Locale,
        (DecimalSymbols,"equals","(Ljava/lang/Object;)Z")=>Self::Compare(false),
        (DecimalSymbols,"hashCode","()I")=>Self::Compare(true),
        (DecimalSymbols, "getZeroDigit", CHARACTER) => Self::Character(abi::ZERO_DIGIT, false),
        (DecimalSymbols, "setZeroDigit", SET_CHARACTER) => Self::Character(abi::ZERO_DIGIT, true),
        (DecimalSymbols, "getGroupingSeparator", CHARACTER) => Self::Character(abi::GROUPING_SEPARATOR, false),
        (DecimalSymbols, "setGroupingSeparator", SET_CHARACTER) => Self::Character(abi::GROUPING_SEPARATOR, true),
        (DecimalSymbols, "getDecimalSeparator", CHARACTER) => Self::Character(abi::DECIMAL_SEPARATOR, false),
        (DecimalSymbols, "setDecimalSeparator", SET_CHARACTER) => Self::Character(abi::DECIMAL_SEPARATOR, true),
        (DecimalSymbols, "getPerMill", CHARACTER) => Self::Character(abi::PER_MILL, false),
        (DecimalSymbols, "setPerMill", SET_CHARACTER) => Self::Character(abi::PER_MILL, true),
        (DecimalSymbols, "getPercent", CHARACTER) => Self::Character(abi::PERCENT, false),
        (DecimalSymbols, "setPercent", SET_CHARACTER) => Self::Character(abi::PERCENT, true),
        (DecimalSymbols, "getDigit", CHARACTER) => Self::Character(abi::DIGIT, false),
        (DecimalSymbols, "setDigit", SET_CHARACTER) => Self::Character(abi::DIGIT, true),
        (DecimalSymbols, "getPatternSeparator", CHARACTER) => Self::Character(abi::PATTERN_SEPARATOR, false),
        (DecimalSymbols, "setPatternSeparator", SET_CHARACTER) => Self::Character(abi::PATTERN_SEPARATOR, true),
        (DecimalSymbols, "getMinusSign", CHARACTER) => Self::Character(abi::MINUS_SIGN, false),
        (DecimalSymbols, "setMinusSign", SET_CHARACTER) => Self::Character(abi::MINUS_SIGN, true),
        (DecimalSymbols, "getMonetaryDecimalSeparator", CHARACTER) => Self::Character(abi::MONETARY_DECIMAL_SEPARATOR, false),
        (DecimalSymbols, "setMonetaryDecimalSeparator", SET_CHARACTER) => Self::Character(abi::MONETARY_DECIMAL_SEPARATOR, true),
        (DecimalSymbols, "getMonetaryGroupingSeparator", CHARACTER) => Self::Character(abi::MONETARY_GROUPING_SEPARATOR, false),
        (DecimalSymbols, "setMonetaryGroupingSeparator", SET_CHARACTER) => Self::Character(abi::MONETARY_GROUPING_SEPARATOR, true),
        (DecimalSymbols, "getInfinity", STRING) => Self::Text(abi::INFINITY, false),
        (DecimalSymbols, "setInfinity", SET_STRING) => Self::Text(abi::INFINITY, true),
        (DecimalSymbols, "getNaN", STRING) => Self::Text(abi::NAN, false),
        (DecimalSymbols, "setNaN", SET_STRING) => Self::Text(abi::NAN, true),
        (DecimalSymbols, "getCurrency", "()Ljava/util/Currency;") => Self::Currency(false),
        (DecimalSymbols, "setCurrency", "(Ljava/util/Currency;)V") => Self::Currency(true),
        (DecimalSymbols, "getCurrencySymbol", STRING) => Self::Text(abi::CURRENCY_SYMBOL, false),
        (DecimalSymbols, "setCurrencySymbol", SET_STRING) => Self::Text(abi::CURRENCY_SYMBOL, true),
        (DecimalSymbols, "getInternationalCurrencySymbol", STRING) => Self::Text(abi::INTERNATIONAL_CURRENCY, false),
        (DecimalSymbols, "getExponentSeparator", STRING) => Self::Text(abi::EXPONENT_SEPARATOR, false),
        (DecimalSymbols, "setExponentSeparator", SET_STRING) => Self::Text(abi::EXPONENT_SEPARATOR, true),
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Locale => 19,
            Self::Character(abi::MONETARY_GROUPING_SEPARATOR, _) => 15,
            _ => 8,
        }
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Factory(_) => PUBLIC | STATIC,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let locals = match self {
            Self::Locale => {
                locale(class, 0, linker, code)?;
                vec![]
            }
            Self::Compare(hash) => {
                if !hash {
                    collator::exact_class(linker, code)?;
                }
                handle(class, 0, code);
                if hash {
                    code.push(W::RefNull(RefType::EXTERNREF.heap_type));
                } else {
                    read(class, 1, 0, code);
                }
                code.push(W::Call(linker.import(Import::DecimalSymbolsCompare)));
                vec![]
            }
            Self::Currency(set) => return currency(class, 0, set, linker, code),
            Self::New(locale) => {
                code.extend([W::LocalGet(0), cast(class)]);
                initialize(locale.then_some(1), linker, code);
                code.push(write(class, 0));
                vec![]
            }
            Self::Factory(locale) => {
                initialize(locale.then_some(0), linker, code);
                code.push(W::StructNew(
                    linker.builtin_instance(DecimalSymbols.builtin()),
                ));
                vec![]
            }
            Self::Clone => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(linker.object_clone()),
                    W::LocalTee(1),
                    cast(class),
                ]);
                handle(class, 0, code);
                code.extend([
                    W::Call(linker.import(Import::DecimalSymbolsClone)),
                    write(class, 0),
                    W::LocalGet(1),
                ]);
                vec![PAYLOAD]
            }
            Self::Character(key, set) => {
                handle(class, 0, code);
                code.extend([
                    W::I32Const(key),
                    if set { W::LocalGet(1) } else { W::I32Const(-1) },
                    W::Call(linker.import(Import::DecimalSymbolsChar)),
                ]);
                if set {
                    code.push(W::Drop);
                }
                vec![]
            }
            Self::Text(key, set) => {
                let string = linker.runtime_string();
                let chars = linker.classes.load("[C")?;
                handle(class, 0, code);
                code.extend([W::I32Const(key), W::I32Const(i32::from(set))]);
                if set {
                    if key == abi::EXPONENT_SEPARATOR || linker.classes.target_release() >= 25 {
                        nonnull(1, linker, code);
                    }
                    code.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::If(BlockType::Result(ValType::Ref(RefType {
                            nullable: true,
                            heap_type: HeapType::Concrete(chars),
                        }))),
                        W::RefNull(HeapType::Concrete(chars)),
                        W::Else,
                    ]);
                    code.extend(standard::text(1, string, chars));
                    code.push(W::End);
                } else {
                    code.push(W::RefNull(HeapType::Concrete(chars)));
                }
                code.extend([
                    W::I32Const(0),
                    W::ArrayNewDefault(chars),
                    W::Call(linker.import(Import::DecimalSymbolsText)),
                ]);
                if set {
                    code.push(W::Drop);
                    vec![]
                } else {
                    code.extend([
                        W::LocalTee(1),
                        W::RefIsNull,
                        W::If(BlockType::Result(PAYLOAD)),
                        W::RefNull(NULL_REF),
                        W::Else,
                        W::LocalGet(1),
                        W::StructNew(string),
                        W::End,
                    ]);
                    vec![PAYLOAD]
                }
            }
        };
        Ok(locals)
    }
}

pub(super) fn initialize<R: Read + Seek>(
    locale: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if let Some(local) = locale {
        nonnull(local, linker, code);
        code.push(W::LocalGet(local));
    } else {
        code.push(W::Call(linker.format_locale()));
    }
    code.extend([
        W::RefCastNonNull(HeapType::Abstract {
            shared: false,
            ty: AbstractHeapType::Struct,
        }),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::DecimalSymbolsNew)),
    ]);
}

fn handle(class: u32, receiver: u32, code: &mut Vec<W<'static>>) {
    read(class, receiver, 0, code);
    code.push(W::RefAsNonNull);
}

pub(super) fn currency<R: Read + Seek>(
    class: u32,
    slot: u32,
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let currency = Builtin::Collections(crate::wasm::bytecode::collections::Class::Currency);
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    if set {
        nonnull(1, linker, code);
        code.extend([
            W::LocalGet(1),
            W::Call(virtual_call(currency, "getCurrencyCode", STRING, linker)?),
            W::LocalSet(2),
        ]);
        // A cloned formatter may still share the symbols handle.
        code.extend([W::LocalGet(0), cast(class)]);
        read(class, 0, slot, code);
        code.extend([
            W::RefAsNonNull,
            W::Call(linker.import(Import::DecimalSymbolsClone)),
            write(class, slot),
        ]);
    }
    if !set {
        read(class, 0, slot, code);
        code.extend([
            W::RefAsNonNull,
            W::I32Const(1),
            W::I32Const(0),
            W::ArrayNewDefault(chars),
            W::Call(linker.import(Import::DecimalSymbolsMeta)),
            W::LocalTee(1),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
            W::LocalGet(1),
            cast(chars),
            W::StructNew(string),
            W::Call(crate::wasm::bytecode::instant::static_call(
                class,
                currency,
                "getInstance",
                "(Ljava/lang/String;)Ljava/util/Currency;",
                linker,
            )?),
        ]);
        return Ok(vec![PAYLOAD]);
    }
    read(class, 0, slot, code);
    code.extend([
        W::RefAsNonNull,
        W::I32Const(abi::INTERNATIONAL_CURRENCY),
        W::I32Const(1),
    ]);
    code.extend(standard::text(2, string, chars));
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(Import::DecimalSymbolsText)),
        W::Drop,
    ]);
    Ok(vec![PAYLOAD])
}

pub(super) fn locale<R: Read + Seek>(
    class: u32,
    slot: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = l.classes.load("[C")?;
    read(class, 0, slot, b);
    b.extend([
        W::RefAsNonNull,
        W::I32Const(0),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(l.import(Import::DecimalSymbolsMeta)),
        cast(chars),
        W::StructNew(l.runtime_string()),
        W::Call(crate::wasm::bytecode::instant::static_call(
            class,
            Builtin::Collections(crate::wasm::bytecode::collections::Class::Locale),
            "forLanguageTag",
            "(Ljava/lang/String;)Ljava/util/Locale;",
            l,
        )?),
    ]);
    Ok(())
}
