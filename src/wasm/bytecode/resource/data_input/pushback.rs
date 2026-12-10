//! A FilterInputStream that serves bytes returned by its caller before reading its source.

use super::*;
use crate::{
    java::classfile::SYNCHRONIZED,
    wasm::bytecode::{concat, link::NULL_REF},
};

pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32];
pub(in crate::wasm::bytecode) const BUFFER: u32 = IN + 1;
pub(in crate::wasm::bytecode) const POSITION: u32 = BUFFER + 1;
pub(super) const PUSHBACK: Builtin = Builtin::PushbackInputStream;
const ARRAY: &str = "([B)V";
const INT: &str = "(I)V";
const LONG: &str = "(J)J";
const VOID: &str = "()V";
const TRANSFER: &str = "(Ljava/io/OutputStream;)J";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Read,
    ReadRange,
    Unread,
    UnreadArray,
    UnreadRange,
    Available,
    Skip,
    Mark,
    MarkSupported,
    Reset,
    Close,
    Transfer,
}

impl Method {
    const METHODS: &[(&str, &str, Self)] = &[
        ("<init>", INITIALIZE, Self::Init(false)),
        ("<init>", "(Ljava/io/InputStream;I)V", Self::Init(true)),
        ("read", SINGLE, Self::Read),
        ("read", READ, Self::ReadRange),
        ("unread", INT, Self::Unread),
        ("unread", ARRAY, Self::UnreadArray),
        ("unread", FULLY, Self::UnreadRange),
        ("available", SINGLE, Self::Available),
        ("skip", LONG, Self::Skip),
        ("mark", INT, Self::Mark),
        ("markSupported", "()Z", Self::MarkSupported),
        ("reset", VOID, Self::Reset),
        ("close", VOID, Self::Close),
        ("transferTo", TRANSFER, Self::Transfer),
    ];

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::METHODS
            .iter()
            .find_map(|&(method, signature, operation)| {
                ((method, signature) == (name, descriptor)).then_some(operation)
            })
    }

    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::METHODS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn flags(self, release: u16) -> u16 {
        let synchronized = match self {
            Self::Close => !(21..=23).contains(&release),
            Self::Mark | Self::Reset => release < 21,
            _ => false,
        };
        PUBLIC | if synchronized { SYNCHRONIZED } else { 0 }
    }

    pub fn since(self) -> u16 {
        if matches!(self, Self::Transfer) {
            21
        } else {
            8
        }
    }

    pub fn throws_io(self) -> bool {
        !matches!(self, Self::Init(_) | Self::Mark | Self::MarkSupported)
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let bytes = linker.classes.load("[B")?;
        let locals = match self {
            Self::Init(explicit) => {
                let size = if explicit {
                    W::LocalGet(2)
                } else {
                    W::I32Const(1)
                };
                if explicit {
                    code.extend([size.clone(), W::I32Const(0), W::I32LeS]);
                    fail_if(
                        Builtin::IllegalArgumentException,
                        "size <= 0",
                        linker,
                        &mut code,
                    );
                }
                store(class, 0, IN, [W::LocalGet(1)], &mut code);
                store(
                    class,
                    0,
                    BUFFER,
                    [size.clone(), W::ArrayNewDefault(bytes)],
                    &mut code,
                );
                store(class, 0, POSITION, [size], &mut code);
                vec![]
            }
            Self::Mark => vec![],
            Self::MarkSupported => {
                code.push(W::I32Const(0));
                vec![]
            }
            Self::Reset => {
                fail(
                    Builtin::IOException,
                    "mark/reset not supported",
                    linker,
                    &mut code,
                );
                vec![]
            }
            Self::Close => {
                field(class, IN, 0, &mut code);
                code.extend([W::RefIsNull, W::If(BlockType::Empty), W::Return, W::End]);
                field(class, IN, 0, &mut code);
                code.push(W::Call(virtual_call(SOURCE, "close", VOID, linker)?));
                store(class, 0, IN, [W::RefNull(NULL_REF)], &mut code);
                store(class, 0, BUFFER, [W::RefNull(NULL_REF)], &mut code);
                vec![]
            }
            Self::UnreadArray => {
                nonnull(1, linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::LocalGet(1),
                    cast(bytes),
                    W::ArrayLen,
                    W::Call(virtual_call(PUSHBACK, "unread", FULLY, linker)?),
                ]);
                vec![]
            }
            Self::Transfer => transfer(class, bytes, linker, &mut code)?,
            operation => {
                field(class, IN, 0, &mut code);
                code.push(W::RefIsNull);
                fail_if(Builtin::IOException, "Stream closed", linker, &mut code);
                match operation {
                    Self::Read => read(class, bytes, linker, &mut code)?,
                    Self::ReadRange => read_range(class, bytes, linker, &mut code)?,
                    Self::Unread => unread(class, bytes, linker, &mut code),
                    Self::UnreadRange => unread_range(class, linker, &mut code)?,
                    Self::Available => available(class, bytes, linker, &mut code)?,
                    Self::Skip => skip(class, bytes, linker, &mut code)?,
                    _ => unreachable!(),
                }
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn buffer<R: Read + Seek>(
    class: u32,
    bytes: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, BUFFER, 0, code);
    code.push(W::LocalSet(scratch));
    nonnull(scratch, linker, code);
    code.extend([W::LocalGet(scratch), cast(bytes)]);
}

fn read<R: Read + Seek>(
    class: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    buffer(class, bytes, 1, linker, code);
    code.push(W::ArrayLen);
    field(class, POSITION, 0, code);
    code.extend([W::LocalTee(2), W::I32GtS, W::If(BlockType::Empty)]);
    store(
        class,
        0,
        POSITION,
        [W::LocalGet(2), W::I32Const(1), W::I32Add],
        code,
    );
    code.extend([W::LocalGet(2), W::I32Const(0), W::I32LtS]);
    reject(Builtin::ArrayIndexOutOfBoundsException, linker, code);
    code.extend([
        W::LocalGet(1),
        cast(bytes),
        W::LocalGet(2),
        W::ArrayGetU(bytes),
        W::Return,
        W::End,
    ]);
    field(class, IN, 0, code);
    code.push(W::Call(virtual_call(SOURCE, "read", SINGLE, linker)?));
    Ok(vec![PAYLOAD, ValType::I32])
}

fn read_range<R: Read + Seek>(
    class: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (filled, scratch, result) = (4, 5, 6);
    nonnull(1, linker, code);
    if linker.classes.target_release() >= 21 {
        let check = MethodRef {
            class: Builtin::Objects.name().into(),
            name: "checkFromIndexSize".into(),
            descriptor: "(III)I".into(),
        };
        code.extend([
            W::LocalGet(2),
            W::LocalGet(3),
            W::LocalGet(1),
            cast(bytes),
            W::ArrayLen,
            W::Call(linker.call(class, &check, false)?),
            W::Drop,
        ]);
    } else {
        code.extend([
            W::LocalGet(2),
            W::I32Const(0),
            W::I32LtS,
            W::LocalGet(3),
            W::I32Const(0),
            W::I32LtS,
            W::I32Or,
            W::LocalGet(3),
            W::LocalGet(1),
            cast(bytes),
            W::ArrayLen,
            W::LocalGet(2),
            W::I32Sub,
            W::I32GtS,
            W::I32Or,
        ]);
        reject(Builtin::IndexOutOfBoundsException, linker, code);
    }
    code.extend([
        W::LocalGet(3),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    buffer(class, bytes, scratch, linker, code);
    code.push(W::ArrayLen);
    field(class, POSITION, 0, code);
    code.extend([
        W::I32Sub,
        W::LocalTee(filled),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::LocalGet(filled),
        W::LocalGet(3),
        W::LocalGet(filled),
        W::I32LtS,
        W::Select,
        W::LocalSet(filled),
        W::LocalGet(scratch),
    ]);
    field(class, POSITION, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(filled),
        W::Call(arraycopy(class, linker)?),
    ]);
    let mut updated = Vec::new();
    field(class, POSITION, 0, &mut updated);
    updated.extend([W::LocalGet(filled), W::I32Add]);
    store(class, 0, POSITION, updated, code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(filled),
        W::I32Add,
        W::LocalSet(2),
        W::LocalGet(3),
        W::LocalGet(filled),
        W::I32Sub,
        W::LocalSet(3),
        W::End,
        W::LocalGet(3),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
    ]);
    field(class, IN, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(SOURCE, "read", READ, linker)?),
        W::LocalTee(result),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(filled),
        W::I32Const(-1),
        W::LocalGet(filled),
        W::Select,
        W::Return,
        W::End,
        W::LocalGet(result),
        W::LocalGet(filled),
        W::I32Add,
        W::Return,
        W::End,
        W::LocalGet(filled),
    ]);
    Ok(vec![ValType::I32, PAYLOAD, ValType::I32])
}

