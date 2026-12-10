//! Lazy JSON-P views over one parser's current container or root sequence.

use super::*;
use crate::wasm::bytecode::{collections, sam, streams};

const PARSER: Builtin = Builtin::Document(JsonParser);
const VIEW: Class = Class::JsonParserView;
const ENTRY: Builtin = Builtin::Collections(collections::Class::SimpleImmutableEntry);
const STREAM_SUPPORT: Builtin = Builtin::Streams(streams::Class::StreamSupport);
const STREAM: &str = "()Ljava/util/stream/Stream;";
const FROM_SPLITERATOR: &str = "(Ljava/util/Spliterator;Z)Ljava/util/stream/Stream;";
const GET_VALUE: &str = "()Ljakarta/json/JsonValue;";
const ADVANCE: &str = "(Ljava/util/function/Consumer;)Z";
const CURSOR: u32 = 0;
const MODE: u32 = 1;
const ORIGIN: u32 = 2;
const DONE: u32 = 3;

pub(in crate::wasm::bytecode::documents) const FIELDS: &[ValType] =
    &[PAYLOAD, ValType::I32, ValType::I64, ValType::I32];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode::documents) enum Method {
    Open(i32),
    Advance,
    Split,
    Estimate,
    Flags,
}

impl Method {
    runtime_methods! {
        [pub(in crate::wasm::bytecode::documents) fn] class, name, descriptor => Self;
        (JsonParserImpl, "getArrayStream", STREAM) => Self::Open(abi::START_ARRAY),
        (JsonParserImpl, "getObjectStream", STREAM) => Self::Open(abi::START_OBJECT),
        (JsonParserImpl, "getValueStream", STREAM) => Self::Open(abi::ANY_VALUE),
        (VIEW, "tryAdvance", ADVANCE) => Self::Advance,
        (VIEW, "trySplit", "()Ljava/util/Spliterator;") => Self::Split,
        (VIEW, "estimateSize", "()J") => Self::Estimate,
        (VIEW, "characteristics", "()I") => Self::Flags,
    }

    pub(in crate::wasm::bytecode::documents) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Open(mode) => open(class, mode, linker, code),
            Self::Advance => next(class, linker, code),
            Self::Split => {
                code.push(W::RefNull(NULL_REF));
                Ok(Vec::new())
            }
            Self::Estimate => {
                code.push(W::I64Const(i64::MAX));
                Ok(Vec::new())
            }
            Self::Flags => {
                code.push(W::I32Const(0x10)); // Spliterator.ORDERED
                Ok(Vec::new())
            }
        }
    }
}

