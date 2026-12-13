//! InflaterInputStream delegates decompression to the selected Java Inflater.

use wasm_encoder::BlockType;

use crate::{
    java::classfile::{MethodRef, PROTECTED, PUBLIC, SYNCHRONIZED},
    wasm::bytecode::{
        concat::word,
        documents::{cast, field, nonnull, virtual_call},
        exceptions::{self, PAYLOAD, TAG},
        resource::filter::IN,
    },
};

use super::{Builtin, Class, Linker, Read, Result, Seek, ValType, W, checksum, set};

pub(super) const OWNER: Builtin = Builtin::ZipReader(Class::Inflating);
pub(super) const INFLATER: Builtin = Builtin::ZipReader(Class::Inflater);
const FORMAT_ERROR: Builtin = Builtin::ZipReader(Class::DataFormat);
const ZIP_ERROR: Builtin = Builtin::ZipReader(Class::Error);
const SOURCE: Builtin = Builtin::InputStream;
pub(super) const RANGE: &str = "([BII)I";
const INIT: &str = "(Ljava/io/InputStream;)V";
const WITH_INFLATER: &str = "(Ljava/io/InputStream;Ljava/util/zip/Inflater;)V";
const WITH_SIZE: &str = "(Ljava/io/InputStream;Ljava/util/zip/Inflater;I)V";
pub(in crate::wasm::bytecode) const DEF: u32 = IN + 1;
pub(in crate::wasm::bytecode) const BUFFER: u32 = IN + 2;
pub(in crate::wasm::bytecode) const BUFFER_LEN: u32 = IN + 3;
pub(super) const CLOSED: u32 = IN + 4;
pub(super) const OWNED: u32 = IN + 5;
pub(super) const EOF: u32 = IN + 6;
pub(super) const SINGLE: u32 = IN + 7;
pub(super) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init { supplied: bool, sized: bool },
    One,
    Read,
    Available,
    Skip,
    Close,
    Fill,
    Mark,
    MarkSupported,
    Reset,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, descriptor => Self;
        (Class::Inflating, "<init>", INIT | WITH_INFLATER | WITH_SIZE) =>
            Self::Init { supplied: descriptor != INIT, sized: descriptor == WITH_SIZE },
        (Class::Inflating, "read", "()I") => Self::One,
        (Class::Inflating, "read", RANGE) => Self::Read,
        (Class::Inflating, "available", "()I") => Self::Available,
        (Class::Inflating, "skip", "(J)J") => Self::Skip,
        (Class::Inflating, "close", "()V") => Self::Close,
        (Class::Inflating, "fill", "()V") => Self::Fill,
        (Class::Inflating, "mark", "(I)V") => Self::Mark,
        (Class::Inflating, "markSupported", "()Z") => Self::MarkSupported,
        (Class::Inflating, "reset", "()V") => Self::Reset,
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Fill => PROTECTED,
            Self::Mark | Self::Reset => PUBLIC | SYNCHRONIZED,
            _ => PUBLIC,
        }
    }

    pub(super) fn throws_io(self) -> bool {
        !matches!(self, Self::Init { .. } | Self::Mark | Self::MarkSupported)
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let bytes = linker.classes.load("[B")?;
        match self {
            Self::Init { supplied, sized } => {
                initialize(class, bytes, supplied, sized, linker, code)
            }
            Self::One => {
                require_open(class, linker, code);
                one(class, bytes, OWNER, linker, code)
            }
            Self::Read => read_range(class, bytes, linker, code),
            Self::Available => {
                require_open(class, linker, code);
                field(class, EOF, 0, code);
                if linker.classes.target_release() >= 11 {
                    inflater(class, "finished", "()Z", linker, code)?;
                    code.push(W::I32Or);
                }
                code.push(W::I32Eqz);
                Ok(vec![])
            }
            Self::Skip => skip(class, bytes, OWNER, linker, code),
            Self::Fill => fill(class, bytes, linker, code),
            Self::Close => {
                field(class, CLOSED, 0, code);
                code.extend([W::If(BlockType::Empty), W::Return, W::End]);
                field(class, OWNED, 0, code);
                code.push(W::If(BlockType::Empty));
                inflater(class, "end", "()V", linker, code)?;
                code.push(W::End);
                field(class, IN, 0, code);
                code.push(W::Call(virtual_call(SOURCE, "close", "()V", linker)?));
                set(class, 0, CLOSED, [W::I32Const(1)], code);
                Ok(vec![])
            }
            Self::Mark => Ok(vec![]),
            Self::MarkSupported => {
                code.push(W::I32Const(0));
                Ok(vec![])
            }
            Self::Reset => {
                raise(
                    Builtin::IOException,
                    "mark/reset not supported",
                    linker,
                    code,
                );
                Ok(vec![])
            }
        }
    }
}

