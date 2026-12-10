//! Binary reads layered over the Java InputStream delegation rules.

mod line;
pub(in crate::wasm::bytecode) mod pushback;
mod utf;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{FINAL, MethodRef, PUBLIC, STATIC};

use super::{
    super::{
        Body,
        documents::{self, field, nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        link::Linker,
    },
    filter::IN,
};

pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[PAYLOAD, PAYLOAD, PAYLOAD];
pub(in crate::wasm::bytecode) const DATA_INPUT: Builtin =
    Builtin::Document(documents::Class::DataInput);
const STREAM: Builtin = Builtin::DataInputStream;
const SOURCE: Builtin = Builtin::InputStream;
const INITIALIZE: &str = "(Ljava/io/InputStream;)V";
const STRING: &str = "()Ljava/lang/String;";
const SINGLE: &str = "()I";
const READ: &str = "([BII)I";
const FULLY: &str = "([BII)V";
const UTF: &str = "(Ljava/io/DataInput;)Ljava/lang/String;";
const SCRATCH: u32 = IN + 1;
const UTF_BUFFER: u32 = SCRATCH + 1;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Scalar {
    Boolean,
    Byte,
    UnsignedByte,
    Short,
    UnsignedShort,
    Char,
    Int,
    Long,
    Float,
    Double,
}

impl Scalar {
    fn width(self) -> u32 {
        match self {
            Self::Boolean | Self::Byte | Self::UnsignedByte => 1,
            Self::Short | Self::UnsignedShort | Self::Char => 2,
            Self::Int | Self::Float => 4,
            Self::Long | Self::Double => 8,
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Read { range: bool, fully: bool },
    Skip,
    Scalar(Scalar),
    Line,
    Utf { instance: bool },
}

impl Method {
    const METHODS: &[(&str, &str, Self)] = &[
        ("<init>", INITIALIZE, Self::Init),
        (
            "read",
            "([B)I",
            Self::Read {
                range: false,
                fully: false,
            },
        ),
        (
            "read",
            READ,
            Self::Read {
                range: true,
                fully: false,
            },
        ),
        (
            "readFully",
            "([B)V",
            Self::Read {
                range: false,
                fully: true,
            },
        ),
        (
            "readFully",
            FULLY,
            Self::Read {
                range: true,
                fully: true,
            },
        ),
        ("skipBytes", "(I)I", Self::Skip),
        ("readBoolean", "()Z", Self::Scalar(Scalar::Boolean)),
        ("readByte", "()B", Self::Scalar(Scalar::Byte)),
        (
            "readUnsignedByte",
            SINGLE,
            Self::Scalar(Scalar::UnsignedByte),
        ),
        ("readShort", "()S", Self::Scalar(Scalar::Short)),
        (
            "readUnsignedShort",
            SINGLE,
            Self::Scalar(Scalar::UnsignedShort),
        ),
        ("readChar", "()C", Self::Scalar(Scalar::Char)),
        ("readInt", SINGLE, Self::Scalar(Scalar::Int)),
        ("readLong", "()J", Self::Scalar(Scalar::Long)),
        ("readFloat", "()F", Self::Scalar(Scalar::Float)),
        ("readDouble", "()D", Self::Scalar(Scalar::Double)),
        ("readLine", STRING, Self::Line),
        ("readUTF", STRING, Self::Utf { instance: true }),
        ("readUTF", UTF, Self::Utf { instance: false }),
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

    pub fn flags(self) -> u16 {
        PUBLIC
            | match self {
                Self::Init => 0,
                Self::Utf { instance: false } => FINAL | STATIC,
                _ => FINAL,
            }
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
                store(class, 0, IN, [W::LocalGet(1)], &mut code);
                store(
                    class,
                    0,
                    SCRATCH,
                    [W::I32Const(8), W::ArrayNewDefault(bytes)],
                    &mut code,
                );
                store(
                    class,
                    0,
                    UTF_BUFFER,
                    [
                        W::I32Const(if linker.classes.target_release() < 21 {
                            80
                        } else {
                            0
                        }),
                        W::ArrayNewDefault(bytes),
                    ],
                    &mut code,
                );
                vec![]
            }
            Self::Read {
                range: true,
                fully: true,
            } => read_fully(class, linker, &mut code)?,
            Self::Read { range, fully } => read(class, range, fully, linker, &mut code)?,
            Self::Skip => skip(class, linker, &mut code)?,
            Self::Scalar(kind) => scalar(
                class,
                STREAM,
                Some(IN),
                SCRATCH,
                kind,
                true,
                linker,
                &mut code,
            )?,
            Self::Line => line::read_line(class, linker, &mut code)?,
            Self::Utf { instance: true } => {
                code.push(W::LocalGet(0));
                code.push(W::Call(linker.call(
                    class,
                    &MethodRef {
                        class: STREAM.name().into(),
                        name: "readUTF".into(),
                        descriptor: UTF.into(),
                    },
                    false,
                )?));
                vec![]
            }
            Self::Utf { instance: false } => utf::read_utf(class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn read<R: Read + Seek>(
    class: u32,
    range: bool,
    fully: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if fully {
        code.push(W::LocalGet(0));
    } else {
        field(class, IN, 0, code);
    }
    code.push(W::LocalGet(1));
    if range {
        code.extend([W::LocalGet(2), W::LocalGet(3)]);
    } else {
        let bytes = linker.classes.load("[B")?;
        nonnull(1, linker, code);
        code.extend([W::I32Const(0), W::LocalGet(1), cast(bytes), W::ArrayLen]);
    }
    let target = if fully {
        virtual_call(STREAM, "readFully", FULLY, linker)?
    } else {
        virtual_call(SOURCE, "read", READ, linker)?
    };
    code.push(W::Call(target));
    Ok(vec![])
}

fn read_fully<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (used, progress) = (4, 5);
    if linker.classes.target_release() >= 17 {
        let bytes = linker.classes.load("[B")?;
        nonnull(1, linker, code);
        let bounds = MethodRef {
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
            W::Call(linker.call(class, &bounds, false)?),
            W::Drop,
        ]);
    } else {
        code.extend([W::LocalGet(3), W::I32Const(0), W::I32LtS]);
        reject(Builtin::IndexOutOfBoundsException, linker, code);
    }
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(used),
        W::LocalGet(3),
        W::I32GeS,
        W::BrIf(1),
    ]);
    field(class, IN, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(used),
        W::I32Add,
        W::LocalGet(3),
        W::LocalGet(used),
        W::I32Sub,
        W::Call(virtual_call(SOURCE, "read", READ, linker)?),
        W::LocalTee(progress),
        W::I32Const(0),
        W::I32LtS,
    ]);
    reject(Builtin::EOFException, linker, code);
    code.extend([
        W::LocalGet(used),
        W::LocalGet(progress),
        W::I32Add,
        W::LocalSet(used),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(vec![ValType::I32, ValType::I32])
}

fn skip<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (used, progress) = (2, 3);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(used),
        W::LocalGet(1),
        W::I32GeS,
        W::BrIf(1),
    ]);
    field(class, IN, 0, code);
    code.extend([
        W::LocalGet(1),
        W::LocalGet(used),
        W::I32Sub,
        W::I64ExtendI32S,
        W::Call(virtual_call(SOURCE, "skip", "(J)J", linker)?),
        W::I32WrapI64,
        W::LocalTee(progress),
        W::I32Const(0),
        W::I32LeS,
        W::BrIf(1),
        W::LocalGet(used),
        W::LocalGet(progress),
        W::I32Add,
        W::LocalSet(used),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(used),
    ]);
    Ok(vec![ValType::I32, ValType::I32])
}

