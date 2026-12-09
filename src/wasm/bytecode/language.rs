use std::io::{Read, Seek};

pub(super) mod access_flags;
mod comparator;
pub(super) mod configuration;
pub(super) mod layer;
pub(super) mod module;
pub(super) mod module_metadata;
pub(super) mod module_reader;
mod objects;
pub(super) mod package;

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{MethodRef, PUBLIC, STATIC};
use crate::java::module_descriptor::DirectiveKind;
use crate::wasm::archive_runtime::{Import, string_case as case};

use super::{
    Body,
    boxing::Primitive,
    classes::OBJECT,
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
    standard,
};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    AccessController,
    CharSequence,
    Math,
    StrictMath,
    Package,
    Module,
    ModuleLayer,
    Configuration,
    ResolvedModule,
    ModuleReference,
    ModuleReferenceImpl,
    ModuleReader,
    ArchiveModuleReader,
    ModuleDescriptor,
    ModuleDirective(DirectiveKind),
    ModuleModifier(module_metadata::ModifierClass),
    ModuleVersion,
    Access(access_flags::Class),
    Runtime,
    RuntimeVersion,
    KeyComparator,
}

impl Class {
    pub const ALL: [Self; 29] = [
        Self::AccessController,
        Self::CharSequence,
        Self::Math,
        Self::StrictMath,
        Self::Package,
        Self::Module,
        Self::ModuleLayer,
        Self::Configuration,
        Self::ResolvedModule,
        Self::ModuleReference,
        Self::ModuleReferenceImpl,
        Self::ModuleReader,
        Self::ArchiveModuleReader,
        Self::ModuleDescriptor,
        Self::ModuleDirective(DirectiveKind::Requires),
        Self::ModuleDirective(DirectiveKind::Exports),
        Self::ModuleDirective(DirectiveKind::Opens),
        Self::ModuleDirective(DirectiveKind::Provides),
        Self::ModuleModifier(module_metadata::ModifierClass::Module),
        Self::ModuleModifier(module_metadata::ModifierClass::Requires),
        Self::ModuleModifier(module_metadata::ModifierClass::Exports),
        Self::ModuleModifier(module_metadata::ModifierClass::Opens),
        Self::ModuleVersion,
        Self::Access(access_flags::Class::Flag),
        Self::Access(access_flags::Class::Location),
        Self::Access(access_flags::Class::Format),
        Self::Runtime,
        Self::RuntimeVersion,
        Self::KeyComparator,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::AccessController => "java/security/AccessController",
            Self::CharSequence => "java/lang/CharSequence",
            Self::Math => "java/lang/Math",
            Self::StrictMath => "java/lang/StrictMath",
            Self::Package => "java/lang/Package",
            Self::Module => "java/lang/Module",
            Self::ModuleLayer => "java/lang/ModuleLayer",
            Self::Configuration => "java/lang/module/Configuration",
            Self::ResolvedModule => "java/lang/module/ResolvedModule",
            Self::ModuleReference => "java/lang/module/ModuleReference",
            Self::ModuleReferenceImpl => "jdk/internal/module/ModuleReferenceImpl",
            Self::ModuleReader => "java/lang/module/ModuleReader",
            Self::ArchiveModuleReader => "javawc/internal/ArchiveModuleReader",
            Self::ModuleDescriptor => "java/lang/module/ModuleDescriptor",
            Self::ModuleDirective(kind) => module_metadata::directive_class_name(kind),
            Self::ModuleModifier(kind) => kind.name(),
            Self::ModuleVersion => "java/lang/module/ModuleDescriptor$Version",
            Self::Access(class) => class.name(),
            Self::Runtime => "java/lang/Runtime",
            Self::RuntimeVersion => "java/lang/Runtime$Version",
            Self::KeyComparator => "javawc/internal/KeyComparator",
        }
    }
}

pub(super) const CHAR_SEQUENCE_METHODS: &[(&str, &str)] = &[
    ("length", "()I"),
    ("charAt", "(I)C"),
    ("subSequence", "(II)Ljava/lang/CharSequence;"),
    ("toString", "()Ljava/lang/String;"),
];

#[derive(Clone, Copy)]
pub(super) enum Method {
    DoPrivileged,
    CharCount,
    CharacterCase(i32),
    Identifier(i32),
    CharacterQuery(crate::java::identifier::CharacterProperty),
    ForDigit,
    Min(Primitive),
    Max(Primitive),
    Package(package::Method),
    ModuleName,
    ModuleIsNamed,
    ModuleLoader,
    ModuleToString,
    ModuleResource,
    ModuleQuery(module::Query),
    ModuleLayer(layer::Method),
    ResolvedModule(configuration::Method),
    ModuleMetadata(module_metadata::Method),
    ModuleDirective(module_metadata::DirectiveMethod),
    ModuleVersion(module_metadata::VersionMethod),
    Access(access_flags::Method),
    ModuleReader(module_reader::Method),
    ObjectsEqual,
    Objects(objects::Method),
    Comparator(comparator::Method),
    Version,
    VersionComponent(u32),
    VersionParse,
    VersionToString,
    GetProperty { default: bool },
    GetEnvironment,
    CollectGarbage,
}