fn unread<R: Read + Seek>(
    class: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    field(class, POSITION, 0, code);
    code.extend([W::LocalTee(2), W::I32Eqz]);
    fail_if(
        Builtin::IOException,
        "Push back buffer is full",
        linker,
        code,
    );
    store(
        class,
        0,
        POSITION,
        [W::LocalGet(2), W::I32Const(1), W::I32Sub, W::LocalTee(2)],
        code,
    );
    buffer(class, bytes, 3, linker, code);
    code.extend([W::ArrayLen, W::LocalGet(2), W::I32LeU]);
    reject(Builtin::ArrayIndexOutOfBoundsException, linker, code);
    code.extend([
        W::LocalGet(3),
        cast(bytes),
        W::LocalGet(2),
        W::LocalGet(1),
        W::ArraySet(bytes),
    ]);
    vec![ValType::I32, PAYLOAD]
}

fn unread_range<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, POSITION, 0, code);
    code.extend([W::LocalTee(4), W::LocalGet(3), W::I32LtS]);
    fail_if(
        Builtin::IOException,
        "Push back buffer is full",
        linker,
        code,
    );
    store(
        class,
        0,
        POSITION,
        [W::LocalGet(4), W::LocalGet(3), W::I32Sub, W::LocalTee(4)],
        code,
    );
    code.extend([W::LocalGet(1), W::LocalGet(2)]);
    field(class, BUFFER, 0, code);
    code.extend([
        W::LocalGet(4),
        W::LocalGet(3),
        W::Call(arraycopy(class, linker)?),
    ]);
    Ok(vec![ValType::I32])
}

