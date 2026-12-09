//! Java exception classes and the shared exception tag for bytecode output.

pub(super) mod io;
mod throwable;

pub(super) use throwable::{
    RESOURCE_CLASS, RESOURCE_KEY, ThrowableMethod, initialization_error, wrap_cause,
};

use std::{borrow::Cow, fmt};

use wasm_encoder::{BlockType, Catch, HeapType, Instruction as W, RefType, ValType};

use super::{
    annotation,
    boxing::{self, Primitive},
    builder, collections, compiler, concurrent,
    filesystem::path,
    http, language, nio,
    reflection::{Call, Operation, generic::types as generic},
    resource::{LoaderMethod, StreamMethod, UrlMethod},
    sam::Sam,
    services, servlet,
    standard::StringMethod,
    streams,
};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Builtin {
    Object,
    Objects,
    Language(language::Class),
    Annotation(annotation::Class),
    Generic(generic::Class),
    Compiler(compiler::Class),
    Sam(Sam),
    Collections(collections::Class),
    Streams(streams::Class),
    CommandLine(super::command_line::Class),
    IoException(io::Class),
    Services(services::Class),
    SecurityDomain(super::security_domain::Class),
    Http(http::Class),
    Concurrent(concurrent::Class),
    Servlet(servlet::Class),
    Nio(nio::Class),
    NioPath(path::Class),
    File,
    Formatter(super::formatter::Class),
    Document(super::documents::Class),
    Writer(super::writers::Class),
    Crypto(super::crypto::Class),
    String,
    StringBuilder,
    StringBuffer,
    StringJoiner,
    AbstractStringBuilder,
    Number,
    Wrapper(Primitive),
    Class,
    ReflectArray,
    AccessibleObject,
    Executable,
    Method,
    ReflectConstructor,
    ReflectParameter,
    Field,
    Record,
    RecordComponent,
    Date,
    Calendar(super::calendar::Class),
    FormatError(crate::wasm::archive_runtime::formatter::Error),
    Enum,
    ClassLoader,
    ArchiveClassLoader,
    Url,
    UrlConnection,
    ArchiveUrlConnection,
    Thread,
    InputStream,
    FilterInputStream,
    BufferedInputStream,
    WasiInputStream,
    DigestInputStream,
    ArchiveInputStream,
    ByteArrayInputStream,
    Closeable,
    Flushable,
    AutoCloseable,
    System,
    StandardIo,
    DecodedInput,
    LoggingLevel,
    Reference(super::references::Class),
    Text(super::text::Class),
    PrintStream,
    FilterOutputStream,
    OutputStream,
    Cloneable,
    Serializable,
    Throwable,
    StackTraceElement,
    TracePrintVisit,
    MonitorEntry,
    Exception,
    CloneNotSupportedException,
    InterruptedException,
    ExecutionException,
    CompletionException,
    CancellationException,
    TimeoutException,
    ReflectiveOperationException,
    ClassNotFoundException,
    NoSuchMethodException,
    NoSuchFieldException,
    InstantiationException,
    IllegalAccessException,
    InvocationTargetException,
    IOException,
    IOError,
    UncheckedIOException,
    CharConversionException,
    MalformedURLException,
    FileNotFoundException,
    EOFException,
    RuntimeException,
    Error,
    AssertionError,
    ServiceConfigurationError,
    VirtualMachineError,
    StackOverflowError,
    OutOfMemoryError,
    InternalError,
    LinkageError,
    ClassFormatError,
    ClassCircularityError,
    UnsupportedClassVersionError,
    VerifyError,
    BootstrapMethodError,
    IncompatibleClassChangeError,
    NoSuchMethodError,
    NoSuchFieldError,
    AbstractMethodError,
    IllegalAccessError,
    ArithmeticException,
    NullPointerException,
    ClassCastException,
    MatchException,
    IllegalArgumentException,
    IllegalThreadStateException,
    SecurityException,
    NumberFormatException,
    IllegalStateException,
    IllegalCallerException,
    InaccessibleObjectException,
    InvalidModuleDescriptorException,
    MalformedParametersException,
    IllegalMonitorStateException,
    UnsupportedOperationException,
    ReadOnlyBufferException,
    ReadOnlyFileSystemException,
    BufferOverflowException,
    BufferUnderflowException,
    InvalidMarkException,
    NoSuchElementException,
    EmptyStackException,
    MissingResourceException,
    ConcurrentModificationException,
    IndexOutOfBoundsException,
    ArrayIndexOutOfBoundsException,
    StringIndexOutOfBoundsException,
    ArrayStoreException,
    NegativeArraySizeException,
    ExceptionInInitializerError,
    NoClassDefFoundError,
}

