//! Class-backed resource bundle data and lookup.

pub(in crate::wasm::bytecode) mod control;
mod keys;
mod list_bundle;
pub(in crate::wasm::bytecode) mod load;
mod properties;
mod provider;
use control::NEEDS_RELOAD;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, FINAL, MethodRef, PRIVATE, PROTECTED, PUBLIC, STATIC};
use crate::wasm::bytecode::{
    Body, concat,
    documents::virtual_call,
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
};

use super::{
    Class,
    Class::*,
    ENUMERATION, HAS_NEXT, NEXT, constructor,
    list::{cast, get, set},
};

pub(in crate::wasm::bytecode) const BUNDLE_PARENT: u32 = 0;
const KEY_SET: u32 = 1;
const BASE_NAME: u32 = 2;
const BUNDLE_LOCALE: u32 = 3;
const LIST_LOOKUP: u32 = 4;
const GET_OBJECT: &str = "(Ljava/lang/String;)Ljava/lang/Object;";
const KEYSET: &str = "()Ljava/util/Set;";
const CONTAINS: &str = "(Ljava/lang/String;)Z";
const ADD: &str = "(Ljava/lang/Object;)Z";
const ADD_ALL: &str = "(Ljava/util/Collection;)Z";
const CONTENTS: &str = "()[[Ljava/lang/Object;";
const ENUM_INIT: &str = "(Ljava/util/Set;Ljava/util/Enumeration;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Control(control::Method),
    Provider(provider::Method),
    Constructor,
    SetParent,
    Abstract(u16),
    GetObject,
    GetString(bool),
    HandleKeySet,
    Keys(bool),
    ListGet,
    ListKeys(bool),
    LoadLookup,
    EnumerationInit,
    EnumerationNext,
    EnumerationHasMore,
    Load(load::Request),
    BundleField(u32),
    PropertyInit(bool),
    PropertyGet,
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (AbstractBundleProvider, "<init>", "()V") => Self::Provider(provider::Method::Init(false)),
        (AbstractBundleProvider, "<init>", "([Ljava/lang/String;)V") => Self::Provider(provider::Method::Init(true)),
        (AbstractBundleProvider, "toBundleName", "(Ljava/lang/String;Ljava/util/Locale;)Ljava/lang/String;") => Self::Provider(provider::Method::Name),
        (AbstractBundleProvider, "getBundle", "(Ljava/lang/String;Ljava/util/Locale;)Ljava/util/ResourceBundle;") => Self::Provider(provider::Method::Get),
        (BundleControlProvider, "getControl", "(Ljava/lang/String;)Ljava/util/ResourceBundle$Control;") => Self::Abstract(PUBLIC),
        (BundleProvider, "getBundle", "(Ljava/lang/String;Ljava/util/Locale;)Ljava/util/ResourceBundle;") => Self::Abstract(PUBLIC),
        (BundleControl, "<init>", "()V") => Self::Control(control::Method::Init),
        (BundleControl, "getControl", "(Ljava/util/List;)Ljava/util/ResourceBundle$Control;") => Self::Control(control::Method::Factory(false)),
        (BundleControl, "getNoFallbackControl", "(Ljava/util/List;)Ljava/util/ResourceBundle$Control;") => Self::Control(control::Method::Factory(true)),
        (BundleControl, "getFormats", "(Ljava/lang/String;)Ljava/util/List;") => Self::Control(control::Method::Formats),
        (BundleControl, "getCandidateLocales", "(Ljava/lang/String;Ljava/util/Locale;)Ljava/util/List;") => Self::Control(control::Method::Candidates),
        (BundleControl, "getFallbackLocale", "(Ljava/lang/String;Ljava/util/Locale;)Ljava/util/Locale;") => Self::Control(control::Method::Fallback),
        (BundleControl, "getTimeToLive", "(Ljava/lang/String;Ljava/util/Locale;)J") => Self::Control(control::Method::Ttl),
        (BundleControl, "toBundleName", "(Ljava/lang/String;Ljava/util/Locale;)Ljava/lang/String;") => Self::Control(control::Method::BundleName),
        (BundleControl, "toResourceName", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;") => Self::Control(control::Method::ResourceName),
        (BundleControl, "needsReload", NEEDS_RELOAD) => Self::Control(control::Method::NeedsReload),
        (BundleControl, "newBundle", "(Ljava/lang/String;Ljava/util/Locale;Ljava/lang/String;Ljava/lang/ClassLoader;Z)Ljava/util/ResourceBundle;") => Self::Control(control::Method::NewBundle),
        (ResourceBundle | ListResourceBundle, "<init>", "()V") => Self::Constructor,
        (ResourceBundle, "setParent", "(Ljava/util/ResourceBundle;)V") => Self::SetParent,
        (ResourceBundle, "handleGetObject", GET_OBJECT) => Self::Abstract(PROTECTED),
        (ResourceBundle, "getKeys", ENUMERATION) => Self::Abstract(PUBLIC),
        (ResourceBundle, "getObject", GET_OBJECT) => Self::GetObject,
        (ResourceBundle, "getString", "(Ljava/lang/String;)Ljava/lang/String;") => Self::GetString(false),
        (ResourceBundle, "getStringArray", "(Ljava/lang/String;)[Ljava/lang/String;") => Self::GetString(true),
        (ResourceBundle, "containsKey", CONTAINS) => Self::Keys(true),
        (ResourceBundle, "keySet", KEYSET) => Self::Keys(false),
        (ResourceBundle, "handleKeySet", KEYSET) => Self::HandleKeySet,
        (ResourceBundle, "getBaseBundleName", "()Ljava/lang/String;") => Self::BundleField(BASE_NAME),
        (ResourceBundle, "getLocale", "()Ljava/util/Locale;") => Self::BundleField(BUNDLE_LOCALE),
        (ResourceBundle, "getBundle", "(Ljava/lang/String;)Ljava/util/ResourceBundle;") => Self::Load(load::Request::Default),
        (ResourceBundle, "getBundle", "(Ljava/lang/String;Ljava/util/Locale;)Ljava/util/ResourceBundle;") => Self::Load(load::Request::Explicit),
        (ResourceBundle, "getBundle", "(Ljava/lang/String;Ljava/util/Locale;Ljava/lang/ClassLoader;)Ljava/util/ResourceBundle;") => Self::Load(load::Request::ExplicitLoader),
        (ResourceBundle, "getBundle", "(Ljava/lang/String;Ljava/lang/Module;)Ljava/util/ResourceBundle;") => Self::Load(load::Request::Module),
        (ResourceBundle, "getBundle", "(Ljava/lang/String;Ljava/util/Locale;Ljava/lang/Module;)Ljava/util/ResourceBundle;") => Self::Load(load::Request::LocaleModule),
        (ResourceBundle, "getBundle", "(Ljava/lang/String;Ljava/util/ResourceBundle$Control;)Ljava/util/ResourceBundle;") => Self::Load(load::Request::Control),
        (ResourceBundle, "getBundle", "(Ljava/lang/String;Ljava/util/Locale;Ljava/util/ResourceBundle$Control;)Ljava/util/ResourceBundle;") => Self::Load(load::Request::LocaleControl),
        (ResourceBundle, "getBundle", "(Ljava/lang/String;Ljava/util/Locale;Ljava/lang/ClassLoader;Ljava/util/ResourceBundle$Control;)Ljava/util/ResourceBundle;") => Self::Load(load::Request::LoaderControl),
        (ResourceBundle, "clearCache", "(Ljava/lang/ClassLoader;)V") => Self::Load(load::Request::ClearLoader),
        (ResourceBundle, "clearCache", "()V") => Self::Load(load::Request::Clear),
        (ListResourceBundle, "getContents", CONTENTS) => Self::Abstract(PROTECTED),
        (ListResourceBundle, "handleGetObject", GET_OBJECT) => Self::ListGet,
        (ListResourceBundle, "handleKeySet", KEYSET) => Self::ListKeys(false),
        (ListResourceBundle, "getKeys", ENUMERATION) => Self::ListKeys(true),
        (ListResourceBundle, "loadLookup", "()V") => Self::LoadLookup,
        (PropertyResourceBundle, "<init>", "(Ljava/io/InputStream;)V") => Self::PropertyInit(false),
        (PropertyResourceBundle, "<init>", "(Ljava/io/Reader;)V") => Self::PropertyInit(true),
        (PropertyResourceBundle, "handleGetObject", GET_OBJECT) => Self::PropertyGet,
        (PropertyResourceBundle, "handleKeySet", KEYSET) => Self::ListKeys(false),
        (PropertyResourceBundle, "getKeys", ENUMERATION) => Self::ListKeys(true),
        (ResourceBundleEnumeration, "<init>", ENUM_INIT) => Self::EnumerationInit,
        (ResourceBundleEnumeration, "nextElement", NEXT | "()Ljava/lang/String;") => Self::EnumerationNext,
        (ResourceBundleEnumeration, "hasMoreElements", HAS_NEXT) => Self::EnumerationHasMore,
    }

    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Control(method) => method.access(),
            Self::Provider(method) => method.access(),
            Self::Abstract(access) => access | ABSTRACT,
            Self::LoadLookup => PRIVATE,
            Self::SetParent | Self::HandleKeySet | Self::ListKeys(false) => PROTECTED,
            Self::GetObject | Self::GetString(_) | Self::ListGet => PUBLIC | FINAL,
            Self::Load(_) => PUBLIC | STATIC | FINAL,
            _ => PUBLIC,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Control(method) => method.emit(class, linker, &mut code)?,
            Self::Provider(method) => method.emit(class, linker, &mut code)?,
            Self::Constructor => Vec::new(),
            Self::Abstract(_) => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::SetParent => {
                store(class, BUNDLE_PARENT, 1, &mut code);
                Vec::new()
            }
            Self::GetObject => get_object(class, linker, &mut code)?,
            Self::GetString(array) => {
                let expected = if array {
                    linker.classes.load("[Ljava/lang/String;")?
                } else {
                    linker.runtime_string()
                };
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(bundle_call(
                        class,
                        ResourceBundle,
                        "getObject",
                        GET_OBJECT,
                        linker,
                    )?),
                ]);
                linker.checked_cast(expected, 2, &mut code);
                vec![PAYLOAD]
            }
            Self::HandleKeySet => keys::local_keys(class, linker, &mut code)?,
            Self::Keys(contains) => keys::key_set(class, contains, linker, &mut code)?,
            Self::ListGet | Self::PropertyGet => list_bundle::lookup(class, linker, &mut code)?,
            Self::ListKeys(enumerate) => list_bundle::keys(class, enumerate, linker, &mut code)?,
            Self::LoadLookup => list_bundle::populate(class, linker, &mut code)?,
            Self::EnumerationInit => keys::init_enumeration(class, linker, &mut code)?,
            Self::EnumerationHasMore => keys::has_more(class, linker, &mut code)?,
            Self::EnumerationNext => keys::next(class, linker, &mut code)?,
            Self::BundleField(field) => {
                code.extend(get(class, field, 0));
                Vec::new()
            }
            Self::Load(_) => anyhow::bail!("ResourceBundle lookup needs its linked caller"),
            Self::PropertyInit(characters) => {
                properties::initialize(class, characters, linker, &mut code)?
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn get_object<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const KEY: u32 = 1;
    const FOUND: u32 = 2;
    const PARENT: u32 = 3;
    const NAME: u32 = 4;
    let get_local = bundle_call(class, ResourceBundle, "handleGetObject", GET_OBJECT, linker)?;
    let get_parent = bundle_call(class, ResourceBundle, "getObject", GET_OBJECT, linker)?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(KEY),
        W::Call(get_local),
        W::LocalTee(FOUND),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FOUND),
        W::Return,
        W::End,
    ]);
    code.extend(get(class, BUNDLE_PARENT, 0));
    code.extend([
        W::LocalTee(PARENT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(PARENT),
        W::LocalGet(KEY),
        W::Call(get_parent),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::Call(virtual_call(
            Builtin::Class,
            "getName",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(NAME),
    ]);
    let (exception, init) = constructor(
        class,
        Builtin::MissingResourceException,
        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
        linker,
    )?;
    code.extend([
        W::StructNewDefault(exception),
        W::LocalTee(FOUND),
        W::Call(concat::word("Can't find resource for bundle ", linker)),
        W::LocalGet(NAME),
        W::Call(concat::word(", key ", linker)),
        W::LocalGet(KEY),
        W::Call(linker.concatenate_strings(4)),
        W::LocalGet(NAME),
        W::LocalGet(KEY),
        W::Call(init),
        W::LocalGet(FOUND),
        W::Throw(exceptions::TAG),
    ]);
    Ok(vec![PAYLOAD; 3])
}

fn bundle_call<R: Read + Seek>(
    caller: u32,
    owner: Class,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let method = MethodRef {
        class: owner.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.virtual_call(caller, &method, false)?.0)
}

fn store(class: u32, field: u32, local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(local),
        set(class, field),
    ]);
}
