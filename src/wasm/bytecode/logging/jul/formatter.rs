//! Resource-bundle and MessageFormat handling for JUL Formatter subclasses.

use wasm_encoder::{BlockType, HeapType};

use crate::java::classfile::{ABSTRACT, PROTECTED, PUBLIC};
use crate::wasm::bytecode::{
    concat::word,
    documents::{cast, virtual_call},
    exceptions::{self, PAYLOAD, TAG},
    instant::static_call,
    text,
};

use super::{
    BUNDLE, Builtin, Class, Linker, RESOURCE_BUNDLE, Read, Result, STRING, Seek, ValType, W,
    record::RECORD,
};

pub(super) const GET_FORMATTER: &str = "()Ljava/util/logging/Formatter;";
pub(super) const SET_FORMATTER: &str = "(Ljava/util/logging/Formatter;)V";
pub(super) const FORMAT: &str = "(Ljava/util/logging/LogRecord;)Ljava/lang/String;";
const BOUNDARY: &str = "(Ljava/util/logging/Handler;)Ljava/lang/String;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Abstract,
    Boundary,
    Message,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _descriptor => Self;
        (Class::Formatter, "<init>", "()V") => Self::Init,
        (Class::Formatter, "format", FORMAT) => Self::Abstract,
        (Class::Formatter, "getHead" | "getTail", BOUNDARY) => Self::Boundary,
        (Class::Formatter, "formatMessage", FORMAT) => Self::Message,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Init => PROTECTED,
            Self::Abstract => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => {}
            Self::Abstract => code.push(W::Unreachable),
            Self::Boundary => code.push(W::Call(word("", linker))),
            Self::Message => return format_message(class, linker, code),
        }
        Ok(vec![])
    }
}

fn format_message<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const MESSAGE: u32 = 2;
    const BUNDLE_VALUE: u32 = 3;
    const PARAMETERS: u32 = 4;
    const ERROR: u32 = 5;
    const INDEX: u32 = 6;
    const FENCE: u32 = 7;
    const DIGIT: u32 = 8;
    let get_message = virtual_call(RECORD, "getMessage", STRING, linker)?;
    let get_bundle = virtual_call(RECORD, "getResourceBundle", BUNDLE, linker)?;
    let get_text = virtual_call(
        RESOURCE_BUNDLE,
        "getString",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    code.extend([
        W::LocalGet(1),
        W::Call(get_message),
        W::LocalSet(MESSAGE),
        W::LocalGet(1),
        W::Call(get_bundle),
        W::LocalTee(BUNDLE_VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(BUNDLE_VALUE),
        W::LocalGet(MESSAGE),
        W::Call(get_text),
        W::LocalSet(MESSAGE),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    let missing = linker
        .classes
        .load_builtin(Builtin::MissingResourceException);
    code.extend([
        W::LocalTee(ERROR),
        W::RefTestNonNull(HeapType::Concrete(missing)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(ERROR),
        W::Throw(TAG),
        W::End,
        W::End,
        W::End,
    ]);

    let parameters = virtual_call(RECORD, "getParameters", "()[Ljava/lang/Object;", linker)?;
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let format = static_call(
        class,
        Builtin::Text(text::Class::MessageFormat),
        "format",
        "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/String;",
        linker,
    )?;
    let length = virtual_call(Builtin::String, "length", "()I", linker)?;
    let index_of = virtual_call(Builtin::String, "indexOf", "(II)I", linker)?;
    let char_at = virtual_call(Builtin::String, "charAt", "(I)C", linker)?;
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(1),
        W::Call(parameters),
        W::LocalTee(PARAMETERS),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(MESSAGE),
        W::Return,
        W::End,
        W::LocalGet(PARAMETERS),
        cast(array),
        W::ArrayLen,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(MESSAGE),
        W::Return,
        W::End,
        W::LocalGet(MESSAGE),
        W::Call(length),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(FENCE),
        W::I32Const(-1),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(MESSAGE),
        W::I32Const(i32::from(b'{')),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::Call(index_of),
        W::LocalTee(INDEX),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
        W::LocalGet(INDEX),
        W::LocalGet(FENCE),
        W::I32GeS,
        W::BrIf(1),
        W::LocalGet(MESSAGE),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::Call(char_at),
        W::LocalTee(DIGIT),
        W::I32Const(i32::from(b'0')),
        W::I32GeU,
        W::LocalGet(DIGIT),
        W::I32Const(i32::from(if linker.classes.target_release() == 8 {
            b'3'
        } else {
            b'9'
        })),
        W::I32LeU,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(MESSAGE),
        W::LocalGet(PARAMETERS),
        W::Call(format),
        W::Return,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(MESSAGE),
        W::Return,
    ]);
    exceptions::close_catch(code);
    let exception = linker.classes.load_builtin(Builtin::Exception);
    code.extend([
        W::LocalTee(ERROR),
        W::RefTestNonNull(HeapType::Concrete(exception)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(ERROR),
        W::Throw(TAG),
        W::End,
        W::LocalGet(MESSAGE),
    ]);
    Ok([PAYLOAD; 4].into_iter().chain([ValType::I32; 3]).collect())
}
