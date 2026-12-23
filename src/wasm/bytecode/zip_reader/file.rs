//! Random-access ZIP metadata and entry streams over mounted files.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::{BRIDGE, MethodRef, PUBLIC, SYNTHETIC},
    wasm::{
        archive_runtime::{Import, zip_file as abi},
        bytecode::{
            boxing::Primitive,
            concat,
            documents::{cast, field, nonnull, throw, virtual_call},
            exceptions::{self, PAYLOAD, TAG, io},
            instant::static_call,
            link::{Linker, NULL_REF},
            streams, writers,
        },
    },
};

use super::{Builtin, Class, entry, jar_version, set};

const ENTRY: &str = "()Ljava/util/zip/ZipEntry;";
const FIND_ENTRY: &str = "(Ljava/lang/String;)Ljava/util/zip/ZipEntry;";
const STREAM: &str = "(Ljava/util/zip/ZipEntry;)Ljava/io/InputStream;";
const ENUMERATION: &str = "()Ljava/util/Enumeration;";
const ZIP: Builtin = Builtin::ZipReader(Class::File);
const ZIP_ERROR: Builtin = Builtin::ZipReader(Class::Error);

const NAME: u32 = 0;
pub(in crate::wasm::bytecode) const HANDLE: u32 = 1;
pub(in crate::wasm::bytecode) const COUNT: u32 = 2;
const ZIP_FILE: u32 = 0;
const NEXT: u32 = 1;
const STREAM_HANDLE: u32 = 0;
pub(in crate::wasm::bytecode) const STREAM_CONNECTION: u32 = 1;
const EXTERN: ValType = ValType::Ref(RefType::EXTERNREF);