runtime_methods! {
    class, name, descriptor => Method;
    (Class::Math, "min", "(II)I") => Method::Min(Primitive::Int),
    (Class::Math, "min", "(JJ)J") => Method::Min(Primitive::Long),
    (Class::Math, "min", "(FF)F") => Method::Min(Primitive::Float),
    (Class::Math, "min", "(DD)D") => Method::Min(Primitive::Double),
    (Class::Math, "max", "(II)I") => Method::Max(Primitive::Int),
    (Class::Math, "max", "(JJ)J") => Method::Max(Primitive::Long),
    (Class::Math, "max", "(FF)F") => Method::Max(Primitive::Float),
    (Class::Math, "max", "(DD)D") => Method::Max(Primitive::Double),
}

impl Method {
    const CHARACTER_QUERIES: &[(&str, &[&str], crate::java::identifier::CharacterProperty)] = {
        use crate::java::identifier::CharacterProperty::*;
        &[
            ("isDigit", &["(C)Z", "(I)Z"], IsDigit),
            ("isDefined", &["(C)Z", "(I)Z"], IsDefined),
            ("isLetter", &["(C)Z", "(I)Z"], IsLetter),
            ("isLetterOrDigit", &["(C)Z", "(I)Z"], IsLetterOrDigit),
            ("isAlphabetic", &["(I)Z"], IsAlphabetic),
            ("isIdeographic", &["(I)Z"], IsIdeographic),
            ("isSpaceChar", &["(C)Z", "(I)Z"], IsSpaceChar),
            ("isWhitespace", &["(C)Z", "(I)Z"], IsWhitespace),
            ("isISOControl", &["(C)Z", "(I)Z"], IsIsoControl),
            (
                "isIdentifierIgnorable",
                &["(C)Z", "(I)Z"],
                IsIdentifierIgnorable,
            ),
            (
                "isUnicodeIdentifierStart",
                &["(C)Z", "(I)Z"],
                IsUnicodeIdentifierStart,
            ),
            (
                "isUnicodeIdentifierPart",
                &["(C)Z", "(I)Z"],
                IsUnicodeIdentifierPart,
            ),
            ("isMirrored", &["(C)Z", "(I)Z"], IsMirrored),
            ("getType", &["(C)I", "(I)I"], Type),
            ("getDirectionality", &["(C)B", "(I)B"], Directionality),
            ("getNumericValue", &["(C)I", "(I)I"], NumericValue),
            ("digit", &["(CI)I", "(II)I"], DigitValue),
        ]
    };
    const METHODS: &[(Builtin, &str, &str, Self)] = &[
        (
            Builtin::Wrapper(Primitive::Char),
            "forDigit",
            "(II)C",
            Self::ForDigit,
        ),
        (Builtin::System, "gc", "()V", Self::CollectGarbage),
        (
            Builtin::Language(Class::AccessController),
            "doPrivileged",
            "(Ljava/security/PrivilegedAction;)Ljava/lang/Object;",
            Self::DoPrivileged,
        ),
        (
            Builtin::Language(Class::Module),
            "getName",
            "()Ljava/lang/String;",
            Self::ModuleName,
        ),
        (
            Builtin::Language(Class::Module),
            "isNamed",
            "()Z",
            Self::ModuleIsNamed,
        ),
        (
            Builtin::Language(Class::Module),
            "getClassLoader",
            "()Ljava/lang/ClassLoader;",
            Self::ModuleLoader,
        ),
        (
            Builtin::Language(Class::Module),
            "toString",
            "()Ljava/lang/String;",
            Self::ModuleToString,
        ),
        (
            Builtin::Language(Class::Module),
            "getResourceAsStream",
            "(Ljava/lang/String;)Ljava/io/InputStream;",
            Self::ModuleResource,
        ),
        (
            Builtin::Language(Class::Module),
            "getLayer",
            "()Ljava/lang/ModuleLayer;",
            Self::ModuleLayer(layer::Method::GetLayer),
        ),
        (
            Builtin::Language(Class::ModuleLayer),
            "boot",
            "()Ljava/lang/ModuleLayer;",
            Self::ModuleLayer(layer::Method::Instance(true)),
        ),
        (
            Builtin::Language(Class::ModuleLayer),
            "empty",
            "()Ljava/lang/ModuleLayer;",
            Self::ModuleLayer(layer::Method::Instance(false)),
        ),
        (
            Builtin::Language(Class::ModuleLayer),
            "parents",
            "()Ljava/util/List;",
            Self::ModuleLayer(layer::Method::Parents),
        ),
        (
            Builtin::Language(Class::ModuleLayer),
            "modules",
            "()Ljava/util/Set;",
            Self::ModuleLayer(layer::Method::Modules),
        ),
        (
            Builtin::Language(Class::ModuleLayer),
            "findModule",
            "(Ljava/lang/String;)Ljava/util/Optional;",
            Self::ModuleLayer(layer::Method::FindModule),
        ),
        (
            Builtin::Language(Class::ModuleLayer),
            "findLoader",
            "(Ljava/lang/String;)Ljava/lang/ClassLoader;",
            Self::ModuleLayer(layer::Method::FindLoader),
        ),
        (
            Builtin::Language(Class::ModuleLayer),
            "toString",
            "()Ljava/lang/String;",
            Self::ModuleLayer(layer::Method::ToString),
        ),
        (
            Builtin::Language(Class::ModuleLayer),
            "configuration",
            "()Ljava/lang/module/Configuration;",
            Self::ModuleLayer(layer::Method::Configuration),
        ),
        (
            Builtin::Language(Class::Configuration),
            "empty",
            "()Ljava/lang/module/Configuration;",
            Self::ModuleLayer(layer::Method::Instance(false)),
        ),
        (
            Builtin::Language(Class::Configuration),
            "parents",
            "()Ljava/util/List;",
            Self::ModuleLayer(layer::Method::Parents),
        ),
        (
            Builtin::Language(Class::Configuration),
            "modules",
            "()Ljava/util/Set;",
            Self::ModuleLayer(layer::Method::Modules),
        ),
        (
            Builtin::Language(Class::Configuration),
            "findModule",
            "(Ljava/lang/String;)Ljava/util/Optional;",
            Self::ModuleLayer(layer::Method::FindModule),
        ),
        (
            Builtin::Language(Class::Configuration),
            "toString",
            "()Ljava/lang/String;",
            Self::ModuleLayer(layer::Method::ToString),
        ),
        (
            Builtin::Language(Class::ResolvedModule),
            "name",
            "()Ljava/lang/String;",
            Self::ResolvedModule(configuration::Method::Name),
        ),
        (
            Builtin::Language(Class::ResolvedModule),
            "configuration",
            "()Ljava/lang/module/Configuration;",
            Self::ResolvedModule(configuration::Method::Configuration),
        ),
        (
            Builtin::Language(Class::ResolvedModule),
            "reads",
            "()Ljava/util/Set;",
            Self::ResolvedModule(configuration::Method::Reads),
        ),
        (
            Builtin::Language(Class::ResolvedModule),
            "toString",
            "()Ljava/lang/String;",
            Self::ResolvedModule(configuration::Method::ToString),
        ),
        (
            Builtin::Language(Class::ResolvedModule),
            "reference",
            "()Ljava/lang/module/ModuleReference;",
            Self::ResolvedModule(configuration::Method::Reference),
        ),
        (
            Builtin::Language(Class::Module),
            "getDescriptor",
            "()Ljava/lang/module/ModuleDescriptor;",
            Self::ModuleMetadata(module_metadata::Method::OfModule),
        ),
        (
            Builtin::Language(Class::ModuleReference),
            "descriptor",
            "()Ljava/lang/module/ModuleDescriptor;",
            Self::ModuleMetadata(module_metadata::Method::Descriptor),
        ),
        (
            Builtin::Language(Class::ModuleReference),
            "location",
            "()Ljava/util/Optional;",
            Self::ModuleMetadata(module_metadata::Method::Location),
        ),
        (
            Builtin::Language(Class::ModuleReference),
            "<init>",
            "(Ljava/lang/module/ModuleDescriptor;Ljava/net/URI;)V",
            Self::ModuleReader(module_reader::Method::ReferenceInit),
        ),
        (
            Builtin::Language(Class::ModuleReference),
            "open",
            "()Ljava/lang/module/ModuleReader;",
            Self::ModuleReader(module_reader::Method::Abstract),
        ),
        (
            Builtin::Language(Class::ModuleReferenceImpl),
            "open",
            "()Ljava/lang/module/ModuleReader;",
            Self::ModuleReader(module_reader::Method::OpenReference),
        ),
        (
            Builtin::Language(Class::ModuleReader),
            "find",
            "(Ljava/lang/String;)Ljava/util/Optional;",
            Self::ModuleReader(module_reader::Method::Abstract),
        ),
        (
            Builtin::Language(Class::ModuleReader),
            "open",
            "(Ljava/lang/String;)Ljava/util/Optional;",
            Self::ModuleReader(module_reader::Method::DefaultOpen),
        ),
        (
            Builtin::Language(Class::ModuleReader),
            "read",
            "(Ljava/lang/String;)Ljava/util/Optional;",
            Self::ModuleReader(module_reader::Method::DefaultRead),
        ),
        (
            Builtin::Language(Class::ModuleReader),
            "release",
            "(Ljava/nio/ByteBuffer;)V",
            Self::ModuleReader(module_reader::Method::Release),
        ),
        (
            Builtin::Language(Class::ModuleReader),
            "list",
            "()Ljava/util/stream/Stream;",
            Self::ModuleReader(module_reader::Method::Abstract),
        ),
        (
            Builtin::Language(Class::ModuleReader),
            "close",
            "()V",
            Self::ModuleReader(module_reader::Method::Abstract),
        ),
        (
            Builtin::Language(Class::ArchiveModuleReader),
            "find",
            "(Ljava/lang/String;)Ljava/util/Optional;",
            Self::ModuleReader(module_reader::Method::Find),
        ),
        (
            Builtin::Language(Class::ArchiveModuleReader),
            "open",
            "(Ljava/lang/String;)Ljava/util/Optional;",
            Self::ModuleReader(module_reader::Method::Open),
        ),
        (
            Builtin::Language(Class::ArchiveModuleReader),
            "read",
            "(Ljava/lang/String;)Ljava/util/Optional;",
            Self::ModuleReader(module_reader::Method::Read),
        ),
        (
            Builtin::Language(Class::ArchiveModuleReader),
            "list",
            "()Ljava/util/stream/Stream;",
            Self::ModuleReader(module_reader::Method::List),
        ),
        (
            Builtin::Language(Class::ArchiveModuleReader),
            "close",
            "()V",
            Self::ModuleReader(module_reader::Method::Close),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "name",
            "()Ljava/lang/String;",
            Self::ModuleMetadata(module_metadata::Method::Name),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "isAutomatic",
            "()Z",
            Self::ModuleMetadata(module_metadata::Method::Automatic),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "isOpen",
            "()Z",
            Self::ModuleMetadata(module_metadata::Method::Open),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "packages",
            "()Ljava/util/Set;",
            Self::ModuleMetadata(module_metadata::Method::Packages),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "uses",
            "()Ljava/util/Set;",
            Self::ModuleMetadata(module_metadata::Method::Uses),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "requires",
            "()Ljava/util/Set;",
            Self::ModuleMetadata(module_metadata::Method::Directives(DirectiveKind::Requires)),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "exports",
            "()Ljava/util/Set;",
            Self::ModuleMetadata(module_metadata::Method::Directives(DirectiveKind::Exports)),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "opens",
            "()Ljava/util/Set;",
            Self::ModuleMetadata(module_metadata::Method::Directives(DirectiveKind::Opens)),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "provides",
            "()Ljava/util/Set;",
            Self::ModuleMetadata(module_metadata::Method::Directives(DirectiveKind::Provides)),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "modifiers",
            "()Ljava/util/Set;",
            Self::ModuleMetadata(module_metadata::Method::Modifiers),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "accessFlags",
            "()Ljava/util/Set;",
            Self::ModuleMetadata(module_metadata::Method::AccessFlags),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "rawVersion",
            "()Ljava/util/Optional;",
            Self::ModuleMetadata(module_metadata::Method::RawVersion),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "version",
            "()Ljava/util/Optional;",
            Self::ModuleMetadata(module_metadata::Method::Version),
        ),
        (
            Builtin::Language(Class::ModuleVersion),
            "parse",
            "(Ljava/lang/String;)Ljava/lang/module/ModuleDescriptor$Version;",
            Self::ModuleVersion(module_metadata::VersionMethod::Parse),
        ),
        (
            Builtin::Language(Class::ModuleVersion),
            "compareTo",
            "(Ljava/lang/module/ModuleDescriptor$Version;)I",
            Self::ModuleVersion(module_metadata::VersionMethod::Compare),
        ),
        (
            Builtin::Language(Class::ModuleVersion),
            "compareTo",
            "(Ljava/lang/Object;)I",
            Self::ModuleVersion(module_metadata::VersionMethod::CompareBridge),
        ),
        (
            Builtin::Language(Class::ModuleVersion),
            "equals",
            "(Ljava/lang/Object;)Z",
            Self::ModuleVersion(module_metadata::VersionMethod::Equals),
        ),
        (
            Builtin::Language(Class::ModuleVersion),
            "hashCode",
            "()I",
            Self::ModuleVersion(module_metadata::VersionMethod::Hash),
        ),
        (
            Builtin::Language(Class::ModuleVersion),
            "toString",
            "()Ljava/lang/String;",
            Self::ModuleVersion(module_metadata::VersionMethod::ToString),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "mainClass",
            "()Ljava/util/Optional;",
            Self::ModuleMetadata(module_metadata::Method::MainClass),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "read",
            "(Ljava/io/InputStream;)Ljava/lang/module/ModuleDescriptor;",
            Self::ModuleMetadata(module_metadata::Method::Read {
                buffer: false,
                supplier: false,
            }),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "read",
            "(Ljava/io/InputStream;Ljava/util/function/Supplier;)Ljava/lang/module/ModuleDescriptor;",
            Self::ModuleMetadata(module_metadata::Method::Read {
                buffer: false,
                supplier: true,
            }),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "read",
            "(Ljava/nio/ByteBuffer;)Ljava/lang/module/ModuleDescriptor;",
            Self::ModuleMetadata(module_metadata::Method::Read {
                buffer: true,
                supplier: false,
            }),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "read",
            "(Ljava/nio/ByteBuffer;Ljava/util/function/Supplier;)Ljava/lang/module/ModuleDescriptor;",
            Self::ModuleMetadata(module_metadata::Method::Read {
                buffer: true,
                supplier: true,
            }),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "compareTo",
            "(Ljava/lang/module/ModuleDescriptor;)I",
            Self::ModuleMetadata(module_metadata::Method::Compare),
        ),
        (
            Builtin::Language(Class::ModuleDescriptor),
            "compareTo",
            "(Ljava/lang/Object;)I",
            Self::ModuleMetadata(module_metadata::Method::CompareBridge),
        ),
        (
            Builtin::Language(Class::Module),
            "canRead",
            "(Ljava/lang/Module;)Z",
            Self::ModuleQuery(module::Query::Read),
        ),
        (
            Builtin::Language(Class::Module),
            "canUse",
            "(Ljava/lang/Class;)Z",
            Self::ModuleQuery(module::Query::Use),
        ),
        (
            Builtin::Language(Class::Module),
            "isExported",
            "(Ljava/lang/String;)Z",
            Self::ModuleQuery(module::Query::Package {
                open: false,
                qualified: false,
            }),
        ),
        (
            Builtin::Language(Class::Module),
            "isExported",
            "(Ljava/lang/String;Ljava/lang/Module;)Z",
            Self::ModuleQuery(module::Query::Package {
                open: false,
                qualified: true,
            }),
        ),
        (
            Builtin::Language(Class::Module),
            "isOpen",
            "(Ljava/lang/String;)Z",
            Self::ModuleQuery(module::Query::Package {
                open: true,
                qualified: false,
            }),
        ),
        (
            Builtin::Language(Class::Module),
            "isOpen",
            "(Ljava/lang/String;Ljava/lang/Module;)Z",
            Self::ModuleQuery(module::Query::Package {
                open: true,
                qualified: true,
            }),
        ),
        (
            Builtin::Objects,
            "equals",
            "(Ljava/lang/Object;Ljava/lang/Object;)Z",
            Self::ObjectsEqual,
        ),
        (
            Builtin::System,
            "getProperty",
            "(Ljava/lang/String;)Ljava/lang/String;",
            Self::GetProperty { default: false },
        ),
        (
            Builtin::System,
            "getProperty",
            "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
            Self::GetProperty { default: true },
        ),
        (
            Builtin::System,
            "getenv",
            "(Ljava/lang/String;)Ljava/lang/String;",
            Self::GetEnvironment,
        ),
        (
            Builtin::Wrapper(Primitive::Char),
            "charCount",
            "(I)I",
            Self::CharCount,
        ),
        (
            Builtin::Wrapper(Primitive::Char),
            "toLowerCase",
            "(C)C",
            Self::CharacterCase(case::LOWER),
        ),
        (
            Builtin::Wrapper(Primitive::Char),
            "toLowerCase",
            "(I)I",
            Self::CharacterCase(case::LOWER),
        ),
        (
            Builtin::Wrapper(Primitive::Char),
            "toUpperCase",
            "(C)C",
            Self::CharacterCase(case::UPPER),
        ),
        (
            Builtin::Wrapper(Primitive::Char),
            "toUpperCase",
            "(I)I",
            Self::CharacterCase(case::UPPER),
        ),
        (
            Builtin::Wrapper(Primitive::Char),
            "toTitleCase",
            "(C)C",
            Self::CharacterCase(case::TITLE),
        ),
        (
            Builtin::Wrapper(Primitive::Char),
            "toTitleCase",
            "(I)I",
            Self::CharacterCase(case::TITLE),
        ),
        (
            Builtin::Wrapper(Primitive::Char),
            "isLowerCase",
            "(C)Z",
            Self::CharacterCase(case::IS_LOWER),
        ),
        (
            Builtin::Wrapper(Primitive::Char),
            "isLowerCase",
            "(I)Z",
            Self::CharacterCase(case::IS_LOWER),
        ),
        (
            Builtin::Wrapper(Primitive::Char),
            "isUpperCase",
            "(C)Z",
            Self::CharacterCase(case::IS_UPPER),
        ),
        (
            Builtin::Wrapper(Primitive::Char),
            "isUpperCase",
            "(I)Z",
            Self::CharacterCase(case::IS_UPPER),
        ),
        (
            Builtin::Wrapper(Primitive::Char),
            "isTitleCase",
            "(C)Z",
            Self::CharacterCase(case::IS_TITLE),
        ),
        (
            Builtin::Wrapper(Primitive::Char),
            "isTitleCase",
            "(I)Z",
            Self::CharacterCase(case::IS_TITLE),
        ),
        (
            Builtin::Wrapper(Primitive::Char),
            "isJavaIdentifierStart",
            "(I)Z",
            Self::Identifier(1),
        ),
        (
            Builtin::Wrapper(Primitive::Char),
            "isJavaIdentifierPart",
            "(I)Z",
            Self::Identifier(2),
        ),
        (
            Builtin::Wrapper(Primitive::Char),
            "isJavaIdentifierStart",
            "(C)Z",
            Self::Identifier(1),
        ),
        (
            Builtin::Wrapper(Primitive::Char),
            "isJavaIdentifierPart",
            "(C)Z",
            Self::Identifier(2),
        ),
        (
            Builtin::Language(Class::Runtime),
            "version",
            "()Ljava/lang/Runtime$Version;",
            Self::Version,
        ),
        (
            Builtin::Language(Class::RuntimeVersion),
            "feature",
            "()I",
            Self::VersionComponent(0),
        ),
        (
            Builtin::Language(Class::RuntimeVersion),
            "interim",
            "()I",
            Self::VersionComponent(1),
        ),
        (
            Builtin::Language(Class::RuntimeVersion),
            "update",
            "()I",
            Self::VersionComponent(2),
        ),
        (
            Builtin::Language(Class::RuntimeVersion),
            "patch",
            "()I",
            Self::VersionComponent(3),
        ),
        (
            Builtin::Language(Class::RuntimeVersion),
            "major",
            "()I",
            Self::VersionComponent(0),
        ),
        (
            Builtin::Language(Class::RuntimeVersion),
            "minor",
            "()I",
            Self::VersionComponent(1),
        ),
        (
            Builtin::Language(Class::RuntimeVersion),
            "security",
            "()I",
            Self::VersionComponent(2),
        ),
        (
            Builtin::Language(Class::RuntimeVersion),
            "parse",
            "(Ljava/lang/String;)Ljava/lang/Runtime$Version;",
            Self::VersionParse,
        ),
        (
            Builtin::Language(Class::RuntimeVersion),
            "toString",
            "()Ljava/lang/String;",
            Self::VersionToString,
        ),
    ];

