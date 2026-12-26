//! Locale identities used by the headless runtime.

mod equivalents;
mod iso;
mod matching;
mod range;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{MethodRef, PUBLIC, STATIC};
use crate::wasm::{
    archive_runtime::{Import, locale_builder as builder, locale_display as display},
    bytecode::{
        Body,
        boxing::Primitive,
        concat,
        documents::nonnull,
        enums,
        exceptions::{self, Builtin, PAYLOAD},
        link::Linker,
        standard,
    },
};

use super::{
    Class,
    Class::{
        FilteringMode, IllformedLocaleException, IsoCountryCode, LanguageRange, Locale,
        LocaleBuilder, LocaleCategory,
    },
    list::{cast, get},
};

pub(super) const LOCALE_DESCRIPTOR: &str = "()Ljava/util/Locale;";
const ISO_COUNTRY: Builtin = Builtin::Collections(IsoCountryCode);
const CATEGORY: Builtin = Builtin::Collections(LocaleCategory);
pub(in crate::wasm::bytecode) const CATEGORIES: &[&str] = &["DISPLAY", "FORMAT"];
const STRING: &str = "()Ljava/lang/String;";
const LOCALIZED_NAME: &str = "(Ljava/util/Locale;)Ljava/lang/String;";
const EXTENSIONS: u32 = 4;
pub(in crate::wasm::bytecode) const ERROR_INDEX: u32 = exceptions::THROWABLE_FIELDS.len() as u32;
const BUILDER_TEXT: &str = "(Ljava/lang/String;)Ljava/util/Locale$Builder;";
const BUILDER_CLEAR: &str = "()Ljava/util/Locale$Builder;";
const INDEXED_ERROR: &str = "(Ljava/lang/String;I)V";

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
    ModeValues,
    ModeValueOf,
    Match {
        tags: bool,
        lookup: bool,
        explicit: bool,
    },
    RangeNew(bool),
    RangePart(u32),
    RangeParse,
    RangeMap(bool),
    RangeEquals,
    RangeHash,
    RangeText,
    IsoValues,
    IsoValueOf,
    IsoArray(bool),
    IsoSet,
    IsoThree(bool),
    CategoryValues,
    CategoryValueOf,
    Part(u32),
    Text(bool),
    Available(bool),
    ParseTag,
    FoldTag,
    BuilderNew,
    BuilderUpdate(i32),
    BuilderBuild,
    ErrorConstructor(u32),
    ErrorIndex,
    HasExtensions,
    ExtensionValue(bool),
    ExtensionKeys,
    UnicodeNames(bool),
    StripExtensions,
    Display {
        part: i32,
        explicit: bool,
    },
    Equals,
    Hash,
    Clone,
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (LocaleBuilder, "<init>", "()V") => Self::BuilderNew,
        (LocaleBuilder, "build", "()Ljava/util/Locale;") => Self::BuilderBuild,
        (LocaleBuilder, "setLocale", "(Ljava/util/Locale;)Ljava/util/Locale$Builder;") => Self::BuilderUpdate(builder::LOCALE),
        (LocaleBuilder, "setLanguageTag", BUILDER_TEXT) => Self::BuilderUpdate(builder::TAG),
        (LocaleBuilder, "setLanguage", BUILDER_TEXT) => Self::BuilderUpdate(builder::LANGUAGE),
        (LocaleBuilder, "setScript", BUILDER_TEXT) => Self::BuilderUpdate(builder::SCRIPT),
        (LocaleBuilder, "setRegion", BUILDER_TEXT) => Self::BuilderUpdate(builder::REGION),
        (LocaleBuilder, "setVariant", BUILDER_TEXT) => Self::BuilderUpdate(builder::VARIANT),
        (LocaleBuilder, "setExtension", "(CLjava/lang/String;)Ljava/util/Locale$Builder;") => Self::BuilderUpdate(builder::EXTENSION),
        (LocaleBuilder, "setUnicodeLocaleKeyword", "(Ljava/lang/String;Ljava/lang/String;)Ljava/util/Locale$Builder;") => Self::BuilderUpdate(builder::KEYWORD),
        (LocaleBuilder, "addUnicodeLocaleAttribute", BUILDER_TEXT) => Self::BuilderUpdate(builder::ADD),
        (LocaleBuilder, "removeUnicodeLocaleAttribute", BUILDER_TEXT) => Self::BuilderUpdate(builder::REMOVE),
        (LocaleBuilder, "clear", BUILDER_CLEAR) => Self::BuilderUpdate(builder::CLEAR),
        (LocaleBuilder, "clearExtensions", BUILDER_CLEAR) => Self::BuilderUpdate(builder::CLEAR_EXTENSIONS),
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
        (Locale, "filter", "(Ljava/util/List;Ljava/util/Collection;)Ljava/util/List;") => Self::Match { tags: false, lookup: false, explicit: false },
        (Locale, "filter", "(Ljava/util/List;Ljava/util/Collection;Ljava/util/Locale$FilteringMode;)Ljava/util/List;") => Self::Match { tags: false, lookup: false, explicit: true },
        (Locale, "filterTags", "(Ljava/util/List;Ljava/util/Collection;)Ljava/util/List;") => Self::Match { tags: true, lookup: false, explicit: false },
        (Locale, "filterTags", "(Ljava/util/List;Ljava/util/Collection;Ljava/util/Locale$FilteringMode;)Ljava/util/List;") => Self::Match { tags: true, lookup: false, explicit: true },
        (Locale, "lookup", "(Ljava/util/List;Ljava/util/Collection;)Ljava/util/Locale;") => Self::Match { tags: false, lookup: true, explicit: false },
        (Locale, "lookupTag", "(Ljava/util/List;Ljava/util/Collection;)Ljava/lang/String;") => Self::Match { tags: true, lookup: true, explicit: false },
        (FilteringMode, "values", "()[Ljava/util/Locale$FilteringMode;") => Self::ModeValues,
        (FilteringMode, "valueOf", "(Ljava/lang/String;)Ljava/util/Locale$FilteringMode;") => Self::ModeValueOf,
        (LanguageRange, "<init>", "(Ljava/lang/String;)V") => Self::RangeNew(false),
        (LanguageRange, "<init>", "(Ljava/lang/String;D)V") => Self::RangeNew(true),
        (LanguageRange, "getRange", STRING) => Self::RangePart(0),
        (LanguageRange, "getWeight", "()D") => Self::RangePart(1),
        (LanguageRange, "parse", "(Ljava/lang/String;)Ljava/util/List;") => Self::RangeParse,
        (LanguageRange, "parse", "(Ljava/lang/String;Ljava/util/Map;)Ljava/util/List;") => Self::RangeMap(true),
        (LanguageRange, "mapEquivalents", "(Ljava/util/List;Ljava/util/Map;)Ljava/util/List;") => Self::RangeMap(false),
        (LanguageRange, "equals", "(Ljava/lang/Object;)Z") => Self::RangeEquals,
        (LanguageRange, "hashCode", "()I") => Self::RangeHash,
        (LanguageRange, "toString", STRING) => Self::RangeText,
        (IsoCountryCode, "values", "()[Ljava/util/Locale$IsoCountryCode;") => Self::IsoValues,
        (IsoCountryCode, "valueOf", "(Ljava/lang/String;)Ljava/util/Locale$IsoCountryCode;") => Self::IsoValueOf,
        (Locale, "getISOLanguages", "()[Ljava/lang/String;") => Self::IsoArray(false),
        (Locale, "getISOCountries", "()[Ljava/lang/String;") => Self::IsoArray(true),
        (Locale, "getISOCountries", "(Ljava/util/Locale$IsoCountryCode;)Ljava/util/Set;") => Self::IsoSet,
        (Locale, "getISO3Language", STRING) => Self::IsoThree(false),
        (Locale, "getISO3Country", STRING) => Self::IsoThree(true),
        (LocaleCategory, "values", "()[Ljava/util/Locale$Category;") => Self::CategoryValues,
        (LocaleCategory, "valueOf", "(Ljava/lang/String;)Ljava/util/Locale$Category;") => Self::CategoryValueOf,
        (Locale, "getLanguage", STRING) => Self::Part(0),
        (Locale, "getScript", STRING) => Self::Part(1),
        (Locale, "getCountry", STRING) => Self::Part(2),
        (Locale, "getVariant", STRING) => Self::Part(3),
        (Locale, "toString" | "toLanguageTag", STRING) => Self::Text(name == "toLanguageTag"),
        (Locale, "getAvailableLocales", "()[Ljava/util/Locale;") => Self::Available(false),
        (Locale, "availableLocales", "()Ljava/util/stream/Stream;") => Self::Available(true),
        (Locale, "forLanguageTag", "(Ljava/lang/String;)Ljava/util/Locale;") => Self::ParseTag,
        (Locale, "caseFoldLanguageTag", "(Ljava/lang/String;)Ljava/lang/String;") => Self::FoldTag,
        (IllformedLocaleException, "<init>", "()V") => Self::ErrorConstructor(0),
        (IllformedLocaleException, "<init>", "(Ljava/lang/String;)V") => Self::ErrorConstructor(1),
        (IllformedLocaleException, "<init>", INDEXED_ERROR) => Self::ErrorConstructor(2),
        (IllformedLocaleException, "getErrorIndex", "()I") => Self::ErrorIndex,
        (Locale, "hasExtensions", "()Z") => Self::HasExtensions,
        (Locale, "getExtensionKeys", "()Ljava/util/Set;") => Self::ExtensionKeys,
        (Locale, "getUnicodeLocaleKeys", "()Ljava/util/Set;") => Self::UnicodeNames(false),
        (Locale, "getUnicodeLocaleAttributes", "()Ljava/util/Set;") => Self::UnicodeNames(true),
        (Locale, "getExtension", "(C)Ljava/lang/String;") => Self::ExtensionValue(false),
        (Locale, "getUnicodeLocaleType", "(Ljava/lang/String;)Ljava/lang/String;") => Self::ExtensionValue(true),
        (Locale, "stripExtensions", LOCALE_DESCRIPTOR) => Self::StripExtensions,
        (Locale, "getDisplayLanguage" | "getDisplayCountry" | "getDisplayScript" | "getDisplayVariant" | "getDisplayName", STRING | LOCALIZED_NAME) =>
            Self::Display {
                part: match name {
                    "getDisplayLanguage" => display::LANGUAGE,
                    "getDisplayCountry" => display::COUNTRY,
                    "getDisplayScript" => display::SCRIPT,
                    "getDisplayVariant" => display::VARIANT,
                    _ => display::NAME,
                },
                explicit: descriptor == LOCALIZED_NAME,
            },
        (Locale, "equals", "(Ljava/lang/Object;)Z") => Self::Equals,
        (Locale, "hashCode", "()I") => Self::Hash,
        (Locale, "clone", "()Ljava/lang/Object;") => Self::Clone,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub fn access(self) -> u16 {
        if let Self::Display { part, explicit: false } = self && part != display::SCRIPT {
            return PUBLIC | crate::java::classfile::FINAL;
        }
        if matches!(
            self,
            Self::Factory(_)
                | Self::Default
                | Self::SetDefault
                | Self::CategoryDefault(_)
                | Self::ModeValues
                | Self::ModeValueOf
                | Self::Match { .. }
                | Self::RangeParse
                | Self::RangeMap(_)
                | Self::IsoValues
                | Self::IsoValueOf
                | Self::IsoArray(_)
                | Self::IsoSet
                | Self::CategoryValues
                | Self::CategoryValueOf
                | Self::Available(_)
                | Self::ParseTag
                | Self::FoldTag
        ) {
            PUBLIC | STATIC
        } else {
            PUBLIC
        }
    }

    pub fn since(self) -> u16 {
        match self {
            Self::IsoValues | Self::IsoValueOf | Self::IsoSet | Self::RangeText => 9,
            Self::Factory(_) => 19,
            Self::FoldTag | Self::Available(true) => 21,
            _ => 8,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::BuilderNew => {
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::Call(linker.import(Import::LocaleBuilderNew)),
                    super::list::set(class, 0),
                ]);
                Vec::new()
            }
            Self::BuilderBuild => {
                let locale = linker.builtin_instance(Builtin::Collections(Locale));
                let string = linker.runtime_string();
                let chars = linker.classes.load("[C")?;
                code.extend(get(class, 0, 0));
                code.extend([
                    W::RefAsNonNull,
                    W::StructNewDefault(locale),
                    W::LocalTee(1),
                    cast(locale),
                    W::StructNewDefault(string),
                    W::I32Const(0),
                    W::ArrayNewDefault(chars),
                    W::I32Const(i32::from(linker.classes.target_release())),
                    W::Call(linker.import(Import::LocaleBuilderBuild)),
                    W::LocalGet(1),
                ]);
                vec![PAYLOAD]
            }
            Self::BuilderUpdate(op) => builder_update(class, op, linker, &mut code)?,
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
            Self::RangeNew(weighted) => range::initialize(class, weighted, linker, &mut code)?,
            Self::ModeValues => {
                enums::values(Builtin::Collections(FilteringMode), linker, &mut code)?;
                Vec::new()
            }
            Self::ModeValueOf => {
                enums::value_of(Builtin::Collections(FilteringMode), linker, &mut code);
                Vec::new()
            }
            Self::Match {
                tags,
                lookup,
                explicit,
            } => matching::emit(tags, lookup, explicit, linker, &mut code)?,
            Self::RangeMap(parse) => equivalents::emit(class, parse, linker, &mut code)?,
            Self::RangeParse => range::parse(linker, &mut code)?,
            Self::RangeEquals => {
                range::equals(class, linker, &mut code);
                Vec::new()
            }
            Self::RangeHash => {
                range::hash(class, linker, &mut code)?;
                Vec::new()
            }
            Self::RangeText => {
                range::text(class, linker, &mut code)?;
                Vec::new()
            }
            Self::IsoArray(country) => iso::array(country, linker, &mut code)?,
            Self::IsoSet => iso::set(class, linker, &mut code)?,
            Self::IsoThree(country) => iso::three(class, country, linker, &mut code)?,
            Self::IsoValues => {
                enums::values(ISO_COUNTRY, linker, &mut code)?;
                Vec::new()
            }
            Self::IsoValueOf => {
                enums::value_of(ISO_COUNTRY, linker, &mut code);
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
            Self::Part(field) | Self::RangePart(field) => {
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
            Self::Available(stream) => {
                let locals = super::super::text::spi::available(None, linker, &mut code)?;
                if stream {
                    code.push(W::Call(super::super::instant::static_call(
                        class,
                        Builtin::Streams(super::super::streams::Class::Arrays),
                        "stream",
                        "([Ljava/lang/Object;)Ljava/util/stream/Stream;",
                        linker,
                    )?));
                }
                locals
            }
            Self::ErrorConstructor(arity) => {
                error_constructor(class, arity, linker, &mut code)?;
                Vec::new()
            }
            Self::ErrorIndex => {
                code.extend(get(class, ERROR_INDEX, 0));
                Vec::new()
            }
            Self::FoldTag => {
                fold_tag(class, linker, &mut code)?;
                vec![PAYLOAD, ValType::I32, PAYLOAD]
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
            Self::ExtensionKeys | Self::UnicodeNames(_) => {
                let array = linker.classes.load("[Ljava/lang/Object;")?;
                code.extend([W::LocalGet(0), cast(class)]);
                let locals = if let Self::UnicodeNames(attributes) = self {
                    let chars = linker.classes.load("[C")?;
                    let string = linker.runtime_string();
                    code.extend([
                        W::I32Const(i32::from(attributes)),
                        W::I32Const(0),
                        W::ArrayNewDefault(chars),
                        W::I32Const(0),
                        W::ArrayNewDefault(array),
                        W::StructNewDefault(string),
                        W::Call(linker.import(Import::LocaleUnicodeNames)),
                        W::LocalSet(1),
                    ]);
                    vec![PAYLOAD]
                } else {
                    extension_characters(array, linker, &mut code);
                    vec![PAYLOAD, ValType::I64, ValType::I32, ValType::I32]
                };
                code.extend([
                    W::LocalGet(1),
                    cast(array),
                    W::ArrayLen,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                super::empty::push_constant(Class::Collections, "EMPTY_SET", linker, &mut code);
                code.extend([W::Return, W::End]);
                super::set_from_array(1, array, linker, &mut code);
                code.push(W::StructNew(
                    linker.builtin_instance(Builtin::Collections(Class::UnmodifiableSet)),
                ));
                locals
            }
            Self::ExtensionValue(unicode) => {
                let chars = linker.classes.load("[C")?;
                let string = linker.runtime_string();
                if unicode {
                    nonnull(1, linker, &mut code);
                }
                code.extend([W::LocalGet(0), cast(class)]);
                if unicode {
                    code.extend(standard::text(1, string, chars));
                } else {
                    code.extend([
                        W::LocalGet(1),
                        W::ArrayNewFixed {
                            array_type_index: chars,
                            array_size: 1,
                        },
                    ]);
                }
                code.extend([
                    W::I32Const(i32::from(unicode)),
                    W::Call(linker.import(Import::LocaleExtensionValue)),
                    W::LocalSet(3),
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::Return,
                    W::End,
                    W::LocalGet(2),
                    cast(chars),
                    W::StructNew(string),
                    W::LocalSet(2),
                    W::LocalGet(3),
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IllegalArgumentException),
                    W::LocalGet(2),
                    &mut code,
                );
                code.extend([W::End, W::LocalGet(2)]);
                vec![PAYLOAD, wasm_encoder::ValType::I32]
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
            Self::Display { part, explicit } => {
                let chars = linker.classes.load("[C")?;
                let string = linker.runtime_string();
                if part == display::VARIANT {
                    // The empty variant returns before the display locale is checked.
                    code.extend(get(class, 3, 0));
                    code.extend(standard::backing(string, chars));
                    code.extend([W::ArrayLen, W::I32Eqz, W::If(BlockType::Empty)]);
                    code.extend(get(class, 3, 0));
                    code.extend([W::Return, W::End]);
                }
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
                    W::I32Const(part),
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

fn builder_update<R: Read + Seek>(
    class: u32,
    op: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use builder::*;
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let message = match op {
        CLEAR | CLEAR_EXTENSIONS => 1,
        EXTENSION | KEYWORD => 3,
        _ => 2,
    };
    let index = message + 1;
    let exception = message + 2;
    if matches!(op, LOCALE | TAG | ADD | REMOVE | KEYWORD) {
        nonnull(1, linker, code);
    }
    code.extend(get(class, 0, 0));
    code.extend([
        W::RefAsNonNull,
        W::I32Const(op),
        if op == EXTENSION {
            W::LocalGet(1)
        } else {
            W::I32Const(0)
        },
    ]);
    match op {
        CLEAR | CLEAR_EXTENSIONS => code.push(W::RefNull(HeapType::Concrete(string))),
        LOCALE => {
            let locale = linker.classes.load_builtin(Builtin::Collections(Locale));
            code.extend([W::LocalGet(1), cast(locale)]);
        }
        _ => code.extend([
            W::LocalGet(if op == EXTENSION { 2 } else { 1 }),
            W::RefCastNullable(HeapType::Concrete(string)),
        ]),
    }
    if op == KEYWORD {
        code.extend([
            W::LocalGet(2),
            W::RefCastNullable(HeapType::Concrete(string)),
        ]);
    } else {
        code.push(W::RefNull(HeapType::Concrete(string)));
    }
    let error = Builtin::Collections(IllformedLocaleException);
    let ty = linker.exception(error);
    let init = linker
        .construct(
            class,
            &MethodRef {
                class: error.name().into(),
                name: "<init>".into(),
                descriptor: INDEXED_ERROR.into(),
            },
            ty,
            ty,
        )?
        .expect("indexed locale exception constructor");
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(Import::LocaleBuilderUpdate)),
        W::LocalSet(index),
        W::LocalTee(message),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::StructNewDefault(ty),
        W::LocalTee(exception),
        W::LocalGet(message),
        cast(chars),
        W::StructNew(string),
        W::LocalGet(index),
        W::Call(init),
        W::LocalGet(exception),
        cast(ty),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(0),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}

fn error_constructor<R: Read + Seek>(
    class: u32,
    arity: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let parent = linker.classes.load_builtin(Builtin::RuntimeException);
    let constructor = MethodRef {
        class: Builtin::RuntimeException.name().into(),
        name: "<init>".into(),
        descriptor: if arity == 0 {
            "()V"
        } else {
            "(Ljava/lang/String;)V"
        }
        .into(),
    };
    let init = linker
        .construct(class, &constructor, parent, class)?
        .expect("RuntimeException constructor");
    code.push(W::LocalGet(0));
    if arity == 1 {
        code.push(W::LocalGet(1));
    } else if arity == 2 {
        let decimal = linker.call(
            class,
            &MethodRef {
                class: "java/lang/Integer".into(),
                name: "toString".into(),
                descriptor: "(I)Ljava/lang/String;".into(),
            },
            false,
        )?;
        // The indexed constructor always performs Java string concatenation,
        // including the conversion of a null message to the string "null".
        code.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(concat::word("", linker)),
            W::Else,
            W::Call(concat::word(" [at index ", linker)),
            W::LocalGet(2),
            W::Call(decimal),
            W::Call(concat::word("]", linker)),
            W::Call(linker.concatenate_strings(3)),
            W::End,
            W::Call(linker.concatenate_strings(2)),
        ]);
    }
    code.extend([
        W::Call(init),
        W::LocalGet(0),
        cast(class),
        if arity == 2 {
            W::LocalGet(2)
        } else {
            W::I32Const(-1)
        },
        W::StructSet {
            struct_type_index: class,
            field_index: ERROR_INDEX,
        },
    ]);
    Ok(())
}

fn fold_tag<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let error = Builtin::Collections(IllformedLocaleException);
    let ty = linker.exception(error);
    let indexed = linker.classes.target_release() >= 25;
    let constructor = MethodRef {
        class: error.name().into(),
        name: "<init>".into(),
        descriptor: if indexed {
            INDEXED_ERROR
        } else {
            "(Ljava/lang/String;)V"
        }
        .into(),
    };
    let init = linker
        .construct(class, &constructor, ty, ty)?
        .expect("IllformedLocaleException constructor");
    nonnull(0, linker, code);
    code.extend(standard::text(0, string, chars));
    code.extend([
        W::Call(linker.import(Import::LocaleCaseFold)),
        W::LocalSet(2),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(1),
        W::LocalGet(2),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::StructNewDefault(ty),
        W::LocalTee(3),
    ]);
    if indexed {
        code.extend([W::LocalGet(1), W::LocalGet(2)]);
    } else {
        code.extend([
            W::Call(concat::word("Ill formed tag: ", linker)),
            W::LocalGet(1),
            W::Call(linker.concatenate_strings(2)),
        ]);
    }
    code.extend([
        W::Call(init),
        W::LocalGet(3),
        cast(ty),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(1),
    ]);
    Ok(())
}

// The host returns a bitmap. Box each character through the guest's
// Character.valueOf cache so identity is shared with Java code.
fn extension_characters<R: Read + Seek>(
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    const VALUES: u32 = 1;
    const MASK: u32 = 2;
    const INDEX: u32 = 3;
    const DIGIT: u32 = 4;
    code.extend([
        W::Call(linker.import(Import::LocaleExtensionKeyMask)),
        W::LocalTee(MASK),
        W::I64Popcnt,
        W::I32WrapI64,
        W::ArrayNewDefault(array),
        W::LocalSet(VALUES),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(MASK),
        W::I64Eqz,
        W::BrIf(1),
        W::LocalGet(VALUES),
        cast(array),
        W::LocalGet(INDEX),
        W::LocalGet(MASK),
        W::I64Ctz,
        W::I32WrapI64,
        W::LocalTee(DIGIT),
        W::I32Const(i32::from(b'0')),
        W::I32Const(i32::from(b'a') - 10),
        W::LocalGet(DIGIT),
        W::I32Const(10),
        W::I32LtU,
        W::Select,
        W::I32Add,
        W::Call(linker.wrapper_factory(Primitive::Char)),
        W::ArraySet(array),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::LocalGet(MASK),
        W::LocalGet(MASK),
        W::I64Const(1),
        W::I64Sub,
        W::I64And,
        W::LocalSet(MASK),
        W::Br(0),
        W::End,
        W::End,
    ]);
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
