//! Java 25 standard input and output convenience methods.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{MethodRef, PRIVATE, PUBLIC, STATIC, SYNCHRONIZED};

use super::{
    Body,
    collections::constructor,
    concat,
    documents::{Class, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::Linker,
};

const BUFFERED: Builtin = Builtin::Document(Class::BufferedReader);
const READER: &str = "()Ljava/io/BufferedReader;";
const OBJECT_ARG: &str = "(Ljava/lang/Object;)V";
const READLN: &str = "()Ljava/lang/String;";

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init,
    Print { newline: bool, argument: bool },
    Reader,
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
        ("reader", READER, Self::Reader),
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
        match self {
            Self::Init => PRIVATE,
            Self::Reader => STATIC | SYNCHRONIZED,
            _ => PUBLIC | STATIC,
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
            Self::Reader => reader(class, linker, &mut code)?,
            Self::ReadLine => read_line(class, linker, &mut code)?,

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

fn reader<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let global = linker.standard_line_input();
    let system = linker.classes.load_builtin(Builtin::System);
    let input = linker.standard_input()?.index;
    let property = static_call(
        class,
        Builtin::System,
        "getProperty",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    let charset = static_call(
        class,
        Builtin::Document(Class::Charset),
        "forName",
        "(Ljava/lang/String;Ljava/nio/charset/Charset;)Ljava/nio/charset/Charset;",
        linker,
    )?;
    let utf8 = linker.object_constant(Builtin::Document(Class::StandardCharsets), "UTF_8");
    let (decoder, init_decoder) = constructor(
        class,
        Builtin::Document(Class::InputStreamReader),
        "(Ljava/io/InputStream;Ljava/nio/charset/Charset;)V",
        linker,
    )?;
    let (buffered, init_buffered) = constructor(class, BUFFERED, "(Ljava/io/Reader;)V", linker)?;
    code.extend([
        W::GlobalGet(global),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(linker.initialize(system)),
        W::Call(concat::word("stdin.encoding", linker)),
        W::Call(concat::word("", linker)),
        W::Call(property),
        W::Call(linker.initialize(utf8.owner)),
        W::GlobalGet(utf8.index),
        W::Call(charset),
        W::LocalSet(0),
        W::StructNewDefault(decoder),
        W::LocalTee(1),
        W::GlobalGet(input),
        W::LocalGet(0),
        W::Call(init_decoder),
        W::StructNewDefault(buffered),
        W::LocalTee(2),
        W::LocalGet(1),
        W::Call(init_buffered),
        W::LocalGet(2),
        W::GlobalSet(global),
        W::End,
        W::GlobalGet(global),
    ]);
    Ok(vec![PAYLOAD; 3])
}

fn read_line<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    exceptions::open_catch(code);
    code.extend([
        W::Call(io_call(class, "reader", READER, linker)?),
        W::Call(virtual_call(BUFFERED, "readLine", READLN, linker)?),
        W::Return,
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(0),
        W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::IOException))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    let failure = linker.exception(Builtin::IOError);
    exceptions::wrap_cause(failure, 0, linker, code)?;
    code.push(W::Throw(exceptions::TAG));
    Ok(vec![PAYLOAD])
}
