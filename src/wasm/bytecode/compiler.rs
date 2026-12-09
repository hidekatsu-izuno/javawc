//! Rust implementations of the Java compiler API.

mod diagnostic;
mod file_objects;
mod manager;
mod task;
mod tool;

use manager::{FILE_OBJECTS, GET_STANDARD_MANAGER, LOCATION, SET_FILE_LOCATION, SET_PATH_LOCATION};
use task::{FILE_FOR_OUTPUT, GET_TASK};

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::{
        classfile::{ABSTRACT, ENUM, FINAL, INTERFACE, MethodRef, PROTECTED, PUBLIC, STATIC},
        source_version::NameQuery,
    },
    wasm::archive_runtime::Import,
};

use super::{
    Body,
    classes::OBJECT,
    concat,
    documents::{field, virtual_call},
    enums,
    exceptions::{self, Builtin, PAYLOAD},
    language::Class::RuntimeVersion,
    link::{Linker, NULL_REF},
    standard,
};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    SourceVersion,
    ElementKind,
    TypeKind,
    DiagnosticKind,
    Completion,
    Completions,
    SimpleCompletion,
    FileObject,
    JavaFileObject,
    JavaFileKind,
    SimpleJavaFileObject,
    SourceFileObject,
    NestingKind,
    Modifier,
    ToolProvider,
    Tool,
    OptionChecker,
    JavaCompiler,
    JavacTool,
    CompilationTask,
    TaskImpl,
    JavaFileManager,
    FileManagerLocation,
    StandardLocation,
    Diagnostic,
    DiagnosticListener,
    DiagnosticCollector,
    CompilerDiagnostic,
    StandardJavaFileManager,
    JavacFileManager,
    PathFileObject,
    ArchiveFileObject,
    ModuleFileLocation,
}

use Class::*;

const RELEASES: &[&str] = &[
    "RELEASE_0",
    "RELEASE_1",
    "RELEASE_2",
    "RELEASE_3",
    "RELEASE_4",
    "RELEASE_5",
    "RELEASE_6",
    "RELEASE_7",
    "RELEASE_8",
    "RELEASE_9",
    "RELEASE_10",
    "RELEASE_11",
    "RELEASE_12",
    "RELEASE_13",
    "RELEASE_14",
    "RELEASE_15",
    "RELEASE_16",
    "RELEASE_17",
    "RELEASE_18",
    "RELEASE_19",
    "RELEASE_20",
    "RELEASE_21",
    "RELEASE_22",
    "RELEASE_23",
    "RELEASE_24",
    "RELEASE_25",
];

const ELEMENT_KINDS: &[&str] = &[
    "PACKAGE",
    "ENUM",
    "CLASS",
    "ANNOTATION_TYPE",
    "INTERFACE",
    "ENUM_CONSTANT",
    "FIELD",
    "PARAMETER",
    "LOCAL_VARIABLE",
    "EXCEPTION_PARAMETER",
    "METHOD",
    "CONSTRUCTOR",
    "STATIC_INIT",
    "INSTANCE_INIT",
    "TYPE_PARAMETER",
    "OTHER",
    "RESOURCE_VARIABLE",
    "MODULE",
    "RECORD",
    "RECORD_COMPONENT",
    "BINDING_VARIABLE",
];

const TYPE_KINDS: &[&str] = &[
    "BOOLEAN",
    "BYTE",
    "SHORT",
    "INT",
    "LONG",
    "CHAR",
    "FLOAT",
    "DOUBLE",
    "VOID",
    "NONE",
    "NULL",
    "ARRAY",
    "DECLARED",
    "ERROR",
    "TYPEVAR",
    "WILDCARD",
    "PACKAGE",
    "EXECUTABLE",
    "OTHER",
    "UNION",
    "INTERSECTION",
    "MODULE",
];

const DIAGNOSTIC_KINDS: &[&str] = &["ERROR", "WARNING", "MANDATORY_WARNING", "NOTE", "OTHER"];