fn available<R: Read + Seek>(
    class: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    buffer(class, bytes, 1, linker, code);
    code.push(W::ArrayLen);
    field(class, POSITION, 0, code);
    code.extend([W::I32Sub, W::LocalSet(2)]);
    field(class, IN, 0, code);
    code.extend([
        W::Call(virtual_call(SOURCE, "available", SINGLE, linker)?),
        W::LocalSet(3),
        W::I32Const(i32::MAX),
        W::LocalGet(2),
        W::LocalGet(3),
        W::I32Add,
        W::LocalGet(2),
        W::I32Const(i32::MAX),
        W::LocalGet(3),
        W::I32Sub,
        W::I32GtS,
        W::Select,
    ]);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
}

fn skip<R: Read + Seek>(
    class: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([
        W::LocalGet(1),
        W::I64Const(0),
        W::I64LeS,
        W::If(BlockType::Empty),
        W::I64Const(0),
        W::Return,
        W::End,
    ]);
    buffer(class, bytes, 2, linker, code);
    code.push(W::ArrayLen);
    field(class, POSITION, 0, code);
    code.extend([
        W::I32Sub,
        W::I64ExtendI32S,
        W::LocalTee(3),
        W::I64Const(0),
        W::I64GtS,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::LocalGet(3),
        W::LocalGet(1),
        W::LocalGet(3),
        W::I64LtS,
        W::Select,
        W::LocalSet(3),
    ]);
    let mut updated = Vec::new();
    field(class, POSITION, 0, &mut updated);
    updated.extend([W::LocalGet(3), W::I32WrapI64, W::I32Add]);
    store(class, 0, POSITION, updated, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(3),
        W::I64Sub,
        W::LocalSet(1),
        W::End,
        W::LocalGet(1),
        W::I64Const(0),
        W::I64GtS,
        W::If(BlockType::Empty),
    ]);
    field(class, IN, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(SOURCE, "skip", LONG, linker)?),
        W::LocalGet(3),
        W::I64Add,
        W::Return,
        W::End,
        W::LocalGet(3),
    ]);
    Ok(vec![PAYLOAD, ValType::I64])
}

