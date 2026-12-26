//! Java Formatter objects backed by the shared formatter and a guest Appendable.

mod sink;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, ENUM, FINAL, INTERFACE, MethodRef, PUBLIC, STATIC, VARARGS};

use super::{
    Body,
    documents::{nonnull, streams::CharsetArg, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    standard::formatter,
};

pub(super) const OUT: u32 = 0;
pub(super) const LOCALE: u32 = 1;
const EXCEPTION: u32 = 2;

pub(super) const FORMAT: &str = "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/util/Formatter;";
pub(super) const LOCAL_FORMAT: &str =
    "(Ljava/util/Locale;Ljava/lang/String;[Ljava/lang/Object;)Ljava/util/Formatter;";
pub(super) const APPEND: &str = "(Ljava/lang/CharSequence;)Ljava/lang/Appendable;";
pub(super) const APPENDABLE: Builtin = Builtin::Writer(super::writers::Class::Appendable);
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Formatter,
    Formattable,
    Flags,
    Closed,
    LayoutForm,
}

impl Class {
    pub const ALL: [Self; 5] = [
        Self::Formatter,
        Self::Formattable,
        Self::Flags,
        Self::Closed,
        Self::LayoutForm,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Formatter => "java/util/Formatter",
            Self::Formattable => "java/util/Formattable",
            Self::Flags => "java/util/FormattableFlags",
            Self::LayoutForm => "java/util/Formatter$BigDecimalLayoutForm",
            Self::Closed => "java/util/FormatterClosedException",
        }
    }

    pub fn builtin(self) -> Builtin {
        Builtin::Formatter(self)
    }

    pub fn parent(self) -> Builtin {
        match self {
            Self::Closed => Builtin::IllegalStateException,
            Self::LayoutForm => Builtin::Enum,
            _ => Builtin::Object,
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Formatter | Self::Flags => PUBLIC | FINAL,
            Self::Formattable => PUBLIC | INTERFACE | ABSTRACT,
            Self::Closed => PUBLIC,
            Self::LayoutForm => PUBLIC | ENUM | FINAL,
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Self::Formatter => &[PAYLOAD, PAYLOAD, PAYLOAD],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init { sink: sink::Kind, locale: bool },
    Format(bool),
    Out,
    Locale,
    Description,
    LastException,
    Flush,
    Close,
    Callback,
    LayoutValues,
    LayoutValueOf,
}

impl Method {
    runtime_methods! {
        [pub(super) fn]
        class, name, signature => Self;
        (Class::Formatter, "<init>", "()V") => Self::Init { sink: sink::Kind::Memory, locale: false },
        (Class::Formatter, "<init>", "(Ljava/lang/Appendable;)V") => Self::Init { sink: sink::Kind::Appendable, locale: false },
        (Class::Formatter, "<init>", "(Ljava/util/Locale;)V") => Self::Init { sink: sink::Kind::Memory, locale: true },
        (Class::Formatter, "<init>", "(Ljava/lang/Appendable;Ljava/util/Locale;)V") => Self::Init { sink: sink::Kind::Appendable, locale: true },
        (Class::Formatter, "<init>", "(Ljava/io/PrintStream;)V") => Self::Init { sink: sink::Kind::PrintStream, locale: false },
        (Class::Formatter, "<init>", "(Ljava/io/OutputStream;)V") => Self::Init { sink: sink::Kind::Stream(CharsetArg::Default), locale: false },
        (Class::Formatter, "<init>", "(Ljava/io/OutputStream;Ljava/lang/String;)V") => Self::Init { sink: sink::Kind::Stream(CharsetArg::Name), locale: false },
        (Class::Formatter, "<init>", "(Ljava/io/OutputStream;Ljava/lang/String;Ljava/util/Locale;)V") => Self::Init { sink: sink::Kind::Stream(CharsetArg::Name), locale: true },
        (Class::Formatter, "<init>", "(Ljava/io/OutputStream;Ljava/nio/charset/Charset;Ljava/util/Locale;)V") => Self::Init { sink: sink::Kind::Stream(CharsetArg::Object), locale: true },
        (Class::Formatter, "<init>", "(Ljava/lang/String;)V") => Self::Init { sink: sink::Kind::FileName(CharsetArg::Default), locale: false },
        (Class::Formatter, "<init>", "(Ljava/lang/String;Ljava/lang/String;)V") => Self::Init { sink: sink::Kind::FileName(CharsetArg::Name), locale: false },
        (Class::Formatter, "<init>", "(Ljava/lang/String;Ljava/lang/String;Ljava/util/Locale;)V") => Self::Init { sink: sink::Kind::FileName(CharsetArg::Name), locale: true },
        (Class::Formatter, "<init>", "(Ljava/lang/String;Ljava/nio/charset/Charset;Ljava/util/Locale;)V") => Self::Init { sink: sink::Kind::FileName(CharsetArg::Object), locale: true },
        (Class::Formatter, "<init>", "(Ljava/io/File;)V") => Self::Init { sink: sink::Kind::File(CharsetArg::Default), locale: false },
        (Class::Formatter, "<init>", "(Ljava/io/File;Ljava/lang/String;)V") => Self::Init { sink: sink::Kind::File(CharsetArg::Name), locale: false },
        (Class::Formatter, "<init>", "(Ljava/io/File;Ljava/lang/String;Ljava/util/Locale;)V") => Self::Init { sink: sink::Kind::File(CharsetArg::Name), locale: true },
        (Class::Formatter, "<init>", "(Ljava/io/File;Ljava/nio/charset/Charset;Ljava/util/Locale;)V") => Self::Init { sink: sink::Kind::File(CharsetArg::Object), locale: true },
        (Class::Formatter, "format", FORMAT) => Self::Format(false),
        (Class::Formatter, "format", LOCAL_FORMAT) => Self::Format(true),
        (Class::Formatter, "out", "()Ljava/lang/Appendable;") => Self::Out,
        (Class::Formatter, "locale", "()Ljava/util/Locale;") => Self::Locale,
        (Class::Formatter, "toString", "()Ljava/lang/String;") => Self::Description,
        (Class::Formatter, "ioException", "()Ljava/io/IOException;") => Self::LastException,
        (Class::Formatter, "flush", "()V") => Self::Flush,
        (Class::Formatter, "close", "()V") => Self::Close,
        (Class::LayoutForm, "values", "()[Ljava/util/Formatter$BigDecimalLayoutForm;") => Self::LayoutValues,
        (Class::LayoutForm, "valueOf", "(Ljava/lang/String;)Ljava/util/Formatter$BigDecimalLayoutForm;") => Self::LayoutValueOf,
        (Class::Formattable, "formatTo", "(Ljava/util/Formatter;III)V") => Self::Callback,
    }

    pub fn since(self) -> u16 {
        match self {
            Self::Init { sink, .. } if matches!(sink.charset(), Some(CharsetArg::Object)) => 10,
            _ => 8,
        }
    }

    pub fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Format(_) => VARARGS,
                Self::Callback => ABSTRACT,
                Self::LayoutValues | Self::LayoutValueOf => STATIC,
                _ => 0,
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Init { sink, locale } => initialize(class, sink, locale, linker, &mut code)?,
            Self::Format(locale) => {
                ensure_open(class, linker, &mut code);
                formatter::emit(class, locale, linker, &mut code)?
            }
            Self::Out | Self::Locale | Self::Description => {
                ensure_open(class, linker, &mut code);
                let field = if matches!(self, Self::Locale) {
                    LOCALE
                } else {
                    OUT
                };
                get(class, field, 0, &mut code);
                if matches!(self, Self::Description) {
                    code.push(W::Call(linker.object_to_string()?));
                }
                Vec::new()
            }
            Self::LastException => {
                get(class, EXCEPTION, 0, &mut code);
                Vec::new()
            }
            Self::Flush => complete(class, false, linker, &mut code)?,
            Self::Close => complete(class, true, linker, &mut code)?,
            Self::LayoutValues => {
                super::enums::values(Class::LayoutForm.builtin(), linker, &mut code)?;
                Vec::new()
            }
            Self::LayoutValueOf => {
                super::enums::value_of(Class::LayoutForm.builtin(), linker, &mut code);
                Vec::new()
            }
            Self::Callback => {
                code.push(W::Unreachable);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn initialize<R: Read + Seek>(
    class: u32,
    sink: sink::Kind,
    locale: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let locale_param = 1 + sink.parameters();
    let scratch = locale_param + u32::from(locale);
    code.extend([W::LocalGet(0), cast(class)]);
    let locals = sink.emit(class, scratch, linker, code)?;
    code.extend([set(class, OUT), W::LocalGet(0), cast(class)]);
    if locale {
        code.push(W::LocalGet(locale_param));
    } else {
        code.push(W::Call(linker.format_locale()));
    }
    code.push(set(class, LOCALE));
    Ok(locals)
}

pub(super) fn new_builder<R: Read + Seek>(
    caller: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let builder = linker.builtin_instance(Builtin::StringBuilder);
    let constructor = MethodRef {
        class: Builtin::StringBuilder.name().into(),
        name: "<init>".into(),
        descriptor: "()V".into(),
    };
    let init = linker
        .construct(caller, &constructor, builder, builder)?
        .expect("StringBuilder constructor");
    code.extend([
        W::StructNewDefault(builder),
        W::LocalTee(scratch),
        W::Call(init),
        W::LocalGet(scratch),
    ]);
    Ok(())
}

/// The sink and locale must already be on the operand stack.
pub(super) fn make(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::RefNull(NULL_REF), W::StructNew(class)]);
}

fn complete<R: Read + Seek>(
    class: u32,
    close: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if close {
        get(class, OUT, 0, code);
        code.extend([W::RefIsNull, W::If(BlockType::Empty), W::Return, W::End]);
    } else {
        ensure_open(class, linker, code);
    }
    let (owner, method) = if close {
        (Builtin::Closeable, "close")
    } else {
        (Builtin::Flushable, "flush")
    };
    let resource = linker.classes.load_builtin(owner);
    let call = virtual_call(owner, method, "()V", linker)?;
    get(class, OUT, 0, code);
    linker.type_test(resource, code);
    code.push(W::If(BlockType::Empty));
    begin_io(code);
    get(class, OUT, 0, code);
    code.push(W::Call(call));
    finish_io(class, 1, close, linker, code);
    code.push(W::End);
    if close {
        clear(class, code);
    }
    Ok(vec![PAYLOAD])
}

fn clear(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::RefNull(NULL_REF),
        set(class, OUT),
    ]);
}

pub(super) fn ensure_open<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    get(class, OUT, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Class::Closed.builtin()),
    ));
    code.push(W::End);
}

pub(super) fn begin_io(code: &mut Vec<W<'static>>) {
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
}

// A locale-specific Formattable callback may use a temporary Formatter.
// Its most recent failed append belongs to the original sink as well.
pub(super) fn copy_io_error(class: u32, formatter: u32, code: &mut Vec<W<'static>>) {
    get(class, EXCEPTION, formatter, code);
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
    ]);
    get(class, EXCEPTION, formatter, code);
    code.extend([set(class, EXCEPTION), W::End]);
}

pub(super) fn finish_io<R: Read + Seek>(
    class: u32,
    error: u32,
    closing: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.push(W::LocalSet(error));
    if closing {
        clear(class, code);
    }
    code.extend([
        W::LocalGet(error),
        W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::IOException))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(error),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(0),
        cast(class),
        W::LocalGet(error),
        set(class, EXCEPTION),
        W::End,
    ]);
}

pub(super) fn get(class: u32, field_index: u32, receiver: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(receiver),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]);
}

fn set(class: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index,
    }
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}
