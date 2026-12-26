mod deflate;

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{java::classfile::MethodRef, wasm::archive_runtime::Import};

use super::super::{
    builder::TextBuilder,
    concat::word,
    documents::{cast, field, nonnull, virtual_call},
    exceptions::{self, PAYLOAD, TAG},
    link::{Linker, NULL_REF},
    resource::filter::IN,
    standard,
};
use super::{Builtin, Class, entry, set};

const SOURCE: Builtin = Builtin::InputStream;
const STREAM: Builtin = Builtin::ZipReader(Class::Input);
const ENTRY_TYPE: Builtin = Builtin::ZipReader(Class::Entry);
const ZIP_ERROR: Builtin = Builtin::ZipReader(Class::Error);
const RANGE: &str = "([BII)I";
const READ_FULLY: &str = "([BII)V";
const ENTRY: &str = "()Ljava/util/zip/ZipEntry;";
const CREATE: &str = "(Ljava/lang/String;)Ljava/util/zip/ZipEntry;";
const INIT: &str = "(Ljava/io/InputStream;)V";
const INIT_CHARSET: &str = "(Ljava/io/InputStream;Ljava/nio/charset/Charset;)V";
const UTF8: &str = "UTF_8";
const HEADER_SIZE: i32 = 30;
const BUFFER_SIZE: i32 = 512;
const ENCRYPTED: i32 = 1;
const DATA_DESCRIPTOR: i32 = 8;
const UTF8_FLAG: i32 = 0x800;
const DEFLATED: i32 = 8;
const ZIP64_MARKER: i64 = u32::MAX as i64;

// FilterInputStream's input field precedes these standard InflaterInputStream fields.
const BUFFER: u32 = IN + 2;
const BUFFER_LEN: u32 = IN + 3;
pub(super) const CURRENT: u32 = IN + 1 + super::inflating::FIELDS.len() as u32;
const REMAINING: u32 = CURRENT + 1;
const CHECKSUM: u32 = CURRENT + 2;
const END_OF_ENTRY: u32 = CURRENT + 3;
const DATA: u32 = CURRENT + 4;
const CHARSET: u32 = CURRENT + 5;
const SCRATCH: u32 = CURRENT + 6;
const FLAGS: u32 = CURRENT + 7;
const ZIP64_DESCRIPTOR: u32 = CURRENT + 8;
const INFLATER: u32 = CURRENT + 9;
const POSITION: u32 = CURRENT + 10;
const INFLATED: u32 = CURRENT + 11;
const COMPRESSED: u32 = CURRENT + 12;
const FINISHED: u32 = CURRENT + 13;
const READ_ACTIVE: u32 = 4;
const READ_BUILDER: u32 = 9;

pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I64,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I64,
    ValType::I32,
    ValType::I64,
    ValType::I64,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Next,
    Create,
    CloseEntry,
    Read,
    ReadRange,
    Available,
    Skip,
    Close,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::Input, "<init>", INIT | INIT_CHARSET) => Self::Init(descriptor == INIT_CHARSET),
        (Class::Input, "getNextEntry", ENTRY) => Self::Next,
        (Class::Input, "createZipEntry", CREATE) => Self::Create,
        (Class::Input, "closeEntry", "()V") => Self::CloseEntry,
        (Class::Input, "read", "()I") => Self::Read,
        (Class::Input, "read", RANGE) => Self::ReadRange,
        (Class::Input, "available", "()I") => Self::Available,
        (Class::Input, "skip", "(J)J") => Self::Skip,
        (Class::Input, "close", "()V") => Self::Close,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let bytes = linker.classes.load("[B")?;
        match self {
            Self::Init(charset) => initialize(class, bytes, charset, linker, code),
            Self::Next => next(class, bytes, linker, code),
            Self::Create => {
                let (entry, init) =
                    constructor(ENTRY_TYPE, "(Ljava/lang/String;)V", class, linker)?;
                code.extend([
                    W::StructNewDefault(entry),
                    W::LocalTee(2),
                    W::LocalGet(1),
                    W::Call(init),
                    W::LocalGet(2),
                ]);
                Ok(vec![PAYLOAD])
            }
            Self::Read => read_one(class, bytes, linker, code),
            Self::ReadRange => read_range(class, bytes, linker, code),
            Self::CloseEntry => consume(class, false, linker, code),
            Self::Skip => consume(class, true, linker, code),
            Self::Available => {
                require_open(class, linker, code);
                field(class, END_OF_ENTRY, 0, code);
                code.push(W::I32Eqz);
                Ok(Vec::new())
            }
            Self::Close => {
                let close = virtual_call(SOURCE, "close", "()V", linker)?;
                deflate::close(class, linker, code);
                field(class, IN, 0, code);
                code.extend([
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend([W::LocalGet(1), W::Call(close)]);
                set(class, 0, IN, [W::RefNull(NULL_REF)], code);
                set(class, 0, DATA, [W::RefNull(NULL_REF)], code);
                set(class, 0, CURRENT, [W::RefNull(NULL_REF)], code);
                code.push(W::End);
                Ok(vec![PAYLOAD])
            }
        }
    }
}

