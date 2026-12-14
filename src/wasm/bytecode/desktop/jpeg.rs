//! JPEG table values for the standard Image I/O plugin.
mod tables;
use super::*;
use crate::wasm::bytecode::documents::{cast, field};

pub(in crate::wasm::bytecode) const QUANT: Builtin = Builtin::Desktop(JPEGQTable);
pub(in crate::wasm::bytecode) const HUFF: Builtin = Builtin::Desktop(JPEGHuffmanTable);
pub(in crate::wasm::bytecode) const Q_NAMES: &[&str] = &[
    "K1Luminance",
    "K1Div2Luminance",
    "K2Chrominance",
    "K2Div2Chrominance",
];
pub(in crate::wasm::bytecode) const H_NAMES: &[&str] = &[
    "StdDCLuminance",
    "StdDCChrominance",
    "StdACLuminance",
    "StdACChrominance",
];

pub(in crate::wasm::bytecode) fn constant<R: Read + Seek>(
    owner: Builtin,
    ordinal: usize,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.builtin_instance(owner);
    if owner == QUANT {
        let array = linker.classes.load("[I")?;
        for value in tables::QUANTIZATION[ordinal / 2] {
            code.push(W::I32Const(i32::from(if ordinal % 2 == 1 {
                value.div_ceil(2)
            } else {
                value
            })));
        }
        code.push(W::ArrayNewFixed {
            array_type_index: array,
            array_size: 64,
        });
    } else {
        let array = linker.classes.load("[S")?;
        let (lengths, values) = tables::HUFFMAN[ordinal];
        for data in [lengths, values] {
            code.extend(data.iter().map(|&v| W::I32Const(i32::from(v))));
            code.push(W::ArrayNewFixed {
                array_type_index: array,
                array_size: data.len() as u32,
            });
        }
    }
    code.push(W::StructNew(class));
    Ok(())
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    InitQ,
    InitH,
    Copy(u32),
    Scale,
    Text(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class,name,descriptor=>Self;
        (JPEGQTable, "<init>", "([I)V") => Self::InitQ,
        (JPEGQTable, "getTable", "()[I") => Self::Copy(0),
        (JPEGQTable, "getScaledInstance", "(FZ)Ljavax/imageio/plugins/jpeg/JPEGQTable;") => Self::Scale,
        (JPEGQTable, "toString", STRING) => Self::Text(true),
        (JPEGHuffmanTable, "<init>", "([S[S)V") => Self::InitH,
        (JPEGHuffmanTable, "getLengths", "()[S") => Self::Copy(0),
        (JPEGHuffmanTable, "getValues", "()[S") => Self::Copy(1),
        (JPEGHuffmanTable, "toString", STRING) => Self::Text(false),
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::InitQ => {
                let array = linker.classes.load("[I")?;
                code.extend([W::LocalGet(1), W::RefIsNull]);
                reject("table must not be null.", linker, code);
                code.extend([
                    W::LocalGet(1),
                    cast(array),
                    W::ArrayLen,
                    W::I32Const(64),
                    W::I32Ne,
                ]);
                reject("table.length != 64", linker, code);
                store_copy(class, 0, linker, code);
            }
            Self::InitH => return huffman(class, linker, code),
            Self::Copy(index) => {
                field(class, index, 0, code);
                code.push(W::Call(linker.object_clone()));
            }
            Self::Scale => return scale(class, linker, code),
            Self::Text(quant) => return text(class, quant, linker, code),
        }
        Ok(vec![])
    }
}

fn store_copy<R: Read + Seek>(
    class: u32,
    index: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(index + 1),
        W::Call(linker.object_clone()),
        W::StructSet {
            struct_type_index: class,
            field_index: index,
        },
    ]);
}

fn reject<R: Read + Seek>(message: &str, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        literal(message, linker),
        code,
    );
    code.push(W::End);
}

// Called only on nonempty arrays checked by the constructors.
fn begin(index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Const(0),
        W::LocalSet(index),
        W::Loop(BlockType::Empty),
    ]);
}
fn end(index: u32, local: u32, array: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(index),
        W::LocalGet(local),
        cast(array),
        W::ArrayLen,
        W::I32LtU,
        W::BrIf(0),
        W::End,
    ]);
}

