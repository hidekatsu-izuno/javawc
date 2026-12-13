//! Jakarta Part objects and independent input stream cursors.

mod configuration;

pub(super) use configuration::{LOCATION, MAX_FILE, MAX_REQUEST, THRESHOLD};

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::{
    archive_runtime::{Import, SERVLET_BODY_ERROR, servlet_multipart as abi},
    bytecode::{
        Body, Signature,
        arrays::ARRAY_HEAP,
        collections, concat,
        exceptions::{self, Builtin, PAYLOAD},
        link::Linker,
    },
};

use super::{Class, emit, parameters::nullable_text};

const TOKEN: u32 = 0;
const INDEX: u32 = 1;
const POSITION: u32 = 2;

#[derive(Clone, Copy)]
pub(super) enum Method {
    ConfigDefaults,
    ConfigValues,
    ConfigAnnotation,
    SetConfig,
    Get(bool),
    Text(i32),
    Action(i32),
    Read { array: bool, range: bool },
    Available,
    Close,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        signature: &Signature,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::ConfigDefaults | Self::ConfigValues => {
                configuration::construct(
                    class,
                    matches!(self, Self::ConfigValues),
                    linker,
                    &mut code,
                );
                Vec::new()
            }
            Self::ConfigAnnotation => {
                configuration::from_annotation(class, linker, &mut code)?;
                Vec::new()
            }
            Self::SetConfig => {
                configuration::register(class, linker, &mut code)?;
                Vec::new()
            }
            Self::Get(one) => {
                let status = signature.params.len() as u32;
                let result = status + 1;
                let array = linker.classes.load("[Ljava/lang/Object;")?;
                let part = linker.builtin_instance(Builtin::Servlet(Class::PartImpl));
                code.extend(emit::get(class, TOKEN, 0));
                code.push(W::I32Const(i32::from(one)));
                text_argument(one, linker, &mut code)?;
                code.extend([
                    W::StructNewDefault(part),
                    empty_array(array),
                    W::Call(linker.import(Import::ServletGetParts)),
                    W::LocalSet(result),
                    W::LocalSet(status),
                ]);
                for (failure, exception, message) in [
                    (
                        abi::UNCONFIGURED,
                        Builtin::IllegalStateException,
                        "No multipart configuration",
                    ),
                    (
                        abi::INVALID,
                        Builtin::Servlet(Class::Exception),
                        "Invalid multipart request",
                    ),
                    (
                        abi::LIMIT,
                        Builtin::IllegalStateException,
                        "Multipart request limit exceeded",
                    ),
                    (
                        abi::IO,
                        Builtin::IOException,
                        "Unable to read multipart request",
                    ),
                    (
                        abi::REENTRANT,
                        Builtin::IllegalStateException,
                        "Multipart request is being parsed",
                    ),
                ] {
                    code.extend([
                        W::LocalGet(status),
                        W::I32Const(failure),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                    ]);
                    let message = concat::word(message, linker);
                    let detail = if failure == abi::REENTRANT {
                        let selected = concat::word(
                            "getReader() has already been called for this request",
                            linker,
                        );
                        code.extend(emit::get(class, TOKEN, 0));
                        code.extend([
                            W::I32Const(crate::wasm::archive_runtime::SERVLET_BODY_READER_SELECTED),
                            W::Call(linker.import(Import::ServletBodyState)),
                            W::If(BlockType::Result(PAYLOAD)),
                            W::Call(selected),
                            W::Else,
                            W::Call(message),
                            W::End,
                            W::LocalSet(result),
                        ]);
                        W::LocalGet(result)
                    } else {
                        W::Call(message)
                    };
                    exceptions::throw_new_with_message(
                        linker.exception(exception),
                        detail,
                        &mut code,
                    );
                    code.push(W::End);
                }
                if one {
                    code.push(W::LocalGet(result));
                } else {
                    list(array, result, linker, &mut code)?;
                }
                vec![ValType::I32, PAYLOAD]
            }
            Self::Text(op) => {
                let string = linker.runtime_string();
                let chars = linker.classes.load("[C")?;
                let array = linker.classes.load("[Ljava/lang/Object;")?;
                part_fields(class, &mut code);
                code.push(W::I32Const(op));
                text_argument(matches!(op, abi::HEADER | abi::HEADERS), linker, &mut code)?;
                code.extend([
                    W::StructNewDefault(string),
                    empty_array(chars),
                    empty_array(array),
                    W::Call(linker.import(Import::ServletPartText)),
                ]);
                if matches!(op, abi::HEADERS | abi::HEADER_NAMES) {
                    let result = signature.params.len() as u32;
                    code.push(W::LocalSet(result));
                    list(array, result, linker, &mut code)?;
                    vec![PAYLOAD]
                } else {
                    vec![]
                }
            }
            Self::Action(op) => {
                part_fields(class, &mut code);
                code.push(W::I32Const(op));
                text_argument(op == abi::WRITE, linker, &mut code)?;
                code.push(W::Call(linker.import(Import::ServletPartAction)));
                if op != abi::SIZE {
                    code.extend([W::I64Const(0), W::I64LtS]);
                    check_io(linker, &mut code);
                }
                if op == abi::OPEN {
                    let stream = linker.builtin_instance(Builtin::Servlet(Class::PartInput));
                    part_fields(class, &mut code);
                    code.extend([W::I64Const(0), W::StructNew(stream)]);
                }
                vec![]
            }
            Self::Read { array, range } => {
                let result = signature.params.len() as u32;
                part_fields(class, &mut code);
                code.extend(emit::get(class, POSITION, 0));
                emit::read_arguments(array, range, linker, &mut code)?;
                code.extend([
                    W::Call(linker.import(Import::ServletPartRead)),
                    W::LocalTee(result),
                    W::I32Const(SERVLET_BODY_ERROR),
                    W::I32Eq,
                ]);
                check_io(linker, &mut code);
                code.extend([
                    W::LocalGet(result),
                    W::I32Const(0),
                    W::I32GeS,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    emit::cast(class),
                ]);
                code.extend(emit::get(class, POSITION, 0));
                code.push(if array {
                    W::LocalGet(result)
                } else {
                    W::I32Const(1)
                });
                code.extend([
                    W::I64ExtendI32U,
                    W::I64Add,
                    emit::set(class, POSITION),
                    W::End,
                    W::LocalGet(result),
                ]);
                vec![ValType::I32]
            }
            Self::Available => {
                part_fields(class, &mut code);
                code.extend(emit::get(class, POSITION, 0));
                code.extend([
                    W::RefNull(ARRAY_HEAP),
                    W::I32Const(0),
                    W::I32Const(-1),
                    W::Call(linker.import(Import::ServletPartRead)),
                    W::LocalTee(1),
                    W::I32Const(SERVLET_BODY_ERROR),
                    W::I32Eq,
                ]);
                check_io(linker, &mut code);
                code.push(W::LocalGet(1));
                vec![ValType::I32]
            }
            Self::Close => {
                // Closing an in-memory stream has no effect. Only release the
                // host's file reference once for each disk-backed stream.
                code.extend(emit::get(class, POSITION, 0));
                code.extend([
                    W::I64Const(0),
                    W::I64LtS,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                part_fields(class, &mut code);
                code.extend([
                    W::I32Const(abi::CLOSE),
                    W::RefNull(ARRAY_HEAP),
                    W::Call(linker.import(Import::ServletPartAction)),
                    W::I64Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    emit::cast(class),
                    W::I64Const(-1),
                    emit::set(class, POSITION),
                    W::End,
                ]);
                vec![]
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn text_argument<R: Read + Seek>(
    present: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if present {
        nullable_text(1, linker.runtime_string(), linker.classes.load("[C")?, code);
    } else {
        code.push(W::RefNull(ARRAY_HEAP));
    }
    Ok(())
}

fn empty_array(array: u32) -> W<'static> {
    W::ArrayNewFixed {
        array_type_index: array,
        array_size: 0,
    }
}

fn list<R: Read + Seek>(
    array: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    collections::snapshot_list(linker, code, |_, code| {
        code.extend([W::LocalGet(local), emit::cast(array)]);
        Ok(())
    })
}

fn part_fields(class: u32, code: &mut Vec<W<'static>>) {
    code.extend(emit::get(class, TOKEN, 0));
    code.extend(emit::get(class, INDEX, 0));
}

fn check_io<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IOException),
    ));
    code.push(W::End);
}