fn open<R: Read + Seek>(
    class: u32,
    mode: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ANCHOR: u32 = 1;
    field(class, CLOSED, 0, code);
    code.push(W::If(BlockType::Empty));
    throw(Builtin::IllegalStateException, linker, code);
    code.push(W::End);
    if mode != abi::ANY_VALUE {
        state(class, code);
        code.extend([
            W::I32Const(abi::CURRENT),
            W::Call(linker.import(Import::JsonParserStep)),
            W::I32Const(mode),
            W::I32Ne,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::IllegalStateException, linker, code);
        code.push(W::End);
    }
    state(class, code);
    code.extend([
        W::Call(linker.import(Import::JsonParserContext)),
        W::LocalSet(ANCHOR),
        W::I32Const(mode),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalStateException, linker, code);
    let stream = MethodRef {
        class: STREAM_SUPPORT.name().into(),
        name: "stream".into(),
        descriptor: FROM_SPLITERATOR.into(),
    };
    code.extend([
        W::End,
        W::LocalGet(0),
        W::I32Const(mode),
        W::LocalGet(ANCHOR),
        W::I32Const(0),
        W::StructNew(instance(VIEW, linker)),
        W::I32Const(0),
        W::Call(linker.call(class, &stream, false)?),
    ]);
    Ok(vec![ValType::I64])
}

fn next<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const READER: u32 = 2;
    const KIND: u32 = 3;
    const COUNT: u32 = 4;
    const CAUSE: u32 = 5;
    const ANCHOR: u32 = 6;
    const VALUE: u32 = 7;
    const KEY: u32 = 8;
    let parser = linker
        .classes
        .load_builtin(Builtin::Document(JsonParserImpl));
    let get_value = virtual_call(PARSER, "getValue", GET_VALUE, linker)?;
    let accept = virtual_call(
        Builtin::Sam(sam::CONSUMER),
        "accept",
        "(Ljava/lang/Object;)V",
        linker,
    )?;

    nonnull(1, linker, code);
    field(class, DONE, 0, code);
    code.extend([W::If(BlockType::Empty), W::I32Const(0), W::Return, W::End]);
    field(class, CURSOR, 0, code);
    code.push(W::LocalSet(READER));
    field(parser, CLOSED, READER, code);
    code.push(W::If(BlockType::Empty));
    throw(Builtin::IllegalStateException, linker, code);
    code.push(W::End);

    state_at(parser, READER, code);
    code.extend([
        W::Call(linker.import(Import::JsonParserContext)),
        W::LocalSet(ANCHOR),
    ]);
    field(class, MODE, 0, code);
    code.extend([W::I32Ne, W::LocalGet(ANCHOR)]);
    field(class, ORIGIN, 0, code);
    code.extend([W::I64Ne, W::I32Or, W::If(BlockType::Empty)]);
    finish(class, code);
    code.push(W::End);

    let mut step = Vec::new();
    field(class, MODE, 0, &mut step);
    step.extend([
        W::I32Eqz,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(abi::NEXT_ROOT),
        W::Else,
        W::I32Const(abi::NEXT),
        W::End,
        W::Call(linker.import(Import::JsonParserStep)),
    ]);
    drive(parser, [READER, KIND, COUNT, CAUSE], step, linker, code)?;
    code.extend([
        W::LocalGet(KIND),
        W::I32Eqz,
        W::LocalGet(KIND),
        W::I32Const(abi::END_ARRAY),
        W::I32Eq,
        W::I32Or,
        W::LocalGet(KIND),
        W::I32Const(abi::END_OBJECT),
        W::I32Eq,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    finish(class, code);
    code.push(W::End);

    field(class, MODE, 0, code);
    code.extend([
        W::I32Const(abi::START_OBJECT),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    code.extend([
        W::LocalGet(KIND),
        W::I32Const(abi::KEY_NAME),
        W::I32Ne,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::Document(Class::JsonError), linker, code);
    code.extend([
        W::End,
        W::LocalGet(READER),
        W::Call(virtual_call(PARSER, "getString", STRING, linker)?),
        W::LocalSet(KEY),
        W::LocalGet(READER),
        W::Call(virtual_call(PARSER, "next", EVENT, linker)?),
        W::Drop,
        W::LocalGet(READER),
        W::Call(get_value),
        W::LocalSet(VALUE),
    ]);
    let entry = linker.builtin_instance(ENTRY);
    let constructor = MethodRef {
        class: ENTRY.name().into(),
        name: "<init>".into(),
        descriptor: "(Ljava/lang/Object;Ljava/lang/Object;)V".into(),
    };
    let constructor = linker
        .construct(class, &constructor, entry, entry)?
        .expect("SimpleImmutableEntry constructor");
    code.extend([
        W::StructNewDefault(entry),
        W::LocalTee(READER),
        W::LocalGet(KEY),
        W::LocalGet(VALUE),
        W::Call(constructor),
        W::LocalGet(READER),
        W::Else,
        W::LocalGet(READER),
        W::Call(get_value),
        W::End,
        W::LocalSet(VALUE),
        W::LocalGet(1),
        W::LocalGet(VALUE),
        W::Call(accept),
        W::I32Const(1),
    ]);
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I64,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn finish(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::I32Const(1),
        W::StructSet {
            struct_type_index: class,
            field_index: DONE,
        },
        W::I32Const(0),
        W::Return,
    ]);
}