impl Builtin {
    pub fn name(self) -> &'static str {
        match self {
            Self::Object => "java/lang/Object",
            Self::Objects => "java/util/Objects",
            Self::Language(class) => class.name(),
            Self::Annotation(class) => class.name(),
            Self::Generic(class) => class.name(),
            Self::Compiler(class) => class.name(),
            Self::Sam(sam) => sam.name,
            Self::Collections(class) => class.name(),
            Self::Streams(class) => class.name(),
            Self::CommandLine(class) => class.name(),
            Self::IoException(class) => class.name(),
            Self::Services(class) => class.name(),
            Self::SecurityDomain(class) => class.name(),
            Self::Http(class) => class.name(),
            Self::Concurrent(class) => class.name(),
            Self::Servlet(class) => class.name(),
            Self::Nio(class) => class.name(),
            Self::NioPath(class) => class.name(),
            Self::File => "java/io/File",
            Self::Formatter(class) => class.name(),
            Self::Document(class) => class.name(),
            Self::Writer(class) => class.name(),
            Self::Crypto(class) => class.name(),
            Self::String => "java/lang/String",
            Self::StringBuilder => "java/lang/StringBuilder",
            Self::StringBuffer => "java/lang/StringBuffer",
            Self::StringJoiner => "java/util/StringJoiner",
            Self::AbstractStringBuilder => "java/lang/AbstractStringBuilder",
            Self::Number => "java/lang/Number",
            Self::Wrapper(primitive) => primitive.wrapper(),
            Self::Class => "java/lang/Class",
            Self::ReflectArray => "java/lang/reflect/Array",
            Self::AccessibleObject => "java/lang/reflect/AccessibleObject",
            Self::Executable => "java/lang/reflect/Executable",
            Self::Method => "java/lang/reflect/Method",
            Self::ReflectConstructor => "java/lang/reflect/Constructor",
            Self::ReflectParameter => "java/lang/reflect/Parameter",
            Self::Field => "java/lang/reflect/Field",
            Self::Record => "java/lang/Record",
            Self::RecordComponent => "java/lang/reflect/RecordComponent",
            Self::Date => "java/util/Date",
            Self::Calendar(class) => class.name(),
            Self::FormatError(error) => error.name(),
            Self::Enum => "java/lang/Enum",
            Self::ClassLoader => "java/lang/ClassLoader",
            Self::ArchiveClassLoader => "javawc/internal/ArchiveClassLoader",
            Self::Url => "java/net/URL",
            Self::UrlConnection => "java/net/URLConnection",
            Self::ArchiveUrlConnection => "javawc/internal/ArchiveURLConnection",
            Self::Thread => "java/lang/Thread",
            Self::InputStream => "java/io/InputStream",
            Self::FilterInputStream => "java/io/FilterInputStream",
            Self::BufferedInputStream => "java/io/BufferedInputStream",
            Self::WasiInputStream => "javawc/internal/WasiInputStream",
            Self::DigestInputStream => "java/security/DigestInputStream",
            Self::ArchiveInputStream => "javawc/internal/ArchiveInputStream",
            Self::ByteArrayInputStream => "java/io/ByteArrayInputStream",
            Self::Closeable => "java/io/Closeable",
            Self::Flushable => "java/io/Flushable",
            Self::AutoCloseable => "java/lang/AutoCloseable",
            Self::System => "java/lang/System",
            Self::StandardIo => "java/lang/IO",
            Self::DecodedInput => "javawc/internal/DecodedInput",
            Self::LoggingLevel => "java/util/logging/Level",
            Self::Reference(class) => class.name(),
            Self::Text(class) => class.name(),
            Self::PrintStream => "java/io/PrintStream",
            Self::FilterOutputStream => "java/io/FilterOutputStream",
            Self::OutputStream => "java/io/OutputStream",
            Self::Cloneable => "java/lang/Cloneable",
            Self::Serializable => "java/io/Serializable",
            Self::Throwable => "java/lang/Throwable",
            Self::StackTraceElement => "java/lang/StackTraceElement",
            Self::TracePrintVisit => "javawc/internal/TracePrintVisit",
            Self::MonitorEntry => "javawc/internal/MonitorEntry",
            Self::Exception => "java/lang/Exception",
            Self::CloneNotSupportedException => "java/lang/CloneNotSupportedException",
            Self::InterruptedException => "java/lang/InterruptedException",
            Self::ExecutionException => "java/util/concurrent/ExecutionException",
            Self::CompletionException => "java/util/concurrent/CompletionException",
            Self::CancellationException => "java/util/concurrent/CancellationException",
            Self::TimeoutException => "java/util/concurrent/TimeoutException",
            Self::ReflectiveOperationException => "java/lang/ReflectiveOperationException",
            Self::ClassNotFoundException => "java/lang/ClassNotFoundException",
            Self::NoSuchMethodException => "java/lang/NoSuchMethodException",
            Self::NoSuchFieldException => "java/lang/NoSuchFieldException",
            Self::InstantiationException => "java/lang/InstantiationException",
            Self::IllegalAccessException => "java/lang/IllegalAccessException",
            Self::InvocationTargetException => "java/lang/reflect/InvocationTargetException",
            Self::IOException => "java/io/IOException",
            Self::IOError => "java/io/IOError",
            Self::UncheckedIOException => "java/io/UncheckedIOException",
            Self::CharConversionException => "java/io/CharConversionException",
            Self::MalformedURLException => "java/net/MalformedURLException",
            Self::FileNotFoundException => "java/io/FileNotFoundException",
            Self::EOFException => "java/io/EOFException",
            Self::RuntimeException => "java/lang/RuntimeException",
            Self::Error => "java/lang/Error",
            Self::AssertionError => "java/lang/AssertionError",
            Self::ServiceConfigurationError => "java/util/ServiceConfigurationError",
            Self::VirtualMachineError => "java/lang/VirtualMachineError",
            Self::StackOverflowError => "java/lang/StackOverflowError",
            Self::OutOfMemoryError => "java/lang/OutOfMemoryError",
            Self::InternalError => "java/lang/InternalError",
            Self::LinkageError => "java/lang/LinkageError",
            Self::ClassFormatError => "java/lang/ClassFormatError",
            Self::ClassCircularityError => "java/lang/ClassCircularityError",
            Self::UnsupportedClassVersionError => "java/lang/UnsupportedClassVersionError",
            Self::VerifyError => "java/lang/VerifyError",
            Self::BootstrapMethodError => "java/lang/BootstrapMethodError",
            Self::IncompatibleClassChangeError => "java/lang/IncompatibleClassChangeError",
            Self::NoSuchMethodError => "java/lang/NoSuchMethodError",
            Self::NoSuchFieldError => "java/lang/NoSuchFieldError",
            Self::AbstractMethodError => "java/lang/AbstractMethodError",
            Self::IllegalAccessError => "java/lang/IllegalAccessError",
            Self::ArithmeticException => "java/lang/ArithmeticException",
            Self::NullPointerException => "java/lang/NullPointerException",
            Self::ClassCastException => "java/lang/ClassCastException",
            Self::MatchException => "java/lang/MatchException",
            Self::IllegalArgumentException => "java/lang/IllegalArgumentException",
            Self::IllegalThreadStateException => "java/lang/IllegalThreadStateException",
            Self::SecurityException => "java/lang/SecurityException",
            Self::NumberFormatException => "java/lang/NumberFormatException",
            Self::IllegalStateException => "java/lang/IllegalStateException",
            Self::IllegalCallerException => "java/lang/IllegalCallerException",
            Self::InaccessibleObjectException => "java/lang/reflect/InaccessibleObjectException",
            Self::InvalidModuleDescriptorException => {
                "java/lang/module/InvalidModuleDescriptorException"
            }
            Self::MalformedParametersException => "java/lang/reflect/MalformedParametersException",
            Self::IllegalMonitorStateException => "java/lang/IllegalMonitorStateException",
            Self::UnsupportedOperationException => "java/lang/UnsupportedOperationException",
            Self::ReadOnlyBufferException => "java/nio/ReadOnlyBufferException",
            Self::ReadOnlyFileSystemException => "java/nio/file/ReadOnlyFileSystemException",
            Self::BufferOverflowException => "java/nio/BufferOverflowException",
            Self::BufferUnderflowException => "java/nio/BufferUnderflowException",
            Self::InvalidMarkException => "java/nio/InvalidMarkException",
            Self::NoSuchElementException => "java/util/NoSuchElementException",
            Self::EmptyStackException => "java/util/EmptyStackException",
            Self::MissingResourceException => "java/util/MissingResourceException",
            Self::ConcurrentModificationException => "java/util/ConcurrentModificationException",
            Self::IndexOutOfBoundsException => "java/lang/IndexOutOfBoundsException",
            Self::ArrayIndexOutOfBoundsException => "java/lang/ArrayIndexOutOfBoundsException",
            Self::StringIndexOutOfBoundsException => "java/lang/StringIndexOutOfBoundsException",
            Self::ArrayStoreException => "java/lang/ArrayStoreException",
            Self::NegativeArraySizeException => "java/lang/NegativeArraySizeException",
            Self::ExceptionInInitializerError => "java/lang/ExceptionInInitializerError",
            Self::NoClassDefFoundError => "java/lang/NoClassDefFoundError",
        }
    }

    const CORE: &'static [Self] = &[
        Self::Object,
        Self::Objects,
        Self::String,
        Self::StringBuilder,
        Self::StringBuffer,
        Self::StringJoiner,
        Self::AbstractStringBuilder,
        Self::Number,
        Self::Class,
        Self::ReflectArray,
        Self::AccessibleObject,
        Self::Executable,
        Self::Method,
        Self::ReflectConstructor,
        Self::ReflectParameter,
        Self::Field,
        Self::Record,
        Self::RecordComponent,
        Self::Date,
        Self::Enum,
        Self::File,
        Self::ClassLoader,
        Self::ArchiveClassLoader,
        Self::Url,
        Self::UrlConnection,
        Self::ArchiveUrlConnection,
        Self::Thread,
        Self::InputStream,
        Self::FilterInputStream,
        Self::BufferedInputStream,
        Self::WasiInputStream,
        Self::DigestInputStream,
        Self::ArchiveInputStream,
        Self::ByteArrayInputStream,
        Self::Closeable,
        Self::Flushable,
        Self::AutoCloseable,
        Self::System,
        Self::StandardIo,
        Self::DecodedInput,
        Self::LoggingLevel,
        Self::PrintStream,
        Self::FilterOutputStream,
        Self::OutputStream,
        Self::Cloneable,
        Self::Serializable,
        Self::Throwable,
        Self::StackTraceElement,
        Self::TracePrintVisit,
        Self::MonitorEntry,
        Self::Exception,
        Self::CloneNotSupportedException,
        Self::InterruptedException,
        Self::ExecutionException,
        Self::CompletionException,
        Self::CancellationException,
        Self::TimeoutException,
        Self::ReflectiveOperationException,
        Self::ClassNotFoundException,
        Self::NoSuchMethodException,
        Self::NoSuchFieldException,
        Self::InstantiationException,
        Self::IllegalAccessException,
        Self::InvocationTargetException,
        Self::IOException,
        Self::IOError,
        Self::UncheckedIOException,
        Self::CharConversionException,
        Self::MalformedURLException,
        Self::FileNotFoundException,
        Self::EOFException,
        Self::RuntimeException,
        Self::Error,
        Self::AssertionError,
        Self::ServiceConfigurationError,
        Self::VirtualMachineError,
        Self::StackOverflowError,
        Self::OutOfMemoryError,
        Self::InternalError,
        Self::LinkageError,
        Self::ClassFormatError,
        Self::ClassCircularityError,
        Self::UnsupportedClassVersionError,
        Self::VerifyError,
        Self::BootstrapMethodError,
        Self::IncompatibleClassChangeError,
        Self::NoSuchMethodError,
        Self::NoSuchFieldError,
        Self::AbstractMethodError,
        Self::IllegalAccessError,
        Self::ArithmeticException,
        Self::NullPointerException,
        Self::ClassCastException,
        Self::MatchException,
        Self::IllegalArgumentException,
        Self::IllegalThreadStateException,
        Self::SecurityException,
        Self::NumberFormatException,
        Self::IllegalStateException,
        Self::IllegalCallerException,
        Self::InaccessibleObjectException,
        Self::InvalidModuleDescriptorException,
        Self::MalformedParametersException,
        Self::IllegalMonitorStateException,
        Self::UnsupportedOperationException,
        Self::ReadOnlyBufferException,
        Self::ReadOnlyFileSystemException,
        Self::BufferOverflowException,
        Self::BufferUnderflowException,
        Self::InvalidMarkException,
        Self::NoSuchElementException,
        Self::EmptyStackException,
        Self::MissingResourceException,
        Self::ConcurrentModificationException,
        Self::IndexOutOfBoundsException,
        Self::ArrayIndexOutOfBoundsException,
        Self::StringIndexOutOfBoundsException,
        Self::ArrayStoreException,
        Self::NegativeArraySizeException,
        Self::ExceptionInInitializerError,
        Self::NoClassDefFoundError,
    ];

    pub fn all() -> impl Iterator<Item = Self> {
        Self::CORE
            .iter()
            .copied()
            .chain(language::Class::ALL.into_iter().map(Self::Language))
            .chain(
                super::formatter::Class::ALL
                    .into_iter()
                    .map(Self::Formatter),
            )
            .chain(annotation::Class::ALL.iter().copied().map(Self::Annotation))
            .chain(
                annotation::servlet::Class::ALL
                    .iter()
                    .copied()
                    .map(|class| Self::Annotation(annotation::Class::Servlet(class))),
            )
            .chain(generic::Class::ALL.iter().copied().map(Self::Generic))
            .chain(compiler::Class::ALL.into_iter().map(Self::Compiler))
            .chain(
                Primitive::VALUES
                    .into_iter()
                    .chain([Primitive::Void])
                    .map(Self::Wrapper),
            )
            .chain(Sam::ALL.iter().copied().map(Self::Sam))
            .chain(
                collections::Class::ALL
                    .iter()
                    .copied()
                    .map(Self::Collections),
            )
            .chain(services::Class::ALL.into_iter().map(Self::Services))
            .chain(
                super::security_domain::Class::ALL
                    .into_iter()
                    .map(Self::SecurityDomain),
            )
            .chain(streams::Class::ALL.iter().copied().map(Self::Streams))
            .chain(
                super::command_line::Class::ALL
                    .into_iter()
                    .map(Self::CommandLine),
            )
            .chain(io::Class::ALL.into_iter().map(Self::IoException))
            .chain(http::Class::ALL.iter().copied().map(Self::Http))
            .chain(concurrent::Class::ALL.iter().copied().map(Self::Concurrent))
            .chain(
                super::references::Class::ALL
                    .into_iter()
                    .map(Self::Reference),
            )
            .chain(super::text::Class::ALL.into_iter().map(Self::Text))
            .chain(super::calendar::Class::ALL.into_iter().map(Self::Calendar))
            .chain(
                crate::wasm::archive_runtime::formatter::Error::ALL
                    .into_iter()
                    .map(Self::FormatError),
            )
            .chain(servlet::Class::ALL.iter().copied().map(Self::Servlet))
            .chain(nio::Class::ALL.iter().copied().map(Self::Nio))
            .chain(path::Class::ALL.iter().copied().map(Self::NioPath))
            .chain(super::writers::Class::ALL.into_iter().map(Self::Writer))
            .chain(super::crypto::Class::ALL.iter().copied().map(Self::Crypto))
            .chain(
                super::documents::Class::ALL
                    .iter()
                    .copied()
                    .map(Self::Document),
            )
    }

    pub fn by_name(name: &str) -> Option<Self> {
        Self::all().find(|class| class.name() == name)
    }

    pub fn since(self) -> u16 {
        if matches!(self, Self::Language(language::Class::Access(_))) {
            return 20;
        }
        if self == Self::StandardIo {
            return 25;
        }
        if let Self::Collections(class) = self {
            return class.since();
        }
        if let Self::Services(class) = self {
            return class.since();
        }
        if matches!(
            self,
            Self::CommandLine(_)
                | Self::Text(super::text::Class::GraphemeBreakIterator)
                | Self::MatchException
        ) {
            return 21;
        }
        if matches!(
            self,
            Self::Language(
                language::Class::Module
                    | language::Class::ModuleLayer
                    | language::Class::Configuration
                    | language::Class::ResolvedModule
                    | language::Class::ModuleReference
                    | language::Class::ModuleReferenceImpl
                    | language::Class::ModuleReader
                    | language::Class::ArchiveModuleReader
                    | language::Class::ModuleDescriptor
                    | language::Class::ModuleDirective(_)
                    | language::Class::ModuleModifier(_)
                    | language::Class::ModuleVersion
                    | language::Class::RuntimeVersion
            ) | Self::IllegalCallerException
                | Self::InaccessibleObjectException
                | Self::InvalidModuleDescriptorException
        ) {
            return 9;
        }
        if self == Self::Crypto(super::crypto::Class::NamedParameterSpec) {
            11
        } else if matches!(
            self,
            Self::Record
                | Self::RecordComponent
                | Self::Streams(streams::Class::LongMapMultiConsumer)
                | Self::FormatError(crate::wasm::archive_runtime::formatter::Error::ArgumentIndex)
        ) {
            16
        } else if self.name().starts_with("java/util/concurrent/Flow") {
            9
        } else if self.name().starts_with("java/net/http/") {
            11
        } else {
            8
        }
    }

    pub fn parent(self) -> Option<Self> {
        match self {
            Self::FormatError(crate::wasm::archive_runtime::formatter::Error::Format) => {
                Some(Self::IllegalArgumentException)
            }
            Self::FormatError(_) => Some(Self::FormatError(
                crate::wasm::archive_runtime::formatter::Error::Format,
            )),
            Self::Object => None,
            Self::Language(language::Class::ModuleReferenceImpl) => {
                Some(Self::Language(language::Class::ModuleReference))
            }
            Self::Language(language::Class::ModuleModifier(_)) => Some(Self::Enum),
            Self::Language(language::Class::Access(_)) => Some(Self::Enum),
            Self::Language(_) => Some(Self::Object),
            Self::Annotation(class) => Some(class.parent()),
            Self::Generic(class) => Some(class.parent()),
            Self::Compiler(class) => Some(class.parent()),
            Self::Collections(class) => Some(class.parent()),
            Self::Streams(class) => Some(class.parent()),
            Self::CommandLine(class) => Some(class.parent()),
            Self::Formatter(class) => Some(class.parent()),
            Self::IoException(class) => Some(class.parent()),
            Self::Services(_) | Self::SecurityDomain(_) => Some(Self::Object),
            Self::Http(class) => Some(class.parent()),
            Self::Concurrent(class) => Some(class.parent()),
            Self::Reference(class) => Some(class.parent()),
            Self::Text(class) => Some(class.parent()),
            Self::Calendar(class) => Some(class.parent()),
            Self::Servlet(class) => Some(class.parent()),
            Self::Nio(class) => Some(class.parent()),
            Self::NioPath(class) => Some(class.parent()),
            Self::Document(class) => Some(class.parent()),
            Self::Writer(class) => Some(class.parent()),
            Self::Crypto(class) => Some(class.parent()),
            Self::Wrapper(primitive) => Some(if primitive.number() {
                Self::Number
            } else {
                Self::Object
            }),
            Self::Throwable
            | Self::StackTraceElement
            | Self::TracePrintVisit
            | Self::MonitorEntry
            | Self::Objects
            | Self::Sam(_)
            | Self::Cloneable
            | Self::Serializable
            | Self::String
            | Self::StringJoiner
            | Self::AbstractStringBuilder
            | Self::Number
            | Self::Class
            | Self::ReflectArray
            | Self::Record
            | Self::RecordComponent
            | Self::ReflectParameter
            | Self::Date
            | Self::Enum
            | Self::AccessibleObject
            | Self::ClassLoader
            | Self::Url
            | Self::UrlConnection
            | Self::Thread
            | Self::InputStream
            | Self::Closeable
            | Self::Flushable
            | Self::AutoCloseable
            | Self::System
            | Self::LoggingLevel
            | Self::File
            | Self::OutputStream => Some(Self::Object),
            Self::ArchiveClassLoader => Some(Self::ClassLoader),
            Self::ArchiveUrlConnection => Some(Self::UrlConnection),
            Self::StringBuilder | Self::StringBuffer => Some(Self::AbstractStringBuilder),
            Self::Executable => Some(Self::AccessibleObject),
            Self::Method | Self::ReflectConstructor => Some(Self::Executable),
            Self::Field => Some(Self::AccessibleObject),
            Self::ArchiveInputStream
            | Self::ByteArrayInputStream
            | Self::FilterInputStream
            | Self::WasiInputStream => Some(Self::InputStream),
            Self::DigestInputStream | Self::BufferedInputStream => Some(Self::FilterInputStream),
            Self::PrintStream => Some(Self::FilterOutputStream),
            Self::FilterOutputStream => Some(Self::OutputStream),
            Self::StandardIo => Some(Self::Object),
            Self::Exception | Self::Error => Some(Self::Throwable),
            Self::IOError => Some(Self::Error),
            Self::DecodedInput => Some(Self::Document(super::documents::Class::CharacterReader)),
            Self::ServiceConfigurationError => Some(Self::Error),
            Self::InterruptedException
            | Self::CloneNotSupportedException
            | Self::ReflectiveOperationException
            | Self::ExecutionException
            | Self::TimeoutException => Some(Self::Exception),
            Self::ClassNotFoundException
            | Self::NoSuchMethodException
            | Self::NoSuchFieldException
            | Self::InstantiationException
            | Self::IllegalAccessException
            | Self::InvocationTargetException => Some(Self::ReflectiveOperationException),
            Self::IOException => Some(Self::Exception),
            Self::EOFException
            | Self::FileNotFoundException
            | Self::MalformedURLException
            | Self::CharConversionException => Some(Self::IOException),
            Self::RuntimeException => Some(Self::Exception),
            Self::NumberFormatException => Some(Self::IllegalArgumentException),
            Self::ReadOnlyBufferException | Self::ReadOnlyFileSystemException => {
                Some(Self::UnsupportedOperationException)
            }
            Self::InvalidMarkException => Some(Self::IllegalStateException),
            Self::BufferOverflowException | Self::BufferUnderflowException => {
                Some(Self::RuntimeException)
            }
            Self::CompletionException | Self::UncheckedIOException => Some(Self::RuntimeException),
            Self::CancellationException => Some(Self::IllegalStateException),
            Self::VirtualMachineError => Some(Self::Error),
            Self::OutOfMemoryError | Self::InternalError | Self::StackOverflowError => {
                Some(Self::VirtualMachineError)
            }
            Self::LinkageError | Self::AssertionError => Some(Self::Error),
            Self::ClassFormatError | Self::ClassCircularityError | Self::VerifyError => {
                Some(Self::LinkageError)
            }
            Self::UnsupportedClassVersionError => Some(Self::ClassFormatError),
            Self::IncompatibleClassChangeError => Some(Self::LinkageError),
            Self::AbstractMethodError
            | Self::IllegalAccessError
            | Self::NoSuchMethodError
            | Self::NoSuchFieldError => Some(Self::IncompatibleClassChangeError),
            Self::ArithmeticException
            | Self::NullPointerException
            | Self::ClassCastException
            | Self::MatchException
            | Self::IllegalArgumentException
            | Self::SecurityException
            | Self::IllegalStateException
            | Self::IllegalCallerException
            | Self::InaccessibleObjectException
            | Self::InvalidModuleDescriptorException
            | Self::MalformedParametersException
            | Self::IllegalMonitorStateException
            | Self::UnsupportedOperationException
            | Self::NoSuchElementException
            | Self::EmptyStackException
            | Self::MissingResourceException
            | Self::ConcurrentModificationException
            | Self::IndexOutOfBoundsException
            | Self::ArrayStoreException
            | Self::NegativeArraySizeException => Some(Self::RuntimeException),
            Self::ArrayIndexOutOfBoundsException | Self::StringIndexOutOfBoundsException => {
                Some(Self::IndexOutOfBoundsException)
            }
            Self::IllegalThreadStateException => Some(Self::IllegalArgumentException),
            Self::BootstrapMethodError => Some(Self::LinkageError),
            Self::ExceptionInInitializerError | Self::NoClassDefFoundError => {
                Some(Self::LinkageError)
            }
        }
    }

    pub fn method(self, name: &str, descriptor: &str) -> Option<BuiltinMethod> {
        if self == Self::ReflectArray {
            return super::arrays::reflect::Method::find(name, descriptor)
                .map(BuiltinMethod::ReflectArray);
        }
        if self == Self::Date
            && let Some(method) = super::date::Method::find(name, descriptor)
        {
            return Some(BuiltinMethod::Date(method));
        }
        if matches!(self, Self::FilterInputStream | Self::DigestInputStream) {
            return super::resource::filter::Method::find(self, name, descriptor)
                .map(BuiltinMethod::FilterInput);
        }
        if self == Self::StringJoiner {
            return super::joiner::Method::find(name, descriptor).map(BuiltinMethod::StringJoiner);
        }
        if let Self::FormatError(error) = self
            && let Some(field) = super::standard::formatter::error_field(error, name, descriptor)
        {
            return Some(BuiltinMethod::FormatErrorField(field));
        }
        if let Self::Reference(class) = self {
            return super::references::Method::find(class, name, descriptor)
                .map(BuiltinMethod::Reference);
        }
        if let Self::Calendar(class) = self {
            return super::calendar::Method::find(class, name, descriptor)
                .map(|method| BuiltinMethod::Calendar(class, method));
        }
        if let Self::SecurityDomain(class) = self {
            return super::security_domain::Method::operation(class, name, descriptor)
                .map(BuiltinMethod::SecurityDomain);
        }
        if let Self::Text(class) = self {
            return super::text::Method::find(class, name, descriptor).map(BuiltinMethod::Text);
        }
        if self == Self::LoggingLevel {
            return super::logging::Method::find(name, descriptor).map(BuiltinMethod::LoggingLevel);
        }
        if let Self::Formatter(class) = self
            && class != super::formatter::Class::Closed
        {
            return super::formatter::Method::operation(class, name, descriptor)
                .map(BuiltinMethod::Formatter);
        }
        if let Self::CommandLine(class) = self {
            return super::command_line::Method::find(class, name, descriptor)
                .map(BuiltinMethod::CommandLine);
        }
        if let Self::IoException(class) = self {
            return io::Method::find(class, name, descriptor).map(BuiltinMethod::IoException);
        }
        if let Some(method) = Operation::find(self, name, descriptor) {
            return Some(BuiltinMethod::Reflection(method));
        }
        if self == Self::Thread
            && let Some(method) = super::threads::Method::find(name, descriptor)
        {
            return Some(BuiltinMethod::Thread(method));
        }
        if let Some(method) = LoaderMethod::find(self, name, descriptor) {
            return Some(BuiltinMethod::Loader(method));
        }
        if let Self::NioPath(class) = self
            && let Some(method) = path::Method::find(class, name, descriptor)
        {
            return Some(BuiltinMethod::NioPath(method));
        }
        if let Some(method) = ThrowableMethod::find(self, name, descriptor) {
            return Some(BuiltinMethod::Throwable(method));
        }
        match self {
            Self::Collections(class) => {
                return collections::Method::find(class, name, descriptor)
                    .map(BuiltinMethod::Collections);
            }
            Self::Streams(class) => {
                return streams::Method::find(class, name, descriptor).map(BuiltinMethod::Streams);
            }
            Self::Compiler(class) => {
                return compiler::Method::operation(class, name, descriptor)
                    .map(|method| BuiltinMethod::Compiler(class, method));
            }
            Self::Annotation(class) => {
                return annotation::Method::find(class, name, descriptor)
                    .map(|method| BuiltinMethod::Annotation(class, method));
            }
            Self::Generic(class) => {
                return generic::Method::find(class, name, descriptor)
                    .map(|method| BuiltinMethod::Generic(class, method));
            }
            Self::Services(class) => {
                return services::Method::find(class, name, descriptor)
                    .map(BuiltinMethod::Services);
            }
            Self::Http(class) => {
                return http::Method::find(class, name, descriptor).map(BuiltinMethod::Http);
            }
            Self::Concurrent(class) => {
                return concurrent::Method::find(class, name, descriptor)
                    .map(BuiltinMethod::Concurrent);
            }
            Self::Servlet(class) => {
                return servlet::Method::find(class, name, descriptor).map(BuiltinMethod::Servlet);
            }
            Self::Nio(class) => {
                return nio::Method::find(class, name, descriptor)
                    .map(|method| BuiltinMethod::Nio(class, method));
            }
            Self::File => {
                return super::filesystem::Method::find(name, descriptor).map(BuiltinMethod::File);
            }
            Self::Crypto(class) => {
                return super::crypto::Method::find(class, name, descriptor)
                    .map(|method| BuiltinMethod::Crypto(class, method));
            }
            Self::Document(class) => {
                return super::documents::Method::find(class, name, descriptor)
                    .map(|method| BuiltinMethod::Document(class, method));
            }
            Self::Writer(class) => {
                return super::writers::Method::find(class, name, descriptor)
                    .map(BuiltinMethod::Writer);
            }
            Self::Sam(sam) => {
                if sam == super::sam::FUNCTION
                    && name == "identity"
                    && descriptor == super::sam::FUNCTION_FACTORY
                {
                    return Some(BuiltinMethod::FunctionIdentity);
                }
                if sam == super::sam::COMPARATOR
                    && let Some(method) = language::Method::find(self, name, descriptor)
                {
                    return Some(BuiltinMethod::Language(method));
                }
                return sam
                    .declares(name, descriptor)
                    .then_some(BuiltinMethod::Abstract);
            }
            Self::Objects => {
                return (name == "requireNonNull"
                    && descriptor == "(Ljava/lang/Object;)Ljava/lang/Object;")
                    .then_some(BuiltinMethod::RequireNonNull)
                    .or_else(|| {
                        language::Method::find(self, name, descriptor).map(BuiltinMethod::Language)
                    });
            }
            Self::Language(language::Class::CharSequence) => {
                return language::CHAR_SEQUENCE_METHODS
                    .contains(&(name, descriptor))
                    .then_some(BuiltinMethod::Abstract);
            }
            Self::Language(_) => {
                return language::Method::find(self, name, descriptor).map(BuiltinMethod::Language);
            }
            Self::Enum => {
                return match (name, descriptor) {
                    ("<init>", "(Ljava/lang/String;I)V") => Some(BuiltinMethod::EnumConstructor),
                    ("name", "()Ljava/lang/String;") => Some(BuiltinMethod::EnumName),
                    ("toString", "()Ljava/lang/String;") => Some(BuiltinMethod::EnumToString),
                    ("ordinal", "()I") => Some(BuiltinMethod::EnumOrdinal),
                    ("getDeclaringClass", "()Ljava/lang/Class;") => Some(BuiltinMethod::EnumClass),
                    ("compareTo", "(Ljava/lang/Enum;)I") => Some(BuiltinMethod::EnumCompare(false)),
                    ("compareTo", "(Ljava/lang/Object;)I") => {
                        Some(BuiltinMethod::EnumCompare(true))
                    }
                    ("valueOf", "(Ljava/lang/Class;Ljava/lang/String;)Ljava/lang/Enum;") => {
                        Some(BuiltinMethod::EnumValueOf)
                    }
                    _ => None,
                };
            }
            Self::Record => {
                return match (name, descriptor) {
                    ("<init>", "()V") => Some(BuiltinMethod::ProtectedConstructor),
                    ("equals", "(Ljava/lang/Object;)Z")
                    | ("hashCode", "()I")
                    | ("toString", "()Ljava/lang/String;") => Some(BuiltinMethod::Abstract),
                    _ => None,
                };
            }
            Self::Wrapper(_) => {
                return boxing::Method::find(self, name, descriptor)
                    .map(BuiltinMethod::Boxing)
                    .or_else(|| {
                        language::Method::find(self, name, descriptor).map(BuiltinMethod::Language)
                    });
            }
            Self::Number if name != "<init>" => {
                return boxing::Method::find(self, name, descriptor).map(BuiltinMethod::Boxing);
            }
            Self::StackTraceElement => {
                return super::stack_trace::Element::find(name, descriptor)
                    .map(BuiltinMethod::StackTraceElement);
            }
            Self::String => return StringMethod::find(name, descriptor).map(BuiltinMethod::String),
            Self::Url => return UrlMethod::find(name, descriptor).map(BuiltinMethod::Url),
            Self::UrlConnection | Self::ArchiveUrlConnection => {
                return UrlMethod::connection(name, descriptor).map(BuiltinMethod::Url);
            }
            Self::StringBuilder => {
                return builder::Method::find(name, descriptor).map(BuiltinMethod::StringBuilder);
            }
            Self::StringBuffer => {
                return builder::Method::buffer_find(name, descriptor)
                    .map(BuiltinMethod::StringBuffer);
            }
            Self::AbstractStringBuilder => return None,
            Self::PrintStream => {
                return super::print_stream::Method::find(name, descriptor)
                    .map(BuiltinMethod::Print);
            }
            Self::StandardIo => {
                return super::standard_io::Method::find(name, descriptor)
                    .map(BuiltinMethod::StandardIo);
            }
            Self::DecodedInput => {
                return (name == "read" && descriptor == "()I")
                    .then_some(BuiltinMethod::DecodedInputRead);
            }
            Self::System => {
                if let Some(method) = language::Method::find(self, name, descriptor) {
                    return Some(BuiltinMethod::Language(method));
                }
                return match (name, descriptor) {
                    ("setIn", "(Ljava/io/InputStream;)V") => Some(BuiltinMethod::SetStandardInput),
                    ("setOut", "(Ljava/io/PrintStream;)V") => {
                        Some(BuiltinMethod::SetStandardOutput(false))
                    }
                    ("setErr", "(Ljava/io/PrintStream;)V") => {
                        Some(BuiltinMethod::SetStandardOutput(true))
                    }
                    ("exit", "(I)V") => Some(BuiltinMethod::Exit),
                    ("currentTimeMillis", "()J") => Some(BuiltinMethod::Clock(false)),
                    ("nanoTime", "()J") => Some(BuiltinMethod::Clock(true)),
                    ("identityHashCode", "(Ljava/lang/Object;)I") => {
                        Some(BuiltinMethod::IdentityHash)
                    }
                    _ => None,
                };
            }
            Self::Cloneable | Self::Serializable | Self::FilterOutputStream => return None,
            Self::Class => {
                return (name == "getEnumConstants" && descriptor == "()[Ljava/lang/Object;")
                    .then_some(BuiltinMethod::EnumConstants);
            }
            Self::ClassLoader
            | Self::ArchiveClassLoader
            | Self::Thread
            | Self::AccessibleObject
            | Self::Executable
            | Self::Method
            | Self::ReflectConstructor
            | Self::ReflectParameter
            | Self::Field
            | Self::RecordComponent => {
                return None;
            }
            Self::InputStream if name == "<init>" && descriptor == "()V" => {
                return Some(BuiltinMethod::Constructor);
            }
            Self::InputStream | Self::ArchiveInputStream => {
                return StreamMethod::find(name, descriptor)
                    .map(|method| BuiltinMethod::Stream(self, method));
            }
            Self::ByteArrayInputStream => {
                return StreamMethod::byte_array(name, descriptor)
                    .map(|method| BuiltinMethod::Stream(self, method));
            }
            Self::WasiInputStream => {
                return super::resource::buffered::native_method(name, descriptor)
                    .map(|method| BuiltinMethod::Stream(self, method));
            }
            Self::BufferedInputStream => {
                return super::resource::buffered::Method::find(name, descriptor)
                    .map(BuiltinMethod::BufferedInput);
            }
            Self::OutputStream => {
                if name == "<init>" && descriptor == "()V" {
                    return Some(BuiltinMethod::ProtectedConstructor);
                }
                return servlet::output::Method::standard(name, descriptor)
                    .map(BuiltinMethod::OutputStream);
            }
            Self::Closeable | Self::AutoCloseable => {
                return (name == "close" && descriptor == "()V")
                    .then_some(BuiltinMethod::Stream(self, StreamMethod::Close));
            }
            Self::Flushable => {
                return (name == "flush" && descriptor == "()V").then_some(BuiltinMethod::Abstract);
            }
            _ => {}
        }
        if self == Self::Object
            && let Some(method) = super::threads::scheduler::ObjectMonitor::find(name, descriptor)
        {
            return Some(BuiltinMethod::ObjectMonitor(method));
        }
        match (name, descriptor) {
            ("<init>", "()V") => Some(BuiltinMethod::Constructor),
            ("equals", "(Ljava/lang/Object;)Z") if self == Self::Object => {
                Some(BuiltinMethod::Equals)
            }
            ("hashCode", "()I") if self == Self::Object => Some(BuiltinMethod::ObjectHash),
            ("clone", "()Ljava/lang/Object;") if self == Self::Object => {
                Some(BuiltinMethod::ObjectClone)
            }
            ("toString", "()Ljava/lang/String;") if self == Self::Object => {
                Some(BuiltinMethod::ObjectToString)
            }
            ("getClass", "()Ljava/lang/Class;") if self == Self::Object => {
                Some(BuiltinMethod::ObjectClass)
            }
            _ => None,
        }
    }

    pub fn is_marker(self) -> bool {
        matches!(self, Self::Cloneable | Self::Serializable)
    }

    pub fn is_interface(self) -> bool {
        self.is_marker()
            || matches!(
                self,
                Self::Formatter(super::formatter::Class::Formattable)
                    | Self::Closeable
                    | Self::Flushable
                    | Self::AutoCloseable
                    | Self::Sam(_)
                    | Self::Language(language::Class::CharSequence | language::Class::ModuleReader)
                    | Self::Nio(nio::Class::Readable)
            )
            || matches!(self, Self::Collections(class) if class.is_interface())
            || matches!(self, Self::Annotation(class) if class.is_interface())
            || matches!(self, Self::Generic(class) if class.is_interface())
            || matches!(self, Self::Compiler(class) if class.access() & crate::java::classfile::INTERFACE != 0)
            || matches!(self, Self::Services(services::Class::ProviderInterface))
            || matches!(self, Self::Streams(class) if class.is_interface())
            || matches!(self, Self::Http(class) if class.access() & crate::java::classfile::INTERFACE != 0)
            || matches!(self, Self::Concurrent(class) if class.access() & crate::java::classfile::INTERFACE != 0)
            || matches!(self, Self::Servlet(class) if class.access() & crate::java::classfile::INTERFACE != 0)
            || matches!(self, Self::Crypto(class) if class.access() & crate::java::classfile::INTERFACE != 0)
            || matches!(self, Self::Document(class) if class.access() & crate::java::classfile::INTERFACE != 0)
            || matches!(self, Self::Writer(super::writers::Class::Appendable))
            || matches!(
                self,
                Self::Text(super::text::Class::CharacterIterator | super::text::Class::MatchResult)
            )
            || matches!(
                self,
                Self::NioPath(
                    path::Class::Path
                        | path::Class::DirectoryStream
                        | path::Class::DirectoryFilter
                        | path::Class::Watchable
                        | path::Class::PathMatcher
                        | path::Class::OpenOption
                        | path::Class::CopyOption
                )
            )
    }
}

