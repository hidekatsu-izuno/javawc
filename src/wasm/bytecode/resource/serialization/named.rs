//! Named serialization field access shared by GetField and PutField.

use super::*;

pub(in crate::wasm::bytecode) const OBJECT_STREAM_CLASS: &str = "()Ljava/io/ObjectStreamClass;";
pub(in crate::wasm::bytecode) const FIND_FIELD: &str =
    "(Ljava/lang/String;)Ljava/io/ObjectStreamField;";

pub(super) const PUT_FIELDS: &[ValType] = &[PAYLOAD; 4];
pub(in crate::wasm::bytecode) const PUT_STREAM: u32 = 0;
pub(in crate::wasm::bytecode) const PUT_DESCRIPTOR: u32 = 1;
pub(in crate::wasm::bytecode) const PUT_PRIMITIVES: u32 = 2;
pub(in crate::wasm::bytecode) const PUT_REFERENCES: u32 = 3;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    StreamClass,
    Defaulted,
    Get(u8),
    Put(u8),
    Write,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, descriptor => Self;
        (Class::GetField | Class::PutField, "<init>", "()V") => Self::Init,
        (Class::GetField | Class::WireValues, "getObjectStreamClass", OBJECT_STREAM_CLASS) => Self::StreamClass,
        (Class::GetField | Class::WireValues, "defaulted", "(Ljava/lang/String;)Z") => Self::Defaulted,
        (Class::GetField | Class::WireValues, "get",
            "(Ljava/lang/String;Z)Z" | "(Ljava/lang/String;B)B" | "(Ljava/lang/String;C)C" |
            "(Ljava/lang/String;S)S" | "(Ljava/lang/String;I)I" | "(Ljava/lang/String;J)J" |
            "(Ljava/lang/String;F)F" | "(Ljava/lang/String;D)D" |
            "(Ljava/lang/String;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Get(kind(descriptor)),
        (Class::PutField | Class::PutValues, "put",
            "(Ljava/lang/String;Z)V" | "(Ljava/lang/String;B)V" | "(Ljava/lang/String;C)V" |
            "(Ljava/lang/String;S)V" | "(Ljava/lang/String;I)V" | "(Ljava/lang/String;J)V" |
            "(Ljava/lang/String;F)V" | "(Ljava/lang/String;D)V" |
            "(Ljava/lang/String;Ljava/lang/Object;)V") => Self::Put(kind(descriptor)),
        (Class::PutField | Class::PutValues, "write", "(Ljava/io/ObjectOutput;)V") => Self::Write,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => Ok(vec![]),
            Self::StreamClass => {
                super::super::object_input::graph::named_fields::descriptor(class, linker, code)
            }
            Self::Defaulted | Self::Get(_) => {
                let kind = match self {
                    Self::Get(kind) => Some(kind),
                    _ => None,
                };
                super::super::object_input::graph::named_fields::get(class, kind, linker, code)
            }
            Self::Put(kind) => super::super::object_output::graph::named_fields::put_value(
                class, kind, linker, code,
            ),
            Self::Write => super::super::object_output::graph::named_fields::deprecated_write(
                class, linker, code,
            ),
        }
    }
}

fn kind(descriptor: &str) -> u8 {
    descriptor
        .trim_start_matches("(Ljava/lang/String;")
        .as_bytes()[0]
}

pub(in crate::wasm::bytecode) fn width(kind: u8) -> u32 {
    match kind {
        b'Z' | b'B' => 1,
        b'C' | b'S' => 2,
        b'I' | b'F' => 4,
        b'J' | b'D' => 8,
        _ => unreachable!("primitive field width"),
    }
}

pub(in crate::wasm::bytecode) fn matches_kind(
    expected: Option<u8>,
    actual: u32,
    code: &mut Vec<W<'static>>,
) {
    match expected {
        None => code.push(W::I32Const(1)),
        Some(kind) => {
            code.extend([W::LocalGet(actual), W::I32Const(i32::from(kind)), W::I32Eq]);
            if kind == b'L' {
                code.extend([
                    W::LocalGet(actual),
                    W::I32Const(i32::from(b'[')),
                    W::I32Eq,
                    W::I32Or,
                ]);
            }
        }
    }
}

pub(in crate::wasm::bytecode) fn no_field<R: Read + Seek>(
    expected: Option<u8>,
    name: u32,
    message: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let kind = match expected {
        None => "null",
        Some(b'L') => "class java.lang.Object",
        Some(kind) => Primitive::of(kind).expect("recognized field kind").name(),
    };
    code.extend([
        W::Call(concat::word("no such field ", linker)),
        W::LocalGet(name),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("null", linker)),
        W::Else,
        W::LocalGet(name),
        W::End,
        W::Call(concat::word(&format!(" with type {kind}"), linker)),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(message),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(message),
        code,
    );
}
