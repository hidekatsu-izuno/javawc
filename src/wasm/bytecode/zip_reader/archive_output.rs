//! ZipOutputStream keeps deflation, writes and Java exceptions in the guest.

use wasm_encoder::{BlockType, HeapType, RefType};

use crate::{
    java::classfile::{MethodRef, PUBLIC, SYNCHRONIZED},
    wasm::{
        archive_runtime::Import,
        bytecode::{
            concat::word,
            documents::{cast, field, nonnull, virtual_call},
            exceptions::{self, PAYLOAD},
            instant::static_call,
            link::NULL_REF,
            print_stream::OUT,
            standard,
        },
    },
};

use super::{
    Builtin, Class, Linker, Read, Result, Seek, ValType, W, checksum, codec::DEFLATER, entry,
    input, output, set,
};

const ARCHIVE: Builtin = Builtin::ZipReader(Class::ArchiveOutput);
const BASE: Builtin = Builtin::ZipReader(Class::Deflating);
const ENTRY: Builtin = Builtin::ZipReader(Class::Entry);
const ZIP_ERROR: Builtin = Builtin::ZipReader(Class::Error);
const CHARSET: Builtin = Builtin::Document(super::super::documents::Class::Charset);
const RANGE: &str = "([BII)V";
const PARENT_INIT: &str = "(Ljava/io/OutputStream;Ljava/util/zip/Deflater;)V";
const DEFLATED: i32 = 8;
const DATA_DESCRIPTOR: i32 = 8 << 16;
const UTF8: i32 = 1 << (16 + 11);
const HOST: u32 = output::CRC;
const CURRENT: u32 = HOST + 1;
const CRC: u32 = HOST + 2;
const CODER: u32 = HOST + 3;
const COMMENT: u32 = HOST + 4;
const METHOD: u32 = HOST + 5;
const WRITTEN: u32 = HOST + 6;
const FINISHED: u32 = HOST + 7;
const CLOSED: u32 = HOST + 8;
pub(super) const FIELDS: &[ValType] = &[
    ValType::Ref(RefType::EXTERNREF),
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I64,
    ValType::I32,
    ValType::I32,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Comment,
    Compression,
    Level,
    Entry,
    CloseEntry,
    Write,
    Finish,
    Close,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, descriptor => Self;
        (Class::ArchiveOutput, "<init>", "(Ljava/io/OutputStream;)V" | "(Ljava/io/OutputStream;Ljava/nio/charset/Charset;)V") =>
            Self::Init(descriptor != "(Ljava/io/OutputStream;)V"),
        (Class::ArchiveOutput, "setComment", "(Ljava/lang/String;)V") => Self::Comment,
        (Class::ArchiveOutput, "setMethod", "(I)V") => Self::Compression,
        (Class::ArchiveOutput, "setLevel", "(I)V") => Self::Level,
        (Class::ArchiveOutput, "putNextEntry", "(Ljava/util/zip/ZipEntry;)V") => Self::Entry,
        (Class::ArchiveOutput, "closeEntry", "()V") => Self::CloseEntry,
        (Class::ArchiveOutput, "write", RANGE) => Self::Write,
        (Class::ArchiveOutput, "finish", "()V") => Self::Finish,
        (Class::ArchiveOutput, "close", "()V") => Self::Close,
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Write) {
                SYNCHRONIZED
            } else {
                0
            }
    }

    pub(super) fn throws_io(self) -> bool {
        matches!(
            self,
            Self::Entry | Self::CloseEntry | Self::Write | Self::Finish | Self::Close
        )
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let layout = Layout {
            class,
            entry: linker.classes.load_builtin(ENTRY),
            bytes: linker.classes.load("[B")?,
            chars: linker.classes.load("[C")?,
            string: linker.runtime_string(),
        };
        match self {
            Self::Init(charset) => initialize(layout, charset, linker, code),
            Self::Comment => {
                encode(layout, 1, linker, code)?;
                code.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend([
                    W::LocalGet(2),
                    cast(layout.bytes),
                    W::ArrayLen,
                    W::I32Const(u16::MAX as i32),
                    W::I32GtU,
                ]);
                fail_if(
                    Builtin::IllegalArgumentException,
                    "ZIP file comment too long",
                    linker,
                    code,
                );
                code.push(W::End);
                set(class, 0, COMMENT, [W::LocalGet(2)], code);
                Ok(vec![PAYLOAD])
            }
            Self::Compression => {
                entry::invalid_method(code);
                fail_if(
                    Builtin::IllegalArgumentException,
                    "invalid compression method",
                    linker,
                    code,
                );
                set(class, 0, METHOD, [W::LocalGet(1)], code);
                Ok(vec![])
            }
            Self::Level => {
                field(class, output::DEF, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(DEFLATER, "setLevel", "(I)V", linker)?),
                ]);
                Ok(vec![])
            }
            Self::Entry => start_entry(layout, linker, code),
            Self::CloseEntry => end_entry(layout, linker, code),
            Self::Write => write_data(layout, linker, code),
            Self::Finish => finish(layout, linker, code),
            Self::Close => {
                field(class, CLOSED, 0, code);
                code.extend([W::If(BlockType::Empty), W::Return, W::End]);
                let close = parent_call(class, "close", "()V", linker)?;
                code.extend([W::LocalGet(0), W::Call(close)]);
                set(class, 0, CLOSED, [W::I32Const(1)], code);
                Ok(vec![])
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Layout {
    class: u32,
    entry: u32,
    bytes: u32,
    chars: u32,
    string: u32,
}

fn initialize<R: Read + Seek>(
    layout: Layout,
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    if explicit {
        nonnull(2, linker, code);
    }
    let scratch = if explicit { 3 } else { 2 };
    let deflater = linker.builtin_instance(DEFLATER);
    let deflater_init = construct(layout.class, DEFLATER, deflater, deflater, "(IZ)V", linker)?;
    let init = construct(
        layout.class,
        BASE,
        layout.class,
        linker.classes.load_builtin(BASE),
        PARENT_INIT,
        linker,
    )?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::StructNewDefault(deflater),
        W::LocalTee(scratch),
        W::I32Const(-1),
        W::I32Const(1),
        W::Call(deflater_init),
        W::LocalGet(scratch),
        W::Call(init),
    ]);
    set(layout.class, 0, output::OWNED, [W::I32Const(1)], code);
    let coder = if explicit {
        W::LocalGet(2)
    } else {
        let (init, utf8) = input::utf8(linker);
        code.push(W::Call(init));
        W::GlobalGet(utf8)
    };
    set(layout.class, 0, CODER, [coder], code);
    set(
        layout.class,
        0,
        CRC,
        [W::StructNewDefault(linker.builtin_instance(checksum::CRC))],
        code,
    );
    set(layout.class, 0, METHOD, [W::I32Const(DEFLATED)], code);
    set(
        layout.class,
        0,
        HOST,
        [W::Call(linker.import(Import::ZipOutputOpen))],
        code,
    );
    Ok(vec![PAYLOAD])
}