impl Class {
    pub const ALL: [Self; 33] = [
        SourceVersion,
        ElementKind,
        TypeKind,
        DiagnosticKind,
        Completion,
        Completions,
        SimpleCompletion,
        FileObject,
        JavaFileObject,
        JavaFileKind,
        SimpleJavaFileObject,
        SourceFileObject,
        NestingKind,
        Modifier,
        ToolProvider,
        Tool,
        OptionChecker,
        JavaCompiler,
        JavacTool,
        CompilationTask,
        TaskImpl,
        JavaFileManager,
        FileManagerLocation,
        StandardLocation,
        Diagnostic,
        DiagnosticListener,
        DiagnosticCollector,
        CompilerDiagnostic,
        StandardJavaFileManager,
        JavacFileManager,
        PathFileObject,
        ArchiveFileObject,
        ModuleFileLocation,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SourceVersion => "javax/lang/model/SourceVersion",
            ElementKind => "javax/lang/model/element/ElementKind",
            TypeKind => "javax/lang/model/type/TypeKind",
            DiagnosticKind => "javax/tools/Diagnostic$Kind",
            Completion => "javax/annotation/processing/Completion",
            Completions => "javax/annotation/processing/Completions",
            SimpleCompletion => "javax/annotation/processing/Completions$SimpleCompletion",
            FileObject => "javax/tools/FileObject",
            JavaFileObject => "javax/tools/JavaFileObject",
            JavaFileKind => "javax/tools/JavaFileObject$Kind",
            SimpleJavaFileObject => "javax/tools/SimpleJavaFileObject",
            SourceFileObject => "javax/tools/SimpleJavaFileObject$1",
            NestingKind => "javax/lang/model/element/NestingKind",
            Modifier => "javax/lang/model/element/Modifier",
            ToolProvider => "javax/tools/ToolProvider",
            Tool => "javax/tools/Tool",
            OptionChecker => "javax/tools/OptionChecker",
            JavaCompiler => "javax/tools/JavaCompiler",
            // Preserve the provider identity exposed by ToolProvider and ServiceLoader.
            JavacTool => "com/sun/tools/javac/api/JavacTool",
            CompilationTask => "javax/tools/JavaCompiler$CompilationTask",
            TaskImpl => "com/sun/tools/javac/api/JavacTaskImpl",
            JavaFileManager => "javax/tools/JavaFileManager",
            FileManagerLocation => "javax/tools/JavaFileManager$Location",
            StandardLocation => "javax/tools/StandardLocation",
            Diagnostic => "javax/tools/Diagnostic",
            DiagnosticListener => "javax/tools/DiagnosticListener",
            DiagnosticCollector => "javax/tools/DiagnosticCollector",
            CompilerDiagnostic => "javawc/internal/CompilerDiagnostic",
            StandardJavaFileManager => "javax/tools/StandardJavaFileManager",
            JavacFileManager => "com/sun/tools/javac/file/JavacFileManager",
            PathFileObject => "javawc/internal/CompilerPathFileObject",
            ArchiveFileObject => "javawc/internal/CompilerArchiveFileObject",
            ModuleFileLocation => "com/sun/tools/javac/file/Locations$ModuleLocationHandler",
        }
    }

    pub fn parent(self) -> Builtin {
        if self.constants(25).is_some() {
            Builtin::Enum
        } else {
            match self {
                SourceFileObject | PathFileObject | ArchiveFileObject => {
                    Builtin::Compiler(SimpleJavaFileObject)
                }
                _ => Builtin::Object,
            }
        }
    }

    pub fn access(self) -> u16 {
        match self {
            SourceVersion | ElementKind | TypeKind | DiagnosticKind | JavaFileKind
            | NestingKind | StandardLocation => PUBLIC | FINAL | ENUM,
            Modifier => PUBLIC | ENUM,
            Completion
            | FileObject
            | JavaFileObject
            | Tool
            | OptionChecker
            | JavaCompiler
            | CompilationTask
            | JavaFileManager
            | FileManagerLocation
            | Diagnostic
            | DiagnosticListener
            | StandardJavaFileManager => PUBLIC | ABSTRACT | INTERFACE,
            Completions | SimpleJavaFileObject | ToolProvider | JavacFileManager => PUBLIC,
            JavacTool | DiagnosticCollector => PUBLIC | FINAL,
            TaskImpl => PUBLIC,
            SimpleCompletion | SourceFileObject | CompilerDiagnostic | PathFileObject
            | ArchiveFileObject | ModuleFileLocation => 0,
        }
    }

    pub fn interfaces(self) -> &'static [Builtin] {
        match self {
            SimpleCompletion => &[Builtin::Compiler(Completion)],
            JavaFileObject => &[Builtin::Compiler(FileObject)],
            SimpleJavaFileObject => &[Builtin::Compiler(JavaFileObject)],
            JavaCompiler => &[Builtin::Compiler(Tool), Builtin::Compiler(OptionChecker)],
            JavacTool => &[Builtin::Compiler(JavaCompiler)],
            CompilationTask => &[Builtin::Sam(super::sam::CALLABLE)],
            TaskImpl => &[Builtin::Compiler(CompilationTask)],
            JavaFileManager => &[
                Builtin::Closeable,
                Builtin::Flushable,
                Builtin::Compiler(OptionChecker),
            ],
            StandardLocation => &[Builtin::Compiler(FileManagerLocation)],
            DiagnosticCollector => &[Builtin::Compiler(DiagnosticListener)],
            CompilerDiagnostic => &[Builtin::Compiler(Diagnostic)],
            StandardJavaFileManager => &[Builtin::Compiler(JavaFileManager)],
            JavacFileManager => &[Builtin::Compiler(StandardJavaFileManager)],
            ModuleFileLocation => &[Builtin::Compiler(FileManagerLocation)],
            _ => &[],
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            SimpleCompletion | SimpleJavaFileObject => &[PAYLOAD; 2],
            JavaFileKind | SourceFileObject => &[PAYLOAD],
            TaskImpl => task::FIELDS,
            DiagnosticCollector => &[PAYLOAD],
            CompilerDiagnostic => diagnostic::FIELDS,
            JavacFileManager => manager::MANAGER_FIELDS,
            PathFileObject => &[PAYLOAD; 2],
            ArchiveFileObject => manager::ARCHIVE_FIELDS,
            ModuleFileLocation => manager::MODULE_FIELDS,
            _ => &[],
        }
    }

    pub fn instance_fields(self) -> &'static [(u32, u16, &'static str, &'static str)] {
        use file_objects::{FILE_KIND, JAVA_FILE_EXTENSION, JAVA_FILE_KIND, JAVA_FILE_URI};
        match self {
            SimpleJavaFileObject => &[
                (JAVA_FILE_URI, PROTECTED | FINAL, "uri", "Ljava/net/URI;"),
                (JAVA_FILE_KIND, PROTECTED | FINAL, "kind", FILE_KIND),
            ],
            JavaFileKind => &[(
                JAVA_FILE_EXTENSION,
                PUBLIC | FINAL,
                "extension",
                "Ljava/lang/String;",
            )],
            _ => &[],
        }
    }

    pub fn constants(self, release: u16) -> Option<&'static [&'static str]> {
        Some(match self {
            SourceVersion => &RELEASES[..=usize::from(release)],
            ElementKind if release >= 16 => ELEMENT_KINDS,
            ElementKind if release >= 9 => &ELEMENT_KINDS[..18],
            ElementKind => &ELEMENT_KINDS[..17],
            TypeKind if release >= 9 => TYPE_KINDS,
            TypeKind => &TYPE_KINDS[..21],
            DiagnosticKind => DIAGNOSTIC_KINDS,
            JavaFileKind => file_objects::KINDS,
            NestingKind => &["TOP_LEVEL", "MEMBER", "LOCAL", "ANONYMOUS"],
            Modifier => file_objects::modifiers(release),
            StandardLocation => task::locations(release),
            _ => return None,
        })
    }
}

