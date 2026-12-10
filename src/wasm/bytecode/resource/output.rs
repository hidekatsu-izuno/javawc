//! Filtered and buffered writes through a guest Java OutputStream.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{MethodRef, PUBLIC, SYNCHRONIZED};

use super::super::{
    Body, arrays, concat,
    documents::{cast, field, nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    print_stream::OUT,
    servlet::output::Method as OutputMethod,
};

const CLOSED: u32 = OUT + 1;
pub(in crate::wasm::bytecode) const FILTER_FIELDS: &[ValType] = &[PAYLOAD, ValType::I32];
pub(in crate::wasm::bytecode) const BUFFER: u32 = FILTER_FIELDS.len() as u32;
pub(in crate::wasm::bytecode) const COUNT: u32 = BUFFER + 1;
const MAX_SIZE: u32 = COUNT + 1;
const LOCK: u32 = MAX_SIZE + 1;
pub(in crate::wasm::bytecode) const BUFFER_FIELDS: &[ValType] =
    &[PAYLOAD, ValType::I32, ValType::I32, PAYLOAD];

const SIZE: i32 = 8192;
const OUTPUT: Builtin = Builtin::OutputStream;
const FILTER: Builtin = Builtin::FilterOutputStream;
const FILTER_INIT: &str = "(Ljava/io/OutputStream;)V";
const BUFFER_INIT: &str = "(Ljava/io/OutputStream;I)V";
const BYTE: &str = "(I)V";
const ARRAY: &str = "([B)V";
const RANGE: &str = "([BII)V";
const VOID: &str = "()V";
type Class = Builtin;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    FilterInit,
    BufferInit(bool),
    ForwardByte,
    Array,
    ForwardRange,
    BufferByte,
    BufferRange,
    Flush(bool),
    Close,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode) fn] class, name, descriptor => Self;
        (Builtin::FilterOutputStream, "<init>", FILTER_INIT) => Self::FilterInit,
        (Builtin::BufferedOutputStream, "<init>", FILTER_INIT | BUFFER_INIT) => Self::BufferInit(descriptor == BUFFER_INIT),
        (Builtin::FilterOutputStream, "write", BYTE) => Self::ForwardByte,
        (Builtin::FilterOutputStream, "write", ARRAY) => Self::Array,
        (Builtin::FilterOutputStream, "write", RANGE) => Self::ForwardRange,
        (Builtin::BufferedOutputStream, "write", BYTE) => Self::BufferByte,
        (Builtin::BufferedOutputStream, "write", RANGE) => Self::BufferRange,
        (Builtin::FilterOutputStream | Builtin::BufferedOutputStream, "flush", VOID) => Self::Flush(class == Builtin::BufferedOutputStream),
        (Builtin::FilterOutputStream, "close", VOID) => Self::Close,
    }

    pub(in crate::wasm::bytecode) fn signatures(
        class: Class,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
    }

    pub(in crate::wasm::bytecode) fn access(self, release: u16) -> u16 {
        if self.buffer_lock() && release != 21 {
            PUBLIC | SYNCHRONIZED
        } else {
            PUBLIC
        }
    }

    pub(in crate::wasm::bytecode) fn backing_monitor(self, release: u16) -> Option<u32> {
        (self.buffer_lock() && release == 21).then_some(LOCK)
    }

    fn buffer_lock(self) -> bool {
        matches!(
            self,
            Self::BufferByte | Self::BufferRange | Self::Flush(true)
        )
    }

    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::FilterInit => {
                store(class, OUT, [W::LocalGet(1)], &mut code);
                vec![]
            }
            Self::BufferInit(explicit) => init_buffer(explicit, class, linker, &mut code)?,
            Self::ForwardByte => {
                field(class, OUT, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(OUTPUT, "write", BYTE, linker)?),
                ]);
                vec![]
            }
            Self::Array => return OutputMethod::Array.emit(class, linker, code),
            Self::ForwardRange => forward_each(class, linker, &mut code)?,
            Self::BufferByte => buffer_byte(class, linker, &mut code)?,
            Self::BufferRange => buffer_range(class, linker, &mut code)?,
            Self::Flush(buffered) => {
                if buffered {
                    flush_buffer(class, linker, &mut code)?;
                }
                field(class, OUT, 0, &mut code);
                code.push(W::Call(virtual_call(OUTPUT, "flush", VOID, linker)?));
                vec![]
            }
            Self::Close => close(class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn init_buffer<R: Read + Seek>(
    explicit: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = linker.classes.load("[B")?;
    let size = if explicit {
        W::LocalGet(2)
    } else {
        W::I32Const(SIZE)
    };
    if explicit {
        code.extend([
            size.clone(),
            W::I32Const(0),
            W::I32LeS,
            W::If(BlockType::Empty),
        ]);
        let message = concat::word("Buffer size <= 0", linker);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::Call(message),
            code,
        );
        code.push(W::End);
    }
    store(class, OUT, [W::LocalGet(1)], code);
    store(
        class,
        BUFFER,
        [size.clone(), W::ArrayNewDefault(bytes)],
        code,
    );
    store(class, MAX_SIZE, [size], code);
    if linker.classes.target_release() == 21 {
        let get_class = virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", linker)?;
        let mirror = linker.class_mirror(class).1;
        let object = linker.builtin_instance(Builtin::Object);
        store(
            class,
            LOCK,
            [
                W::LocalGet(0),
                W::Call(get_class),
                W::Call(mirror),
                W::RefEq,
                W::If(BlockType::Result(PAYLOAD)),
                W::StructNewDefault(object),
                W::Else,
                W::LocalGet(0),
                W::End,
            ],
            code,
        );
    }
    Ok(vec![])
}

