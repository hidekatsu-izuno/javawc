//! Binary writes layered over Java OutputStream delegation.

pub(super) mod utf;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{FINAL, MethodRef, PUBLIC, SYNCHRONIZED};
use crate::wasm::bytecode::{
    Body, concat,
    documents::{self, field, nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
    print_stream::OUT,
};

pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[ValType::I32, PAYLOAD, PAYLOAD];
pub(in crate::wasm::bytecode) const WRITTEN: u32 = super::output::FILTER_FIELDS.len() as u32;
pub(in crate::wasm::bytecode) const DATA_OUTPUT: Builtin =
    Builtin::Document(documents::Class::DataOutput);
const SCRATCH: u32 = WRITTEN + 1;
const UTF_BUFFER: u32 = SCRATCH + 1;
const OUTPUT: Builtin = Builtin::OutputStream;
const BYTE: &str = "(I)V";
const RANGE: &str = "([BII)V";
const TEXT: &str = "(Ljava/lang/String;)V";
const VOID: &str = "()V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Scalar {
    Boolean,
    Byte,
    Short,
    Int,
    Long,
    Float,
    Double,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Raw(bool),
    Flush,
    Scalar(Scalar),
    Text(bool),
    Utf,
    Size,
}

impl Method {
    const METHODS: &[(&str, &str, Self)] = &[
        ("<init>", "(Ljava/io/OutputStream;)V", Self::Init),
        ("write", BYTE, Self::Raw(true)),
        ("write", RANGE, Self::Raw(false)),
        ("flush", VOID, Self::Flush),
        ("writeBoolean", "(Z)V", Self::Scalar(Scalar::Boolean)),
        ("writeByte", BYTE, Self::Scalar(Scalar::Byte)),
        ("writeShort", BYTE, Self::Scalar(Scalar::Short)),
        ("writeChar", BYTE, Self::Scalar(Scalar::Short)),
        ("writeInt", BYTE, Self::Scalar(Scalar::Int)),
        ("writeLong", "(J)V", Self::Scalar(Scalar::Long)),
        ("writeFloat", "(F)V", Self::Scalar(Scalar::Float)),
        ("writeDouble", "(D)V", Self::Scalar(Scalar::Double)),
        ("writeBytes", TEXT, Self::Text(false)),
        ("writeChars", TEXT, Self::Text(true)),
        ("writeUTF", TEXT, Self::Utf),
        ("size", "()I", Self::Size),
    ];

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::METHODS
            .iter()
            .find_map(|&(n, d, method)| ((n, d) == (name, descriptor)).then_some(method))
    }

    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::METHODS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn flags(self) -> u16 {
        PUBLIC
            | match self {
                Self::Raw(_) => SYNCHRONIZED,
                Self::Init | Self::Flush => 0,
                _ => FINAL,
            }
    }

    pub fn throws_io(self) -> bool {
        !matches!(self, Self::Init | Self::Size)
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Init => {
                let bytes = linker.classes.load("[B")?;
                store(class, OUT, [W::LocalGet(1)], &mut code);
                store(
                    class,
                    SCRATCH,
                    [W::I32Const(8), W::ArrayNewDefault(bytes)],
                    &mut code,
                );
                vec![]
            }
            Self::Raw(true) | Self::Scalar(Scalar::Byte | Scalar::Boolean) => {
                field(class, OUT, 0, &mut code);
                code.push(W::LocalGet(1));
                if matches!(self, Self::Scalar(Scalar::Boolean)) {
                    code.extend([W::I32Eqz, W::I32Eqz]);
                }
                code.push(W::Call(virtual_call(OUTPUT, "write", BYTE, linker)?));
                count(class, 2, [W::I32Const(1)], &mut code);
                vec![ValType::I32]
            }
            Self::Raw(false) => {
                field(class, OUT, 0, &mut code);
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(virtual_call(OUTPUT, "write", RANGE, linker)?),
                ]);
                count(class, 4, [W::LocalGet(3)], &mut code);
                vec![ValType::I32]
            }
            Self::Flush => {
                field(class, OUT, 0, &mut code);
                code.push(W::Call(virtual_call(OUTPUT, "flush", VOID, linker)?));
                vec![]
            }
            Self::Scalar(kind) => scalar(class, kind, linker, &mut code)?,
            Self::Text(chars) => text(class, chars, linker, &mut code)?,
            Self::Utf => utf::write(class, Some(UTF_BUFFER), linker, &mut code)?,
            Self::Size => {
                field(class, WRITTEN, 0, &mut code);
                vec![]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(in crate::wasm::bytecode) fn write_utf<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    utf::write(class, None, linker, code)
}