fn initialize<R: Read + Seek>(
    class: u32,
    bytes: u32,
    supplied: bool,
    sized: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(1, linker, code);
    let mut locals = Vec::new();
    if supplied {
        nonnull(2, linker, code);
    } else {
        allocate_inflater(class, 2, false, linker, code)?;
        locals.push(PAYLOAD);
    }
    let size = if sized {
        W::LocalGet(3)
    } else {
        W::I32Const(512)
    };
    initialize_fields(class, bytes, 2, size, !supplied, linker, code);
    Ok(locals)
}

pub(super) fn allocate_inflater<R: Read + Seek>(
    caller: u32,
    scratch: u32,
    raw: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.builtin_instance(INFLATER);
    let constructor = MethodRef {
        class: INFLATER.name().into(),
        name: "<init>".into(),
        descriptor: "(Z)V".into(),
    };
    let call = linker
        .construct(caller, &constructor, class, class)?
        .expect("Inflater constructor");
    code.extend([
        W::StructNewDefault(class),
        W::LocalTee(scratch),
        W::I32Const(i32::from(raw)),
        W::Call(call),
    ]);
    Ok(())
}

pub(super) fn initialize_fields<R: Read + Seek>(
    class: u32,
    bytes: u32,
    inflater: u32,
    size: W<'static>,
    owned: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        size.clone(),
        W::I32Const(0),
        W::I32LeS,
        W::If(BlockType::Empty),
    ]);
    raise(
        Builtin::IllegalArgumentException,
        "buffer size <= 0",
        linker,
        code,
    );
    code.push(W::End);
    set(class, 0, IN, [W::LocalGet(1)], code);
    set(class, 0, DEF, [W::LocalGet(inflater)], code);
    set(class, 0, BUFFER, [size, W::ArrayNewDefault(bytes)], code);
    set(
        class,
        0,
        SINGLE,
        [W::I32Const(1), W::ArrayNewDefault(bytes)],
        code,
    );
    set(class, 0, OWNED, [W::I32Const(i32::from(owned))], code);
}

fn read_range<R: Read + Seek>(
    class: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const COUNT: u32 = 4;
    const ERROR: u32 = 5;
    require_open(class, linker, code);
    checksum::range(bytes, Builtin::IndexOutOfBoundsException, linker, code);
    code.extend([
        W::LocalGet(3),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    let fill = MethodRef {
        class: OWNER.name().into(),
        name: "fill".into(),
        descriptor: "()V".into(),
    };
    let fill = linker.virtual_call(class, &fill, false)?.0;
    exceptions::open_catch(code);
    code.push(W::Loop(BlockType::Empty));
    inflater(class, "finished", "()Z", linker, code)?;
    inflater(class, "needsDictionary", "()Z", linker, code)?;
    code.extend([W::I32Or, W::If(BlockType::Empty)]);
    set(class, 0, EOF, [W::I32Const(1)], code);
    code.extend([W::I32Const(-1), W::Return, W::End]);
    field(class, DEF, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(INFLATER, "inflate", RANGE, linker)?),
        W::LocalTee(COUNT),
        W::If(BlockType::Empty),
        W::LocalGet(COUNT),
        W::Return,
        W::End,
    ]);
    inflater(class, "finished", "()Z", linker, code)?;
    inflater(class, "needsDictionary", "()Z", linker, code)?;
    code.extend([W::I32Or, W::I32Eqz]);
    inflater(class, "needsInput", "()Z", linker, code)?;
    code.extend([
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(fill),
        W::End,
        W::Br(0),
        W::End,
        W::Unreachable,
    ]);
    exceptions::close_catch(code);
    format_error(ERROR, linker, code)?;
    Ok(vec![ValType::I32, PAYLOAD])
}

