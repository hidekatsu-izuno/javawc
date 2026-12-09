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
        exceptions::{Builtin, PAYLOAD},
        link::Linker,
        standard,
    },
};

use super::{
    Class,
    Class::Locale,
    list::{cast, get},
};

pub(super) const LOCALE_DESCRIPTOR: &str = "()Ljava/util/Locale;";
const STRING: &str = "()Ljava/lang/String;";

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
    Part(u32),
    Text,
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
        (Locale, "getLanguage", STRING) => Self::Part(0),
        (Locale, "getScript", STRING) => Self::Part(1),
        (Locale, "getCountry", STRING) => Self::Part(2),
        (Locale, "getVariant", STRING) => Self::Part(3),
        (Locale, "toString", STRING) => Self::Text,
        (Locale, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (Locale, "hashCode", "()I") => Self::Hash,
        (Locale, "clone", "()Ljava/lang/Object;") => Self::Clone,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub fn access(self) -> u16 {
        if matches!(self, Self::Factory(_) | Self::Default | Self::SetDefault) {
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
                ]);
                Vec::new()
            }
            Self::Part(field) => {
                code.extend(get(class, field, 0));
                Vec::new()
            }
            Self::Text => {
                let chars = linker.classes.load("[C")?;
                let string = linker.runtime_string();
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(0),
                    W::ArrayNewDefault(chars),
                    W::Call(linker.import(Import::LocaleText)),
                    W::RefCastNonNull(wasm_encoder::HeapType::Concrete(chars)),
                    W::StructNew(string),
                ]);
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
                for field in 0..4 {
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
    code.push(W::StructNew(class));
}
