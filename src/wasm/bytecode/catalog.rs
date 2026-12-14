//! Java XML Catalog API. Resource access stays in guest URL handlers.
mod features;
mod manager;
mod resolver;

use super::{
    Body, collections,
    concat::word,
    documents::{Class as Doc, cast, field, nonnull, throw, virtual_call},
    enums,
    exceptions::{self, Builtin, PAYLOAD},
    http,
    instant::static_call,
    link::{Linker, NULL_REF},
    standard,
};
use crate::java::classfile::{
    ABSTRACT, BRIDGE, ENUM, FINAL, INTERFACE, PUBLIC, STATIC, SYNTHETIC, VARARGS,
};
use crate::wasm::archive_runtime::Import;
use Class::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, RefType, ValType};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    Catalog,
    CatalogImpl,
    Features,
    Builder,
    Feature,
    Manager,
    Resolver,
    ResolverImpl,
    Action,
    Error,
    XmlResolver,
}
impl Class {
    pub(super) const ALL: &'static [Self] = &[
        Catalog,
        CatalogImpl,
        Features,
        Builder,
        Feature,
        Manager,
        Resolver,
        ResolverImpl,
        Action,
        Error,
        XmlResolver,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            Catalog => "javax/xml/catalog/Catalog",
            CatalogImpl => "javawc/internal/XmlCatalog",
            Features => "javax/xml/catalog/CatalogFeatures",
            Builder => "javax/xml/catalog/CatalogFeatures$Builder",
            Feature => "javax/xml/catalog/CatalogFeatures$Feature",
            Manager => "javax/xml/catalog/CatalogManager",
            Resolver => "javax/xml/catalog/CatalogResolver",
            ResolverImpl => "javawc/internal/XmlCatalogResolver",
            Action => "javax/xml/catalog/CatalogResolver$NotFoundAction",
            Error => "javax/xml/catalog/CatalogException",
            XmlResolver => "javax/xml/stream/XMLResolver",
        }
    }
    pub(super) fn constants(self) -> &'static [&'static str] {
        match self {
            Feature => &["FILES", "PREFER", "DEFER", "RESOLVE"],
            Action => &["CONTINUE", "IGNORE", "STRICT"],
            _ => &[],
        }
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Catalog | Resolver | XmlResolver => PUBLIC | INTERFACE | ABSTRACT,
            Manager => PUBLIC | FINAL,
            Feature => PUBLIC | ENUM | FINAL,
            Action => PUBLIC | ENUM,
            CatalogImpl | ResolverImpl => FINAL,
            _ => PUBLIC,
        }
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            Feature | Action => Builtin::Enum,
            Error => Builtin::RuntimeException,
            _ => Builtin::Object,
        }
    }
    pub(super) fn interfaces(self) -> &'static [Builtin] {
        match self {
            Resolver => &[
                Builtin::Document(Doc::SaxEntityResolver),
                Builtin::Catalog(XmlResolver),
                Builtin::Document(Doc::UriResolver),
                Builtin::Document(Doc::LSResourceResolver),
            ],
            ResolverImpl => &[Builtin::Catalog(Resolver)],
            CatalogImpl => &[Builtin::Catalog(Catalog)],
            _ => &[],
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            Features | Builder => &[PAYLOAD; 4],
            CatalogImpl => &[
                ValType::Ref(RefType::EXTERNREF),
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
            ],
            ResolverImpl => &[PAYLOAD, PAYLOAD],
            _ => &[],
        }
    }
    pub(super) fn since(self) -> u16 {
        match self {
            Action => 22,
            XmlResolver => 8,
            _ => 9,
        }
    }
}
const GET: &str = "()Ljava/lang/String;";
const MATCH: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const OBJECT_ENTITY: &str =
    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Object;";
const SAX: &str = "(Ljava/lang/String;Ljava/lang/String;)Lorg/xml/sax/InputSource;";
const STAX: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/io/InputStream;";
const SOURCE: &str = "(Ljava/lang/String;Ljava/lang/String;)Ljavax/xml/transform/Source;";
const LS: &str = "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Lorg/w3c/dom/ls/LSInput;";
const CATALOG: &str =
    "(Ljavax/xml/catalog/CatalogFeatures;[Ljava/net/URI;)Ljavax/xml/catalog/Catalog;";