/// A resolution error known from the closed archive classpath.
pub(super) struct LinkageFailure {
    pub class: Builtin,
    pub message: Option<String>,
    detail: String,
}

impl LinkageFailure {
    pub fn new(class: Builtin, detail: fmt::Arguments<'_>) -> Self {
        Self {
            class,
            message: None,
            detail: detail.to_string(),
        }
    }

    pub fn with_message(class: Builtin, detail: fmt::Arguments<'_>) -> Self {
        let mut failure = Self::new(class, detail);
        failure.message = Some(failure.detail.clone());
        failure
    }

    pub fn missing_class(name: &str) -> Self {
        Self {
            class: Builtin::NoClassDefFoundError,
            message: Some(name.to_owned()),
            detail: format!("class {name} is absent from this archive's classpath"),
        }
    }
}

impl fmt::Display for LinkageFailure {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(output, "{}: {}", self.class.name(), self.detail)
    }
}

impl fmt::Debug for LinkageFailure {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, output)
    }
}

impl std::error::Error for LinkageFailure {}

pub(super) enum BuiltinMethod {
    SetStandardInput,
    SetStandardOutput(bool),
    StandardIo(super::standard_io::Method),
    DecodedInputRead,
    BufferedInput(super::resource::buffered::Method),
    FunctionIdentity,
    Annotation(annotation::Class, annotation::Method),
    Generic(generic::Class, generic::Method),
    Compiler(compiler::Class, compiler::Method),
    CommandLine(super::command_line::Method),
    IoException(io::Method),
    LoggingLevel(super::logging::Method),
    Reference(super::references::Method),
    Text(super::text::Method),
    SecurityDomain(super::security_domain::Method),
    Calendar(super::calendar::Class, super::calendar::Method),
    Streams(streams::Method),
    File(super::filesystem::Method),
    NioPath(path::Method),
    Abstract,
    RequireNonNull,
    Constructor,
    ProtectedConstructor,
    Throwable(ThrowableMethod),
    StackTraceElement(super::stack_trace::Element),
    Equals,
    ObjectHash,
    ObjectClone,
    ObjectMonitor(super::threads::scheduler::ObjectMonitor),
    IdentityHash,
    ObjectClass,
    ObjectToString,
    ReflectArray(super::arrays::reflect::Method),
    Boxing(boxing::Method),
    Language(language::Method),
    EnumConstructor,
    EnumName,
    EnumToString,
    EnumOrdinal,
    EnumClass,
    EnumConstants,
    EnumCompare(bool),
    EnumValueOf,
    Reflection(Operation),
    String(StringMethod),
    FormatErrorField(u32),
    StringBuilder(builder::Method),
    StringBuffer(builder::Method),
    StringJoiner(super::joiner::Method),
    Date(super::date::Method),
    Collections(collections::Method),
    Services(services::Method),
    Http(http::Method),
    Concurrent(concurrent::Method),
    Servlet(servlet::Method),
    Nio(nio::Class, nio::Method),
    Document(super::documents::Class, super::documents::Method),
    Writer(super::writers::Method),
    Crypto(super::crypto::Class, super::crypto::Method),
    Print(super::print_stream::Method),
    Formatter(super::formatter::Method),
    Clock(bool),
    Exit,
    Loader(LoaderMethod),
    Thread(super::threads::Method),
    Url(UrlMethod),
    Stream(Builtin, StreamMethod),
    FilterInput(super::resource::filter::Method),
    OutputStream(servlet::output::Method),
}