fn initialize<R: Read + Seek>(
    class: u32,
    bytes: u32,
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let pushback = if explicit { 3 } else { 2 };
    let data = pushback + 1;
    nonnull(1, linker, code);
    if explicit {
        nonnull(2, linker, code);
    }
    let (pushback_type, pushback_init) = constructor(
        Builtin::PushbackInputStream,
        "(Ljava/io/InputStream;I)V",
        class,
        linker,
    )?;
    let (data_type, data_init) = constructor(Builtin::DataInputStream, INIT, class, linker)?;
    code.extend([
        W::StructNewDefault(pushback_type),
        W::LocalTee(pushback),
        W::LocalGet(1),
        W::I32Const(BUFFER_SIZE),
        W::Call(pushback_init),
        W::StructNewDefault(data_type),
        W::LocalTee(data),
        W::LocalGet(pushback),
        W::Call(data_init),
    ]);
    for buffer in [BUFFER, SCRATCH] {
        set(
            class,
            0,
            buffer,
            [W::I32Const(BUFFER_SIZE), W::ArrayNewDefault(bytes)],
            code,
        );
    }
    set(class, 0, IN, [W::LocalGet(pushback)], code);
    set(class, 0, DATA, [W::LocalGet(data)], code);
    let charset = if explicit {
        W::LocalGet(2)
    } else {
        let (initialize, default) = utf8(linker);
        code.push(W::Call(initialize));
        W::GlobalGet(default)
    };
    set(class, 0, CHARSET, [charset], code);
    Ok(vec![PAYLOAD; 2])
}