    pub fn find(builtin: Builtin, name: &str, descriptor: &str) -> Option<Self> {
        if builtin == Builtin::Language(Class::Package) {
            return package::Method::operation(Class::Package, name, descriptor).map(Self::Package);
        }
        if let Builtin::Language(Class::Access(class)) = builtin {
            return access_flags::Method::operation(class, name, descriptor).map(Self::Access);
        }
        if let Builtin::Language(class) = builtin
            && let Some(method) = module_metadata::directive_method(class, name, descriptor)
        {
            return Some(Self::ModuleDirective(method));
        }
        if let Some(method) = comparator::Method::operation(builtin, name, descriptor) {
            return Some(Self::Comparator(method));
        }
        if let Builtin::Language(Class::Math | Class::StrictMath) = builtin {
            return operation(Class::Math, name, descriptor);
        }
        if builtin == Builtin::Objects
            && let Some(method) = objects::Method::find(name, descriptor)
        {
            return Some(Self::Objects(method));
        }
        if builtin == Builtin::Wrapper(Primitive::Char)
            && let Some(&(_, _, property)) =
                Self::CHARACTER_QUERIES
                    .iter()
                    .find(|&&(method, signatures, _)| {
                        name == method && signatures.contains(&descriptor)
                    })
        {
            return Some(Self::CharacterQuery(property));
        }
        Self::METHODS
            .iter()
            .find_map(|&(class, method, signature, operation)| {
                ((class, method, signature) == (builtin, name, descriptor)).then_some(operation)
            })
    }