impl BuiltinMethod {
    pub fn since(&self) -> u16 {
        match self {
            Self::Collections(method) => method.since(),
            Self::Annotation(_, method) => method.since(),
            Self::Generic(_, method) => method.since(),
            Self::Compiler(_, method) => method.since(),
            Self::Streams(method) => method.since(),
            Self::Services(method) => method.since(),
            Self::Concurrent(method) => method.since(),
            Self::StackTraceElement(method) => method.since(),
            Self::Loader(method) => method.since(),
            Self::Thread(method) => method.since(),
            Self::Nio(_, method) => method.since(),
            Self::NioPath(method) => method.since(),
            Self::Http(method) => method.since(),
            Self::Crypto(_, method) => method.since(),
            Self::Document(_, method) => method.since(),
            Self::Writer(method) => method.since(),
            Self::Print(method) => method.since(),
            Self::Formatter(method) => method.since(),
            Self::Stream(_, method) => method.since(),
            Self::Language(method) => method.since(),
            Self::Reference(method) => method.since(),
            Self::Text(method) => method.since(),
            Self::String(method) => method.since(),
            Self::Reflection(Operation::RecordComponents | Operation::RecordComponent(_)) => 16,
            Self::Reflection(Operation::PermittedSubclasses) => 17,
            Self::Reflection(Operation::Parameter(method)) => method.since(),
            _ => 8,
        }
    }