pub(super) const FILE_FIELDS: &[ValType] = &[PAYLOAD, EXTERN, ValType::I32];
pub(super) const ENUM_FIELDS: &[ValType] = &[PAYLOAD, ValType::I32];
pub(super) const VERSIONED_FIELDS: &[ValType] = &[PAYLOAD, EXTERN, PAYLOAD, ValType::I32];
pub(super) const STREAM_FIELDS: &[ValType] = &[EXTERN, PAYLOAD];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init {
        file: bool,
        mode: bool,
        charset: bool,
    },
    Name,
    Display,
    Comment,
    Size,
    Entries,
    EntryStream,
    VersionedStream,
    HasVersioned,
    NextVersioned,
    GetEntry,
    Stream,
    Close,
    HasMore,
    Next(bool),
    Read(bool),
    InputState(i32),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::File, "<init>", "(Ljava/lang/String;)V") => Self::Init { file: false, mode: false, charset: false },
        (Class::File, "<init>", "(Ljava/lang/String;Ljava/nio/charset/Charset;)V") => Self::Init { file: false, mode: false, charset: true },
        (Class::File, "<init>", "(Ljava/io/File;)V") => Self::Init { file: true, mode: false, charset: false },
        (Class::File, "<init>", "(Ljava/io/File;Ljava/nio/charset/Charset;)V") => Self::Init { file: true, mode: false, charset: true },
        (Class::File, "<init>", "(Ljava/io/File;I)V") => Self::Init { file: true, mode: true, charset: false },
        (Class::File, "<init>", "(Ljava/io/File;ILjava/nio/charset/Charset;)V") => Self::Init { file: true, mode: true, charset: true },
        (Class::File, "toString", "()Ljava/lang/String;") => Self::Display,
        (Class::File, "getName", "()Ljava/lang/String;") => Self::Name,
        (Class::File, "getComment", "()Ljava/lang/String;") => Self::Comment,
        (Class::File, "size", "()I") => Self::Size,
        (Class::File | Class::JarFile, "stream", "()Ljava/util/stream/Stream;") => Self::EntryStream,
        (Class::JarFile, "versionedStream", "()Ljava/util/stream/Stream;") => Self::VersionedStream,
        (Class::VersionedEntries, "hasNext", "()Z") => Self::HasVersioned,
        (Class::VersionedEntries, "next", "()Ljava/lang/Object;") => Self::NextVersioned,
        (Class::File | Class::JarFile, "entries", ENUMERATION) => Self::Entries,
        (Class::File | Class::JarFile, "getEntry", FIND_ENTRY) => Self::GetEntry,
        (Class::File, "getInputStream", STREAM) => Self::Stream,
        (Class::File, "close", "()V") => Self::Close,
        (Class::FileEntries | Class::JarEntries, "hasMoreElements" | "hasNext", "()Z") => Self::HasMore,
        (Class::FileEntries, "nextElement", ENTRY) => Self::Next(false),
        (Class::JarEntries, "nextElement", "()Ljava/util/jar/JarEntry;") => Self::Next(false),
        (Class::FileEntries | Class::JarEntries, "nextElement" | "next", "()Ljava/lang/Object;") => Self::Next(true),
        (Class::FileInput, "read", "()I") => Self::Read(false),
        (Class::FileInput, "read", "([BII)I") => Self::Read(true),
        (Class::FileInput, "available", "()I") => Self::InputState(abi::AVAILABLE),
        (Class::FileInput, "skip", "(J)J") => Self::InputState(abi::SKIP),
        (Class::FileInput, "close", "()V") => Self::InputState(abi::CLOSE),
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Next(true)) {
                BRIDGE | SYNTHETIC
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let jar = matches!(
            linker.classes.builtin(class),
            Some(Builtin::ZipReader(Class::JarFile | Class::JarEntries))
        );
        match self {
            Self::Init {
                file,
                mode,
                charset,
            } => {
                return open(
                    class,
                    file,
                    mode.then_some(2),
                    charset.then_some(2 + u32::from(mode)),
                    2 + u32::from(mode) + u32::from(charset),
                    linker,
                    code,
                );
            }
            Self::Name => field(class, NAME, 0, code),
            Self::Display => {
                // The name remains available after close. Neither getName nor
                // hashCode is virtual here, even on a JarFile subclass.
                field(class, NAME, 0, code);
                code.extend([
                    W::Call(concat::word("@", linker)),
                    W::LocalGet(0),
                    W::Call(static_call(
                        class,
                        Builtin::System,
                        "identityHashCode",
                        "(Ljava/lang/Object;)I",
                        linker,
                    )?),
                    W::Call(static_call(
                        class,
                        Builtin::Wrapper(Primitive::Int),
                        "toHexString",
                        "(I)Ljava/lang/String;",
                        linker,
                    )?),
                    W::Call(linker.concatenate_strings(3)),
                ]);
            }
            Self::Comment => {
                let string = linker.classes.load_builtin(Builtin::String);
                let chars = linker.classes.load("[C")?;
                ensure_open(class, 0, linker, code);
                zip_handle(class, 0, code);
                code.extend([
                    W::I32Const(0),
                    W::ArrayNewDefault(chars),
                    W::Call(linker.import(Import::ZipFileComment)),
                    W::LocalSet(1),
                ]);
                nullable_string(1, string, chars, code);
                return Ok(vec![PAYLOAD]);
            }
            Self::Size => {
                ensure_open(class, 0, linker, code);
                field(class, COUNT, 0, code);
            }
            Self::VersionedStream => return versioned_stream(class, linker, code),
            Self::HasVersioned => return prepare_versioned(class, linker, code),
            Self::NextVersioned => {
                let has = virtual_call(
                    Builtin::ZipReader(Class::VersionedEntries),
                    "hasNext",
                    "()Z",
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(has),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::NoSuchElementException, linker, code);
                code.push(W::End);
                field(class, PENDING, 0, code);
                set(class, 0, PENDING, [W::RefNull(NULL_REF)], code);
                set(class, 0, READY, [W::I32Const(0)], code);
            }
            Self::Entries | Self::EntryStream => {
                ensure_open(class, 0, linker, code);
                let enumeration = linker.builtin_instance(Builtin::ZipReader(if jar {
                    Class::JarEntries
                } else {
                    Class::FileEntries
                }));
                code.extend([W::LocalGet(0), W::I32Const(0), W::StructNew(enumeration)]);
                if matches!(self, Self::EntryStream) {
                    code.push(W::LocalSet(1));
                    streams::iterator_stream(1, linker, code);
                    return Ok(vec![PAYLOAD]);
                }
            }
            Self::GetEntry | Self::Stream => {
                let stream = matches!(self, Self::Stream);
                nonnull_named(1, if stream { "entry" } else { "name" }, linker, code);
                ensure_open(class, 0, linker, code);
                let versioned = jar && !stream && linker.classes.target_release() >= 9;
                // Locals 3 through 9 belong to the regular entry metadata reader.
                const LOGICAL: u32 = 10;
                if versioned {
                    code.push(W::Block(BlockType::Empty));
                    jar_version::version_lookup(class, linker, code)?;
                    code.extend([
                        W::LocalTee(2),
                        W::I32Const(0),
                        W::I32GeS,
                        W::If(BlockType::Empty),
                    ]);
                    // URLJarFileEntry copies the underlying ZipEntry. Its
                    // name is the selected physical path, unlike a direct
                    // JarFile lookup which exposes the logical name.
                    field(class, super::jar::URL_FILE, 0, code);
                    code.extend([
                        W::I32Const(1),
                        W::I32Ne,
                        W::If(BlockType::Empty),
                        W::LocalGet(1),
                        W::LocalSet(LOGICAL),
                        W::End,
                        W::Br(1),
                        W::End,
                    ]);
                }
                if stream {
                    stream_index(class, linker, code)?;
                } else {
                    zip_handle(class, 0, code);
                    code.push(W::LocalGet(1));
                    let mode = if linker.classes.target_release() <= 11 {
                        abi::LOOKUP_ENCODED
                    } else {
                        1
                    };
                    lookup(mode, linker, code)?;
                }
                code.push(W::LocalSet(2));
                if versioned {
                    // NestedJarFile also keeps the lookup name when a base
                    // directory matches without its trailing slash. Leave the
                    // physical name and index intact for getRealName and reads.
                    if linker.classes.separate_application_loader() {
                        field(class, super::jar::URL_FILE, 0, code);
                        code.extend([
                            W::I32Const(1),
                            W::I32GtU,
                            W::If(BlockType::Empty),
                            W::LocalGet(1),
                            W::LocalSet(LOGICAL),
                            W::End,
                        ]);
                    }
                    code.push(W::End);
                }
                if !stream && linker.classes.target_release() <= 11 {
                    code.extend([
                        W::LocalGet(2),
                        W::I32Const(abi::LOOKUP_UNMAPPABLE),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                    ]);
                    throw(Builtin::IllegalArgumentException, linker, code);
                    code.push(W::End);
                }
                code.extend([
                    W::LocalGet(2),
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                ]);
                if stream {
                    zip_handle(class, 0, code);
                    code.extend([
                        W::LocalGet(2),
                        W::I32Const(i32::from(linker.classes.target_release())),
                        W::Call(linker.import(Import::ZipFileStream)),
                        W::LocalTee(3),
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                    ]);
                    throw_message(ZIP_ERROR, "ZipFile invalid LOC header", linker, code);
                    let input = linker.builtin_instance(Builtin::ZipReader(Class::FileInput));
                    code.extend([
                        W::End,
                        W::LocalGet(3),
                        W::RefAsNonNull,
                        W::RefNull(NULL_REF),
                        W::StructNew(input),
                    ]);
                    return Ok(vec![ValType::I32, EXTERN]);
                }
                let mut locals = vec![ValType::I32];
                locals.extend(metadata(
                    class,
                    0,
                    2,
                    3,
                    jar,
                    versioned.then_some(LOGICAL),
                    linker,
                    code,
                )?);
                if versioned {
                    locals.push(PAYLOAD);
                }
                return Ok(locals);
            }
            Self::Close => {
                field(class, HANDLE, 0, code);
                code.extend([W::RefIsNull, W::If(BlockType::Empty), W::Return, W::End]);
                zip_handle(class, 0, code);
                code.push(W::Call(linker.import(Import::ZipFileClose)));
                set(
                    class,
                    0,
                    HANDLE,
                    [W::RefNull(RefType::EXTERNREF.heap_type)],
                    code,
                );
            }
            Self::HasMore | Self::Next(_) => {
                let zip = linker.classes.load_builtin(ZIP);
                field(class, ZIP_FILE, 0, code);
                code.push(W::LocalSet(1));
                let next = matches!(self, Self::Next(_));
                if next || linker.classes.target_release() == 8 {
                    ensure_open(zip, 1, linker, code);
                }
                field(class, NEXT, 0, code);
                if next {
                    code.push(W::LocalTee(2));
                }
                field(zip, COUNT, 1, code);
                code.push(W::I32LtS);
                if next {
                    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                    throw(Builtin::NoSuchElementException, linker, code);
                    code.push(W::End);
                    set(
                        class,
                        0,
                        NEXT,
                        [W::LocalGet(2), W::I32Const(1), W::I32Add],
                        code,
                    );
                    let mut locals = vec![PAYLOAD, ValType::I32];
                    locals.extend(metadata(zip, 1, 2, 3, jar, None, linker, code)?);
                    return Ok(locals);
                }
                return Ok(vec![PAYLOAD]);
            }
            Self::Read(array) => {
                if array {
                    let bytes = linker.classes.load("[B")?;
                    nonnull(1, linker, code);
                    writers::check_range(1, 2, 3, bytes, linker, code);
                    stream_handle(class, code);
                    code.extend([W::LocalGet(1), cast(bytes), W::LocalGet(2), W::LocalGet(3)]);
                } else {
                    stream_handle(class, code);
                    code.extend([
                        W::RefNull(crate::wasm::bytecode::arrays::ARRAY_HEAP),
                        W::I32Const(0),
                        W::I32Const(1),
                    ]);
                }
                let slot = if array { 4 } else { 1 };
                code.extend([
                    W::Call(linker.import(Import::ZipFileRead)),
                    W::LocalTee(slot),
                    W::I32Const(abi::EOF),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                ]);
                input_error(slot, linker, code);
                code.extend([W::End, W::LocalGet(slot)]);
                return Ok(vec![ValType::I32]);
            }
            Self::InputState(operation) => {
                stream_handle(class, code);
                code.extend([
                    W::I32Const(operation),
                    if operation == abi::SKIP {
                        W::LocalGet(1)
                    } else {
                        W::I64Const(0)
                    },
                ]);
                code.push(W::Call(linker.import(Import::ZipFileStreamState)));
                let result = if operation == abi::SKIP { 2 } else { 1 };
                code.extend([
                    W::LocalSet(result + 1),
                    W::LocalSet(result),
                    W::LocalGet(result + 1),
                    W::If(BlockType::Empty),
                ]);
                input_error(result + 1, linker, code);
                code.push(W::End);
                match operation {
                    abi::SKIP => code.push(W::LocalGet(result)),
                    abi::AVAILABLE => code.extend([W::LocalGet(result), W::I32WrapI64]),
                    abi::CLOSE => {
                        const OWNER: u32 = 3;
                        field(class, STREAM_CONNECTION, 0, code);
                        code.extend([
                            W::LocalTee(OWNER),
                            W::RefIsNull,
                            W::If(BlockType::Empty),
                            W::Return,
                            W::End,
                        ]);
                        crate::wasm::bytecode::resource::close_jar_stream(OWNER, linker, code)?;
                        return Ok(vec![ValType::I64, ValType::I32, PAYLOAD]);
                    }
                    _ => {}
                }
                return Ok(vec![ValType::I64, ValType::I32]);
            }
        }
        Ok(Vec::new())
    }
}

