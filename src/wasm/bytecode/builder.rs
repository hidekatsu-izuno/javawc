//! Mutable UTF-16 storage for archive-compiled StringBuilder.

mod sequence;

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::MethodRef;

use super::{
    Body,
    boxing::Primitive,
    classes::OBJECT,
    concat::{self, Argument},
    documents::virtual_call,
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
    standard,
};

pub(super) const VALUE: u32 = 0;
pub(super) const LENGTH: u32 = 1;
const UTF16: u32 = 2;
const DEFAULT_CAPACITY: i32 = 16;

pub(super) struct TextBuilder {
    local: u32,
    append: u32,
    finish: u32,
}

impl TextBuilder {
    pub(super) fn start<R: Read + Seek>(
        local: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Self> {
        let builder = Builtin::StringBuilder;
        let class = linker.builtin_instance(builder);
        let constructor = linker
            .construct(
                OBJECT,
                &MethodRef {
                    class: builder.name().to_owned(),
                    name: "<init>".into(),
                    descriptor: "()V".into(),
                },
                class,
                class,
            )?
            .context("StringBuilder constructor")?;
        let append = virtual_call(
            builder,
            "append",
            "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
            linker,
        )?;
        let finish = virtual_call(builder, "toString", "()Ljava/lang/String;", linker)?;
        code.extend([
            W::StructNewDefault(class),
            W::LocalTee(local),
            W::Call(constructor),
        ]);
        Ok(Self {
            local,
            append,
            finish,
        })
    }

    pub(super) fn append(
        &self,
        value: impl IntoIterator<Item = W<'static>>,
        code: &mut Vec<W<'static>>,
    ) {
        code.push(W::LocalGet(self.local));
        code.extend(value);
        code.extend([W::Call(self.append), W::Drop]);
    }

    pub(super) fn finish(&self, code: &mut Vec<W<'static>>) {
        code.extend([W::LocalGet(self.local), W::Call(self.finish)]);
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Empty,
    WithCapacity,
    FromString,
    Append(Argument),
    AppendChars,
    AppendSequence(bool),
    AppendBridge(Bridge),
    Length,
    CharAt,
    Capacity,
    ToString,
}

#[derive(Clone, Copy)]
pub(super) enum Bridge {
    Char,
    Sequence,
    Range,
}

impl Method {
    const BRIDGES: &[(&str, Self)] = &[
        (
            "(C)Ljava/lang/Appendable;",
            Self::AppendBridge(Bridge::Char),
        ),
        (
            "(Ljava/lang/CharSequence;)Ljava/lang/Appendable;",
            Self::AppendBridge(Bridge::Sequence),
        ),
        (
            "(Ljava/lang/CharSequence;II)Ljava/lang/Appendable;",
            Self::AppendBridge(Bridge::Range),
        ),
    ];

    fn bridge(descriptor: &str) -> Option<Self> {
        Self::BRIDGES
            .iter()
            .find_map(|&(signature, method)| (signature == descriptor).then_some(method))
    }

    const BUFFER_APPEND: &[(&str, Self)] = &[
        (
            "(Ljava/lang/String;)Ljava/lang/StringBuffer;",
            Self::Append(Argument::String),
        ),
        (
            "(Ljava/lang/Object;)Ljava/lang/StringBuffer;",
            Self::Append(Argument::Object),
        ),
        ("([C)Ljava/lang/StringBuffer;", Self::AppendChars),
        (
            "(Ljava/lang/CharSequence;)Ljava/lang/StringBuffer;",
            Self::AppendSequence(false),
        ),
        (
            "(Ljava/lang/CharSequence;II)Ljava/lang/StringBuffer;",
            Self::AppendSequence(true),
        ),
        (
            "(Z)Ljava/lang/StringBuffer;",
            Self::Append(Argument::Primitive(Primitive::Boolean)),
        ),
        (
            "(C)Ljava/lang/StringBuffer;",
            Self::Append(Argument::Primitive(Primitive::Char)),
        ),
        (
            "(I)Ljava/lang/StringBuffer;",
            Self::Append(Argument::Primitive(Primitive::Int)),
        ),
        (
            "(J)Ljava/lang/StringBuffer;",
            Self::Append(Argument::Primitive(Primitive::Long)),
        ),
        (
            "(F)Ljava/lang/StringBuffer;",
            Self::Append(Argument::Primitive(Primitive::Float)),
        ),
        (
            "(D)Ljava/lang/StringBuffer;",
            Self::Append(Argument::Primitive(Primitive::Double)),
        ),
    ];

    pub(super) fn buffer_signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::signatures()
            .filter(|&(name, _)| name != "append")
            .chain(
                Self::BUFFER_APPEND
                    .iter()
                    .chain(Self::BRIDGES)
                    .map(|&(descriptor, _)| ("append", descriptor)),
            )
    }

    pub(super) fn buffer_find(name: &str, descriptor: &str) -> Option<Self> {
        if name == "append" {
            Self::BUFFER_APPEND
                .iter()
                .find_map(|&(signature, method)| (signature == descriptor).then_some(method))
                .or_else(|| Self::bridge(descriptor))
        } else {
            Self::find(name, descriptor)
        }
    }

    pub(super) fn buffer_synchronized(self) -> bool {
        !matches!(
            self,
            Self::Empty | Self::WithCapacity | Self::FromString | Self::AppendBridge(_)
        )
    }

    const OPERATIONS: &[(&str, &str, Self)] = &[
        ("<init>", "()V", Self::Empty),
        ("<init>", "(I)V", Self::WithCapacity),
        ("<init>", "(Ljava/lang/String;)V", Self::FromString),
        ("length", "()I", Self::Length),
        ("charAt", "(I)C", Self::CharAt),
        ("capacity", "()I", Self::Capacity),
        ("toString", "()Ljava/lang/String;", Self::ToString),
        (
            "append",
            "(Ljava/lang/String;)Ljava/lang/StringBuilder;",
            Self::Append(Argument::String),
        ),
        (
            "append",
            "(Ljava/lang/Object;)Ljava/lang/StringBuilder;",
            Self::Append(Argument::Object),
        ),
        ("append", "([C)Ljava/lang/StringBuilder;", Self::AppendChars),
        (
            "append",
            "(Ljava/lang/CharSequence;)Ljava/lang/StringBuilder;",
            Self::AppendSequence(false),
        ),
        (
            "append",
            "(Ljava/lang/CharSequence;II)Ljava/lang/StringBuilder;",
            Self::AppendSequence(true),
        ),
        (
            "append",
            "(Z)Ljava/lang/StringBuilder;",
            Self::Append(Argument::Primitive(Primitive::Boolean)),
        ),
        (
            "append",
            "(C)Ljava/lang/StringBuilder;",
            Self::Append(Argument::Primitive(Primitive::Char)),
        ),
        (
            "append",
            "(I)Ljava/lang/StringBuilder;",
            Self::Append(Argument::Primitive(Primitive::Int)),
        ),
        (
            "append",
            "(J)Ljava/lang/StringBuilder;",
            Self::Append(Argument::Primitive(Primitive::Long)),
        ),
        (
            "append",
            "(F)Ljava/lang/StringBuilder;",
            Self::Append(Argument::Primitive(Primitive::Float)),
        ),
        (
            "append",
            "(D)Ljava/lang/StringBuilder;",
            Self::Append(Argument::Primitive(Primitive::Double)),
        ),
    ];

    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::OPERATIONS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
            .chain(
                Self::BRIDGES
                    .iter()
                    .map(|&(descriptor, _)| ("append", descriptor)),
            )
    }

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::OPERATIONS
            .iter()
            .find(|&&(method, signature, _)| (method, signature) == (name, descriptor))
            .map(|&(_, _, operation)| operation)
            .or_else(|| {
                (name == "append")
                    .then(|| Self::bridge(descriptor))
                    .flatten()
            })
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let string = linker.runtime_string();
        let chars = linker.classes.load("[C")?;
        let layout = Layout { class, chars };
        let mut locals = Vec::new();
        match self {
            Self::Empty | Self::WithCapacity => {
                layout.receiver(&mut code);
                if matches!(self, Self::WithCapacity) {
                    code.extend([
                        W::LocalGet(1),
                        W::I32Const(0),
                        W::I32LtS,
                        W::If(BlockType::Empty),
                    ]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::NegativeArraySizeException),
                    ));
                    code.extend([W::End, W::LocalGet(1)]);
                } else {
                    code.push(W::I32Const(DEFAULT_CAPACITY));
                }
                code.extend([W::ArrayNewDefault(chars), layout.set(VALUE)]);
            }
            Self::FromString => {
                let (source, length, capacity, dest) = (2, 3, 4, 5);
                code.push(W::LocalGet(1));
                exceptions::check_nonnull(
                    &mut code,
                    1,
                    linker.exception(Builtin::NullPointerException),
                );
                code.push(W::Drop);
                code.extend(standard::text(1, string, chars));
                code.extend([
                    W::LocalTee(source),
                    layout.cast_chars(),
                    W::ArrayLen,
                    W::LocalTee(length),
                    W::I32Const(DEFAULT_CAPACITY),
                ]);
                checked_add(
                    capacity,
                    linker.exception(Builtin::OutOfMemoryError),
                    &mut code,
                );
                code.extend([
                    W::LocalGet(capacity),
                    W::ArrayNewDefault(chars),
                    W::LocalSet(dest),
                ]);
                layout.copy(dest, W::I32Const(0), source, length, &mut code);
                layout.store(VALUE, dest, &mut code);
                layout.store(LENGTH, length, &mut code);
                if sequence::reads_after_inflating(linker.classes.target_release()) {
                    sequence::track_encoding(layout, source, length, capacity, &mut code);
                }
                locals.extend([PAYLOAD, ValType::I32, ValType::I32, PAYLOAD]);
            }
            Self::Append(_) | Self::AppendChars => {
                if let Self::Append(argument) = self {
                    concat::argument_chars(argument, 1, string, chars, linker, &mut code)?;
                } else {
                    code.push(W::LocalGet(1));
                    exceptions::check_nonnull(
                        &mut code,
                        1,
                        linker.exception(Builtin::NullPointerException),
                    );
                }
                append(
                    layout,
                    linker.exception(Builtin::OutOfMemoryError),
                    sequence::reads_after_inflating(linker.classes.target_release())
                        && !matches!(self, Self::Append(Argument::Primitive(kind)) if kind != Primitive::Char),
                    &mut code,
                );
                locals.extend([
                    PAYLOAD,
                    PAYLOAD,
                    ValType::I32,
                    ValType::I32,
                    ValType::I32,
                    ValType::I32,
                    PAYLOAD,
                ]);
            }
            Self::AppendBridge(part) => {
                let owner = linker.classes.builtin(class).expect("builder class");
                let (arguments, count) = match part {
                    Bridge::Char => ("C", 2),
                    Bridge::Sequence => ("Ljava/lang/CharSequence;", 2),
                    Bridge::Range => ("Ljava/lang/CharSequence;II", 4),
                };
                let descriptor = format!("({arguments})L{};", owner.name());
                let append = super::documents::virtual_call(owner, "append", &descriptor, linker)?;
                code.extend((0..count).map(W::LocalGet));
                code.push(W::Call(append));
            }
            Self::AppendSequence(range) => {
                locals = sequence::append(layout, string, range, linker, &mut code)?;
            }
            Self::Length => {
                layout.receiver(&mut code);
                code.push(layout.get(LENGTH));
            }
            Self::CharAt => {
                layout.receiver(&mut code);
                code.extend([
                    layout.get(LENGTH),
                    W::LocalGet(1),
                    W::I32LeU,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::StringIndexOutOfBoundsException),
                ));
                code.push(W::End);
                layout.receiver(&mut code);
                code.extend([
                    layout.get(VALUE),
                    layout.cast_chars(),
                    W::LocalGet(1),
                    W::ArrayGetU(chars),
                ]);
            }
            Self::Capacity => {
                layout.receiver(&mut code);
                code.extend([layout.get(VALUE), layout.cast_chars(), W::ArrayLen]);
            }
            Self::ToString => {
                let (length, source, dest) = (1, 2, 3);
                layout.receiver(&mut code);
                code.extend([layout.get(LENGTH), W::LocalSet(length)]);
                if matches!(linker.classes.target_release(), 17 | 25) {
                    code.extend([
                        W::LocalGet(length),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::Call(linker.string_literal(&[]).1),
                        W::Return,
                        W::End,
                    ]);
                }
                layout.receiver(&mut code);
                code.extend([
                    layout.get(VALUE),
                    W::LocalSet(source),
                    W::LocalGet(length),
                    W::ArrayNewDefault(chars),
                    W::LocalSet(dest),
                ]);
                layout.copy(dest, W::I32Const(0), source, length, &mut code);
                code.extend([W::LocalGet(dest), W::StructNew(string)]);
                locals.extend([ValType::I32, PAYLOAD, PAYLOAD]);
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

#[derive(Clone, Copy)]
struct Layout {
    class: u32,
    chars: u32,
}

impl Layout {
    fn receiver(&self, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(0),
            W::RefCastNonNull(HeapType::Concrete(self.class)),
        ]);
    }

    fn get(&self, field: u32) -> W<'static> {
        W::StructGet {
            struct_type_index: self.class,
            field_index: field,
        }
    }

    fn set(&self, field: u32) -> W<'static> {
        W::StructSet {
            struct_type_index: self.class,
            field_index: field,
        }
    }

    fn cast_chars(&self) -> W<'static> {
        W::RefCastNonNull(HeapType::Concrete(self.chars))
    }

    fn store(&self, field: u32, local: u32, code: &mut Vec<W<'static>>) {
        self.receiver(code);
        code.extend([W::LocalGet(local), self.set(field)]);
    }

    fn copy(
        &self,
        dest: u32,
        offset: W<'static>,
        source: u32,
        length: u32,
        code: &mut Vec<W<'static>>,
    ) {
        code.extend([
            W::LocalGet(dest),
            self.cast_chars(),
            offset,
            W::LocalGet(source),
            self.cast_chars(),
            W::I32Const(0),
            W::LocalGet(length),
            W::ArrayCopy {
                array_type_index_dst: self.chars,
                array_type_index_src: self.chars,
            },
        ]);
    }
}

