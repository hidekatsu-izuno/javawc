//! Locale identities used by the headless runtime.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W};

use crate::java::classfile::{PUBLIC, STATIC};
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        Body, concat,
        documents::nonnull,
        enums,
        exceptions::{self, Builtin, PAYLOAD},
        link::Linker,
        standard,
    },
};

use super::{
    Class,
    Class::{Locale, LocaleCategory},
    list::{cast, get},
};

pub(super) const LOCALE_DESCRIPTOR: &str = "()Ljava/util/Locale;";
const CATEGORY: Builtin = Builtin::Collections(LocaleCategory);
pub(in crate::wasm::bytecode) const CATEGORIES: &[&str] = &["DISPLAY", "FORMAT"];
const STRING: &str = "()Ljava/lang/String;";
const LOCALIZED_NAME: &str = "(Ljava/util/Locale;)Ljava/lang/String;";
const EXTENSIONS: u32 = 4;

pub(in crate::wasm::bytecode) const CONSTANTS: &[&str] = &[
    "ROOT",
    "CHINA",
    "PRC",
    "TAIWAN",
    "ENGLISH",
    "FRENCH",
    "GERMAN",
    "ITALIAN",
    "JAPANESE",
    "KOREAN",
    "CHINESE",
    "SIMPLIFIED_CHINESE",
    "TRADITIONAL_CHINESE",
    "FRANCE",
    "GERMANY",
    "ITALY",
    "JAPAN",
    "KOREA",
    "UK",
    "US",
    "CANADA",
    "CANADA_FRENCH",
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    New(u32),
    Factory(u32),
    Default,
    SetDefault,
    CategoryDefault(bool),
    CategoryValues,
    CategoryValueOf,
    Part(u32),
    Text(bool),
    Available,
    ParseTag,
    HasExtensions,
    StripExtensions,
    Display { country: bool, explicit: bool },
    Equals,
    Hash,
    Clone,
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Locale, "<init>", "(Ljava/lang/String;)V") => Self::New(1),
        (Locale, "<init>", "(Ljava/lang/String;Ljava/lang/String;)V") => Self::New(2),
        (Locale, "<init>", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V") => Self::New(3),
        (Locale, "of", "(Ljava/lang/String;)Ljava/util/Locale;") => Self::Factory(1),
        (Locale, "of", "(Ljava/lang/String;Ljava/lang/String;)Ljava/util/Locale;") => Self::Factory(2),
        (Locale, "of", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/util/Locale;") => Self::Factory(3),
        (Locale, "getDefault", LOCALE_DESCRIPTOR) => Self::Default,
        (Locale, "setDefault", "(Ljava/util/Locale;)V") => Self::SetDefault,
        (Locale, "getDefault", "(Ljava/util/Locale$Category;)Ljava/util/Locale;") => Self::CategoryDefault(false),
        (Locale, "setDefault", "(Ljava/util/Locale$Category;Ljava/util/Locale;)V") => Self::CategoryDefault(true),
        (LocaleCategory, "values", "()[Ljava/util/Locale$Category;") => Self::CategoryValues,
        (LocaleCategory, "valueOf", "(Ljava/lang/String;)Ljava/util/Locale$Category;") => Self::CategoryValueOf,
        (Locale, "getLanguage", STRING) => Self::Part(0),
        (Locale, "getScript", STRING) => Self::Part(1),
        (Locale, "getCountry", STRING) => Self::Part(2),
        (Locale, "getVariant", STRING) => Self::Part(3),
        (Locale, "toString" | "toLanguageTag", STRING) => Self::Text(name == "toLanguageTag"),
        (Locale, "getAvailableLocales", "()[Ljava/util/Locale;") => Self::Available,
        (Locale, "forLanguageTag", "(Ljava/lang/String;)Ljava/util/Locale;") => Self::ParseTag,
        (Locale, "hasExtensions", "()Z") => Self::HasExtensions,
        (Locale, "stripExtensions", LOCALE_DESCRIPTOR) => Self::StripExtensions,
        (Locale, "getDisplayLanguage" | "getDisplayCountry", STRING | LOCALIZED_NAME) =>
            Self::Display { country: name == "getDisplayCountry", explicit: descriptor == LOCALIZED_NAME },
        (Locale, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (Locale, "hashCode", "()I") => Self::Hash,
        (Locale, "clone", "()Ljava/lang/Object;") => Self::Clone,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub fn access(self) -> u16 {
        if matches!(
            self,
            Self::Factory(_)
                | Self::Default
                | Self::SetDefault
                | Self::CategoryDefault(_)
                | Self::CategoryValues
                | Self::CategoryValueOf
                | Self::Available
                | Self::ParseTag
        ) {
            PUBLIC | STATIC
        } else {
            PUBLIC
        }
    }

    pub fn since(self) -> u16 {
        if matches!(self, Self::Factory(_)) {
            19
        } else {
            8
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::New(arity) => {
                initialize(class, 0, 1, arity, 0, linker, &mut code)?;
                Vec::new()
            }
            Self::Factory(arity) => {
                let concrete = linker.builtin_instance(Builtin::Collections(Locale));
                code.extend([W::StructNewDefault(concrete), W::LocalSet(arity)]);
                initialize(class, arity, 0, arity, 0, linker, &mut code)?;
                code.push(W::LocalGet(arity));
                vec![PAYLOAD]
            }
            Self::Default => {
                let global = linker.default_locale();
                emit_default(class, global, 1, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::SetDefault => {
                nonnull(0, linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::GlobalSet(linker.default_locale()),
                    W::LocalGet(0),
                    W::GlobalSet(linker.format_locale_slot()),
                    W::LocalGet(0),
                    W::GlobalSet(linker.display_locale_slot()),
                ]);
                Vec::new()
            }
            Self::CategoryDefault(set) => {
                nonnull(0, linker, &mut code);
                if set {
                    nonnull(1, linker, &mut code);
                }
                let enumeration = linker.classes.load_builtin(Builtin::Enum);
                code.extend(get(enumeration, 1, 0));
                code.extend([
                    W::I32Eqz,
                    W::If(if set {
                        BlockType::Empty
                    } else {
                        BlockType::Result(PAYLOAD)
                    }),
                ]);
                let display = linker.display_locale_slot();
                if set {
                    code.extend([
                        W::LocalGet(1),
                        W::GlobalSet(display),
                        W::Else,
                        W::LocalGet(1),
                        W::GlobalSet(linker.format_locale_slot()),
                    ]);
                } else {
                    emit_default(class, display, 3, linker, &mut code)?;
                    code.extend([W::Else, W::Call(linker.format_locale())]);
                }
                code.push(W::End);
                Vec::new()
            }
            Self::CategoryValues => {
                enums::values(CATEGORY, linker, &mut code)?;
                Vec::new()
            }
            Self::CategoryValueOf => {
                enums::value_of(CATEGORY, linker, &mut code);
                Vec::new()
            }
            Self::Part(field) => {
                code.extend(get(class, field, 0));
                Vec::new()
            }
            Self::Text(tag) => {
                let chars = linker.classes.load("[C")?;
                let string = linker.runtime_string();
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(0),
                    W::ArrayNewDefault(chars),
                    W::Call(linker.import(if tag {
                        Import::LocaleLanguageTag
                    } else {
                        Import::LocaleText
                    })),
                    W::RefCastNonNull(wasm_encoder::HeapType::Concrete(chars)),
                    W::StructNew(string),
                ]);
                Vec::new()
            }
            Self::Available => {
                super::super::text::locales_array(Import::AvailableLocales, linker, &mut code)?;
                Vec::new()
            }
            Self::ParseTag => {
                let null_parameter = match linker.classes.target_release() {
                    17 => Some("<parameter1>"),
                    release if release >= 21 => Some("s"),
                    _ => None,
                };
                if let Some(parameter) = null_parameter {
                    let message = concat::word(
                        &format!(
                            "Cannot invoke \"String.length()\" because \"{parameter}\" is null"
                        ),
                        linker,
                    );
                    code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
                    exceptions::throw_new_with_message(
                        linker.exception(Builtin::NullPointerException),
                        W::Call(message),
                        &mut code,
                    );
                    code.push(W::End);
                } else {
                    nonnull(0, linker, &mut code);
                }
                let locale = linker.builtin_instance(Builtin::Collections(Locale));
                let string = linker.runtime_string();
                let chars = linker.classes.load("[C")?;
                code.extend([
                    W::StructNewDefault(locale),
                    W::LocalTee(1),
                    cast(locale),
                    W::Call(concat::word("", linker)),
                    cast(string),
                ]);
                code.extend(standard::text(0, string, chars));
                code.extend([
                    W::I32Const(i32::from(linker.classes.target_release())),
                    W::Call(linker.import(Import::LocaleParseLanguageTag)),
                    W::LocalGet(1),
                ]);
                vec![PAYLOAD]
            }
            Self::StripExtensions => {
                code.extend(get(class, EXTENSIONS, 0));
                code.extend([
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Return,
                    W::End,
                ]);
                for field in 0..EXTENSIONS {
                    code.extend(get(class, field, 0));
                }
                code.extend([
                    W::RefNull(crate::wasm::bytecode::link::NULL_REF),
                    W::StructNew(class),
                ]);
                Vec::new()
            }
            Self::HasExtensions => {
                code.extend(get(class, EXTENSIONS, 0));
                code.extend([W::RefIsNull, W::I32Eqz]);
                Vec::new()
            }
            Self::Equals => {
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::I32Const(1),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                ]);
                linker.type_test(class, &mut code);
                code.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                let equals = linker.string_equals();
                for field in 0..4 {
                    code.extend(get(class, field, 0));
                    code.extend(get(class, field, 1));
                    code.push(W::Call(equals));
                    if field != 0 {
                        code.push(W::I32And);
                    }
                }
                code.extend(get(class, EXTENSIONS, 0));
                code.push(W::LocalTee(2));
                code.extend(get(class, EXTENSIONS, 1));
                code.extend([
                    W::LocalTee(3),
                    W::RefEq,
                    W::If(BlockType::Result(wasm_encoder::ValType::I32)),
                    W::I32Const(1),
                    W::Else,
                    W::LocalGet(2),
                    W::RefIsNull,
                    W::If(BlockType::Result(wasm_encoder::ValType::I32)),
                    W::I32Const(0),
                    W::Else,
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(equals),
                    W::End,
                    W::End,
                    W::I32And,
                ]);
                vec![PAYLOAD; 2]
            }
            Self::Display { country, explicit } => {
                let chars = linker.classes.load("[C")?;
                let string = linker.runtime_string();
                code.extend([W::LocalGet(0), cast(class)]);
                if explicit {
                    nonnull(1, linker, &mut code);
                    code.push(W::LocalGet(1));
                } else {
                    let slot = linker.display_locale_slot();
                    emit_default(class, slot, 3, linker, &mut code)?;
                }
                code.extend([
                    cast(class),
                    W::I32Const(0),
                    W::ArrayNewDefault(chars),
                    W::I32Const(i32::from(country)),
                    W::I32Const(i32::from(linker.classes.target_release())),
                    W::Call(linker.import(Import::LocaleDisplayNamePart)),
                    W::RefCastNonNull(HeapType::Concrete(chars)),
                    W::StructNew(string),
                ]);
                Vec::new()
            }
            Self::Hash => {
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(i32::from(linker.classes.target_release())),
                    W::Call(linker.import(Import::LocaleHash)),
                ]);
                Vec::new()
            }
            Self::Clone => {
                for field in 0..=EXTENSIONS {
                    code.extend(get(class, field, 0));
                }
                code.push(W::StructNew(class));
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(in crate::wasm::bytecode) fn emit_default<R: Read + Seek>(
    class: u32,
    global: u32,
    mode: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::GlobalGet(global),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::StructNewDefault(class),
        W::LocalSet(0),
    ]);
    initialize(class, 0, 0, 0, mode, linker, code)?;
    code.extend([
        W::LocalGet(0),
        W::GlobalSet(global),
        W::End,
        W::GlobalGet(global),
    ]);
    Ok(())
}