const NO_ARGS_SOURCE: &str = "()Ljavax/lang/model/SourceVersion;";
const STRING_SOURCE: &str = "(Ljava/lang/String;)Ljavax/lang/model/SourceVersion;";
const QUERY: &str = "(Ljava/lang/CharSequence;)Z";
const QUERY_VERSION: &str = "(Ljava/lang/CharSequence;Ljavax/lang/model/SourceVersion;)Z";
const RUNTIME: &str = "Ljava/lang/Runtime$Version;";
const STR: &str = "()Ljava/lang/String;";
pub(super) use file_objects::file_extension;

#[derive(Clone, Copy)]
pub(super) enum Method {
    Values,
    ValueOf,
    Latest,
    Query(NameQuery, bool),
    ToRuntime,
    FromRuntime,
    PrimitiveKind,
    Kind(&'static [&'static str], u16),
    Abstract,
    Complete(bool),
    CompletionField(u32),
    CompletionText,
    FileObject(file_objects::Method),
    ModifierText,
    Tool(tool::Method),
    Task(task::Method),
    Diagnostic(diagnostic::Method),
    Manager(manager::Method),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (SourceVersion, "values", "()[Ljavax/lang/model/SourceVersion;") => Self::Values,
        (SourceVersion, "valueOf", STRING_SOURCE) => Self::ValueOf,
        (SourceVersion, "latest" | "latestSupported", NO_ARGS_SOURCE) => Self::Latest,
        (SourceVersion, "isIdentifier", QUERY) => Self::Query(NameQuery::Identifier, false),
        (SourceVersion, "isKeyword", QUERY | QUERY_VERSION) =>
            Self::Query(NameQuery::Keyword, descriptor == QUERY_VERSION),
        (SourceVersion, "isName", QUERY | QUERY_VERSION) =>
            Self::Query(NameQuery::Qualified, descriptor == QUERY_VERSION),
        (SourceVersion, "runtimeVersion", "()Ljava/lang/Runtime$Version;") => Self::ToRuntime,
        (SourceVersion, "valueOf", "(Ljava/lang/Runtime$Version;)Ljavax/lang/model/SourceVersion;") => Self::FromRuntime,
        (ElementKind, "values", "()[Ljavax/lang/model/element/ElementKind;") => Self::Values,
        (ElementKind, "valueOf", "(Ljava/lang/String;)Ljavax/lang/model/element/ElementKind;") => Self::ValueOf,
        (ElementKind, "isClass", "()Z") => Self::Kind(&["CLASS", "ENUM", "RECORD"], 8),
        (ElementKind, "isInterface", "()Z") => Self::Kind(&["INTERFACE", "ANNOTATION_TYPE"], 8),
        (ElementKind, "isField", "()Z") => Self::Kind(&["FIELD", "ENUM_CONSTANT"], 8),
        (ElementKind, "isDeclaredType", "()Z") =>
            Self::Kind(&["CLASS", "ENUM", "RECORD", "INTERFACE", "ANNOTATION_TYPE"], 19),
        (ElementKind, "isExecutable", "()Z") =>
            Self::Kind(&["METHOD", "CONSTRUCTOR", "STATIC_INIT", "INSTANCE_INIT"], 19),
        (ElementKind, "isInitializer", "()Z") => Self::Kind(&["STATIC_INIT", "INSTANCE_INIT"], 19),
        (ElementKind, "isVariable", "()Z") =>
            Self::Kind(&["FIELD", "ENUM_CONSTANT", "PARAMETER", "LOCAL_VARIABLE", "EXCEPTION_PARAMETER",
                "RESOURCE_VARIABLE", "BINDING_VARIABLE"], 19),
        (TypeKind, "values", "()[Ljavax/lang/model/type/TypeKind;") => Self::Values,
        (TypeKind, "valueOf", "(Ljava/lang/String;)Ljavax/lang/model/type/TypeKind;") => Self::ValueOf,
        (TypeKind, "isPrimitive", "()Z") => Self::PrimitiveKind,
        (DiagnosticKind, "values", "()[Ljavax/tools/Diagnostic$Kind;") => Self::Values,
        (DiagnosticKind, "valueOf", "(Ljava/lang/String;)Ljavax/tools/Diagnostic$Kind;") => Self::ValueOf,
        (Completion, "getValue" | "getMessage", STR) => Self::Abstract,
        (Completions, "of", "(Ljava/lang/String;)Ljavax/annotation/processing/Completion;") => Self::Complete(false),
        (Completions, "of", "(Ljava/lang/String;Ljava/lang/String;)Ljavax/annotation/processing/Completion;") => Self::Complete(true),
        (SimpleCompletion, "getValue" | "getMessage", STR) => Self::CompletionField(u32::from(name == "getMessage")),
        (SimpleCompletion, "toString", STR) => Self::CompletionText,
        (JavaFileKind, "values", "()[Ljavax/tools/JavaFileObject$Kind;") => Self::Values,
        (JavaFileKind, "valueOf", "(Ljava/lang/String;)Ljavax/tools/JavaFileObject$Kind;") => Self::ValueOf,
        (NestingKind, "values", "()[Ljavax/lang/model/element/NestingKind;") => Self::Values,
        (NestingKind, "valueOf", "(Ljava/lang/String;)Ljavax/lang/model/element/NestingKind;") => Self::ValueOf,
        (NestingKind, "isNested", "()Z") => Self::Kind(&["MEMBER", "LOCAL", "ANONYMOUS"], 8),
        (Modifier, "values", "()[Ljavax/lang/model/element/Modifier;") => Self::Values,
        (Modifier, "valueOf", "(Ljava/lang/String;)Ljavax/lang/model/element/Modifier;") => Self::ValueOf,
        (Modifier, "toString", STR) => Self::ModifierText,
        (ToolProvider, "getSystemJavaCompiler", "()Ljavax/tools/JavaCompiler;") =>
            Self::Tool(tool::Method::Create),
        (JavacTool, "<init>", "()V") => Self::Tool(tool::Method::Init),
        (JavacTool, "create", "()Lcom/sun/tools/javac/api/JavacTool;") =>
            Self::Tool(tool::Method::Create),
        (Tool | JavacTool, "name", STR) => Self::Tool(tool::Method::Name),
        (Tool, "getSourceVersions", "()Ljava/util/Set;") => Self::Abstract,
        (JavacTool, "getSourceVersions", "()Ljava/util/Set;") =>
            Self::Tool(tool::Method::SourceVersions),
        (OptionChecker, "isSupportedOption", "(Ljava/lang/String;)I") => Self::Abstract,
        (JavacTool, "isSupportedOption", "(Ljava/lang/String;)I") =>
            Self::Tool(tool::Method::SupportedOption),
        (Tool | JavacTool, "run", "(Ljava/io/InputStream;Ljava/io/OutputStream;Ljava/io/OutputStream;[Ljava/lang/String;)I") =>
            Self::Tool(tool::Method::Run),
        (JavaCompiler | JavacTool, "getTask", GET_TASK) => Self::Task(task::Method::Get),
        (JavaCompiler | JavacTool, "getStandardFileManager", GET_STANDARD_MANAGER) =>
            Self::Manager(manager::Method::Create),
        (StandardJavaFileManager | JavacFileManager, "getJavaFileObjects", "([Ljava/lang/String;)Ljava/lang/Iterable;") =>
            Self::Manager(manager::Method::Files(manager::Input::String, true, 8)),
        (StandardJavaFileManager | JavacFileManager, "getJavaFileObjects", "([Ljava/io/File;)Ljava/lang/Iterable;") =>
            Self::Manager(manager::Method::Files(manager::Input::File, true, 8)),
        (StandardJavaFileManager | JavacFileManager, "getJavaFileObjects", "([Ljava/nio/file/Path;)Ljava/lang/Iterable;") =>
            Self::Manager(manager::Method::Files(manager::Input::Path, true, 9)),
        (StandardJavaFileManager | JavacFileManager, "getJavaFileObjectsFromStrings", FILE_OBJECTS) =>
            Self::Manager(manager::Method::Files(manager::Input::String, false, 8)),
        (StandardJavaFileManager | JavacFileManager, "getJavaFileObjectsFromFiles", FILE_OBJECTS) =>
            Self::Manager(manager::Method::Files(manager::Input::File, false, 8)),
        (StandardJavaFileManager | JavacFileManager, "getJavaFileObjectsFromPaths", FILE_OBJECTS | "(Ljava/util/Collection;)Ljava/lang/Iterable;") =>
            Self::Manager(manager::Method::Files(manager::Input::Path, false, if descriptor == FILE_OBJECTS { 9 } else { 13 })),
        (StandardJavaFileManager | JavacFileManager, "asPath", "(Ljavax/tools/FileObject;)Ljava/nio/file/Path;") =>
            Self::Manager(manager::Method::AsPath),
        (StandardJavaFileManager | JavacFileManager, "setLocation", SET_FILE_LOCATION) =>
            Self::Manager(manager::Method::SetLocation(false)),
        (StandardJavaFileManager | JavacFileManager, "setLocationFromPaths", SET_PATH_LOCATION) =>
            Self::Manager(manager::Method::SetLocation(true)),
        (StandardJavaFileManager | JavacFileManager, "getLocation" | "getLocationAsPaths", LOCATION) =>
            Self::Manager(manager::Method::Location(name == "getLocationAsPaths")),
        (JavacFileManager, "hasLocation", "(Ljavax/tools/JavaFileManager$Location;)Z") =>
            Self::Manager(manager::Method::HasLocation),
        (StandardJavaFileManager | JavacFileManager, "isSameFile", "(Ljavax/tools/FileObject;Ljavax/tools/FileObject;)Z") =>
            Self::Manager(manager::Method::SameFile),
        (JavacFileManager, "flush" | "close", "()V") => Self::Manager(manager::Method::Cleanup(name == "close")),
        (JavacFileManager, "getJavaFileForOutput", FILE_FOR_OUTPUT) => Self::Manager(manager::Method::ForOutput),
        (JavacFileManager, "list", "(Ljavax/tools/JavaFileManager$Location;Ljava/lang/String;Ljava/util/Set;Z)Ljava/lang/Iterable;") => Self::Manager(manager::Method::List),
        (JavacFileManager, "inferBinaryName", "(Ljavax/tools/JavaFileManager$Location;Ljavax/tools/JavaFileObject;)Ljava/lang/String;") => Self::Manager(manager::Method::InferName),
        (JavacFileManager, "getJavaFileForInput", "(Ljavax/tools/JavaFileManager$Location;Ljava/lang/String;Ljavax/tools/JavaFileObject$Kind;)Ljavax/tools/JavaFileObject;") => Self::Manager(manager::Method::Find(false)),
        (JavacFileManager, "getFileForInput", "(Ljavax/tools/JavaFileManager$Location;Ljava/lang/String;Ljava/lang/String;)Ljavax/tools/FileObject;") => Self::Manager(manager::Method::Find(true)),
        (JavaFileManager | JavacFileManager, "getLocationForModule", "(Ljavax/tools/JavaFileManager$Location;Ljava/lang/String;)Ljavax/tools/JavaFileManager$Location;") =>
            Self::Manager(manager::Method::Module(manager::ModuleMethod::ByName)),
        (JavaFileManager | JavacFileManager, "getLocationForModule", "(Ljavax/tools/JavaFileManager$Location;Ljavax/tools/JavaFileObject;)Ljavax/tools/JavaFileManager$Location;") =>
            Self::Manager(manager::Method::Module(manager::ModuleMethod::ByFile)),
        (JavaFileManager | JavacFileManager, "listLocationsForModules", LOCATION) =>
            Self::Manager(manager::Method::Module(manager::ModuleMethod::List)),
        (JavaFileManager | JavacFileManager, "inferModuleName", "(Ljavax/tools/JavaFileManager$Location;)Ljava/lang/String;") =>
            Self::Manager(manager::Method::Module(manager::ModuleMethod::Infer)),
        (StandardJavaFileManager | JavacFileManager, "setLocationForModule", "(Ljavax/tools/JavaFileManager$Location;Ljava/lang/String;Ljava/util/Collection;)V") =>
            Self::Manager(manager::Method::Module(manager::ModuleMethod::Set)),
        (ModuleFileLocation, "getName", STR) => Self::Manager(manager::Method::Module(manager::ModuleMethod::Name)),
        (ModuleFileLocation, "isOutputLocation", "()Z") => Self::Manager(manager::Method::Module(manager::ModuleMethod::Output)),
        (PathFileObject, "getName", STR) => Self::Manager(manager::Method::FileName),
        (ArchiveFileObject, "getName", STR) => Self::Manager(manager::Method::ArchiveName),
        (ArchiveFileObject, "isNameCompatible", "(Ljava/lang/String;Ljavax/tools/JavaFileObject$Kind;)Z") =>
            Self::Manager(manager::Method::ArchiveCompatible),
        (ArchiveFileObject, "equals", "(Ljava/lang/Object;)Z") => Self::Manager(manager::Method::ArchiveEquals),
        (ArchiveFileObject, "hashCode", "()I") => Self::Manager(manager::Method::ArchiveHash),
        (PathFileObject, "getLastModified", "()J") => Self::Manager(manager::Method::FileModified),
        (PathFileObject, "delete", "()Z") => Self::Manager(manager::Method::FileDelete),
        (PathFileObject | ArchiveFileObject, "getCharContent", "(Z)Ljava/lang/CharSequence;") => Self::Manager(manager::Method::Contents),
        (PathFileObject | ArchiveFileObject, "openInputStream", "()Ljava/io/InputStream;") => Self::Manager(manager::Method::OpenInput),
        (PathFileObject, "openOutputStream", "()Ljava/io/OutputStream;") => Self::Manager(manager::Method::OpenOutput),
        (CompilationTask | TaskImpl, "call", "()Ljava/lang/Boolean;") =>
            Self::Task(task::Method::Call),
        (CompilationTask | TaskImpl, "call", "()Ljava/lang/Object;") =>
            Self::Task(task::Method::Bridge),
        (CompilationTask | TaskImpl, "setLocale", "(Ljava/util/Locale;)V") => Self::Task(task::Method::Locale),
        (CompilationTask | TaskImpl, "setProcessors" | "addModules", "(Ljava/lang/Iterable;)V") =>
            Self::Task(task::Method::Configure(name == "addModules")),
        (JavaFileManager, "getJavaFileForOutput", FILE_FOR_OUTPUT) => Self::Abstract,
        (JavaFileManager, "getClassLoader", "(Ljavax/tools/JavaFileManager$Location;)Ljava/lang/ClassLoader;") => Self::Abstract,
        (JavaFileManager, "list", "(Ljavax/tools/JavaFileManager$Location;Ljava/lang/String;Ljava/util/Set;Z)Ljava/lang/Iterable;") => Self::Abstract,
        (JavaFileManager, "inferBinaryName", "(Ljavax/tools/JavaFileManager$Location;Ljavax/tools/JavaFileObject;)Ljava/lang/String;") => Self::Abstract,
        (JavaFileManager, "isSameFile", "(Ljavax/tools/FileObject;Ljavax/tools/FileObject;)Z") => Self::Abstract,
        (JavaFileManager, "handleOption", "(Ljava/lang/String;Ljava/util/Iterator;)Z") => Self::Abstract,
        (JavaFileManager, "hasLocation", "(Ljavax/tools/JavaFileManager$Location;)Z") => Self::Abstract,
        (JavaFileManager, "getJavaFileForInput", "(Ljavax/tools/JavaFileManager$Location;Ljava/lang/String;Ljavax/tools/JavaFileObject$Kind;)Ljavax/tools/JavaFileObject;") => Self::Abstract,
        (JavaFileManager, "getFileForInput", "(Ljavax/tools/JavaFileManager$Location;Ljava/lang/String;Ljava/lang/String;)Ljavax/tools/FileObject;") => Self::Abstract,
        (JavaFileManager, "getFileForOutput", "(Ljavax/tools/JavaFileManager$Location;Ljava/lang/String;Ljava/lang/String;Ljavax/tools/FileObject;)Ljavax/tools/FileObject;") => Self::Abstract,
        (JavaFileManager, "flush" | "close", "()V") => Self::Abstract,
        (StandardLocation, "values", "()[Ljavax/tools/StandardLocation;") => Self::Values,
        (StandardLocation, "valueOf", "(Ljava/lang/String;)Ljavax/tools/StandardLocation;") => Self::ValueOf,
        (FileManagerLocation, "getName", STR) => Self::Abstract,
        (StandardLocation, "getName", STR) => Self::Task(task::Method::LocationName),
        (FileManagerLocation | StandardLocation, "isOutputLocation" | "isModuleOrientedLocation", "()Z") =>
            Self::Task(task::Method::LocationKind(name == "isOutputLocation")),
        (Diagnostic | CompilerDiagnostic, "getKind", "()Ljavax/tools/Diagnostic$Kind;") =>
            Self::Diagnostic(diagnostic::Method::Kind),
        (Diagnostic | CompilerDiagnostic, "getSource", "()Ljava/lang/Object;") =>
            Self::Diagnostic(diagnostic::Method::Source),
        (Diagnostic | CompilerDiagnostic, "getCode", STR) => Self::Diagnostic(diagnostic::Method::Text(true)),
        (CompilerDiagnostic, "toString", STR) => Self::Diagnostic(diagnostic::Method::Text(false)),
        (Diagnostic | CompilerDiagnostic, "getMessage", "(Ljava/util/Locale;)Ljava/lang/String;") =>
            Self::Diagnostic(diagnostic::Method::Text(false)),
        (Diagnostic | CompilerDiagnostic, "getPosition" | "getStartPosition" | "getEndPosition" | "getLineNumber" | "getColumnNumber", "()J") =>
            Self::Diagnostic(diagnostic::Method::Position(diagnostic::position_field(name))),
        (DiagnosticListener | DiagnosticCollector, "report", "(Ljavax/tools/Diagnostic;)V") =>
            Self::Diagnostic(diagnostic::Method::Report),
        (DiagnosticCollector, "<init>", "()V") => Self::Diagnostic(diagnostic::Method::Init),
        (DiagnosticCollector, "getDiagnostics", "()Ljava/util/List;") =>
            Self::Diagnostic(diagnostic::Method::List),
        (FileObject | SimpleJavaFileObject, "toUri", "()Ljava/net/URI;") => Self::FileObject(file_objects::Method::Uri),
        (FileObject | SimpleJavaFileObject, "getName", STR) => Self::FileObject(file_objects::Method::Name),
        (FileObject | SimpleJavaFileObject, "openInputStream", "()Ljava/io/InputStream;") =>
            Self::FileObject(file_objects::Method::Unsupported),
        (FileObject | SimpleJavaFileObject, "openOutputStream", "()Ljava/io/OutputStream;") =>
            Self::FileObject(file_objects::Method::Unsupported),
        (FileObject | SimpleJavaFileObject, "getCharContent", "(Z)Ljava/lang/CharSequence;") =>
            Self::FileObject(file_objects::Method::Unsupported),
        (FileObject | SimpleJavaFileObject, "openReader", "(Z)Ljava/io/Reader;") => Self::FileObject(file_objects::Method::Reader),
        (FileObject | SimpleJavaFileObject, "openWriter", "()Ljava/io/Writer;") => Self::FileObject(file_objects::Method::Writer),
        (FileObject | SimpleJavaFileObject, "getLastModified", "()J") => Self::FileObject(file_objects::Method::LastModified),
        (FileObject | SimpleJavaFileObject, "delete", "()Z") => Self::FileObject(file_objects::Method::Delete),
        (JavaFileObject | SimpleJavaFileObject, "getKind", "()Ljavax/tools/JavaFileObject$Kind;") =>
            Self::FileObject(file_objects::Method::Kind),
        (JavaFileObject | SimpleJavaFileObject, "isNameCompatible", "(Ljava/lang/String;Ljavax/tools/JavaFileObject$Kind;)Z") =>
            Self::FileObject(file_objects::Method::Compatible),
        (JavaFileObject | SimpleJavaFileObject, "getNestingKind", "()Ljavax/lang/model/element/NestingKind;") =>
            Self::FileObject(file_objects::Method::Unknown),
        (JavaFileObject | SimpleJavaFileObject, "getAccessLevel", "()Ljavax/lang/model/element/Modifier;") =>
            Self::FileObject(file_objects::Method::Unknown),
        (SimpleJavaFileObject, "<init>", "(Ljava/net/URI;Ljavax/tools/JavaFileObject$Kind;)V") => Self::FileObject(file_objects::Method::Init),
        (SimpleJavaFileObject, "toString", STR) => Self::FileObject(file_objects::Method::Text),
        (SimpleJavaFileObject, "forSource", "(Ljava/net/URI;Ljava/lang/String;)Ljavax/tools/JavaFileObject;") =>
            Self::FileObject(file_objects::Method::ForSource),
        (SourceFileObject, "getCharContent", "(Z)Ljava/lang/CharSequence;") => Self::FileObject(file_objects::Method::Content),
    }

    pub fn access(self, class: Class) -> u16 {
        if let Self::Tool(method) = self {
            return method.access(class);
        }
        if let Self::Task(method) = self {
            return method.access(class);
        }
        if let Self::Diagnostic(method) = self {
            return method.access(class);
        }
        if let Self::Manager(method) = self {
            return method.access(class);
        }
        if let Self::FileObject(method) = self {
            return match (class, method) {
                (FileObject | JavaFileObject, _) => PUBLIC | ABSTRACT,
                (_, file_objects::Method::Init) => PROTECTED,
                (_, file_objects::Method::ForSource) => PUBLIC | STATIC,
                _ => PUBLIC,
            };
        }
        PUBLIC
            | match self {
                Self::Values
                | Self::ValueOf
                | Self::Latest
                | Self::Query(..)
                | Self::FromRuntime
                | Self::Complete(_) => STATIC,
                Self::Abstract => ABSTRACT,
                _ => 0,
            }
    }

    pub fn since(self) -> u16 {
        match self {
            Self::Query(_, true) => 9,
            Self::ToRuntime | Self::FromRuntime => 18,
            Self::Kind(_, since) => since,
            Self::FileObject(file_objects::Method::ForSource | file_objects::Method::Content) => 23,
            Self::Tool(tool::Method::Name) => 9,
            Self::Task(method) => method.since(),
            Self::Manager(method) => method.since(),
            _ => 8,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: Class,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let builtin = Builtin::Compiler(class);
        let locals = match self {
            Self::Values => {
                enums::values(builtin, linker, &mut code)?;
                vec![]
            }
            Self::ValueOf => {
                enum_value_of(class, linker, &mut code);
                vec![]
            }
            Self::Latest => {
                let latest = RELEASES[usize::from(linker.classes.target_release())];
                let class = linker.classes.load_builtin(builtin);
                code.extend([
                    W::Call(linker.initialize(class)),
                    W::GlobalGet(linker.object_constant(builtin, latest).index),
                ]);
                vec![]
            }
            Self::Query(query, explicit) => name_query(query, explicit, linker, &mut code)?,
            Self::FromRuntime => {
                let feature =
                    virtual_call(Builtin::Language(RuntimeVersion), "feature", "()I", linker)?;
                let value_of = static_call(builtin, "valueOf", STRING_SOURCE, linker)?;
                let integer =
                    static_call(Builtin::String, "valueOf", "(I)Ljava/lang/String;", linker)?;
                code.extend([
                    W::Call(concat::word("RELEASE_", linker)),
                    W::LocalGet(0),
                    W::Call(feature),
                    W::Call(integer),
                    W::Call(linker.concatenate_strings(2)),
                    W::Call(value_of),
                ]);
                vec![]
            }
            Self::ToRuntime => {
                let parse = static_call(
                    Builtin::Language(RuntimeVersion),
                    "parse",
                    &format!("(Ljava/lang/String;){RUNTIME}"),
                    linker,
                )?;
                let integer =
                    static_call(Builtin::String, "valueOf", "(I)Ljava/lang/String;", linker)?;
                ordinal(0, linker, &mut code);
                code.extend([
                    W::LocalTee(1),
                    W::I32Const(6),
                    W::I32LtU,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                    W::LocalGet(1),
                    W::Call(integer),
                    W::Call(parse),
                    W::End,
                ]);
                vec![ValType::I32]
            }
            Self::PrimitiveKind => {
                ordinal(0, linker, &mut code);
                code.extend([W::I32Const(8), W::I32LtU]);
                vec![]
            }
            Self::Kind(kinds, _) => {
                let available = class
                    .constants(linker.classes.target_release())
                    .expect("element kinds");
                ordinal(0, linker, &mut code);
                code.extend([W::LocalSet(1), W::I32Const(0)]);
                for (index, _) in available
                    .iter()
                    .enumerate()
                    .filter(|(_, name)| kinds.contains(name))
                {
                    code.extend([
                        W::LocalGet(1),
                        W::I32Const(index as i32),
                        W::I32Eq,
                        W::I32Or,
                    ]);
                }
                vec![ValType::I32]
            }
            Self::Abstract => {
                code.push(W::Unreachable);
                vec![]
            }
            Self::Complete(message) => {
                let implementation = linker.builtin_instance(Builtin::Compiler(SimpleCompletion));
                code.extend([W::LocalGet(0), W::RefIsNull]);
                if message {
                    code.extend([W::LocalGet(1), W::RefIsNull, W::I32Or]);
                }
                code.push(W::If(BlockType::Empty));
                throw_null("Null completion strings not accepted.", linker, &mut code);
                code.extend([
                    W::End,
                    W::LocalGet(0),
                    if message {
                        W::LocalGet(1)
                    } else {
                        W::Call(concat::word("", linker))
                    },
                    W::StructNew(implementation),
                ]);
                vec![]
            }
            Self::CompletionField(index) => {
                field(linker.classes.load_builtin(builtin), index, 0, &mut code);
                vec![]
            }
            Self::CompletionText => {
                let class = linker.classes.load_builtin(builtin);
                code.push(W::Call(concat::word("[\"", linker)));
                field(class, 0, 0, &mut code);
                code.push(W::Call(concat::word("\", \"", linker)));
                field(class, 1, 0, &mut code);
                code.extend([
                    W::Call(concat::word("\"]", linker)),
                    W::Call(linker.concatenate_strings(5)),
                ]);
                vec![]
            }
            Self::FileObject(method) => {
                if class.access() & INTERFACE != 0 {
                    code.push(W::Unreachable);
                    vec![]
                } else {
                    method.emit(class, linker, &mut code)?
                }
            }
            Self::ModifierText => file_objects::modifier_text(linker, &mut code),
            Self::Tool(method) => method.emit(class, linker, &mut code)?,
            Self::Task(method) => method.emit(class, linker, &mut code)?,
            Self::Diagnostic(method) => method.emit(class, linker, &mut code)?,
            Self::Manager(method) => method.emit(class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn ordinal<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    field(linker.classes.load_builtin(Builtin::Enum), 1, local, code);
}

fn static_call<R: Read + Seek>(
    class: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        OBJECT,
        &MethodRef {
            class: class.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}

fn throw_null<R: Read + Seek>(message: &str, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let message = concat::word(message, linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(message),
        code,
    );
}

fn enum_value_of<R: Read + Seek>(class: Class, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let builtin = Builtin::Compiler(class);
    let index = linker.classes.load_builtin(builtin);
    let names = class
        .constants(linker.classes.target_release())
        .expect("compiler enum");
    let equals = linker.string_equals();
    code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
    throw_null("Name is null", linker, code);
    code.extend([W::End, W::Call(linker.initialize(index))]);
    for &name in names {
        code.extend([
            W::LocalGet(0),
            W::Call(concat::word(name, linker)),
            W::Call(equals),
            W::If(BlockType::Empty),
            W::GlobalGet(linker.object_constant(builtin, name).index),
            W::Return,
            W::End,
        ]);
    }
    let prefix = format!(
        "No enum constant {}.",
        class.name().replace('/', ".").replace('$', ".")
    );
    code.extend([
        W::Call(concat::word(&prefix, linker)),
        W::LocalGet(0),
        W::Call(linker.concatenate_strings(2)),
    ]);
    code.extend([W::LocalSet(0)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(0),
        code,
    );
}

fn name_query<R: Read + Seek>(
    query: NameQuery,
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let result = if explicit { 2 } else { 1 };
    let release = linker.classes.target_release();
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let text = linker.object_to_string()?;
    code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
    if release >= 17 {
        let parameter = if matches!(query, NameQuery::Keyword) {
            "s"
        } else {
            "name"
        };
        throw_null(
            &format!(
                "Cannot invoke \"java.lang.CharSequence.toString()\" because \"{parameter}\" is null"
            ),
            linker,
            code,
        );
    } else {
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::NullPointerException),
        ));
    }
    code.extend([W::End, W::LocalGet(0), W::Call(text), W::LocalSet(0)]);
    super::documents::nonnull(0, linker, code);
    code.extend(standard::text(0, string, chars));
    code.push(W::I32Const(i32::from(release)));
    if explicit {
        code.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(-1),
            W::Else,
        ]);
        ordinal(1, linker, code);
        code.push(W::End);
    } else {
        code.push(W::I32Const(i32::from(release)));
    }
    code.extend([
        W::I32Const(query as i32),
        W::Call(linker.import(Import::SourceNameCheck)),
        W::LocalTee(result),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    if release >= 17 {
        throw_null(
            "Cannot invoke \"javax.lang.model.SourceVersion.compareTo(java.lang.Enum)\" because \"version\" is null",
            linker,
            code,
        );
    } else {
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::NullPointerException),
        ));
    }
    code.extend([W::End, W::LocalGet(result)]);
    Ok(vec![ValType::I32])
}
