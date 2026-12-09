//! Java 25 standard input and output convenience methods.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{MethodRef, PRIVATE, PUBLIC, STATIC},
    wasm::archive_runtime::{Import, text_decoder::NEED_BYTES},
};

use super::{
    Body,
    arrays::ARRAY_HEAP,
    concat,
    documents::{nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    resource::decoded_input,
};

const OBJECT_ARG: &str = "(Ljava/lang/Object;)V";
const READLN: &str = "()Ljava/lang/String;";

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init,
    Print { newline: bool, argument: bool },
    ReadLine,
    ReadPrompt,
}

impl Method {
    const METHODS: &[(&str, &str, Self)] = &[
        ("<init>", "()V", Self::Init),
        (
            "print",
            OBJECT_ARG,
            Self::Print {
                newline: false,
                argument: true,
            },
        ),
        (
            "println",
            OBJECT_ARG,
            Self::Print {
                newline: true,
                argument: true,
            },
        ),
        (
            "println",
            "()V",
            Self::Print {
                newline: true,
                argument: false,
            },
        ),
        ("readln", READLN, Self::ReadLine),
        (
            "readln",
            "(Ljava/lang/String;)Ljava/lang/String;",
            Self::ReadPrompt,
        ),
    ];

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::METHODS
            .iter()
            .find_map(|&(method, signature, target)| {
                (method == name && signature == descriptor).then_some(target)
            })
    }

    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::METHODS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub fn access(self) -> u16 {
        if matches!(self, Self::Init) {
            PRIVATE
        } else {
            PUBLIC | STATIC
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
                let message = concat::word("no instances", linker);
                exceptions::throw_new_with_message(
                    linker.exception(Builtin::Error),
                    W::Call(message),
                    &mut code,
                );
                Vec::new()
            }
            Self::Print { newline, argument } => {
                let (initialize, out) = linker.standard_output();
                let method = if newline { "println" } else { "print" };
                let descriptor = if argument { OBJECT_ARG } else { "()V" };
                code.extend([W::Call(initialize), W::GlobalGet(out)]);
                let saved = u32::from(argument);
                if !newline {
                    code.push(W::LocalTee(saved));
                }
                if argument {
                    code.push(W::LocalGet(0));
                }
                let call = virtual_call(Builtin::PrintStream, method, descriptor, linker)?;
                code.push(W::Call(call));
                if newline {
                    Vec::new()
                } else {
                    let flush = virtual_call(Builtin::PrintStream, "flush", "()V", linker)?;
                    code.extend([W::LocalGet(saved), W::Call(flush)]);
                    vec![PAYLOAD]
                }
            }
            Self::ReadLine => read_line(linker, &mut code)?,
            Self::ReadPrompt => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(io_call(class, "print", OBJECT_ARG, linker)?),
                    W::Call(io_call(class, "readln", READLN, linker)?),
                ]);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn io_call<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        class,
        &MethodRef {
            class: Builtin::StandardIo.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}

fn read_line<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const READER: u32 = 0;
    const LINE: u32 = 1;
    const COUNT: u32 = 2;
    const CAUSE: u32 = 3;

    let reader = linker.builtin_instance(Builtin::DecodedInput);
    let global = linker.standard_line_input();
    let string = linker.runtime_string();
    let encoding = concat::word("stdin.encoding", linker);
    let template = linker.string_literal(&[]).1;
    let system = linker.classes.load_builtin(Builtin::System);
    let input = linker.standard_input()?.index;

    code.extend([
        W::GlobalGet(global),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(linker.initialize(system)),
        W::GlobalGet(input),
        W::LocalSet(READER),
    ]);
    nonnull(READER, linker, code);
    code.push(W::LocalGet(READER));
    decoded_input::new(
        [
            W::Call(encoding),
            W::RefCastNonNull(HeapType::Concrete(string)),
            W::StructGet {
                struct_type_index: string,
                field_index: 0,
            },
            W::RefCastNonNull(ARRAY_HEAP),
            W::I32Const(i32::from(linker.classes.target_release())),
            W::Call(linker.import(Import::SystemProperty)),
            W::Call(linker.import(Import::TextDecoderNew)),
        ],
        linker,
        code,
    )?;
    code.extend([
        W::GlobalSet(global),
        W::End,
        W::GlobalGet(global),
        W::LocalSet(READER),
    ]);
    exceptions::open_catch(code);
    code.push(W::Loop(BlockType::Empty));
    decoded_input::state(reader, READER, code);
    code.extend([
        W::Call(template),
        W::RefCastNonNull(HeapType::Concrete(string)),
        W::StructGet {
            struct_type_index: string,
            field_index: 0,
        },
        W::RefCastNonNull(ARRAY_HEAP),
        W::Call(linker.import(Import::TextDecoderLine)),
        W::LocalSet(LINE),
        W::I32Const(NEED_BYTES),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(LINE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(LINE),
        W::StructNew(string),
        W::Return,
        W::End,
    ]);
    decoded_input::refill(reader, READER, COUNT, linker, code)?;
    code.extend([W::Br(0), W::End]);
    exceptions::close_catch(code);
    code.push(W::LocalSet(CAUSE));
    decoded_input::state(reader, READER, code);
    code.extend([
        W::Call(linker.import(Import::TextDecoderDiscardLine)),
        W::LocalGet(CAUSE),
        W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::IOException))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CAUSE),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    let failure = linker.exception(Builtin::IOError);
    exceptions::wrap_cause(failure, CAUSE, linker, code)?;
    code.push(W::Throw(exceptions::TAG));
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}