fn initialize<R: Read + Seek>(
    class: u32,
    receiver: u32,
    first_argument: u32,
    arity: u32,
    default: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    for local in first_argument..first_argument + arity {
        nonnull(local, linker, code);
    }
    code.extend([
        W::LocalGet(receiver),
        cast(class),
        W::Call(concat::word("", linker)),
        cast(string),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
    ]);
    for offset in 0..3 {
        if offset < arity {
            code.extend(standard::text(first_argument + offset, string, chars));
        } else {
            code.push(W::RefNull(HeapType::Concrete(chars)));
        }
    }
    code.extend([
        W::I32Const(default),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::LocaleInitialize)),
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn emit_constant<R: Read + Seek>(
    class: u32,
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let builtin = Builtin::Collections(Locale);
    let alias = match name {
        "CHINA" | "PRC" => Some("SIMPLIFIED_CHINESE"),
        "TAIWAN" => Some("TRADITIONAL_CHINESE"),
        _ => None,
    };
    if let Some(alias) = alias {
        code.push(W::GlobalGet(linker.object_constant(builtin, alias).index));
        return;
    }
    let (language, country) = match name {
        "ROOT" => ("", ""),
        "ENGLISH" => ("en", ""),
        "FRENCH" => ("fr", ""),
        "GERMAN" => ("de", ""),
        "ITALIAN" => ("it", ""),
        "JAPANESE" => ("ja", ""),
        "KOREAN" => ("ko", ""),
        "CHINESE" => ("zh", ""),
        "SIMPLIFIED_CHINESE" => ("zh", "CN"),
        "TRADITIONAL_CHINESE" => ("zh", "TW"),
        "FRANCE" => ("fr", "FR"),
        "GERMANY" => ("de", "DE"),
        "ITALY" => ("it", "IT"),
        "JAPAN" => ("ja", "JP"),
        "KOREA" => ("ko", "KR"),
        "UK" => ("en", "GB"),
        "US" => ("en", "US"),
        "CANADA" => ("en", "CA"),
        "CANADA_FRENCH" => ("fr", "CA"),
        _ => unreachable!("unexpected Locale constant"),
    };
    linker.builtin_instance(builtin);
    code.extend([language, "", country, ""].map(|text| W::Call(concat::word(text, linker))));
    code.extend([
        W::RefNull(crate::wasm::bytecode::link::NULL_REF),
        W::StructNew(class),
    ]);
}