    pub fn signatures(builtin: Builtin) -> impl Iterator<Item = (&'static str, &'static str)> {
        let queries = if builtin == Builtin::Wrapper(Primitive::Char) {
            Self::CHARACTER_QUERIES
        } else {
            &[]
        };
        Self::METHODS
            .iter()
            .filter_map(move |&(class, name, descriptor, _)| {
                (class == builtin).then_some((name, descriptor))
            })
            .chain(queries.iter().flat_map(|&(name, descriptors, _)| {
                descriptors
                    .iter()
                    .map(move |&descriptor| (name, descriptor))
            }))
            .chain(
                (builtin == Builtin::Objects)
                    .then(objects::Method::signatures)
                    .into_iter()
                    .flatten(),
            )
            .chain(comparator::Method::operation_signatures(builtin))
            .chain(
                (builtin == Builtin::Language(Class::Package))
                    .then(|| package::Method::operation_signatures(Class::Package))
                    .into_iter()
                    .flatten(),
            )
            .chain(
                match builtin {
                    Builtin::Language(Class::Access(class)) => {
                        Some(access_flags::Method::operation_signatures(class))
                    }
                    _ => None,
                }
                .into_iter()
                .flatten(),
            )
            .chain(
                match builtin {
                    Builtin::Language(class) => Some(module_metadata::directive_signatures(class)),
                    _ => None,
                }
                .into_iter()
                .flatten(),
            )
            .chain(
                matches!(builtin, Builtin::Language(Class::Math | Class::StrictMath))
                    .then(|| operation_signatures(Class::Math))
                    .into_iter()
                    .flatten(),
            )
    }