pub(super) fn open<R: Read + Seek>(
    class: u32,
    file: bool,
    mode: Option<u32>,
    charset: Option<u32>,
    name: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let handle = name + 1;
    let result = name + 2;
    let exception = name + 3;
    if let Some(mode) = mode {
        code.extend([
            W::LocalGet(mode),
            W::I32Const(!abi::OPEN_DELETE),
            W::I32And,
            W::I32Const(abi::OPEN_READ),
            W::I32Ne,
            W::If(BlockType::Empty),
        ]);
        let unsigned = linker.call(
            0,
            &MethodRef {
                class: "java/lang/Integer".into(),
                name: "toUnsignedString".into(),
                descriptor: "(II)Ljava/lang/String;".into(),
            },
            false,
        )?;
        code.extend([
            W::Call(concat::word("Illegal mode: 0x", linker)),
            W::LocalGet(mode),
            W::I32Const(16),
            W::Call(unsigned),
            W::Call(linker.concatenate_strings(2)),
            W::LocalSet(name),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::LocalGet(name),
            code,
        );
        code.push(W::End);
    }
    nonnull(1, linker, code);
    let get_path = virtual_call(Builtin::File, "getPath", "()Ljava/lang/String;", linker)?;
    if file {
        code.push(W::LocalGet(1));
    } else {
        let file = linker.builtin_instance(Builtin::File);
        let init = linker
            .construct(
                file,
                &MethodRef {
                    class: Builtin::File.name().into(),
                    name: "<init>".into(),
                    descriptor: "(Ljava/lang/String;)V".into(),
                },
                file,
                file,
            )?
            .expect("File constructor");
        code.extend([
            W::StructNewDefault(file),
            W::LocalTee(name),
            W::LocalGet(1),
            W::Call(init),
            W::LocalGet(name),
        ]);
    }
    code.extend([W::Call(get_path), W::LocalSet(name)]);
    let string = linker.classes.load_builtin(Builtin::String);
    let chars = linker.classes.load("[C")?;
    field(string, 0, name, code);
    code.extend([
        cast(chars),
        W::I32Const(i32::from(linker.classes.target_release())),
    ]);
    if let Some(mode) = mode {
        code.extend([W::LocalGet(mode), W::I32Const(abi::OPEN_DELETE), W::I32And]);
    } else {
        code.push(W::I32Const(0));
    }
    let import = if let Some(local) = charset {
        nonnull(local, linker, code);
        let ty = linker.classes.load("java/nio/charset/Charset")?;
        field(ty, 0, local, code);
        code.extend([
            cast(string),
            W::StructGet {
                struct_type_index: string,
                field_index: 0,
            },
            cast(chars),
        ]);
        Import::ZipFileOpenCharset
    } else {
        Import::ZipFileOpen
    };
    code.extend([
        W::Call(linker.import(import)),
        W::LocalSet(result),
        W::LocalSet(handle),
    ]);
    code.extend([
        W::LocalGet(result),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    open_error(name, result, exception, linker, code)?;
    code.push(W::End);
    set(class, 0, NAME, [W::LocalGet(name)], code);
    set(class, 0, HANDLE, [W::LocalGet(handle)], code);
    set(class, 0, COUNT, [W::LocalGet(result)], code);
    Ok(vec![PAYLOAD, EXTERN, ValType::I32, PAYLOAD])
}

fn open_error<R: Read + Seek>(
    path: u32,
    error: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let legacy = linker.classes.target_release() == 8;
    for (status, kind, legacy_reason) in [
        (
            abi::OPEN_MISSING,
            io::Class::NoSuchFile,
            " (No such file or directory)",
        ),
        (
            abi::OPEN_DENIED,
            io::Class::AccessDenied,
            " (Permission denied)",
        ),
    ] {
        when_status(error, status, code);
        if legacy {
            file_error(path, scratch, legacy_reason, linker, code);
        } else {
            let exception = Builtin::IoException(kind);
            let class = linker.exception(exception);
            let init = linker
                .construct(
                    class,
                    &MethodRef {
                        class: exception.name().into(),
                        name: "<init>".into(),
                        descriptor: io::SINGLE_FILE.into(),
                    },
                    class,
                    class,
                )?
                .expect("filesystem exception constructor");
            code.extend([
                W::StructNewDefault(class),
                W::LocalTee(scratch),
                W::LocalGet(path),
                W::Call(init),
                W::LocalGet(scratch),
                W::Throw(TAG),
            ]);
        }
        code.push(W::End);
    }
    when_status(error, abi::OPEN_DIRECTORY, code);
    file_error(path, scratch, " (Is a directory)", linker, code);
    code.push(W::End);
    for (status, exception, message) in [
        (abi::OPEN_EMPTY, ZIP_ERROR, "zip file is empty"),
        (
            abi::OPEN_BAD,
            ZIP_ERROR,
            if legacy {
                "error in opening zip file"
            } else {
                "zip END header not found"
            },
        ),
        (
            abi::OPEN_INVALID_PATH,
            Builtin::FileNotFoundException,
            "Invalid file path",
        ),
    ] {
        when_status(error, status, code);
        throw_message(exception, message, linker, code);
        code.push(W::End);
    }
    throw(Builtin::IOException, linker, code);
    Ok(())
}

fn file_error<R: Read + Seek>(
    path: u32,
    name: u32,
    suffix: &'static str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(path),
        W::Call(concat::word(suffix, linker)),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(name),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::FileNotFoundException),
        W::LocalGet(name),
        code,
    );
}

// The ZIP handle and the entry name are on the stack.
fn lookup<R: Read + Seek>(
    mode: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = linker.classes.load_builtin(Builtin::String);
    let chars = linker.classes.load("[C")?;
    code.extend([
        cast(string),
        W::StructGet {
            struct_type_index: string,
            field_index: 0,
        },
        cast(chars),
        W::I32Const(mode),
        W::Call(linker.import(Import::ZipFileLookup)),
    ]);
    Ok(())
}

// A nested JarEntry retains its physical record even after iteration advances.
// Copies and entries from another archive still require a name lookup.
pub(super) fn stream_index<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let boot = linker.classes.separate_application_loader();
    if boot {
        let jar = linker.classes.load_builtin(JAR);
        let item = linker
            .classes
            .load_builtin(Builtin::ZipReader(Class::JarEntry));
        code.extend([W::Block(BlockType::Result(ValType::I32)), W::LocalGet(1)]);
        linker.type_test(item, code);
        code.push(W::If(BlockType::Empty));
        field(item, super::jar::ENTRY_OWNER, 1, code);
        code.extend([W::LocalGet(0), W::RefEq, W::If(BlockType::Empty)]);
        // Only JarFile metadata stores a file owner. JarInputStream stores
        // manifest attributes instead, which cannot equal the receiver.
        field(jar, super::jar::URL_FILE, 0, code);
        code.extend([
            W::I32Const(7),
            W::I32And,
            W::I32Const(2),
            W::I32Sub,
            W::I32Const(1),
            W::I32LeU,
            W::If(BlockType::Empty),
        ]);
        field(item, super::jar::PHYSICAL_INDEX, 1, code);
        code.extend([W::Br(3), W::End, W::End, W::End]);
    }
    zip_handle(class, 0, code);
    let entry = linker
        .classes
        .load_builtin(Builtin::ZipReader(Class::Entry));
    field(entry, entry::NAME, 1, code);
    lookup(0, linker, code)?;
    if boot {
        code.push(W::End);
    }
    Ok(())
}

