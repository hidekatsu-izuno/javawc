//! Java-facing declarations for the OpenJDK tool argument parser.

mod parse;
mod tokenizer;

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{HeapType, Instruction as W, ValType};

use crate::java::classfile::{FINAL, MethodRef, PUBLIC, STATIC};

use super::{
    Body,
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
};

pub(super) const VARIABLE_NAME: u32 = exceptions::THROWABLE_FIELDS.len() as u32;
const STRING_ARG: &str = "(Ljava/lang/String;)V";

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    CommandLine,
    Tokenizer,
    UnmatchedQuote,
}

impl Class {
    pub const ALL: [Self; 3] = [Self::CommandLine, Self::Tokenizer, Self::UnmatchedQuote];

    pub fn name(self) -> &'static str {
        match self {
            Self::CommandLine => "jdk/internal/opt/CommandLine",
            Self::Tokenizer => "jdk/internal/opt/CommandLine$Tokenizer",
            Self::UnmatchedQuote => "jdk/internal/opt/CommandLine$UnmatchedQuote",
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            Self::UnmatchedQuote => Builtin::Exception,
            _ => Builtin::Object,
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Self::CommandLine => PUBLIC | FINAL,
            _ => PUBLIC,
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Self::CommandLine => &[],
            Self::Tokenizer => &[PAYLOAD, ValType::I32],
            Self::UnmatchedQuote => &[PAYLOAD],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    ParseArray,
    ParseList(bool),
    LoadStream,
    TokenizerInit,
    TokenizerNext,
    QuoteInit,
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Class::CommandLine, "parse", "([Ljava/lang/String;)[Ljava/lang/String;") => Self::ParseArray,
        (Class::CommandLine, "parse", "(Ljava/util/List;)Ljava/util/List;") => Self::ParseList(false),
        (Class::CommandLine, "parse", "(Ljava/lang/String;Ljava/util/List;)Ljava/util/List;") => Self::ParseList(true),
        (Class::CommandLine, "loadCmdFile", "(Ljava/io/InputStream;Ljava/util/List;)V") => Self::LoadStream,
        (Class::Tokenizer, "<init>", "(Ljava/io/Reader;)V") => Self::TokenizerInit,
        (Class::Tokenizer, "nextToken", "()Ljava/lang/String;") => Self::TokenizerNext,
        (Class::UnmatchedQuote, "<init>", STRING_ARG) => Self::QuoteInit,
    }

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub fn access(self) -> u16 {
        match self {
            Self::ParseArray | Self::ParseList(_) | Self::LoadStream => PUBLIC | STATIC,
            Self::QuoteInit => 0,
            _ => PUBLIC,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::ParseArray => parse::parse(class, true, false, linker, &mut code)?,
            Self::ParseList(environment) => {
                parse::parse(class, false, environment, linker, &mut code)?
            }
            Self::LoadStream => parse::load_stream(class, linker, &mut code)?,
            Self::TokenizerInit => tokenizer::init(class, linker, &mut code)?,
            Self::TokenizerNext => tokenizer::next(class, linker, &mut code)?,
            Self::QuoteInit => {
                exceptions::io::capture(linker, &mut code)?;
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: VARIABLE_NAME,
                    },
                ]);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn constructor<R: Read + Seek>(
    caller: u32,
    owner: Builtin,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<(u32, u32)> {
    let class = linker.builtin_instance(owner);
    let reference = MethodRef {
        class: owner.name().into(),
        name: "<init>".into(),
        descriptor: descriptor.into(),
    };
    let initialize = linker
        .construct(caller, &reference, class, class)?
        .context("missing constructor for tool argument parser")?;
    Ok((class, initialize))
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}
