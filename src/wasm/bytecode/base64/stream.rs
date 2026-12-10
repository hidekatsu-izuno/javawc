//! Base64 stream objects that delegate to the underlying Java streams.

use crate::wasm::archive_runtime::base64::stream::{self as abi, input, output};

use super::*;

const INPUT: &str = "java/io/InputStream";
const OUTPUT: &str = "java/io/OutputStream";

pub(super) const INPUT_FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
];

// FilterOutputStream supplies the destination and its close state.
pub(super) const OUTPUT_FIELDS: &[ValType] = &[
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    WrapInput,
    WrapOutput,
    Read(bool),
    Write(bool),
    Available,
    Flush,
    CloseInput,
    CloseOutput,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::WrapInput => {
                wrap_input(class, linker, code)?;
                Ok(Vec::new())
            }
            Self::WrapOutput => {
                wrap_output(class, linker, code)?;
                Ok(Vec::new())
            }
            Self::Read(single) => read(class, single, linker, code),
            Self::Write(single) => write(class, Some(single), linker, code),
            Self::Available => {
                code.extend(field(class, input::CLOSED));
                code.push(W::If(BlockType::Empty));
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::IOException),
                    W::Call(concat::word("Stream is closed", linker)),
                    code,
                );
                code.push(W::End);
                forward(class, INPUT, "available", "()I", linker, code)?;
                Ok(Vec::new())
            }
            Self::Flush => {
                forward(class, OUTPUT, "flush", "()V", linker, code)?;
                Ok(Vec::new())
            }
            Self::CloseInput => {
                close_once(class, input::CLOSED, code);
                forward(class, INPUT, "close", "()V", linker, code)?;
                Ok(Vec::new())
            }
            Self::CloseOutput => {
                close_once(class, output::CLOSED + 1, code);
                let locals = write(class, None, linker, code)?;
                forward(class, OUTPUT, "close", "()V", linker, code)?;
                Ok(locals)
            }
        }
    }
}

fn wrap_input<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let wrapper = linker.builtin_instance(Builtin::Base64(DecInputStream));
    let bytes = linker.classes.load("[B")?;
    nonnull(1, linker, code);
    code.push(W::LocalGet(1));
    code.extend(field(class, DIALECT));
    code.push(W::I32Const(i32::from(linker.classes.target_release())));
    code.extend((0..5).map(|_| W::I32Const(0)));
    code.extend([
        W::I32Const(1),
        W::ArrayNewDefault(bytes),
        W::StructNew(wrapper),
    ]);
    Ok(())
}

fn wrap_output<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let wrapper = linker.builtin_instance(Builtin::Base64(EncOutputStream));
    let release = linker.classes.target_release();
    nonnull(1, linker, code);
    code.extend([W::LocalGet(1), W::I32Const(0)]);
    for config in [DIALECT, PADDING, WIDTH, NEWLINE] {
        code.extend(field(class, config));
    }
    code.extend([
        W::I32Const(i32::from(release)),
        W::I32Const(0),
        W::I32Const(0),
        W::I32Const(0),
    ]);
    if release == 8 {
        code.push(W::RefNull(ARRAY_HEAP));
    } else {
        let bytes = linker.classes.load("[B")?;
        code.extend(field(class, WIDTH));
        code.push(W::I32Const(output::DEFAULT_BUFFER));
        code.extend(field(class, WIDTH));
        code.extend([W::Select, W::ArrayNewDefault(bytes)]);
    }
    code.push(W::StructNew(wrapper));
    Ok(())
}

fn read<R: Read + Seek>(
    class: u32,
    single: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let status = if single { 1 } else { 4 };
    let message = status + 1;
    let bytes = linker.classes.load("[B")?;
    let chars = linker.classes.load("[C")?;
    code.extend([W::LocalGet(0), cast(class)]);
    if single {
        code.extend(field(class, input::SINGLE_BYTE));
        code.extend([cast(bytes), W::I32Const(0), W::I32Const(1)]);
    } else {
        code.extend([
            W::LocalGet(1),
            nullable_array(bytes),
            W::LocalGet(2),
            W::LocalGet(3),
        ]);
    }
    let callback = virtual_method(class, INPUT, "read", "()I", linker)?;
    code.extend([
        W::RefFunc(callback),
        empty(chars),
        W::Call(linker.import(Import::Base64StreamRead)),
    ]);
    check_result(
        status,
        message,
        Builtin::IndexOutOfBoundsException,
        linker,
        code,
    );
    if single {
        code.extend([
            W::LocalGet(status),
            W::I32Const(abi::EOF),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I32Const(abi::EOF),
            W::Return,
            W::End,
        ]);
        code.extend(field(class, input::SINGLE_BYTE));
        code.extend([cast(bytes), W::I32Const(0), W::ArrayGetU(bytes)]);
    } else {
        code.push(W::LocalGet(status));
    }
    Ok(vec![ValType::I32, PAYLOAD])
}

fn write<R: Read + Seek>(
    class: u32,
    single: Option<bool>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = linker.classes.load("[B")?;
    let chars = linker.classes.load("[C")?;
    code.extend([W::LocalGet(0), cast(class)]);
    let status = match single {
        None => {
            code.extend([
                W::RefNull(ARRAY_HEAP),
                W::I32Const(0),
                W::I32Const(0),
                W::I32Const(abi::FINISH),
            ]);
            1
        }
        Some(true) => {
            code.extend([
                W::LocalGet(1),
                W::ArrayNewFixed {
                    array_type_index: bytes,
                    array_size: 1,
                },
                W::I32Const(0),
                W::I32Const(1),
                W::I32Const(abi::WRITE),
            ]);
            2
        }
        Some(false) => {
            code.extend([
                W::LocalGet(1),
                nullable_array(bytes),
                W::LocalGet(2),
                W::LocalGet(3),
                W::I32Const(abi::WRITE),
            ]);
            4
        }
    };
    for descriptor in ["(I)V", "([B)V", "([BII)V"] {
        code.push(W::RefFunc(virtual_method(
            class, OUTPUT, "write", descriptor, linker,
        )?));
    }
    code.extend([
        empty(chars),
        W::Call(linker.import(Import::Base64StreamWrite)),
    ]);
    check_result(
        status,
        status + 1,
        Builtin::ArrayIndexOutOfBoundsException,
        linker,
        code,
    );
    Ok(vec![ValType::I32, PAYLOAD])
}

fn close_once(class: u32, closed: u32, code: &mut Vec<W<'static>>) {
    code.extend(field(class, closed));
    code.extend([
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(0),
        cast(class),
        W::I32Const(1),
        W::StructSet {
            struct_type_index: class,
            field_index: closed,
        },
    ]);
}

fn forward<R: Read + Seek>(
    class: u32,
    owner: &str,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend(field(class, abi::SOURCE));
    code.push(W::Call(virtual_method(
        class, owner, name, descriptor, linker,
    )?));
    Ok(())
}

fn check_result<R: Read + Seek>(
    status: u32,
    message: u32,
    bounds: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalSet(message), W::LocalSet(status)]);
    for (failure, exception) in [
        (abi::NULL, Builtin::NullPointerException),
        (abi::BOUNDS, bounds),
        (abi::IO, Builtin::IOException),
    ] {
        code.extend([
            W::LocalGet(status),
            W::I32Const(failure),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(message),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(linker.exception(exception)));
        code.push(W::End);
        throw_message(message, exception, linker, code);
        code.push(W::End);
    }
}

fn nullable_array(class: u32) -> W<'static> {
    W::RefCastNullable(HeapType::Concrete(class))
}