pub(super) fn metadata<R: Read + Seek>(
    zip: u32,
    file: u32,
    index: u32,
    scratch: u32,
    jar: bool,
    logical_name: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let string = linker.classes.load_builtin(Builtin::String);
    let chars = linker.classes.load("[C")?;
    let bytes = linker.classes.load("[B")?;
    let entry = linker.builtin_instance(Builtin::ZipReader(if jar {
        Class::JarEntry
    } else {
        Class::Entry
    }));
    let [size, compressed, crc, method, extra, comment, time] =
        std::array::from_fn(|i| scratch + i as u32);
    zip_handle(zip, file, code);
    code.extend([
        W::LocalGet(index),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::I32Const(0),
        W::ArrayNewDefault(bytes),
        W::I32Const(0), // Keep the raw DOS time, including DST gaps.
        W::Call(linker.import(Import::ZipFileEntryTimed)),
        W::LocalSet(time),
        W::LocalSet(comment),
        W::LocalSet(extra),
        W::LocalSet(method),
        W::LocalSet(crc),
        W::LocalSet(compressed),
        W::LocalSet(size),
        W::StructNew(string),
        W::LocalGet(size),
        W::LocalGet(compressed),
        W::LocalGet(crc),
        W::LocalGet(method),
        W::LocalGet(extra),
    ]);
    nullable_string(comment, string, chars, code);
    code.extend([W::LocalGet(time), W::I32Const(0)]);
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
    ]);
    if jar {
        code.push(W::LocalGet(file));
        code.push(logical_name.map_or(W::RefNull(NULL_REF), W::LocalGet));
        code.extend([
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::LocalGet(index),
        ]);
    }
    code.extend([W::StructNew(entry), W::LocalSet(comment)]);
    entry::times::decode(entry, comment, extra, time, linker, code)?;
    code.push(W::LocalGet(comment));
    Ok(vec![
        ValType::I64,
        ValType::I64,
        ValType::I64,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I64,
    ])
}