fn forward_each<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = linker.classes.load("[B")?;
    const CAPACITY: u32 = 4;
    const INDEX: u32 = 5;
    super::buffer_capacity(
        CAPACITY,
        linker.exception(Builtin::NullPointerException),
        code,
    );
    if linker.classes.target_release() < 21 {
        super::check_buffer(
            2,
            3,
            CAPACITY,
            linker.exception(Builtin::IndexOutOfBoundsException),
            code,
        );
    } else {
        code.extend([
            W::LocalGet(2),
            W::LocalGet(3),
            W::LocalGet(CAPACITY),
            W::Call(static_call(
                class,
                "java/util/Objects",
                "checkFromIndexSize",
                "(III)I",
                linker,
            )?),
            W::Drop,
        ]);
    }
    let write = virtual_call(OUTPUT, "write", BYTE, linker)?;
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(3),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(1),
        cast(bytes),
        W::LocalGet(2),
        W::LocalGet(INDEX),
        W::I32Add,
        W::ArrayGetS(bytes),
        W::Call(write),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![ValType::I32; 2])
}

fn flush_buffer<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, COUNT, 0, code);
    code.extend([W::I32Const(0), W::I32GtS, W::If(BlockType::Empty)]);
    field(class, OUT, 0, code);
    field(class, BUFFER, 0, code);
    code.push(W::I32Const(0));
    field(class, COUNT, 0, code);
    code.push(W::Call(virtual_call(OUTPUT, "write", RANGE, linker)?));
    store(class, COUNT, [W::I32Const(0)], code);
    code.push(W::End);
    Ok(())
}

fn buffer_byte<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CONTENTS: u32 = 2;
    const INDEX: u32 = 3;
    const TARGET: u32 = 4;
    let bytes = linker.classes.load("[B")?;
    if linker.classes.target_release() >= 21 {
        grow(class, bytes, CONTENTS, TARGET, W::I32Const(1), linker, code)?;
    }
    load_buffer(class, CONTENTS, linker, code);
    code.push(W::ArrayLen);
    field(class, COUNT, 0, code);
    code.extend([W::I32LeS, W::If(BlockType::Empty)]);
    flush_buffer(class, linker, code)?;
    code.push(W::End);

    field(class, BUFFER, 0, code);
    code.push(W::LocalSet(CONTENTS));
    field(class, COUNT, 0, code);
    code.push(W::LocalSet(INDEX));
    increment_count(class, W::I32Const(1), code);
    nonnull(CONTENTS, linker, code);
    arrays::check_index(
        CONTENTS,
        INDEX,
        linker.exception(Builtin::ArrayIndexOutOfBoundsException),
        code,
    );
    code.extend([
        W::LocalGet(CONTENTS),
        cast(bytes),
        W::LocalGet(INDEX),
        W::LocalGet(1),
        W::ArraySet(bytes),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
}

fn buffer_range<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const CONTENTS: u32 = 4;
    const TARGET: u32 = 5;
    let bytes = linker.classes.load("[B")?;
    let modern = linker.classes.target_release() >= 21;
    code.push(W::LocalGet(3));
    if modern {
        field(class, MAX_SIZE, 0, code);
    } else {
        load_buffer(class, CONTENTS, linker, code);
        code.push(W::ArrayLen);
    }
    code.extend([W::I32GeS, W::If(BlockType::Empty)]);
    flush_buffer(class, linker, code)?;
    field(class, OUT, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(OUTPUT, "write", RANGE, linker)?),
        W::Return,
        W::End,
    ]);
    if modern {
        grow(class, bytes, CONTENTS, TARGET, W::LocalGet(3), linker, code)?;
    }
    code.push(W::LocalGet(3));
    load_buffer(class, CONTENTS, linker, code);
    code.push(W::ArrayLen);
    field(class, COUNT, 0, code);
    code.extend([W::I32Sub, W::I32GtS, W::If(BlockType::Empty)]);
    flush_buffer(class, linker, code)?;
    code.extend([W::End, W::LocalGet(1), W::LocalGet(2)]);
    field(class, BUFFER, 0, code);
    field(class, COUNT, 0, code);
    code.extend([
        W::LocalGet(3),
        W::Call(static_call(
            class,
            "java/lang/System",
            "arraycopy",
            "(Ljava/lang/Object;ILjava/lang/Object;II)V",
            linker,
        )?),
    ]);
    increment_count(class, W::LocalGet(3), code);
    Ok(vec![PAYLOAD, ValType::I32])
}