fn scalar<R: Read + Seek>(
    class: u32,
    kind: Scalar,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let width = scalar_bits(class, kind, linker, code)?;
    write_scalar(class, width, 2, linker, code)?;
    count(class, 3, [W::I32Const(width as i32)], code);
    Ok(vec![ValType::I64, ValType::I32])
}

pub(in crate::wasm::bytecode) fn scalar_bits<R: Read + Seek>(
    class: u32,
    kind: Scalar,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<u32> {
    use Scalar::*;
    let width = match kind {
        Short => 2,
        Int | Float => 4,
        Long | Double => 8,
        Boolean | Byte => unreachable!("single byte writes use the underlying stream directly"),
    };
    code.push(W::LocalGet(1));
    if matches!(kind, Float | Double) {
        let (wrapper, name, descriptor) = if matches!(kind, Float) {
            ("java/lang/Float", "floatToIntBits", "(F)I")
        } else {
            ("java/lang/Double", "doubleToLongBits", "(D)J")
        };
        code.push(W::Call(linker.call(
            class,
            &MethodRef {
                class: wrapper.into(),
                name: name.into(),
                descriptor: descriptor.into(),
            },
            false,
        )?));
    }
    if width != 8 {
        code.push(W::I64ExtendI32U);
    }
    code.push(W::LocalSet(2));
    Ok(width)
}

pub(in crate::wasm::bytecode) fn packed_byte(
    width: u32,
    index: u32,
    value: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(value),
        W::I64Const(i64::from((width - 1 - index) * 8)),
        W::I64ShrU,
        W::I32WrapI64,
    ]);
}

fn write_scalar<R: Read + Seek>(
    class: u32,
    width: u32,
    value: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let bulk = width == 8 || linker.classes.target_release() >= 17;
    let bytes = linker.classes.load("[B")?;
    let call = virtual_call(OUTPUT, "write", if bulk { RANGE } else { BYTE }, linker)?;
    for index in 0..width {
        if bulk {
            field(class, SCRATCH, 0, code);
            code.extend([cast(bytes), W::I32Const(index as i32)]);
        } else {
            field(class, OUT, 0, code);
        }
        packed_byte(width, index, value, code);
        if bulk {
            code.push(W::ArraySet(bytes));
        } else {
            code.extend([W::I32Const(255), W::I32And, W::Call(call)]);
        }
    }
    if bulk {
        field(class, OUT, 0, code);
        field(class, SCRATCH, 0, code);
        code.extend([W::I32Const(0), W::I32Const(width as i32), W::Call(call)]);
    }
    Ok(())
}

fn text<R: Read + Seek>(
    class: u32,
    chars: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (array, len, index, unit, total) = (2, 3, 4, 5, 6);
    let bytes = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let method = if chars { "writeChars" } else { "writeBytes" };
    text_nonnull(method, 1, linker, code);
    field(string, 0, 1, code);
    code.extend([
        W::LocalTee(array),
        cast(bytes),
        W::ArrayLen,
        W::LocalSet(len),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(len),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(array),
        cast(bytes),
        W::LocalGet(index),
        W::ArrayGetU(bytes),
    ]);
    if chars {
        code.extend([W::I64ExtendI32U, W::LocalSet(unit)]);
        write_scalar(class, 2, unit, linker, code)?;
    } else {
        code.push(W::LocalSet(total));
        field(class, OUT, 0, code);
        code.extend([
            W::LocalGet(total),
            W::I32Extend8S,
            W::Call(virtual_call(OUTPUT, "write", BYTE, linker)?),
        ]);
    }
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    count(
        class,
        total,
        [W::LocalGet(len), W::I32Const(i32::from(chars)), W::I32Shl],
        code,
    );
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I64,
        ValType::I32,
    ])
}

fn text_nonnull<R: Read + Seek>(
    method: &str,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let parameter = match linker.classes.target_release() {
        8 | 11 => return nonnull(local, linker, code),
        17 => "<parameter1>",
        _ if method == "writeUTF" => "str",
        _ => "s",
    };
    let message = format!(r#"Cannot invoke "String.length()" because "{parameter}" is null"#);
    let message = concat::word(&message, linker);
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(message),
        code,
    );
    code.push(W::End);
}

fn count(
    class: u32,
    temp: u32,
    amount: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    let mut value = Vec::new();
    field(class, WRITTEN, 0, &mut value);
    value.extend(amount);
    value.extend([
        W::I32Add,
        W::LocalTee(temp),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(i32::MAX),
        W::Else,
        W::LocalGet(temp),
        W::End,
    ]);
    store(class, WRITTEN, value, code);
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn store(
    class: u32,
    index: u32,
    value: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(value);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: index,
    });
}