fn input_error<R: Read + Seek>(status: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    for (value, kind, message) in [
        (abi::STREAM_CLOSED, Builtin::IOException, "Stream closed"),
        (abi::ZIP_CLOSED, ZIP_ERROR, "ZipFile closed"),
        (abi::BAD_ENTRY, ZIP_ERROR, "invalid ZIP entry data"),
        (
            abi::SIGNED_ENTRY,
            Builtin::SecurityException,
            "invalid signed JAR entry digest",
        ),
        (
            abi::OFFSET,
            ZIP_ERROR,
            "ZIP_Read: specified offset out of range",
        ),
        (
            abi::NEGATIVE_SKIP,
            Builtin::IllegalArgumentException,
            "negative skip length",
        ),
    ] {
        when_status(status, value, code);
        throw_message(kind, message, linker, code);
        code.push(W::End);
    }
    throw(Builtin::IOException, linker, code);
}

pub(super) fn zip_handle(class: u32, recv: u32, code: &mut Vec<W<'static>>) {
    field(class, HANDLE, recv, code);
    code.push(W::RefAsNonNull);
}

pub(super) fn jar_info<R: Read + Seek>(
    class: u32,
    recv: u32,
    code: &mut Vec<W<'static>>,
    linker: &mut Linker<R>,
) {
    zip_handle(class, recv, code);
    let info = if linker.classes.target_release() >= 17 {
        Import::JarFileInfoModern
    } else {
        Import::JarFileInfo
    };
    code.push(W::Call(linker.import(info)));
}