fn next<R: Read + Seek>(
    class: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const HEADER: u32 = 1;
    const LOCAL_FLAGS: u32 = 2;
    const METHOD: u32 = 3;
    const CRC: u32 = 4;
    const SIZE: u32 = 5;
    const COMPRESSED_SIZE: u32 = 6;
    const NAME_LENGTH: u32 = 7;
    const EXTRA_LENGTH: u32 = 8;
    const RAW_NAME: u32 = 9;
    const NAME: u32 = 10;
    const CURRENT_ENTRY: u32 = 11;
    const EXTRA: u32 = 12;
    const FAILURE: u32 = 13;
    const WIDE: u32 = 14;

    require_open(class, linker, code);
    let close_entry = virtual_call(STREAM, "closeEntry", "()V", linker)?;
    field(class, CURRENT, 0, code);
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(close_entry),
        W::End,
    ]);
    field(class, SCRATCH, 0, code);
    code.push(W::LocalSet(HEADER));
    let read_fully = virtual_call(Builtin::DataInputStream, "readFully", READ_FULLY, linker)?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    read_bytes(class, HEADER, W::I32Const(HEADER_SIZE), read_fully, code);
    code.push(W::Br(2));
    exceptions::close_catch(code);
    let eof = linker.exception(Builtin::EOFException);
    code.extend([
        W::LocalTee(FAILURE),
        W::RefTestNonNull(HeapType::Concrete(eof)),
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(FAILURE),
        W::Throw(TAG),
        W::End,
        W::LocalGet(HEADER),
        cast(bytes),
        W::Call(linker.import(Import::ZipLocalHeader)),
    ]);
    code.extend(
        [
            EXTRA_LENGTH,
            NAME_LENGTH,
            COMPRESSED_SIZE,
            SIZE,
            CRC,
            METHOD,
            LOCAL_FLAGS,
        ]
        .map(W::LocalSet),
    );
    code.extend([
        W::LocalGet(LOCAL_FLAGS),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(NAME_LENGTH),
        W::ArrayNewDefault(bytes),
        W::LocalSet(RAW_NAME),
    ]);
    read_bytes(class, RAW_NAME, W::LocalGet(NAME_LENGTH), read_fully, code);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let (charset_init, utf8) = utf8(linker);
    code.extend([
        W::LocalGet(RAW_NAME),
        cast(bytes),
        W::LocalGet(LOCAL_FLAGS),
        W::I32Const(UTF8_FLAG),
        W::I32And,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(charset_init),
        W::GlobalGet(utf8),
        W::Else,
    ]);
    field(class, CHARSET, 0, code);
    code.push(W::End);
    charset_label(string, chars, linker, code)?;
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(Import::ZipDecodeText)),
        W::LocalTee(NAME),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    let invalid = linker.exception(Builtin::IllegalArgumentException);
    if linker.classes.target_release() >= 25 {
        code.extend(exceptions::new_throwable(
            linker.exception(ZIP_ERROR),
            W::StructNewDefault(invalid),
            W::Call(word("invalid LOC header (bad entry name)", linker)),
            true,
        ));
        code.push(W::Throw(TAG));
    } else {
        code.extend(exceptions::throw_new(invalid));
    }
    code.extend([
        W::End,
        W::LocalGet(NAME),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(NAME),
    ]);
    let create = MethodRef {
        class: STREAM.name().into(),
        name: "createZipEntry".into(),
        descriptor: CREATE.into(),
    };
    let create = linker.virtual_call(class, &create, false)?.0;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(NAME),
        W::Call(create),
        W::LocalSet(CURRENT_ENTRY),
    ]);

    code.extend([W::LocalGet(LOCAL_FLAGS), W::I32Const(ENCRYPTED), W::I32And]);
    reject(ZIP_ERROR, "encrypted ZIP entry not supported", linker, code);
    nonnull(CURRENT_ENTRY, linker, code);
    code.extend([
        W::LocalGet(LOCAL_FLAGS),
        W::I32Const(DATA_DESCRIPTOR),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(METHOD),
        W::I32Const(DEFLATED),
        W::I32Ne,
    ]);
    reject(
        ZIP_ERROR,
        "only DEFLATED entries can have EXT descriptor",
        linker,
        code,
    );
    code.push(W::End);
    code.extend([W::LocalGet(EXTRA_LENGTH), W::If(BlockType::Empty)]);
    code.extend([
        W::LocalGet(EXTRA_LENGTH),
        W::ArrayNewDefault(bytes),
        W::LocalSet(EXTRA),
    ]);
    read_bytes(class, EXTRA, W::LocalGet(EXTRA_LENGTH), read_fully, code);
    code.extend([
        W::LocalGet(EXTRA),
        cast(bytes),
        W::LocalGet(SIZE),
        W::LocalGet(COMPRESSED_SIZE),
        W::Call(linker.import(Import::ZipLocalSizes)),
        W::LocalSet(WIDE),
    ]);
    if linker.classes.target_release() >= 25 {
        code.extend([
            W::LocalGet(COMPRESSED_SIZE),
            W::I64Const(ZIP64_MARKER),
            W::I64Eq,
            W::LocalGet(SIZE),
            W::I64Const(ZIP64_MARKER),
            W::I64Eq,
            W::I32Or,
            W::LocalGet(WIDE),
            W::I32And,
            W::LocalSet(WIDE),
        ]);
    } else {
        code.extend([W::I32Const(0), W::LocalSet(WIDE)]);
    }
    code.extend([W::LocalSet(COMPRESSED_SIZE), W::LocalSet(SIZE)]);
    code.push(W::End);
    code.extend([
        W::LocalGet(LOCAL_FLAGS),
        W::I32Const(DATA_DESCRIPTOR),
        W::I32And,
        W::If(BlockType::Empty),
        W::I64Const(-1),
        W::LocalSet(SIZE),
        W::I64Const(-1),
        W::LocalSet(COMPRESSED_SIZE),
        W::I64Const(-1),
        W::LocalSet(CRC),
        W::End,
    ]);
    let entry = linker.classes.load_builtin(ENTRY_TYPE);
    for (slot, local) in [
        (entry::SIZE, SIZE),
        (entry::COMPRESSED, COMPRESSED_SIZE),
        (entry::CRC, CRC),
        (entry::METHOD, METHOD),
        (entry::EXTRA, EXTRA),
    ] {
        set(entry, CURRENT_ENTRY, slot, [W::LocalGet(local)], code);
    }
    // The local header stores an unsigned little-endian DOS time at offset 10.
    code.extend([W::LocalGet(CURRENT_ENTRY), cast(entry), W::I64Const(0)]);
    for i in 0..4 {
        code.extend([
            W::LocalGet(HEADER),
            cast(bytes),
            W::I32Const(10 + i),
            W::ArrayGetU(bytes),
            W::I64ExtendI32U,
            W::I64Const(i64::from(i * 8)),
            W::I64Shl,
            W::I64Or,
        ]);
    }
    code.push(W::StructSet {
        struct_type_index: entry,
        field_index: entry::TIME,
    });
    set(class, 0, REMAINING, [W::LocalGet(SIZE)], code);
    set(class, 0, FLAGS, [W::LocalGet(LOCAL_FLAGS)], code);
    set(class, 0, ZIP64_DESCRIPTOR, [W::LocalGet(WIDE)], code);
    for slot in [CHECKSUM, END_OF_ENTRY, POSITION, BUFFER_LEN, FINISHED] {
        set(class, 0, slot, [W::I32Const(0)], code);
    }
    for slot in [INFLATED, COMPRESSED] {
        set(class, 0, slot, [W::I64Const(0)], code);
    }
    entry::times::decode(entry, CURRENT_ENTRY, EXTRA, CRC, linker, code)?;
    set(class, 0, CURRENT, [W::LocalGet(CURRENT_ENTRY)], code);
    code.push(W::LocalGet(CURRENT_ENTRY));
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I64,
        ValType::I64,
        ValType::I64,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}