pub(in crate::wasm::bytecode) fn scalar<R: Read + Seek>(
    class: u32,
    owner: Builtin,
    input_field: Option<u32>,
    scratch: u32,
    kind: Scalar,
    always_bulk_long: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use Scalar::*;
    let width = kind.width();
    let locals =
        if width == 8 && always_bulk_long || width > 1 && linker.classes.target_release() >= 21 {
            let bytes = linker.classes.load("[B")?;
            code.push(W::LocalGet(0));
            field(class, scratch, 0, code);
            code.extend([
                W::LocalTee(1),
                W::I32Const(0),
                W::I32Const(width as i32),
                W::Call(virtual_call(owner, "readFully", FULLY, linker)?),
            ]);
            for index in 0..width {
                code.extend([
                    W::LocalGet(1),
                    cast(bytes),
                    W::I32Const(index as i32),
                    W::ArrayGetU(bytes),
                ]);
                let shift = (width - 1 - index) * 8;
                if width == 8 {
                    code.extend([W::I64ExtendI32U, W::I64Const(i64::from(shift)), W::I64Shl]);
                } else {
                    code.extend([W::I32Const(shift as i32), W::I32Shl]);
                }
                if index != 0 {
                    code.push(if width == 8 { W::I64Or } else { W::I32Or });
                }
            }
            vec![PAYLOAD]
        } else {
            read_individual(class, owner, input_field, width, linker, code)?
        };
    match kind {
        Boolean => code.extend([W::I32Eqz, W::I32Eqz]),
        Byte => code.push(W::I32Extend8S),
        Short => code.push(W::I32Extend16S),
        Char => code.extend([W::I32Const(65535), W::I32And]),
        Float => code.push(W::F32ReinterpretI32),
        Double => code.push(W::F64ReinterpretI64),
        _ => {}
    }
    Ok(locals)
}

fn read_individual<R: Read + Seek>(
    class: u32,
    owner: Builtin,
    input_field: Option<u32>,
    width: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let read = virtual_call(
        if input_field.is_some() { SOURCE } else { owner },
        "read",
        SINGLE,
        linker,
    )?;
    let mut locals = vec![ValType::I32; width as usize];
    // In the older scalar implementation, all byte reads precede the EOF test.
    // Keep the cached stream reference on releases where OpenJDK uses it.
    let cached = input_field.filter(|_| width > 1 && linker.classes.target_release() >= 17);
    if let Some(input_field) = cached {
        field(class, input_field, 0, code);
        code.push(W::LocalSet(width + 1));
        locals.push(PAYLOAD);
    }
    for local in 1..=width {
        if cached.is_some() {
            code.push(W::LocalGet(width + 1));
        } else if let Some(input_field) = input_field {
            field(class, input_field, 0, code);
        } else {
            code.push(W::LocalGet(0));
        }
        code.extend([W::Call(read), W::LocalSet(local)]);
    }
    for local in 1..=width {
        code.push(W::LocalGet(local));
        if local > 1 {
            code.push(W::I32Or);
        }
    }
    code.extend([W::I32Const(0), W::I32LtS]);
    reject(Builtin::EOFException, linker, code);
    for local in 1..=width {
        code.extend([
            W::LocalGet(local),
            W::I32Const(((width - local) * 8) as i32),
            W::I32Shl,
        ]);
        if local > 1 {
            code.push(W::I32Add);
        }
    }
    Ok(locals)
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn store(
    class: u32,
    object: u32,
    index: u32,
    value: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(object), cast(class)]);
    code.extend(value);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: index,
    });
}

fn reject<R: Read + Seek>(error: Builtin, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    code.extend(exceptions::throw_new(linker.exception(error)));
    code.push(W::End);
}