fn stream_handle(class: u32, code: &mut Vec<W<'static>>) {
    field(class, STREAM_HANDLE, 0, code);
    code.push(W::RefAsNonNull);
}

fn nullable_string(array: u32, string: u32, chars: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(array),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(array),
        cast(chars),
        W::StructNew(string),
        W::End,
    ]);
}

pub(super) fn ensure_open<R: Read + Seek>(
    class: u32,
    recv: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, HANDLE, recv, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    throw_message(
        Builtin::IllegalStateException,
        "zip file closed",
        linker,
        code,
    );
    code.push(W::End);
}

fn nonnull_named<R: Read + Seek>(
    local: u32,
    message: &'static str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    throw_message(Builtin::NullPointerException, message, linker, code);
    code.push(W::End);
}

fn when_status(status: u32, value: i32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(status),
        W::I32Const(value),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
}

fn throw_message<R: Read + Seek>(
    kind: Builtin,
    message: &'static str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    exceptions::throw_new_with_message(
        linker.exception(kind),
        W::Call(concat::word(message, linker)),
        code,
    );
}

const JAR: Builtin = Builtin::ZipReader(Class::JarFile);
const CURSOR: u32 = 1;
const PENDING: u32 = 2;
const READY: u32 = 3;

fn versioned_stream<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    ensure_open(class, 0, linker, code);
    let iterator = linker.builtin_instance(Builtin::ZipReader(Class::VersionedEntries));
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(JAR, "isMultiRelease", "()Z", linker)?),
    ]);
    // Boot always constructs a logical stream, even for an unversioned
    // deployment. Its physical entries remain available via entries().
    field(class, super::jar::URL_FILE, 0, code);
    code.extend([
        W::I32Const(1),
        W::I32GtU,
        W::I32Or,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(
            JAR,
            "stream",
            "()Ljava/util/stream/Stream;",
            linker,
        )?),
        W::Return,
        W::End,
        W::LocalGet(0),
    ]);
    jar_version::stream_feature(class, linker, code)?;
    code.extend([
        W::Call(linker.import(Import::JarNames)),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::StructNew(iterator),
        W::LocalSet(1),
    ]);
    streams::iterator_stream(1, linker, code);
    Ok(vec![PAYLOAD])
}