fn fill<R: Read + Seek>(
    class: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const DATA: u32 = 1;
    const COUNT: u32 = 2;
    require_open(class, linker, code);
    field(class, IN, 0, code);
    field(class, BUFFER, 0, code);
    code.extend([
        W::LocalTee(DATA),
        W::I32Const(0),
        W::LocalGet(DATA),
        cast(bytes),
        W::ArrayLen,
        W::Call(virtual_call(SOURCE, "read", RANGE, linker)?),
        W::LocalSet(COUNT),
    ]);
    set(class, 0, BUFFER_LEN, [W::LocalGet(COUNT)], code);
    code.extend([
        W::LocalGet(COUNT),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    raise(
        Builtin::EOFException,
        "Unexpected end of ZLIB input stream",
        linker,
        code,
    );
    code.push(W::End);
    field(class, DEF, 0, code);
    code.extend([
        W::LocalGet(DATA),
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::Call(virtual_call(INFLATER, "setInput", "([BII)V", linker)?),
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}

pub(super) fn skip<R: Read + Seek>(
    class: u32,
    bytes: u32,
    owner: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TARGET: u32 = 2;
    const DATA: u32 = 3;
    const COUNT: u32 = 4;
    const TOTAL: u32 = 5;
    code.extend([
        W::LocalGet(1),
        W::I64Const(0),
        W::I64LtS,
        W::If(BlockType::Empty),
    ]);
    raise(
        Builtin::IllegalArgumentException,
        "negative skip length",
        linker,
        code,
    );
    code.push(W::End);
    require_open(class, linker, code);
    code.extend([
        W::LocalGet(1),
        W::I64Const(i32::MAX as i64),
        W::LocalGet(1),
        W::I64Const(i32::MAX as i64),
        W::I64LtS,
        W::Select,
        W::I32WrapI64,
        W::LocalSet(TARGET),
        W::I32Const(512),
        W::ArrayNewDefault(bytes),
        W::LocalSet(DATA),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(TARGET),
        W::LocalGet(TOTAL),
        W::I32Sub,
        W::LocalTee(COUNT),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(DATA),
        W::I32Const(0),
        W::LocalGet(COUNT),
        W::I32Const(512),
        W::LocalGet(COUNT),
        W::I32Const(512),
        W::I32LtS,
        W::Select,
        W::Call(virtual_call(owner, "read", RANGE, linker)?),
        W::LocalTee(COUNT),
        W::I32Const(-1),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(TOTAL),
        W::LocalGet(COUNT),
        W::I32Add,
        W::LocalSet(TOTAL),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(TOTAL),
        W::I64ExtendI32U,
    ]);
    Ok(vec![ValType::I32, PAYLOAD, ValType::I32, ValType::I32])
}

pub(super) fn inflater<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, DEF, 0, code);
    code.push(W::Call(virtual_call(INFLATER, name, descriptor, linker)?));
    Ok(())
}

pub(super) fn require_open<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, CLOSED, 0, code);
    code.push(W::If(BlockType::Empty));
    raise(Builtin::IOException, "Stream closed", linker, code);
    code.push(W::End);
}

pub(super) fn raise<R: Read + Seek>(
    kind: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    exceptions::throw_new_with_message(
        linker.exception(kind),
        W::Call(word(message, linker)),
        code,
    );
}

pub(super) fn one<R: Read + Seek>(
    class: u32,
    bytes: u32,
    owner: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let read = virtual_call(owner, "read", RANGE, linker)?;
    code.push(W::LocalGet(0));
    field(class, SINGLE, 0, code);
    code.extend([
        W::LocalTee(1),
        W::I32Const(0),
        W::I32Const(1),
        W::Call(read),
        W::LocalTee(2),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Result(ValType::I32)),
        W::LocalGet(2),
        W::Else,
        W::LocalGet(1),
        cast(bytes),
        W::I32Const(0),
        W::ArrayGetU(bytes),
        W::End,
    ]);
    Ok(vec![PAYLOAD, ValType::I32])
}

pub(super) fn format_error<R: Read + Seek>(
    error: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let format = linker.classes.load_builtin(FORMAT_ERROR);
    code.extend([
        W::LocalTee(error),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(format)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(error),
        W::Throw(TAG),
        W::End,
    ]);
    code.extend([
        W::LocalGet(error),
        W::Call(virtual_call(
            Builtin::Throwable,
            "getMessage",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::LocalTee(error),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(word("Invalid ZLIB data format", linker)),
        W::LocalSet(error),
        W::End,
    ]);
    exceptions::throw_new_with_message(linker.exception(ZIP_ERROR), W::LocalGet(error), code);
    Ok(())
}