    pub fn access(&self, release: u16) -> u16 {
        use crate::java::classfile::{ABSTRACT, FINAL, PROTECTED, PUBLIC, STATIC};
        if let Self::Formatter(method) = self {
            return method.access();
        }
        if let Self::Print(method) = self {
            return method.access();
        }
        if let Self::StandardIo(method) = self {
            return method.access();
        }
        if let Self::CommandLine(method) = self {
            return method.access();
        }
        if let Self::LoggingLevel(method) = self {
            return method.access();
        }
        if let Self::Reference(method) = self {
            return method.access();
        }
        if let Self::Calendar(class, method) = self {
            return method.access(*class);
        }
        if let Self::SecurityDomain(method) = self {
            return method.access();
        }
        if let Self::Text(method) = self {
            return method.access();
        }
        if matches!(
            self,
            Self::StringBuilder(builder::Method::AppendBridge(_))
                | Self::StringBuffer(builder::Method::AppendBridge(_))
        ) {
            return PUBLIC | crate::java::classfile::BRIDGE | crate::java::classfile::SYNTHETIC;
        }
        if let Self::StringBuffer(method) = self {
            return PUBLIC
                | if method.buffer_synchronized() {
                    crate::java::classfile::SYNCHRONIZED
                } else {
                    0
                };
        }
        if matches!(
            self,
            Self::Abstract | Self::OutputStream(servlet::output::Method::Abstract)
        ) {
            return PUBLIC | ABSTRACT;
        }
        if matches!(self, Self::FunctionIdentity) {
            return PUBLIC | STATIC;
        }
        if matches!(
            self,
            Self::EnumConstructor | Self::ProtectedConstructor | Self::ObjectClone
        ) {
            return PROTECTED;
        }
        if matches!(
            self,
            Self::EnumName | Self::EnumOrdinal | Self::EnumClass | Self::EnumCompare(false)
        ) {
            return PUBLIC | FINAL;
        }
        if matches!(self, Self::EnumCompare(true)) {
            return PUBLIC | crate::java::classfile::BRIDGE | crate::java::classfile::SYNTHETIC;
        }
        if matches!(
            self,
            Self::ObjectClass
                | Self::Reflection(Operation::Call(Call::CanAccess) | Operation::TrySetAccessible)
        ) {
            return PUBLIC | FINAL;
        }
        if let Self::Throwable(method) = self {
            return method.access();
        }
        if matches!(self, Self::ObjectMonitor(_)) {
            return PUBLIC | FINAL;
        }
        if let Self::Thread(method) = self {
            return method.access();
        }
        if let Self::Loader(method) = self {
            return method.access();
        }
        if let Self::Stream(builtin, method) = self {
            return method.access(*builtin);
        }
        if let Self::FilterInput(method) = self {
            return method.access();
        }
        if let Self::Boxing(method) = self {
            return method.access();
        }
        if matches!(self, Self::ReflectArray(_)) {
            return super::arrays::reflect::Method::ACCESS;
        }
        if let Self::Date(method) = self {
            return method.access();
        }
        if let Self::Language(method) = self {
            return method.access();
        }
        if let Self::Collections(method) = self {
            return method.access(release);
        }
        if let Self::Compiler(class, method) = self {
            return method.access(*class);
        }
        if let Self::Annotation(_, method) = self {
            return method.access();
        }
        if matches!(
            self,
            Self::Reflection(
                Operation::Lookup {
                    kind: super::reflection::Kind::Method | super::reflection::Kind::Constructor,
                    ..
                } | Operation::Call(Call::Invoke | Call::Construct)
            )
        ) {
            return PUBLIC | crate::java::classfile::VARARGS;
        }
        if let Self::Generic(_, method) = self {
            return method.access();
        }
        if let Self::Streams(method) = self {
            return method.access();
        }
        if let Self::Services(method) = self {
            return method.access();
        }
        if let Self::Http(method) = self {
            return method.flags;
        }
        if let Self::Concurrent(method) = self {
            return method.flags;
        }
        if let Self::Servlet(method) = self {
            return method.flags;
        }
        if let Self::Nio(_, method) = self {
            return method.access();
        }
        if let Self::BufferedInput(method) = self {
            return method.access();
        }
        if let Self::File(method) = self {
            return method.access();
        }
        if let Self::NioPath(method) = self {
            return method.access();
        }
        if let Self::Crypto(_, method) = self {
            return method.flags;
        }
        if let Self::Document(_, method) = self {
            return method.flags;
        }
        if let Self::Writer(method) = self {
            return method.access();
        }
        if let Self::String(method) = self {
            return PUBLIC
                | if method.is_static() { STATIC } else { 0 }
                | if method.is_varargs() {
                    crate::java::classfile::VARARGS
                } else {
                    0
                }
                | if method.is_bridge() {
                    crate::java::classfile::BRIDGE | crate::java::classfile::SYNTHETIC
                } else {
                    0
                };
        }
        PUBLIC
            | if matches!(
                self,
                Self::Exit
                    | Self::SetStandardInput
                    | Self::SetStandardOutput(_)
                    | Self::Clock(_)
                    | Self::RequireNonNull
                    | Self::EnumValueOf
                    | Self::IdentityHash
            ) {
                STATIC
            } else {
                0
            }
    }
}