fn read_bytes(
    class: u32,
    array: u32,
    length: W<'static>,
    read_fully: u32,
    code: &mut Vec<W<'static>>,
) {
    field(class, DATA, 0, code);
    code.extend([
        W::LocalGet(array),
        W::I32Const(0),
        length,
        W::Call(read_fully),
    ]);
}

fn read_one<R: Read + Seek>(
    class: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let read = virtual_call(STREAM, "read", RANGE, linker)?;
    code.push(W::LocalGet(0));
    field(class, SCRATCH, 0, code);
    code.extend([
        W::I32Const(0),
        W::I32Const(1),
        W::Call(read),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::I32Const(-1),
        W::Return,
        W::End,
    ]);
    field(class, SCRATCH, 0, code);
    code.extend([cast(bytes), W::I32Const(0), W::ArrayGetU(bytes)]);
    Ok(Vec::new())
}

fn read_range<R: Read + Seek>(
    class: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LEFT: u32 = 5;
    const COUNT: u32 = 6;
    const CRC: u32 = 7;
    const METHOD: u32 = 8;
    require_open(class, linker, code);
    nonnull(1, linker, code);
    code.extend([
        W::LocalGet(2),
        W::I32Const(0),
        W::I32LtS,
        W::LocalGet(3),
        W::I32Const(0),
        W::I32LtS,
        W::I32Or,
        W::LocalGet(2),
        W::LocalGet(1),
        cast(bytes),
        W::ArrayLen,
        W::LocalGet(3),
        W::I32Sub,
        W::I32GtS,
        W::I32Or,
    ]);
    reject(Builtin::IndexOutOfBoundsException, "", linker, code);
    code.extend([
        W::LocalGet(3),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    field(class, CURRENT, 0, code);
    code.extend([
        W::LocalTee(READ_ACTIVE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(-1),
        W::Return,
        W::End,
    ]);
    let entry = linker.classes.load_builtin(ENTRY_TYPE);
    field(entry, entry::METHOD, READ_ACTIVE, code);
    code.extend([
        W::LocalTee(METHOD),
        W::I32Const(DEFLATED),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    let deflate_locals = deflate::read(class, entry, bytes, linker, code)?;
    code.extend([W::End, W::LocalGet(METHOD)]);
    reject(ZIP_ERROR, "invalid compression method", linker, code);
    field(class, REMAINING, 0, code);
    code.extend([W::LocalTee(LEFT), W::I64Eqz, W::If(BlockType::Empty)]);
    set(class, 0, CURRENT, [W::RefNull(NULL_REF)], code);
    set(class, 0, END_OF_ENTRY, [W::I32Const(1)], code);
    // An empty STORED entry never reaches the last-block CRC check below.
    field(entry, entry::SIZE, READ_ACTIVE, code);
    code.extend([W::I64Eqz, W::If(BlockType::Empty)]);
    check_value(
        READ_BUILDER,
        "invalid entry CRC (expected 0x",
        get_field(entry, entry::CRC, READ_ACTIVE),
        vec![W::I64Const(0)],
        true,
        linker,
        code,
    )?;
    code.extend([W::End, W::I32Const(-1), W::Return, W::End]);
    let read = virtual_call(SOURCE, "read", RANGE, linker)?;
    field(class, IN, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::LocalGet(LEFT),
        W::I32WrapI64,
        W::LocalGet(3),
        W::I64ExtendI32U,
        W::LocalGet(LEFT),
        W::I64LtU,
        W::Select,
        W::Call(read),
        W::LocalTee(COUNT),
        W::I32Const(0),
        W::I32LtS,
    ]);
    reject(ZIP_ERROR, "unexpected EOF", linker, code);
    field(class, CHECKSUM, 0, code);
    code.extend([
        W::LocalGet(1),
        cast(bytes),
        W::LocalGet(2),
        W::LocalGet(COUNT),
        W::Call(linker.import(Import::ZipEntryCrc)),
        W::LocalSet(CRC),
        W::LocalGet(LEFT),
        W::LocalGet(COUNT),
        W::I64ExtendI32U,
        W::I64Sub,
        W::LocalSet(LEFT),
    ]);
    set(class, 0, REMAINING, [W::LocalGet(LEFT)], code);
    set(class, 0, CHECKSUM, [W::LocalGet(CRC)], code);
    code.extend([W::LocalGet(LEFT), W::I64Eqz, W::If(BlockType::Empty)]);
    check_value(
        READ_BUILDER,
        "invalid entry CRC (expected 0x",
        get_field(entry, entry::CRC, READ_ACTIVE),
        vec![W::LocalGet(CRC), W::I64ExtendI32U],
        true,
        linker,
        code,
    )?;
    code.extend([W::End, W::LocalGet(COUNT)]);
    let mut locals = vec![
        PAYLOAD,
        ValType::I64,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ];
    locals.extend(deflate_locals);
    Ok(locals)
}

fn consume<R: Read + Seek>(
    class: u32,
    skip: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let limit = if skip { 2 } else { 1 };
    let (position, count) = (limit + 1, limit + 2);
    if skip {
        code.extend([W::LocalGet(1), W::I64Const(0), W::I64LtS]);
        reject(
            Builtin::IllegalArgumentException,
            "negative skip length",
            linker,
            code,
        );
    }
    require_open(class, linker, code);
    let read = virtual_call(STREAM, "read", RANGE, linker)?;
    if skip {
        code.extend([
            W::LocalGet(1),
            W::I64Const(i64::from(i32::MAX)),
            W::LocalGet(1),
            W::I64Const(i64::from(i32::MAX)),
            W::I64LtU,
            W::Select,
            W::LocalSet(limit),
        ]);
    }
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    if skip {
        code.extend([
            W::LocalGet(position),
            W::LocalGet(limit),
            W::I64GeU,
            W::BrIf(1),
        ]);
    }
    code.push(W::LocalGet(0));
    field(class, SCRATCH, 0, code);
    code.push(W::I32Const(0));
    if skip {
        code.extend([
            W::LocalGet(limit),
            W::LocalGet(position),
            W::I64Sub,
            W::I32WrapI64,
            W::LocalTee(count),
            W::I32Const(BUFFER_SIZE),
            W::LocalGet(count),
            W::I32Const(BUFFER_SIZE),
            W::I32LtU,
            W::Select,
        ]);
    } else {
        code.push(W::I32Const(BUFFER_SIZE));
    }
    code.extend([
        W::Call(read),
        W::LocalTee(count),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
    ]);
    if skip {
        code.extend([
            W::LocalGet(position),
            W::LocalGet(count),
            W::I64ExtendI32U,
            W::I64Add,
            W::LocalSet(position),
        ]);
    }
    code.extend([W::Br(0), W::End, W::End]);
    if skip {
        code.push(W::LocalGet(position));
    } else {
        set(class, 0, END_OF_ENTRY, [W::I32Const(1)], code);
    }
    Ok(vec![ValType::I64, ValType::I64, ValType::I32])
}

fn get_field(class: u32, slot: u32, receiver: u32) -> Vec<W<'static>> {
    let mut code = Vec::new();
    field(class, slot, receiver, &mut code);
    code
}

fn check_value<R: Read + Seek>(
    variable: u32,
    text: &str,
    expected: Vec<W<'static>>,
    actual: Vec<W<'static>>,
    crc: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(expected.clone());
    code.extend(actual.clone());
    code.extend([W::I64Ne, W::If(BlockType::Empty)]);
    let format = MethodRef {
        class: "java/lang/Long".into(),
        name: if crc { "toHexString" } else { "toString" }.into(),
        descriptor: "(J)Ljava/lang/String;".into(),
    };
    let format = linker.call(super::super::classes::OBJECT, &format, false)?;
    let builder = TextBuilder::start(variable, linker, code)?;
    builder.append([W::Call(word(text, linker))], code);
    builder.append(expected.into_iter().chain([W::Call(format)]), code);
    builder.append(
        [W::Call(word(
            if crc { " but got 0x" } else { " but got " },
            linker,
        ))],
        code,
    );
    builder.append(actual.into_iter().chain([W::Call(format)]), code);
    builder.append(
        [W::Call(word(if crc { ")" } else { " bytes)" }, linker))],
        code,
    );
    builder.finish(code);
    let exception = linker.exception(ZIP_ERROR);
    code.push(W::LocalSet(variable));
    exceptions::throw_new_with_message(exception, W::LocalGet(variable), code);
    code.push(W::End);
    Ok(())
}
fn require_open<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    field(class, IN, 0, code);
    code.push(W::RefIsNull);
    reject(Builtin::IOException, "Stream closed", linker, code);
}

fn reject<R: Read + Seek>(
    exception: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    raise(exception, message, linker, code);
    code.push(W::End);
}

fn raise<R: Read + Seek>(
    exception: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let exception = linker.exception(exception);
    if message.is_empty() {
        code.extend(exceptions::throw_new(exception));
    } else {
        exceptions::throw_new_with_message(exception, W::Call(word(message, linker)), code);
    }
}

pub(super) fn charset_label<R: Read + Seek>(
    string: u32,
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let charset = Builtin::Document(super::super::documents::Class::Charset);
    code.push(W::Call(virtual_call(
        charset,
        "name",
        "()Ljava/lang/String;",
        linker,
    )?));
    code.extend(standard::backing(string, chars));
    Ok(())
}

pub(super) fn utf8<R: Read + Seek>(linker: &mut Linker<R>) -> (u32, u32) {
    let standard = Builtin::Document(super::super::documents::Class::StandardCharsets);
    let class = linker.classes.load_builtin(standard);
    (
        linker.initialize(class),
        linker.object_constant(standard, UTF8).index,
    )
}

fn constructor<R: Read + Seek>(
    builtin: Builtin,
    descriptor: &str,
    caller: u32,
    linker: &mut Linker<R>,
) -> Result<(u32, u32)> {
    let class = linker.builtin_instance(builtin);
    let reference = MethodRef {
        class: builtin.name().into(),
        name: "<init>".into(),
        descriptor: descriptor.into(),
    };
    let init = linker
        .construct(caller, &reference, class, class)?
        .context("ZIP helper constructor")?;
    Ok((class, init))
}