    pub fn since(self) -> u16 {
        match self {
            Self::Access(method) => method.since(),
            Self::ModuleMetadata(module_metadata::Method::AccessFlags)
            | Self::ModuleDirective(module_metadata::DirectiveMethod::AccessFlags(_)) => 20,
            Self::Objects(method) => method.since(),
            Self::Version
            | Self::VersionParse
            | Self::VersionComponent(_)
            | Self::VersionToString
            | Self::ModuleName
            | Self::ModuleIsNamed
            | Self::ModuleLoader
            | Self::ModuleToString
            | Self::ModuleResource
            | Self::ModuleQuery(_)
            | Self::ResolvedModule(_)
            | Self::ModuleMetadata(_)
            | Self::ModuleDirective(_)
            | Self::ModuleVersion(_)
            | Self::ModuleReader(_)
            | Self::ModuleLayer(_) => 9,
            _ => 8,
        }
    }

    pub fn access(self) -> u16 {
        if let Self::ModuleReader(method) = self {
            return method.access();
        }
        PUBLIC
            | match self {
                Self::Comparator(method) => method.flags(),
                Self::ModuleLayer(layer::Method::Instance(_)) => STATIC,
                Self::ModuleLayer(_) => 0,
                Self::ResolvedModule(_) => 0,
                Self::ModuleMetadata(method) => method.flags(),
                Self::ModuleDirective(method) => method.flags(),
                Self::ModuleVersion(method) => method.flags(),
                Self::Access(method) => method.flags(),
                Self::Package(package::Method::Caller(_)) => STATIC,
                Self::VersionComponent(_)
                | Self::VersionToString
                | Self::Package(_)
                | Self::ModuleName
                | Self::ModuleIsNamed
                | Self::ModuleLoader
                | Self::ModuleToString
                | Self::ModuleResource
                | Self::ModuleQuery(_) => 0,
                _ => STATIC,
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        match self {
            Self::Package(method) => locals = method.emit(class, linker, &mut code)?,
            Self::Objects(method) => locals = method.emit(class, linker, &mut code)?,
            Self::ModuleQuery(query) => locals = query.emit(class, linker, &mut code),
            Self::ModuleLayer(method) => locals = method.emit(class, linker, &mut code)?,
            Self::ResolvedModule(method) => locals = method.emit(class, linker, &mut code)?,
            Self::ModuleMetadata(method) => locals = method.emit(class, linker, &mut code)?,
            Self::ModuleDirective(method) => locals = method.emit(class, linker, &mut code)?,
            Self::ModuleVersion(method) => locals = method.emit(class, linker, &mut code)?,
            Self::Access(method) => locals = method.emit(class, linker, &mut code)?,
            Self::ModuleReader(method) => locals = method.emit(class, linker, &mut code)?,
            Self::ModuleToString => module::to_string(class, linker, &mut code)?,
            Self::ModuleResource => {
                return super::resource::module::Access::Module.emit(-1, linker, code);
            }
            Self::Comparator(method) => locals = method.emit(linker, &mut code)?,
            Self::DoPrivileged => {
                let action = MethodRef {
                    class: "java/security/PrivilegedAction".into(),
                    name: "run".into(),
                    descriptor: "()Ljava/lang/Object;".into(),
                };
                let (invoke, _) = linker.virtual_call(class, &action, true)?;
                code.extend([W::LocalGet(0), W::Call(invoke)]);
            }
            Self::CharCount => code.extend([
                W::LocalGet(0),
                W::I32Const(0x10000),
                W::I32GeS,
                W::I32Const(1),
                W::I32Add,
            ]),
            Self::CharacterCase(operation) => code.extend([
                W::LocalGet(0),
                W::I32Const(operation),
                W::I32Const(i32::from(linker.classes.target_release())),
                W::Call(linker.import(Import::CharacterCase)),
            ]),
            Self::Identifier(mask) => code.extend([
                W::LocalGet(0),
                W::I32Const(i32::from(linker.classes.target_release())),
                W::Call(linker.import(Import::IdentifierFlags)),
                W::I32Const(mask),
                W::I32And,
                W::I32Const(mask),
                W::I32Eq,
            ]),
            Self::CharacterQuery(property) => {
                use crate::java::identifier::CharacterProperty::{DigitValue, IsDigit};
                let ascii = matches!(property, IsDigit);
                if ascii {
                    code.extend([
                        W::LocalGet(0),
                        W::I32Const(128),
                        W::I32LtU,
                        W::If(BlockType::Result(ValType::I32)),
                        W::LocalGet(0),
                        W::I32Const(i32::from(b'0')),
                        W::I32Sub,
                        W::I32Const(10),
                        W::I32LtU,
                        W::Else,
                    ]);
                }
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(i32::from(linker.classes.target_release())),
                    W::I32Const(property as i32),
                    if matches!(property, DigitValue) {
                        W::LocalGet(1)
                    } else {
                        W::I32Const(0)
                    },
                    W::Call(linker.import(Import::CharacterProperty)),
                ]);
                if ascii {
                    code.push(W::End);
                }
            }
            Self::ForDigit => code.extend([
                W::LocalGet(1),
                W::I32Const(2),
                W::I32Sub,
                W::I32Const(34),
                W::I32LeU,
                W::LocalGet(0),
                W::LocalGet(1),
                W::I32LtU,
                W::I32And,
                W::If(BlockType::Result(ValType::I32)),
                W::LocalGet(0),
                W::I32Const(i32::from(b'0')),
                W::I32Const(i32::from(b'a' - 10)),
                W::LocalGet(0),
                W::I32Const(10),
                W::I32LtU,
                W::Select,
                W::I32Add,
                W::Else,
                W::I32Const(0),
                W::End,
            ]),
            Self::Min(primitive) | Self::Max(primitive) => {
                let min = matches!(self, Self::Min(_));
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                match primitive {
                    Primitive::Int | Primitive::Long => code.extend([
                        W::LocalGet(0),
                        W::LocalGet(1),
                        match (primitive, min) {
                            (Primitive::Int, true) => W::I32LtS,
                            (Primitive::Int, false) => W::I32GtS,
                            (Primitive::Long, true) => W::I64LtS,
                            _ => W::I64GtS,
                        },
                        W::Select,
                    ]),
                    Primitive::Float => code.push(if min { W::F32Min } else { W::F32Max }),
                    Primitive::Double => code.push(if min { W::F64Min } else { W::F64Max }),
                    _ => unreachable!("Math.min/max only accept int, long, float, and double"),
                }
            }
            Self::ModuleName | Self::ModuleIsNamed | Self::ModuleLoader => {
                code.extend([
                    W::LocalGet(0),
                    W::RefCastNonNull(HeapType::Concrete(class)),
                    W::StructGet {
                        struct_type_index: class,
                        field_index: if matches!(self, Self::ModuleLoader) {
                            module::LOADER
                        } else {
                            0
                        },
                    },
                ]);
                if matches!(self, Self::ModuleIsNamed) {
                    code.extend([W::RefIsNull, W::I32Eqz]);
                }
            }
            Self::ObjectsEqual => {
                let method = MethodRef {
                    class: Builtin::Object.name().into(),
                    name: "equals".into(),
                    descriptor: "(Ljava/lang/Object;)Z".into(),
                };
                let (equals, _) = linker.virtual_call(OBJECT, &method, false)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::I32Const(1),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(equals),
                ]);
            }
            Self::Version => code.push(W::Call(linker.runtime_version())),
            Self::VersionComponent(index) => {
                let array = linker.classes.load("[I")?;
                code.extend([
                    W::LocalGet(0),
                    W::RefCastNonNull(HeapType::Concrete(class)),
                    W::StructGet {
                        struct_type_index: class,
                        field_index: 1,
                    },
                    W::RefCastNonNull(HeapType::Concrete(array)),
                    W::I32Const(index as i32),
                    W::ArrayGet(array),
                ]);
            }
            Self::VersionToString => {
                code.extend([
                    W::LocalGet(0),
                    W::RefCastNonNull(HeapType::Concrete(class)),
                    W::StructGet {
                        struct_type_index: class,
                        field_index: 0,
                    },
                    W::RefCastNonNull(HeapType::Concrete(linker.runtime_string())),
                ]);
            }
            Self::VersionParse => {
                let array = linker.classes.load("[I")?;
                let chars = linker.classes.load("[C")?;
                let string = linker.runtime_string();
                let version = linker.builtin_instance(Builtin::Language(Class::RuntimeVersion));
                code.push(W::LocalGet(0));
                exceptions::check_nonnull(
                    &mut code,
                    0,
                    linker.exception(Builtin::NullPointerException),
                );
                code.push(W::Drop);
                code.extend(standard::text(0, string, chars));
                code.extend([
                    W::I32Const(0),
                    W::ArrayNewDefault(array),
                    W::Call(linker.import(Import::ParseRuntimeVersion)),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::IllegalArgumentException),
                ));
                code.extend([
                    W::End,
                    W::LocalGet(1),
                    W::RefCastNonNull(HeapType::Concrete(array)),
                    W::I32Const(0),
                    W::ArrayGet(array),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::NumberFormatException),
                ));
                code.extend([
                    W::End,
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::StructNew(version),
                ]);
                locals.push(PAYLOAD);
            }
            Self::GetProperty { default } => {
                let string = linker.runtime_string();
                let chars = linker.classes.load("[C")?;
                let result = if default { 2 } else { 1 };
                code.push(W::LocalGet(0));
                exceptions::check_nonnull(
                    &mut code,
                    0,
                    linker.exception(Builtin::NullPointerException),
                );
                code.push(W::Drop);
                code.extend(standard::text(0, string, chars));
                code.extend([W::ArrayLen, W::I32Eqz, W::If(BlockType::Empty)]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::IllegalArgumentException),
                ));
                code.push(W::End);
                code.extend(standard::text(0, string, chars));
                code.extend([
                    W::I32Const(i32::from(linker.classes.target_release())),
                    W::Call(linker.import(Import::SystemProperty)),
                    W::LocalTee(result),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    if default {
                        W::LocalGet(1)
                    } else {
                        W::RefNull(HeapType::Concrete(string))
                    },
                    W::Return,
                    W::End,
                    W::LocalGet(result),
                    W::StructNew(string),
                ]);
                locals.push(PAYLOAD);
            }
            Self::CollectGarbage => code.push(W::Call(linker.import(Import::CollectGarbage))),
            Self::GetEnvironment => {
                let string = linker.runtime_string();
                let chars = linker.classes.load("[C")?;
                super::documents::nonnull(0, linker, &mut code);
                code.extend(standard::text(0, string, chars));
                code.extend([
                    W::Call(linker.import(Import::SystemEnvironment)),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(HeapType::Concrete(string)),
                    W::Else,
                    W::LocalGet(1),
                    W::StructNew(string),
                    W::End,
                ]);
                locals.push(PAYLOAD);
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