fn start_entry<R: Read + Seek>(
    l: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const METHOD_VALUE: u32 = 2;
    const FLAGS: u32 = 3;
    const NAME: u32 = 4;
    const EXPLANATION: u32 = 5;
    const HEADER: u32 = 6;
    require_open(l, linker, code);
    field(l.class, CURRENT, 0, code);
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(ARCHIVE, "closeEntry", "()V", linker)?),
        W::End,
    ]);
    nonnull(1, linker, code);
    field(l.entry, entry::TIME, 1, code);
    code.extend([
        W::I64Const(entry::MISSING_TIME),
        W::I64Eq,
        W::If(BlockType::Empty),
    ]);
    let clock = static_call(l.class, Builtin::System, "currentTimeMillis", "()J", linker)?;
    set(l.entry, 1, entry::TIME, [W::Call(clock)], code);
    code.push(W::End);
    field(l.entry, entry::METHOD, 1, code);
    code.extend([
        W::LocalTee(METHOD_VALUE),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    field(l.class, METHOD, 0, code);
    code.push(W::LocalSet(METHOD_VALUE));
    set(l.entry, 1, entry::METHOD, [W::LocalGet(METHOD_VALUE)], code);
    code.extend([
        W::End,
        W::LocalGet(METHOD_VALUE),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(l.entry, entry::SIZE, 1, code);
    code.extend([W::I64Const(-1), W::I64Eq, W::If(BlockType::Empty)]);
    code.extend([W::LocalGet(1), cast(l.entry)]);
    field(l.entry, entry::COMPRESSED, 1, code);
    code.extend([
        W::StructSet {
            struct_type_index: l.entry,
            field_index: entry::SIZE,
        },
        W::Else,
    ]);
    field(l.entry, entry::COMPRESSED, 1, code);
    code.extend([
        W::I64Const(-1),
        W::I64Eq,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        cast(l.entry),
    ]);
    field(l.entry, entry::SIZE, 1, code);
    code.extend([
        W::StructSet {
            struct_type_index: l.entry,
            field_index: entry::COMPRESSED,
        },
        W::End,
        W::End,
    ]);
    field(l.entry, entry::SIZE, 1, code);
    field(l.entry, entry::COMPRESSED, 1, code);
    code.push(W::I64Ne);
    fail_if(
        ZIP_ERROR,
        "STORED entry where compressed != uncompressed size",
        linker,
        code,
    );
    field(l.entry, entry::SIZE, 1, code);
    code.extend([W::I64Const(-1), W::I64Eq]);
    field(l.entry, entry::CRC, 1, code);
    code.extend([W::I64Const(-1), W::I64Eq, W::I32Or]);
    fail_if(
        ZIP_ERROR,
        "STORED entry missing size, compressed size, or crc-32",
        linker,
        code,
    );
    code.push(W::Else);
    for (index, slot) in [entry::SIZE, entry::COMPRESSED, entry::CRC]
        .into_iter()
        .enumerate()
    {
        field(l.entry, slot, 1, code);
        code.extend([W::I64Const(-1), W::I64Eq]);
        if index > 0 {
            code.push(W::I32Or);
        }
    }
    field(l.entry, entry::EXPLICIT_COMPRESSED, 1, code);
    code.extend([
        W::I32Eqz,
        W::I32Or,
        W::If(BlockType::Empty),
        W::I32Const(DATA_DESCRIPTOR),
        W::LocalSet(FLAGS),
        W::End,
        W::End,
    ]);
    field(l.class, CODER, 0, code);
    let coder_name = virtual_call(CHARSET, "name", "()Ljava/lang/String;", linker)?;
    let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
    code.extend([
        W::Call(coder_name),
        W::Call(word("UTF-8", linker)),
        W::Call(equals),
        W::If(BlockType::Empty),
        W::LocalGet(FLAGS),
        W::I32Const(UTF8),
        W::I32Or,
        W::LocalSet(FLAGS),
        W::End,
    ]);
    field(l.entry, entry::NAME, 1, code);
    code.push(W::LocalSet(NAME));
    handle(l, code);
    code.extend(standard::text(NAME, l.string, l.chars));
    encode(l, NAME, linker, code)?;
    code.push(cast(l.bytes));
    field(l.entry, entry::EXTRA, 1, code);
    code.push(W::RefCastNullable(HeapType::Concrete(l.bytes)));
    field(l.entry, entry::COMMENT, 1, code);
    code.push(W::LocalSet(NAME));
    encode(l, NAME, linker, code)?;
    code.push(W::RefCastNullable(HeapType::Concrete(l.bytes)));
    code.extend([W::LocalGet(METHOD_VALUE), W::LocalGet(FLAGS), W::I32Or]);
    for slot in [entry::SIZE, entry::COMPRESSED, entry::CRC, entry::TIME] {
        field(l.entry, slot, 1, code);
    }
    code.extend(template(l.bytes));
    code.push(W::Call(linker.import(Import::ZipOutputEntry)));
    check_frame(l, HEADER, EXPLANATION, linker, code);
    set(l.class, 0, CURRENT, [W::LocalGet(1)], code);
    set(l.class, 0, WRITTEN, [W::I64Const(0)], code);
    write_chunk(l, HEADER, linker, code)?;
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD])
}

fn end_entry<R: Read + Seek>(
    l: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ENTRY_OBJECT: u32 = 1;
    const COMPRESSED: u32 = 2;
    const SIZE: u32 = 3;
    const HASH: u32 = 4;
    const EXPLANATION: u32 = 5;
    const DESCRIPTOR: u32 = 6;
    require_open(l, linker, code);
    field(l.class, CURRENT, 0, code);
    code.extend([
        W::LocalTee(ENTRY_OBJECT),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    field(l.entry, entry::METHOD, ENTRY_OBJECT, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    field(l.class, WRITTEN, 0, code);
    code.extend([
        W::LocalTee(SIZE),
        W::LocalSet(COMPRESSED),
        W::Else,
        W::LocalGet(0),
        W::Call(parent_call(l.class, "finish", "()V", linker)?),
    ]);
    field(l.class, output::DEF, 0, code);
    code.extend([
        W::Call(virtual_call(DEFLATER, "getBytesRead", "()J", linker)?),
        W::LocalSet(SIZE),
    ]);
    field(l.class, output::DEF, 0, code);
    code.extend([
        W::Call(virtual_call(DEFLATER, "getBytesWritten", "()J", linker)?),
        W::LocalSet(COMPRESSED),
        W::End,
    ]);
    field(l.class, CRC, 0, code);
    code.extend([
        W::Call(virtual_call(checksum::CRC, "getValue", "()J", linker)?),
        W::LocalSet(HASH),
    ]);
    handle(l, code);
    code.extend([
        W::LocalGet(SIZE),
        W::LocalGet(COMPRESSED),
        W::LocalGet(HASH),
    ]);
    code.extend(template(l.bytes));
    code.extend(template(l.chars));
    code.push(W::Call(linker.import(Import::ZipOutputEndEntry)));
    check_frame(l, DESCRIPTOR, EXPLANATION, linker, code);
    for (slot, value) in [
        (entry::SIZE, SIZE),
        (entry::COMPRESSED, COMPRESSED),
        (entry::CRC, HASH),
    ] {
        set(l.entry, ENTRY_OBJECT, slot, [W::LocalGet(value)], code);
    }
    write_chunk(l, DESCRIPTOR, linker, code)?;
    field(l.entry, entry::METHOD, ENTRY_OBJECT, code);
    code.push(W::If(BlockType::Empty));
    field(l.class, output::DEF, 0, code);
    code.extend([
        W::Call(virtual_call(DEFLATER, "reset", "()V", linker)?),
        W::End,
    ]);
    field(l.class, CRC, 0, code);
    code.push(W::Call(virtual_call(
        checksum::CRC,
        "reset",
        "()V",
        linker,
    )?));
    set(l.class, 0, CURRENT, [W::RefNull(NULL_REF)], code);
    Ok(vec![
        PAYLOAD,
        ValType::I64,
        ValType::I64,
        ValType::I64,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn write_data<R: Read + Seek>(
    l: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ENTRY_OBJECT: u32 = 4;
    const WRITTEN_COUNT: u32 = 5;
    require_open(l, linker, code);
    checksum::range(l.bytes, Builtin::IndexOutOfBoundsException, linker, code);
    code.extend([
        W::LocalGet(3),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    field(l.class, CURRENT, 0, code);
    code.extend([W::LocalTee(ENTRY_OBJECT), W::RefIsNull]);
    fail_if(ZIP_ERROR, "no current ZIP entry", linker, code);
    field(l.entry, entry::METHOD, ENTRY_OBJECT, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    field(l.class, WRITTEN, 0, code);
    code.extend([
        W::LocalGet(3),
        W::I64ExtendI32U,
        W::I64Add,
        W::LocalSet(WRITTEN_COUNT),
    ]);
    set(l.class, 0, WRITTEN, [W::LocalGet(WRITTEN_COUNT)], code);
    code.push(W::LocalGet(WRITTEN_COUNT));
    field(l.entry, entry::SIZE, ENTRY_OBJECT, code);
    code.push(W::I64GtU);
    fail_if(
        ZIP_ERROR,
        "attempt to write past end of STORED entry",
        linker,
        code,
    );
    field(l.class, OUT, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(Builtin::OutputStream, "write", RANGE, linker)?),
        W::Else,
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(parent_call(l.class, "write", RANGE, linker)?),
        W::End,
    ]);
    field(l.class, CRC, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(checksum::CRC, "update", RANGE, linker)?),
    ]);
    Ok(vec![PAYLOAD, ValType::I64])
}

fn finish<R: Read + Seek>(
    l: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const HEADER: u32 = 1;
    require_open(l, linker, code);
    field(l.class, FINISHED, 0, code);
    code.extend([W::If(BlockType::Empty), W::Return, W::End]);
    field(l.class, CURRENT, 0, code);
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(ARCHIVE, "closeEntry", "()V", linker)?),
        W::End,
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    handle(l, code);
    field(l.class, COMMENT, 0, code);
    code.push(W::RefCastNullable(HeapType::Concrete(l.bytes)));
    code.extend(template(l.bytes));
    code.extend([
        W::Call(linker.import(Import::ZipOutputFinish)),
        W::LocalTee(HEADER),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    field(l.class, OUT, 0, code);
    code.extend([
        W::LocalGet(HEADER),
        W::Call(virtual_call(
            Builtin::OutputStream,
            "write",
            "([B)V",
            linker,
        )?),
        W::Br(0),
        W::End,
        W::End,
    ]);
    set(l.class, 0, FINISHED, [W::I32Const(1)], code);
    Ok(vec![PAYLOAD])
}

fn construct<R: Read + Seek>(
    caller: u32,
    owner: Builtin,
    receiver: u32,
    base: u32,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let target = MethodRef {
        class: owner.name().into(),
        name: "<init>".into(),
        descriptor: descriptor.into(),
    };
    Ok(linker
        .construct(caller, &target, base, receiver)?
        .expect("ZIP stream constructor"))
}

fn parent_call<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let target = MethodRef {
        class: BASE.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker.special_call(class, &target, false)?.0)
}

fn handle(l: Layout, code: &mut Vec<W<'static>>) {
    field(l.class, HOST, 0, code);
    code.push(W::RefAsNonNull);
}

fn template(array: u32) -> [W<'static>; 2] {
    [W::I32Const(0), W::ArrayNewDefault(array)]
}

fn require_open<R: Read + Seek>(l: Layout, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    field(l.class, CLOSED, 0, code);
    fail_if(Builtin::IOException, "Stream closed", linker, code);
}

fn fail_if<R: Read + Seek>(
    kind: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        linker.exception(kind),
        W::Call(word(message, linker)),
        code,
    );
    code.push(W::End);
}

fn check_frame<R: Read + Seek>(
    layout: Layout,
    bytes: u32,
    error: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalSet(error),
        W::LocalSet(bytes),
        W::LocalGet(error),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(error),
        cast(layout.chars),
        W::StructNew(layout.string),
        W::LocalSet(error),
    ]);
    exceptions::throw_new_with_message(linker.exception(ZIP_ERROR), W::LocalGet(error), code);
    code.push(W::End);
}

fn write_chunk<R: Read + Seek>(
    l: Layout,
    value: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(value),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    field(l.class, OUT, 0, code);
    code.extend([
        W::LocalGet(value),
        W::Call(virtual_call(
            Builtin::OutputStream,
            "write",
            "([B)V",
            linker,
        )?),
        W::End,
    ]);
    Ok(())
}

fn encode<R: Read + Seek>(
    l: Layout,
    value: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(value),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(value),
    ]);
    field(l.class, CODER, 0, code);
    code.extend([
        W::Call(virtual_call(
            Builtin::String,
            "getBytes",
            "(Ljava/nio/charset/Charset;)[B",
            linker,
        )?),
        W::End,
    ]);
    Ok(())
}