fn grow<R: Read + Seek>(
    class: u32,
    bytes: u32,
    content: u32,
    target: u32,
    additional: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, COUNT, 0, code);
    code.extend([
        additional,
        W::I32Add,
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(target),
        W::I32Const(i32::MAX),
        W::LocalGet(target),
        W::LocalGet(target),
        W::I32Const(0),
        W::I32LtS,
        W::Select,
        W::LocalTee(target),
    ]);
    load_buffer(class, content, linker, code);
    code.extend([W::ArrayLen, W::I32GtS, W::If(BlockType::Empty)]);
    code.extend([W::LocalGet(content), cast(bytes), W::ArrayLen]);
    field(class, MAX_SIZE, 0, code);
    code.extend([W::I32LtS, W::If(BlockType::Empty)]);
    let minimum = static_call(class, "java/lang/Math", "min", "(II)I", linker)?;
    let copy = static_call(class, "java/util/Arrays", "copyOf", "([BI)[B", linker)?;
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(content),
        W::LocalGet(target),
    ]);
    field(class, MAX_SIZE, 0, code);
    code.extend([
        W::Call(minimum),
        W::Call(copy),
        set(class, BUFFER),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn load_buffer<R: Read + Seek>(
    class: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, BUFFER, 0, code);
    code.push(W::LocalSet(local));
    nonnull(local, linker, code);
    code.extend([W::LocalGet(local), W::RefCastNonNull(arrays::ARRAY_HEAP)]);
}

fn increment_count(class: u32, added: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), cast(class)]);
    field(class, COUNT, 0, code);
    code.extend([added, W::I32Add, set(class, COUNT)]);
}

fn set(class: u32, field: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: field,
    }
}

fn store(
    class: u32,
    field: u32,
    value: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(value);
    code.push(set(class, field));
}

fn static_call<R: Read + Seek>(
    class: u32,
    owner: &str,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        class,
        &MethodRef {
            class: owner.into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}

fn null() -> W<'static> {
    W::RefNull(NULL_REF)
}

fn close<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (flush_failure, close_failure, destination) = (1, 2, 3);
    let legacy = linker.classes.target_release() == 8;
    if legacy {
        field(class, OUT, 0, code);
        code.push(W::LocalSet(destination));
    } else {
        field(class, CLOSED, 0, code);
        code.extend([W::If(BlockType::Empty), W::Return, W::End]);
        store(class, CLOSED, [W::I32Const(1)], code);
    }
    let flush = virtual_call(FILTER, "flush", VOID, linker)?;
    let close = virtual_call(OUTPUT, "close", VOID, linker)?;
    exceptions::open_catch(code);
    code.extend([W::LocalGet(0), W::Call(flush), null(), W::Br(1)]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(flush_failure));

    if legacy {
        code.extend([
            W::LocalGet(destination),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
    } else {
        field(class, OUT, 0, code);
        code.push(W::LocalSet(destination));
    }
    exceptions::open_catch(code);
    code.extend([W::LocalGet(destination), W::Call(close), null(), W::Br(1)]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(close_failure));
    if legacy {
        code.push(W::End);
    }

    code.extend([
        W::LocalGet(flush_failure),
        W::RefIsNull,
        W::I32Eqz,
        W::LocalGet(close_failure),
        W::RefIsNull,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    let (primary, suppressed) = if legacy {
        (flush_failure, close_failure)
    } else {
        code.extend([
            W::LocalGet(flush_failure),
            W::LocalGet(close_failure),
            W::RefEq,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        (close_failure, flush_failure)
    };
    let add = virtual_call(
        Builtin::Throwable,
        "addSuppressed",
        "(Ljava/lang/Throwable;)V",
        linker,
    )?;
    code.extend([W::LocalGet(primary), W::LocalGet(suppressed), W::Call(add)]);
    if !legacy {
        code.push(W::End);
    }
    code.extend([W::LocalGet(primary), W::Throw(exceptions::TAG), W::End]);
    for failure in [flush_failure, close_failure] {
        code.extend([
            W::LocalGet(failure),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(failure),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
    }
    Ok(vec![PAYLOAD; 3])
}