fn arraycopy<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    linker.call(
        class,
        &MethodRef {
            class: Builtin::System.name().into(),
            name: "arraycopy".into(),
            descriptor: "(Ljava/lang/Object;ILjava/lang/Object;II)V".into(),
        },
        false,
    )
}

fn transfer<R: Read + Seek>(
    class: u32,
    bytes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (scratch, available, copy, count, failure) = (2, 3, 4, 5, 6);
    code.extend([W::LocalGet(1), W::RefIsNull]);
    fail_if(Builtin::NullPointerException, "out", linker, code);
    field(class, IN, 0, code);
    code.push(W::RefIsNull);
    fail_if(Builtin::IOException, "Stream closed", linker, code);

    code.extend([
        W::LocalGet(0),
        W::Call(linker.object_class_function()),
        W::Call(linker.class_mirror(class).1),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
    ]);
    let base = MethodRef {
        class: SOURCE.name().into(),
        name: "transferTo".into(),
        descriptor: TRANSFER.into(),
    };
    code.extend([
        W::Call(linker.special_call(class, &base, false)?.0),
        W::Return,
        W::End,
    ]);
    buffer(class, bytes, scratch, linker, code);
    code.push(W::ArrayLen);
    field(class, POSITION, 0, code);
    code.extend([
        W::I32Sub,
        W::LocalTee(available),
        W::I32Const(0),
        W::I32GtS,
        W::If(BlockType::Empty),
        W::LocalGet(available),
        W::ArrayNewDefault(bytes),
        W::LocalTee(copy),
        cast(bytes),
        W::I32Const(0),
        W::LocalGet(scratch),
        cast(bytes),
    ]);
    field(class, POSITION, 0, code);
    code.extend([
        W::LocalGet(available),
        W::ArrayCopy {
            array_type_index_dst: bytes,
            array_type_index_src: bytes,
        },
        W::LocalGet(1),
        W::LocalGet(copy),
        W::Call(virtual_call(Builtin::OutputStream, "write", ARRAY, linker)?),
    ]);
    store(class, 0, POSITION, [W::LocalGet(available)], code);
    code.push(W::End);

    exceptions::open_catch(code);
    field(class, IN, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(SOURCE, "transferTo", TRANSFER, linker)?),
        W::LocalSet(count),
        W::I64Const(i64::MAX),
        W::LocalGet(count),
        W::LocalGet(available),
        W::I64ExtendI32S,
        W::I64Add,
        W::LocalGet(count),
        W::I64Const(i64::MAX),
        W::LocalGet(available),
        W::I64ExtendI32S,
        W::I64Sub,
        W::I64GtS,
        W::Select,
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(failure),
        W::RefTestNonNull(HeapType::Concrete(
            linker.exception(Builtin::ArithmeticException),
        )),
        W::If(BlockType::Empty),
        W::I64Const(i64::MAX),
        W::Return,
        W::End,
        W::LocalGet(failure),
        W::Throw(exceptions::TAG),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, ValType::I64, PAYLOAD])
}

fn fail_if<R: Read + Seek>(
    error: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::If(BlockType::Empty));
    fail(error, message, linker, code);
    code.push(W::End);
}

fn fail<R: Read + Seek>(
    error: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let message = concat::word(message, linker);
    exceptions::throw_new_with_message(linker.exception(error), W::Call(message), code);
}