fn huffman<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[S")?;
    let integer = static_call(
        class,
        Builtin::String,
        "valueOf",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    for (local, limit) in [(1, 16), (2, 256)] {
        code.extend([W::LocalGet(local), W::RefIsNull]);
        reject("Illegal lengths or values", linker, code);
        code.extend([
            W::LocalGet(local),
            cast(array),
            W::ArrayLen,
            W::I32Const(1),
            W::I32Sub,
            W::I32Const(limit),
            W::I32GeU,
        ]);
        reject("Illegal lengths or values", linker, code);
    }
    const INDEX: u32 = 3;
    const SUM: u32 = 4;
    const MESSAGE: u32 = 5;
    for (local, prefix) in [(1, "lengths["), (2, "values[")] {
        begin(INDEX, code);
        code.extend([
            W::LocalGet(local),
            cast(array),
            W::LocalGet(INDEX),
            W::ArrayGetS(array),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
            literal(prefix, linker),
            W::LocalGet(INDEX),
            W::Call(integer),
            literal("] < 0", linker),
            W::Call(linker.concatenate_strings(3)),
            W::LocalSet(MESSAGE),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::LocalGet(MESSAGE),
            code,
        );
        code.push(W::End);
        if local == 1 {
            code.extend([
                W::LocalGet(SUM),
                W::LocalGet(local),
                cast(array),
                W::LocalGet(INDEX),
                W::ArrayGetS(array),
                W::I32Add,
                W::LocalSet(SUM),
            ]);
        }
        end(INDEX, local, array, code);
    }
    // OpenJDK checks the total number of symbols, without constructing a code tree.
    code.extend([
        W::LocalGet(SUM),
        W::LocalGet(2),
        cast(array),
        W::ArrayLen,
        W::I32Ne,
    ]);
    reject(
        "lengths do not correspond to length of value table",
        linker,
        code,
    );
    store_copy(class, 0, linker, code);
    store_copy(class, 1, linker, code);
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD])
}

fn scale<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let array = linker.classes.load("[I")?;
    const OUTPUT: u32 = 3;
    const INDEX: u32 = 4;
    field(class, 0, 0, code);
    code.extend([W::Call(linker.object_clone()), W::LocalSet(OUTPUT)]);
    begin(INDEX, code);
    code.extend([
        W::LocalGet(OUTPUT),
        cast(array),
        W::LocalGet(INDEX),
        W::LocalGet(OUTPUT),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::F32ConvertI32S,
        W::LocalGet(1),
        W::F32Mul,
        W::F32Const(0.5f32.into()),
        W::F32Add,
        W::F32Const(255.0f32.into()),
        W::F32Const(32767.0f32.into()),
        W::LocalGet(2),
        W::Select,
        W::F32Min,
        W::I32TruncSatF32S,
        W::LocalTee(5),
        W::I32Const(1),
        W::LocalGet(5),
        W::I32Const(1),
        W::I32GtS,
        W::Select,
        W::ArraySet(array),
    ]);
    end(INDEX, OUTPUT, array, code);
    code.extend([W::LocalGet(OUTPUT), W::StructNew(class)]);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
}

fn text<R: Read + Seek>(
    class: u32,
    quant: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const BUILDER: u32 = 1;
    const LINE: u32 = 2;
    const DATA: u32 = 3;
    const INDEX: u32 = 4;
    let array = linker.classes.load(if quant { "[I" } else { "[S" })?;
    let property = static_call(
        class,
        Builtin::System,
        "getProperty",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    let append = virtual_call(
        Builtin::StringBuilder,
        "append",
        "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
        linker,
    )?;
    let number = virtual_call(
        Builtin::StringBuilder,
        "append",
        "(I)Ljava/lang/StringBuilder;",
        linker,
    )?;
    let finish = virtual_call(Builtin::StringBuilder, "toString", STRING, linker)?;
    code.extend([
        literal("line.separator", linker),
        literal("\n", linker),
        W::Call(property),
        W::LocalSet(LINE),
    ]);
    crate::wasm::bytecode::formatter::new_builder(class, BUILDER, linker, code)?;
    code.extend([
        literal(
            if quant {
                "JPEGQTable:"
            } else {
                "JPEGHuffmanTable"
            },
            linker,
        ),
        W::Call(append),
        W::Drop,
    ]);
    for i in 0..if quant { 1 } else { 2 } {
        field(class, i, 0, code);
        code.extend([
            W::LocalSet(DATA),
            W::LocalGet(BUILDER),
            W::LocalGet(LINE),
            W::Call(append),
        ]);
        if !quant {
            code.extend([
                literal(if i == 0 { "lengths:" } else { "values:" }, linker),
                W::Call(append),
            ]);
        }
        code.push(W::Drop);
        begin(INDEX, code);
        code.push(W::LocalGet(BUILDER));
        if quant {
            code.extend([
                W::LocalGet(INDEX),
                W::I32Const(7),
                W::I32And,
                W::I32Eqz,
                W::If(BlockType::Result(PAYLOAD)),
                literal("\t", linker),
                W::Else,
                literal(" ", linker),
                W::End,
            ]);
        } else {
            code.push(literal(" ", linker));
        }
        code.extend([
            W::Call(append),
            W::LocalGet(DATA),
            cast(array),
            W::LocalGet(INDEX),
            if quant {
                W::ArrayGet(array)
            } else {
                W::ArrayGetS(array)
            },
            W::Call(number),
            W::Drop,
        ]);
        if quant {
            code.extend([
                W::LocalGet(INDEX),
                W::I32Const(7),
                W::I32And,
                W::I32Const(7),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(BUILDER),
                W::LocalGet(LINE),
                W::Call(append),
                W::Drop,
                W::End,
            ]);
        }
        end(INDEX, DATA, array, code);
    }
    code.extend([W::LocalGet(BUILDER), W::Call(finish)]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}
