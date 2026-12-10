//! Binary Throwable stack snapshots and StackTraceElement bodies.

mod element;
mod print;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::archive_runtime::Import;

use super::{
    Body, Signature, Value, concat,
    exceptions::{
        self, Builtin, FLAGS_FIELD, PAYLOAD, TRACE_CAPTURED, TRACE_DISABLED, TRACE_FIELD,
    },
    link::{Linker, NULL_REF},
};

pub(super) use element::{ELEMENT_FIELDS, Element};
pub(super) fn wire_slot(name: &str) -> Option<u32> {
    element::wire_slot(name)
}
pub(super) use print::{
    Sink, default_print, emit as emit_print, print_to, uncaught, uncaught_thread,
};

const ELEMENT_ARRAY: &str = "[Ljava/lang/StackTraceElement;";

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(super) enum Capture {
    Fill,
    Ensure,
}

#[derive(Clone, Copy)]
pub(super) struct CaptureLayout {
    pub(super) array: u32,
    chars: u32,
    string: u32,
    element: u32,
    capture: u32,
}

impl CaptureLayout {
    pub fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        Ok(Self {
            array: linker.classes.load(ELEMENT_ARRAY)?,
            chars: linker.classes.load("[C")?,
            string: linker.runtime_string(),
            element: linker.builtin_instance(Builtin::StackTraceElement),
            capture: linker.import(Import::CaptureStackTrace),
        })
    }

    pub(super) fn capture(self, code: &mut Vec<W<'static>>) {
        // The empty values carry the exact GC types into the Rust host.
        code.extend([
            W::ArrayNewFixed {
                array_type_index: self.array,
                array_size: 0,
            },
            W::StructNewDefault(self.element),
            W::StructNewDefault(self.string),
            W::ArrayNewFixed {
                array_type_index: self.chars,
                array_size: 0,
            },
            W::Call(self.capture),
        ]);
    }
}

impl Capture {
    pub fn emit(self, throwable: u32, layout: Option<CaptureLayout>) -> (Signature, Body) {
        let mut code = Vec::new();
        if let Some(layout) = layout {
            if self == Self::Ensure {
                code.extend(get(throwable, TRACE_FIELD, 0));
                code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
            }
            let mask = if self == Self::Ensure {
                TRACE_DISABLED | TRACE_CAPTURED
            } else {
                TRACE_DISABLED
            };
            writable(throwable, mask, &mut code);
            code.extend([W::LocalGet(0), cast(throwable)]);
            layout.capture(&mut code);
            code.extend([set(throwable, TRACE_FIELD), W::End]);
            if self == Self::Ensure {
                code.push(W::End);
            }
        }
        code.extend([W::LocalGet(0), W::End]);
        let reference = Value::Ref(throwable);
        (
            Signature {
                params: vec![reference],
                result: Some(reference),
            },
            Body::new([], code),
        )
    }
}

pub(super) fn get_trace<R: Read + Seek>(
    throwable: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let array = linker.enable_stack_traces()?.array;
    let storage = linker.classes.reference_array().expect("reference array");
    code.extend(get(throwable, TRACE_FIELD, 0));
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 0,
        },
        W::Return,
        W::End,
    ]);
    copy(array, storage, 1, 2, 3, &mut code);
    code.extend([W::LocalGet(3), W::End]);
    Ok(Body::new([PAYLOAD, ValType::I32, PAYLOAD], code))
}

pub(super) fn set_trace<R: Read + Seek>(
    throwable: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let array = linker.classes.load(ELEMENT_ARRAY)?;
    let storage = linker.classes.reference_array().expect("reference array");
    let null = linker.exception(Builtin::NullPointerException);
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(null));
    code.push(W::End);
    copy(array, storage, 1, 2, 3, &mut code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(4),
        W::LocalGet(2),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(3),
        cast(array),
        W::LocalGet(4),
        W::ArrayGet(array),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    code.extend([
        W::Call(concat::word("stackTrace[", linker)),
        W::LocalGet(4),
        W::I64ExtendI32S,
        W::Call(linker.integral_chars()),
        cast(chars),
        W::StructNew(string),
        W::Call(concat::word("]", linker)),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(1),
    ]);
    code.extend(exceptions::new_throwable(
        null,
        W::RefNull(NULL_REF),
        W::LocalGet(1),
        false,
    ));
    code.push(W::Throw(exceptions::TAG));
    code.extend([
        W::End,
        W::LocalGet(4),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(4),
        W::Br(0),
        W::End,
        W::End,
    ]);
    writable(throwable, TRACE_DISABLED, &mut code);
    code.extend([
        W::LocalGet(0),
        cast(throwable),
        W::LocalGet(3),
        set(throwable, TRACE_FIELD),
        W::End,
        W::End,
    ]);
    Ok(Body::new([ValType::I32, PAYLOAD, ValType::I32], code))
}

pub(super) fn copy(
    array: u32,
    storage: u32,
    source: u32,
    length: u32,
    result: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(source),
        cast(storage),
        W::ArrayLen,
        W::LocalTee(length),
        W::ArrayNewDefault(array),
        W::LocalTee(result),
        cast(storage),
        W::I32Const(0),
        W::LocalGet(source),
        cast(storage),
        W::I32Const(0),
        W::LocalGet(length),
        W::ArrayCopy {
            array_type_index_dst: storage,
            array_type_index_src: storage,
        },
    ]);
}

fn writable(throwable: u32, mask: i32, code: &mut Vec<W<'static>>) {
    code.extend(get(throwable, FLAGS_FIELD, 0));
    code.extend([
        W::I32Const(mask),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn get(class: u32, field: u32, local: u32) -> [W<'static>; 3] {
    [
        W::LocalGet(local),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index: field,
        },
    ]
}

fn set(class: u32, field: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: field,
    }
}
