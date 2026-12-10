//! Java ZIP entry metadata and sequential archive streams.

mod archive_output;
mod checksum;
mod codec;
mod entry;
mod file;
pub(super) mod gzip_input;
pub(super) mod inflating;
mod input;
mod jar;
mod jar_input;
mod jar_version;
pub(super) mod manifest;
pub(super) mod output;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{Instruction as W, ValType};

use crate::java::classfile::{PROTECTED, PUBLIC};

use super::{Body, exceptions::Builtin, link::Linker};

pub(super) use file::STREAM_OWNER;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Class {
    Inflating,
    Input,
    GzipInput,
    Entry,
    File,
    FileEntries,
    FileInput,
    JarFile,
    JarEntry,
    JarInput,
    JarEntries,
    Error,
    Inflater,
    Deflater,
    Deflating,
    ArchiveOutput,
    GzipOutput,
    Checksum,
    Crc,
    DataFormat,
    Manifest,
    Attributes,
    AttributeName,
}

impl Class {
    pub const ALL: [Self; 23] = [
        Self::Inflating,
        Self::Input,
        Self::GzipInput,
        Self::Entry,
        Self::File,
        Self::FileEntries,
        Self::FileInput,
        Self::JarFile,
        Self::JarEntry,
        Self::JarInput,
        Self::JarEntries,
        Self::Error,
        Self::Inflater,
        Self::Deflater,
        Self::Deflating,
        Self::ArchiveOutput,
        Self::GzipOutput,
        Self::Checksum,
        Self::Crc,
        Self::DataFormat,
        Self::Manifest,
        Self::Attributes,
        Self::AttributeName,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Inflating => "java/util/zip/InflaterInputStream",
            Self::Input => "java/util/zip/ZipInputStream",
            Self::GzipInput => "java/util/zip/GZIPInputStream",
            Self::Entry => "java/util/zip/ZipEntry",
            Self::File => "java/util/zip/ZipFile",
            Self::FileEntries => "java/util/zip/ZipFile$ZipEntryIterator",
            Self::FileInput => "javawc/internal/ZipFileEntryInputStream",
            Self::JarFile => "java/util/jar/JarFile",
            Self::JarEntry => "java/util/jar/JarEntry",
            Self::JarInput => "java/util/jar/JarInputStream",
            Self::JarEntries => "javawc/internal/JarFileEntryIterator",
            Self::Error => "java/util/zip/ZipException",
            Self::Inflater => "java/util/zip/Inflater",
            Self::Deflater => "java/util/zip/Deflater",
            Self::Deflating => "java/util/zip/DeflaterOutputStream",
            Self::ArchiveOutput => "java/util/zip/ZipOutputStream",
            Self::GzipOutput => "java/util/zip/GZIPOutputStream",
            Self::Checksum => "java/util/zip/Checksum",
            Self::Crc => "java/util/zip/CRC32",
            Self::DataFormat => "java/util/zip/DataFormatException",
            Self::Manifest => "java/util/jar/Manifest",
            Self::Attributes => "java/util/jar/Attributes",
            Self::AttributeName => "java/util/jar/Attributes$Name",
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            Self::Inflating => Builtin::FilterInputStream,
            Self::Deflating => Builtin::FilterOutputStream,
            Self::ArchiveOutput | Self::GzipOutput => Builtin::ZipReader(Self::Deflating),
            Self::Input | Self::GzipInput => Builtin::ZipReader(Self::Inflating),
            Self::JarInput => Builtin::ZipReader(Self::Input),
            Self::Entry
            | Self::File
            | Self::FileEntries
            | Self::JarEntries
            | Self::Inflater
            | Self::Checksum
            | Self::Crc
            | Self::Deflater => Builtin::Object,
            Self::JarFile => Builtin::ZipReader(Self::File),
            Self::JarEntry => Builtin::ZipReader(Self::Entry),
            Self::Manifest | Self::Attributes | Self::AttributeName => Builtin::Object,
            Self::FileInput => Builtin::InputStream,
            Self::Error => Builtin::IOException,
            Self::DataFormat => Builtin::Exception,
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Self::Inflating => inflating::FIELDS,
            Self::Input => input::FIELDS,
            Self::GzipInput => gzip_input::FIELDS,
            Self::Entry => entry::FIELDS,
            Self::File => file::FILE_FIELDS,
            Self::FileEntries | Self::JarEntries => file::ENUM_FIELDS,
            Self::FileInput => file::STREAM_FIELDS,
            Self::JarFile => jar::FILE_FIELDS,
            Self::JarEntry => jar::ENTRY_FIELDS,
            Self::JarInput => jar_input::FIELDS,
            Self::Inflater | Self::Deflater => codec::FIELDS,
            Self::Deflating => output::FIELDS,
            Self::ArchiveOutput => archive_output::FIELDS,
            Self::GzipOutput => output::GZIP_FIELDS,
            Self::Crc => checksum::FIELDS,
            Self::Checksum => &[],
            Self::Error | Self::DataFormat => &[],
            Self::Manifest => manifest::FIELDS,
            Self::Attributes => manifest::attributes::FIELDS,
            Self::AttributeName => manifest::attributes::NAME_FIELDS,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Input(input::Method),
    Inflating(inflating::Method),
    GzipInput(gzip_input::Method),
    Entry(entry::Method),
    File(file::Method),
    Jar(jar::Method),
    JarInput(jar_input::Method),
    JarVersion(jar_version::Method),
    Codec(codec::Method, bool),
    Output(output::Method),
    ArchiveOutput(archive_output::Method),
    Checksum(checksum::Method),
    Manifest(manifest::Method),
    Attributes(manifest::attributes::Method),
}

impl Method {
    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        match class {
            Class::Input => input::Method::operation(class, name, descriptor).map(Self::Input),
            Class::Inflating => {
                inflating::Method::operation(class, name, descriptor).map(Self::Inflating)
            }
            Class::GzipInput => {
                gzip_input::Method::operation(class, name, descriptor).map(Self::GzipInput)
            }
            Class::Entry => entry::Method::operation(class, name, descriptor).map(Self::Entry),
            Class::File | Class::FileEntries | Class::FileInput => {
                file::Method::operation(class, name, descriptor).map(Self::File)
            }
            Class::JarFile | Class::JarEntries => file::Method::operation(class, name, descriptor)
                .map(Self::File)
                .or_else(|| jar::Method::operation(class, name, descriptor).map(Self::Jar))
                .or_else(|| {
                    jar_version::Method::operation(class, name, descriptor).map(Self::JarVersion)
                }),
            Class::JarEntry => jar::Method::operation(class, name, descriptor)
                .map(Self::Jar)
                .or_else(|| {
                    jar_version::Method::operation(class, name, descriptor).map(Self::JarVersion)
                })
                .or_else(|| entry::Method::operation(class, name, descriptor).map(Self::Entry)),
            Class::JarInput => {
                jar_input::Method::operation(class, name, descriptor).map(Self::JarInput)
            }
            Class::Inflater | Class::Deflater => codec::Method::operation(class, name, descriptor)
                .map(|method| Self::Codec(method, class == Class::Inflater)),
            Class::Deflating | Class::GzipOutput => {
                output::Method::operation(class, name, descriptor).map(Self::Output)
            }
            Class::ArchiveOutput => {
                archive_output::Method::operation(class, name, descriptor).map(Self::ArchiveOutput)
            }
            Class::Checksum | Class::Crc => {
                checksum::Method::operation(class, name, descriptor).map(Self::Checksum)
            }
            Class::Error | Class::DataFormat => None,
            Class::Manifest => {
                manifest::Method::operation(class, name, descriptor).map(Self::Manifest)
            }
            Class::Attributes | Class::AttributeName => {
                manifest::attributes::Method::operation(class, name, descriptor)
                    .map(Self::Attributes)
            }
        }
    }

    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        input::Method::operation_signatures(class)
            .chain(inflating::Method::operation_signatures(class))
            .chain(gzip_input::Method::operation_signatures(class))
            .chain(entry::Method::operation_signatures(class))
            .chain(file::Method::operation_signatures(class))
            .chain(jar::Method::operation_signatures(class))
            .chain(jar_input::Method::operation_signatures(class))
            .chain(jar_version::Method::operation_signatures(class))
            .chain(codec::Method::operation_signatures(class))
            .chain(output::Method::operation_signatures(class))
            .chain(archive_output::Method::operation_signatures(class))
            .chain(checksum::Method::operation_signatures(class))
            .chain(manifest::Method::operation_signatures(class))
            .chain(manifest::attribute_signatures(class))
    }

    pub fn since(self) -> u16 {
        match self {
            Self::Codec(method, _) => method.since(),
            Self::Checksum(method) => method.since(),
            Self::JarVersion(method) => method.since(),
            _ => 8,
        }
    }

    pub fn flags(self) -> u16 {
        match self {
            Self::Input(input::Method::Create) => PROTECTED,
            Self::Inflating(method) => method.flags(),
            Self::GzipInput(method) => method.flags(),
            Self::File(method) => method.flags(),
            Self::JarInput(method) => method.flags(),
            Self::JarVersion(method) => method.flags(),
            Self::Output(method) => method.flags(),
            Self::ArchiveOutput(method) => method.flags(),
            Self::Checksum(method) => method.flags(),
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
            Self::Input(method) => method.emit(class, linker, &mut code)?,
            Self::Inflating(method) => method.emit(class, linker, &mut code)?,
            Self::GzipInput(method) => method.emit(class, linker, &mut code)?,
            Self::Entry(method) => method.emit(class, linker, &mut code)?,
            Self::File(method) => method.emit(class, linker, &mut code)?,
            Self::Jar(method) => method.emit(class, linker, &mut code)?,
            Self::JarInput(method) => method.emit(class, linker, &mut code)?,
            Self::JarVersion(method) => method.emit(class, linker, &mut code)?,
            Self::Codec(method, inflate) => method.emit(class, inflate, linker, &mut code)?,
            Self::Output(method) => method.emit(class, linker, &mut code)?,
            Self::ArchiveOutput(method) => method.emit(class, linker, &mut code)?,
            Self::Checksum(method) => method.emit(class, linker, &mut code)?,
            Self::Manifest(method) => method.emit(class, linker, &mut code)?,
            Self::Attributes(method) => method.emit(class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    let class = match owner {
        "java/util/zip/ZipInputStream" => Class::Input,
        "java/util/zip/InflaterInputStream" => Class::Inflating,
        "java/util/zip/GZIPInputStream" => Class::GzipInput,
        "java/util/zip/Inflater" => Class::Inflater,
        "java/util/zip/DeflaterOutputStream" => Class::Deflating,
        "java/util/zip/ZipOutputStream" => Class::ArchiveOutput,
        "java/util/zip/GZIPOutputStream" => Class::GzipOutput,
        "java/util/zip/ZipFile" => Class::File,
        "java/util/jar/JarFile" => Class::JarFile,
        "java/util/jar/JarEntry" => Class::JarEntry,
        "java/util/jar/JarInputStream" => Class::JarInput,
        "java/util/jar/Manifest" => Class::Manifest,
        _ => return None,
    };
    match Method::find(class, name, descriptor)? {
        Method::Output(output::Method::Init { gzip: false, .. }) => None,
        Method::Output(_) => Some(&["java/io/IOException"]),
        Method::ArchiveOutput(method) if method.throws_io() => Some(&["java/io/IOException"]),
        Method::File(file::Method::Init { .. } | file::Method::Stream | file::Method::Close) => {
            Some(&["java/io/IOException"])
        }
        Method::Jar(jar::Method::Manifest | jar::Method::Attributes) => {
            Some(&["java/io/IOException"])
        }
        Method::JarInput(method) if method.throws_io() => Some(&["java/io/IOException"]),
        Method::JarVersion(method) if method.throws_io() => Some(&["java/io/IOException"]),
        Method::Manifest(
            manifest::Method::InitStream | manifest::Method::Read | manifest::Method::Write,
        ) => Some(&["java/io/IOException"]),
        Method::Input(
            input::Method::Next
            | input::Method::CloseEntry
            | input::Method::Read
            | input::Method::ReadRange
            | input::Method::Available
            | input::Method::Skip
            | input::Method::Close,
        ) => Some(&["java/io/IOException"]),
        Method::Inflating(method) if method.throws_io() => Some(&["java/io/IOException"]),
        Method::GzipInput(_) => Some(&["java/io/IOException"]),
        Method::Codec(
            codec::Method::Output | codec::Method::OutputRange | codec::Method::OutputBuffer,
            true,
        ) => Some(&["java/util/zip/DataFormatException"]),
        _ => None,
    }
}

fn set(
    class: u32,
    object: u32,
    slot: u32,
    value: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(object), super::documents::cast(class)]);
    code.extend(value);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: slot,
    });
}