// Hold one resolved entry across repeated hasNext calls. Going through
// getJarEntry keeps lookup, signatures and real names consistent with direct reads.
fn prepare_versioned<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let zip = linker.classes.load_builtin(ZIP);
    let chars = linker.classes.load("[C")?;
    let string = linker.classes.load_builtin(Builtin::String);
    let lookup = virtual_call(
        JAR,
        "getJarEntry",
        "(Ljava/lang/String;)Ljava/util/jar/JarEntry;",
        linker,
    )?;
    field(class, READY, 0, code);
    code.extend([W::If(BlockType::Empty), W::I32Const(1), W::Return, W::End]);
    field(class, ZIP_FILE, 0, code);
    code.extend([W::LocalSet(1), W::Loop(BlockType::Empty)]);
    ensure_open(zip, 1, linker, code);
    zip_handle(zip, 1, code);
    field(class, CURSOR, 0, code);
    code.extend([
        W::RefAsNonNull,
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(Import::JarNextName)),
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::LocalGet(2),
        cast(chars),
        W::StructNew(string),
        W::Call(lookup),
        W::LocalSet(2),
    ]);
    // JDK 11 maps unresolved basenames to a null element. Later targets
    // filter them out. A separate flag distinguishes that element from EOF.
    if linker.classes.target_release() > 11 {
        code.extend([W::LocalGet(2), W::RefIsNull, W::BrIf(0)]);
    }
    code.push(W::End);
    set(class, 0, PENDING, [W::LocalGet(2)], code);
    set(class, 0, READY, [W::I32Const(1)], code);
    code.push(W::I32Const(1));
    Ok(vec![PAYLOAD, PAYLOAD])
}