const RESOLVER: &str = "(Ljavax/xml/catalog/Catalog;)Ljavax/xml/catalog/CatalogResolver;";
const LOAD: &str =
    "(Ljava/lang/String;Ljavax/xml/catalog/CatalogFeatures;)Ljavax/xml/catalog/Catalog;";
const EXPAND: &str = "()Ljava/util/List;";
const LOOKUP: &str = "(ILjava/lang/String;Ljava/lang/String;I)Ljava/lang/String;";
const URI: Builtin = Builtin::Http(http::Class::Uri);
const LIST: Builtin = Builtin::Collections(collections::Class::List);
const INVALID: Builtin = Builtin::IllegalArgumentException;

#[derive(Clone, Copy)]
pub(super) enum Method {
    Abstract,
    Init(bool),
    Values(Class),
    ValueOf(Class),
    ActionType,
    ActionText,
    FeatureText(bool),
    New(bool),
    With,
    Build,
    Get,
    ValidateFiles,
    Catalog,
    FromFeatures,
    FromCatalog(bool),
    Load,
    Expand,
    Lookup,
    Match(i32),
    Catalogs,
    Resolve(&'static str),
}
impl Method {
    runtime_methods! {
        class,name,descriptor=>Self;
        (Error,"<init>","(Ljava/lang/String;)V"|"(Ljava/lang/String;Ljava/lang/Throwable;)V")=>Self::Init(descriptor.contains("Throwable")),
        (Feature,"values","()[Ljavax/xml/catalog/CatalogFeatures$Feature;")=>Self::Values(Feature),
        (Feature,"valueOf","(Ljava/lang/String;)Ljavax/xml/catalog/CatalogFeatures$Feature;")=>Self::ValueOf(Feature),
        (Action,"values","()[Ljavax/xml/catalog/CatalogResolver$NotFoundAction;")=>Self::Values(Action),
        (Action,"valueOf","(Ljava/lang/String;)Ljavax/xml/catalog/CatalogResolver$NotFoundAction;")=>Self::ValueOf(Action),
        (Action,"getType","(Ljava/lang/String;)Ljavax/xml/catalog/CatalogResolver$NotFoundAction;")=>Self::ActionType,
        (Action,"toString",GET)=>Self::ActionText,
        (Feature,"getPropertyName"|"defaultValue",GET)=>Self::FeatureText(name=="getPropertyName"),
        (Features,"defaults","()Ljavax/xml/catalog/CatalogFeatures;")=>Self::New(false),
        (Features,"builder","()Ljavax/xml/catalog/CatalogFeatures$Builder;")=>Self::New(true),
        (Builder,"build","()Ljavax/xml/catalog/CatalogFeatures;")=>Self::Build,
        (Builder,"with","(Ljavax/xml/catalog/CatalogFeatures$Feature;Ljava/lang/String;)Ljavax/xml/catalog/CatalogFeatures$Builder;")=>Self::With,
        (Features,"get","(Ljavax/xml/catalog/CatalogFeatures$Feature;)Ljava/lang/String;")=>Self::Get,
        (Manager,"validateFiles","([Ljava/lang/String;)V")=>Self::ValidateFiles,
        (Manager,"catalog",CATALOG)=>Self::Catalog,
        (Manager,"catalogResolver",RESOLVER)=>Self::FromCatalog(false),
        (Manager,"catalogResolver","(Ljavax/xml/catalog/Catalog;Ljavax/xml/catalog/CatalogResolver$NotFoundAction;)Ljavax/xml/catalog/CatalogResolver;")=>Self::FromCatalog(true),
        (Manager,"catalogResolver","(Ljavax/xml/catalog/CatalogFeatures;[Ljava/net/URI;)Ljavax/xml/catalog/CatalogResolver;")=>Self::FromFeatures,
        (CatalogImpl,"load",LOAD)=>Self::Load,
        (CatalogImpl,"expand",EXPAND)=>Self::Expand,
        (CatalogImpl,"lookup",LOOKUP)=>Self::Lookup,
        (Catalog,"matchSystem"|"matchPublic"|"matchURI",MATCH)=>Self::Abstract,
        (CatalogImpl,"matchSystem"|"matchPublic"|"matchURI",MATCH)=>Self::Match(match name{"matchSystem"=>0,"matchPublic"=>1,_=>2}),
        (Catalog,"catalogs","()Ljava/util/stream/Stream;")=>Self::Abstract,
        (CatalogImpl,"catalogs","()Ljava/util/stream/Stream;")=>Self::Catalogs,
        (Resolver,"resolveEntity",SAX|STAX)=>Self::Abstract,
        (Resolver,"resolve",SOURCE)=>Self::Abstract,
        (Resolver,"resolveResource",LS)=>Self::Abstract,
        (XmlResolver,"resolveEntity",OBJECT_ENTITY)=>Self::Abstract,
        (Resolver|ResolverImpl,"resolveEntity",OBJECT_ENTITY)=>Self::Resolve(OBJECT_ENTITY),
        (ResolverImpl,"resolveEntity",SAX)=>Self::Resolve(SAX),
        (ResolverImpl,"resolveEntity",STAX)=>Self::Resolve(STAX),
        (ResolverImpl,"resolve",SOURCE)=>Self::Resolve(SOURCE),
        (ResolverImpl,"resolveResource",LS)=>Self::Resolve(LS),
    }
    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
    }
    pub(super) fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::Values(_)
                | Self::ValueOf(_)
                | Self::ActionType
                | Self::New(_)
                | Self::FromCatalog(_) => STATIC,
                Self::Catalog | Self::FromFeatures => STATIC | VARARGS,
                Self::ValidateFiles | Self::Load => STATIC | SYNTHETIC,
                Self::Expand | Self::Lookup => SYNTHETIC,
                Self::Resolve(OBJECT_ENTITY) => BRIDGE | SYNTHETIC,
                _ => 0,
            }
    }
    pub(super) fn since(self) -> u16 {
        match self {
            Self::FromCatalog(true)
            | Self::Values(Action)
            | Self::ValueOf(Action)
            | Self::ActionType
            | Self::ActionText => 22,
            Self::Abstract => 8,
            _ => 9,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;
        let mut locals = vec![];
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::Init(cause) => {
                store(class, 0, exceptions::DETAIL_FIELD, W::LocalGet(1), c);
                if cause {
                    store(class, 0, exceptions::CAUSE_FIELD, W::LocalGet(2), c);
                    store(
                        class,
                        0,
                        exceptions::FLAGS_FIELD,
                        W::I32Const(exceptions::CAUSE_LOCKED),
                        c,
                    );
                }
            }
            Self::Values(kind) => enums::values(Builtin::Catalog(kind), l, c)?,
            Self::ValueOf(kind) => enums::value_of(Builtin::Catalog(kind), l, c),
            Self::Resolve(sig) => locals = resolver::emit(sig, class, l, c)?,
            Self::ActionType
            | Self::ActionText
            | Self::FeatureText(_)
            | Self::New(_)
            | Self::With
            | Self::Build
            | Self::Get => features::emit(self, class, l, c)?,
            _ => locals = manager::emit(self, class, l, c)?,
        }
        c.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn store(ty: u32, local: u32, slot: u32, value: W<'static>, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(local),
        cast(ty),
        value,
        W::StructSet {
            struct_type_index: ty,
            field_index: slot,
        },
    ]);
}
fn fail<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    exceptions::throw_new_with_message(
        l.exception(Builtin::Catalog(Error)),
        W::Call(word("XML catalog resolution failed", l)),
        c,
    );
}
fn instance<R: Read + Seek>(kind: Class, l: &mut Linker<R>) -> u32 {
    l.builtin_instance(Builtin::Catalog(kind))
}