pub(super) const TAG: u32 = 0;
pub(super) const PAYLOAD: ValType = ValType::Ref(RefType::EQREF);
pub(super) const CAUSE_FIELD: u32 = 0;
pub(super) const SUPPRESSED_FIELD: u32 = 1;
pub(super) const DETAIL_FIELD: u32 = 2;
pub(super) const FLAGS_FIELD: u32 = 3;
pub(super) const TRACE_FIELD: u32 = 4;
const CAUSE_LOCKED: i32 = 1;
const SUPPRESSION_DISABLED: i32 = 2;
pub(super) const TRACE_DISABLED: i32 = 4;
pub(super) const TRACE_CAPTURED: i32 = 8;
pub(super) const THROWABLE_FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD];

pub(super) fn suppressed(
    throwable: u32,
    array: u32,
    add: bool,
    mut code: Vec<W<'static>>,
) -> super::Body {
    let original = if add { 2 } else { 1 };
    let (length, result) = (original + 1, original + 2);
    let heap = HeapType::Concrete(throwable);
    let storage = HeapType::Concrete(array);
    if add {
        code.extend([
            W::LocalGet(0),
            W::RefCastNonNull(heap),
            W::StructGet {
                struct_type_index: throwable,
                field_index: FLAGS_FIELD,
            },
            W::I32Const(SUPPRESSION_DISABLED),
            W::I32And,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(heap),
        W::StructGet {
            struct_type_index: throwable,
            field_index: SUPPRESSED_FIELD,
        },
        W::LocalTee(original),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(original),
        W::RefCastNonNull(storage),
        W::ArrayLen,
        W::End,
        W::LocalTee(length),
    ]);
    if add {
        code.extend([W::I32Const(1), W::I32Add]);
    }
    code.extend([
        W::ArrayNewDefault(array),
        W::LocalSet(result),
        W::LocalGet(length),
        W::If(BlockType::Empty),
        W::LocalGet(result),
        W::RefCastNonNull(storage),
        W::I32Const(0),
        W::LocalGet(original),
        W::RefCastNonNull(storage),
        W::I32Const(0),
        W::LocalGet(length),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::End,
    ]);
    if add {
        code.extend([
            W::LocalGet(result),
            W::RefCastNonNull(storage),
            W::LocalGet(length),
            W::LocalGet(1),
            W::ArraySet(array),
            W::LocalGet(0),
            W::RefCastNonNull(heap),
            W::LocalGet(result),
            W::StructSet {
                struct_type_index: throwable,
                field_index: SUPPRESSED_FIELD,
            },
        ]);
    } else {
        code.push(W::LocalGet(result));
    }
    code.push(W::End);
    super::Body::new([PAYLOAD, ValType::I32, PAYLOAD], code)
}

pub(super) fn open_catch(code: &mut Vec<W<'static>>) {
    code.extend([
        W::Block(BlockType::Result(PAYLOAD)),
        W::TryTable(
            BlockType::Empty,
            Cow::Borrowed(&[Catch::One { tag: TAG, label: 0 }]),
        ),
    ]);
}

pub(super) fn close_catch(code: &mut Vec<W<'static>>) {
    // Normal control must leave the table through a branch or return.
    code.extend([W::End, W::Unreachable, W::End]);
}

pub(super) fn throw_new(class: u32) -> [W<'static>; 2] {
    [W::StructNewDefault(class), W::Throw(TAG)]
}

pub(super) fn new_throwable(
    class: u32,
    cause: W<'static>,
    detail: W<'static>,
    locks_cause: bool,
) -> [W<'static>; 6] {
    [
        cause,
        W::RefNull(super::link::NULL_REF),
        detail,
        W::I32Const(if locks_cause { CAUSE_LOCKED } else { 0 }),
        W::RefNull(super::link::NULL_REF),
        W::StructNew(class),
    ]
}

pub(super) fn throw_new_with_message(class: u32, message: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend(new_throwable(
        class,
        W::RefNull(super::link::NULL_REF),
        message,
        true,
    ));
    code.push(W::Throw(TAG));
}

pub(super) fn check_nonnull(code: &mut Vec<W<'static>>, local: u32, exception: u32) {
    code.extend([W::LocalTee(local), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(throw_new(exception));
    code.extend([W::End, W::LocalGet(local)]);
}

pub(super) fn set_cause(throwable: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: throwable,
        field_index: CAUSE_FIELD,
    }
}

fn set_detail(throwable: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: throwable,
        field_index: DETAIL_FIELD,
    }
}

pub(super) fn get_cause(throwable: u32) -> [W<'static>; 2] {
    [
        W::RefCastNonNull(HeapType::Concrete(throwable)),
        W::StructGet {
            struct_type_index: throwable,
            field_index: CAUSE_FIELD,
        },
    ]
}