fn append(layout: Layout, oom: u32, track_encoding: bool, code: &mut Vec<W<'static>>) {
    let (suffix, buffer, added, length, total, capacity, grown) = (2, 3, 4, 5, 6, 7, 8);
    code.extend([
        W::LocalTee(suffix),
        layout.cast_chars(),
        W::ArrayLen,
        W::LocalSet(added),
    ]);
    layout.receiver(code);
    code.extend([layout.get(LENGTH), W::LocalTee(length), W::LocalGet(added)]);
    checked_add(total, oom, code);
    prepare_append(layout, [buffer, length, total, capacity, grown], code);
    layout.copy(buffer, W::LocalGet(length), suffix, added, code);
    layout.store(VALUE, buffer, code);
    layout.store(LENGTH, total, code);
    if track_encoding {
        sequence::track_encoding(layout, suffix, added, capacity, code);
    }
    code.push(W::LocalGet(0));
}

fn prepare_append(
    layout: Layout,
    [buffer, length, total, capacity, grown]: [u32; 5],
    code: &mut Vec<W<'static>>,
) {
    layout.receiver(code);
    code.extend([
        layout.get(VALUE),
        W::LocalTee(buffer),
        layout.cast_chars(),
        W::ArrayLen,
        W::LocalTee(capacity),
        W::LocalGet(total),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    // Preserve the old buffer until its contents have reached the new allocation.
    code.extend([
        W::LocalGet(capacity),
        W::I32Const(2),
        W::I32Mul,
        W::I32Const(2),
        W::I32Add,
        W::LocalTee(capacity),
        W::LocalGet(total),
        W::LocalGet(capacity),
        W::LocalGet(total),
        W::I32GtS,
        W::Select,
        W::ArrayNewDefault(layout.chars),
        W::LocalSet(grown),
    ]);
    layout.copy(grown, W::I32Const(0), buffer, length, code);
    code.extend([W::LocalGet(grown), W::LocalSet(buffer), W::End]);
}

fn checked_add(local: u32, oom: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Add,
        W::LocalTee(local),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(oom));
    code.push(W::End);
}
