//! Integral buffer comparisons and transfers in logical element order.

use super::*;
use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{
    builder::TextBuilder, classes::OBJECT, concat::word, documents::virtual_call, nio::nonnull,
};
use wasm_encoder::HeapType;

const STRING: &str = "()Ljava/lang/String;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Operation {
    Equals,
    Compare { bridge: bool },
    Mismatch,
    Hash,
    Text,
    PutBuffer { indexed: bool },
}

impl Operation {
    pub(super) fn since(self) -> u16 {
        match self {
            Self::Mismatch => 11,
            Self::PutBuffer { indexed: true } => 16,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        kind: Kind,
        layout: Layout,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> anyhow::Result<Vec<ValType>> {
        match self {
            Self::Equals | Self::Compare { .. } | Self::Mismatch => {
                compare(self, kind, layout, linker, code)
            }
            Self::Hash => hash(kind, layout, linker, code),
            Self::Text => text(layout, linker, code),
            Self::PutBuffer { indexed } => buffer(kind, layout, indexed, linker, code),
        }
    }
}

fn compare<R: Read + Seek>(
    operation: Operation,
    kind: Kind,
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> anyhow::Result<Vec<ValType>> {
    const LEFT: u32 = 2;
    const RIGHT: u32 = 3;
    const INDEX: u32 = 4;
    const LEFT_VALUE: u32 = 5;
    const RIGHT_VALUE: u32 = 6;
    if matches!(operation, Operation::Equals) {
        let class = linker.classes.load_builtin(kind.builtin());
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::RefEq,
            W::If(BlockType::Empty),
            W::I32Const(1),
            W::Return,
            W::End,
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(class)),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    } else {
        if matches!(operation, Operation::Compare { bridge: true }) {
            let class = linker.classes.load_builtin(kind.builtin());
            code.push(W::LocalGet(1));
            linker.checked_cast(class, 1, code);
            code.push(W::Drop);
        }
        nonnull(1, linker, code);
    }
    layout.remaining(0, code);
    code.push(W::LocalSet(LEFT));
    layout.remaining(1, code);
    code.push(W::LocalSet(RIGHT));
    if matches!(operation, Operation::Equals) {
        code.extend([
            W::LocalGet(LEFT),
            W::LocalGet(RIGHT),
            W::I32Ne,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
    }
    let get = virtual_call(kind.builtin(), "get", kind.indexed_get(), linker)?;
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LEFT),
        W::I32GeU,
        W::LocalGet(INDEX),
        W::LocalGet(RIGHT),
        W::I32GeU,
        W::I32Or,
        W::BrIf(1),
    ]);
    for (object, slot) in [(0, LEFT_VALUE), (1, RIGHT_VALUE)] {
        code.push(W::LocalGet(object));
        layout.get(object, POSITION, code);
        code.extend([
            W::LocalGet(INDEX),
            W::I32Add,
            W::Call(get),
            W::LocalSet(slot),
        ]);
    }
    code.extend([
        W::LocalGet(LEFT_VALUE),
        W::LocalGet(RIGHT_VALUE),
        match kind {
            Kind::Int => W::I32Ne,
            Kind::Long => W::I64Ne,
        },
        W::If(BlockType::Empty),
    ]);
    match operation {
        Operation::Equals => code.push(W::I32Const(0)),
        Operation::Compare { .. } => code.extend([
            W::I32Const(-1),
            W::I32Const(1),
            W::LocalGet(LEFT_VALUE),
            W::LocalGet(RIGHT_VALUE),
            match kind {
                Kind::Int => W::I32LtS,
                Kind::Long => W::I64LtS,
            },
            W::Select,
        ]),
        Operation::Mismatch => code.push(W::LocalGet(INDEX)),
        _ => unreachable!("buffer comparison"),
    }
    code.extend([
        W::Return,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    match operation {
        Operation::Equals => code.push(W::I32Const(1)),
        Operation::Compare { .. } => {
            code.extend([W::LocalGet(LEFT), W::LocalGet(RIGHT), W::I32Sub])
        }
        Operation::Mismatch => code.extend([
            W::I32Const(-1),
            W::LocalGet(INDEX),
            W::LocalGet(LEFT),
            W::LocalGet(RIGHT),
            W::I32Eq,
            W::Select,
        ]),
        _ => unreachable!("buffer comparison"),
    }
    Ok(vec![
        ValType::I32,
        ValType::I32,
        ValType::I32,
        kind.value(),
        kind.value(),
    ])
}

fn hash<R: Read + Seek>(
    kind: Kind,
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> anyhow::Result<Vec<ValType>> {
    let get = virtual_call(kind.builtin(), "get", kind.indexed_get(), linker)?;
    layout.get(0, LIMIT, code);
    code.extend([
        W::LocalSet(1),
        W::I32Const(1),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(1),
    ]);
    layout.get(0, POSITION, code);
    code.extend([
        W::I32LeU,
        W::BrIf(1),
        W::LocalGet(2),
        W::I32Const(31),
        W::I32Mul,
        W::LocalGet(0),
        W::LocalGet(1),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(1),
        W::Call(get),
    ]);
    if matches!(kind, Kind::Long) {
        code.push(W::I32WrapI64);
    }
    code.extend([
        W::I32Add,
        W::LocalSet(2),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(2),
    ]);
    Ok(vec![ValType::I32; 2])
}

fn text<R: Read + Seek>(
    layout: Layout,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> anyhow::Result<Vec<ValType>> {
    let get_class = virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", linker)?;
    let class_name = virtual_call(Builtin::Class, "getName", STRING, linker)?;
    let convert = linker.call(
        OBJECT,
        &MethodRef {
            class: Builtin::String.name().to_owned(),
            name: "valueOf".into(),
            descriptor: "(I)Ljava/lang/String;".into(),
        },
        false,
    )?;
    let builder = TextBuilder::start(1, linker, code)?;
    builder.append(
        [W::LocalGet(0), W::Call(get_class), W::Call(class_name)],
        code,
    );
    for (prefix, field) in [("[pos=", POSITION), (" lim=", LIMIT), (" cap=", CAPACITY)] {
        builder.append([W::Call(word(prefix, linker))], code);
        let mut value = Vec::new();
        layout.get(0, field, &mut value);
        value.push(W::Call(convert));
        builder.append(value, code);
    }
    builder.append([W::Call(word("]", linker))], code);
    builder.finish(code);
    Ok(vec![super::super::PAYLOAD])
}

fn buffer<R: Read + Seek>(
    kind: Kind,
    layout: Layout,
    indexed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> anyhow::Result<Vec<ValType>> {
    let (source, target_index, source_index, count) =
        if indexed { (2, 1, 3, 4) } else { (1, 2, 3, 4) };
    const SPARE: u32 = 5;
    const BACKWARD: u32 = 6;
    const OFFSET_IN_COPY: u32 = 7;
    // The heap read-only subclass overrides both transfer overloads.
    layout.flag(0, BYTE_BACKED | READ_ONLY, code);
    code.extend([W::I32Const(READ_ONLY), W::I32Eq]);
    reject(Builtin::ReadOnlyBufferException, linker, code);
    if indexed {
        layout.get(0, LIMIT, code);
        code.push(W::LocalSet(SPARE));
        check_range(target_index, count, SPARE, linker, code);
        nonnull(source, linker, code);
        layout.get(source, LIMIT, code);
        code.push(W::LocalSet(SPARE));
        check_range(source_index, count, SPARE, linker, code);
        layout.require_writable(0, linker, code);
    } else {
        code.extend([W::LocalGet(0), W::LocalGet(source), W::RefEq]);
        reject(Builtin::IllegalArgumentException, linker, code);
        layout.require_writable(0, linker, code);
        nonnull(source, linker, code);
        layout.remaining(source, code);
        code.push(W::LocalTee(count));
        layout.remaining(0, code);
        code.push(W::I32GtU);
        reject(Builtin::BufferOverflowException, linker, code);
        layout.get(0, POSITION, code);
        code.push(W::LocalSet(target_index));
        layout.get(source, POSITION, code);
        code.push(W::LocalSet(source_index));
    }

    let bytes = linker.classes.load("[B")?;
    let get = virtual_call(kind.builtin(), "get", kind.indexed_get(), linker)?;
    let put = virtual_call(kind.builtin(), "put", kind.indexed_put(), linker)?;
    // The two equal-format cases can use Wasm's overlap-safe array.copy.
    layout.flag(0, BYTE_BACKED | LITTLE_ENDIAN, code);
    layout.flag(source, BYTE_BACKED | LITTLE_ENDIAN, code);
    code.extend([W::I32Eq, W::If(BlockType::Empty)]);
    layout.flag(0, BYTE_BACKED, code);
    code.push(W::If(BlockType::Empty));
    byte_array_operand(kind, layout, 0, target_index, bytes, code);
    byte_array_operand(kind, layout, source, source_index, bytes, code);
    code.extend([
        W::LocalGet(count),
        W::I32Const(kind.width()),
        W::I32Mul,
        W::ArrayCopy {
            array_type_index_dst: bytes,
            array_type_index_src: bytes,
        },
        W::Else,
    ]);
    layout.contents(0, code);
    layout.address(0, target_index, code);
    layout.contents(source, code);
    layout.address(source, source_index, code);
    code.extend([W::LocalGet(count), layout.copy(), W::End, W::Else]);

    // For different formats, copy logical values. An overlapping target at a higher
    // byte address needs backwards iteration even if the views are unaligned.
    layout.get(0, CONTENT, code);
    layout.get(source, CONTENT, code);
    code.extend([W::RefEq, W::If(BlockType::Empty)]);
    byte_address(kind, layout, 0, target_index, code);
    byte_address(kind, layout, source, source_index, code);
    code.extend([W::I32GtU, W::LocalSet(BACKWARD), W::End]);
    code.extend([
        W::I32Const(0),
        W::LocalSet(SPARE),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(SPARE),
        W::LocalGet(count),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(count),
        W::I32Const(1),
        W::I32Sub,
        W::LocalGet(SPARE),
        W::I32Sub,
        W::LocalGet(SPARE),
        W::LocalGet(BACKWARD),
        W::Select,
        W::LocalSet(OFFSET_IN_COPY),
        W::LocalGet(0),
        W::LocalGet(target_index),
        W::LocalGet(OFFSET_IN_COPY),
        W::I32Add,
        W::LocalGet(source),
        W::LocalGet(source_index),
        W::LocalGet(OFFSET_IN_COPY),
        W::I32Add,
        W::Call(get),
        W::Call(put),
        W::Drop,
        W::LocalGet(SPARE),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(SPARE),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    if !indexed {
        advance(layout, 0, W::LocalGet(count), code);
        advance(layout, source, W::LocalGet(count), code);
    }
    code.push(W::LocalGet(0));
    Ok(vec![ValType::I32; if indexed { 3 } else { 6 }])
}

fn byte_array_operand(
    kind: Kind,
    layout: Layout,
    object: u32,
    index: u32,
    bytes: u32,
    code: &mut Vec<W<'static>>,
) {
    layout.get(object, CONTENT, code);
    code.push(cast(bytes));
    byte_address(kind, layout, object, index, code);
}

fn byte_address(kind: Kind, layout: Layout, object: u32, index: u32, code: &mut Vec<W<'static>>) {
    layout.get(object, OFFSET, code);
    code.extend([
        W::LocalGet(index),
        W::I32Const(kind.width()),
        W::I32Mul,
        W::I32Add,
    ]);
}
