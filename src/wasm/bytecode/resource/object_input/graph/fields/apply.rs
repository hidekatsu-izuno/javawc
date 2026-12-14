//! Match stream fields to local archive storage and validate before writing.

use super::super::*;
use crate::java::classfile::{FieldRef, STATIC, TRANSIENT};
use crate::wasm::bytecode::resource::serialization::{named, persistent};

pub(super) const SCHEMA: i32 = 0;
pub(in crate::wasm::bytecode) const CHECK: i32 = 1;
pub(in crate::wasm::bytecode) const STORE: i32 = 2;
pub(super) const LEGACY_STORE: i32 = 3;

const WIRE: u32 = 0;
const INSTANCE: u32 = 1;
const NAME_LOCAL: u32 = 2;
const KIND: u32 = 3;
const PRIMITIVE: u32 = 4;
const REFERENCE: u32 = 5;
const MODE: u32 = 6;
const MESSAGE: u32 = 7;
const METADATA_MEMBER: u32 = 8;
const METADATA_KIND: u32 = 9;

pub(in crate::wasm::bytecode) struct Dispatch {
    wire: u32,
    string: u32,
    equals: u32,
}

impl Dispatch {
    pub fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Self {
        Self {
            wire: linker.builtin_instance(WIRE_CLASS),
            string: linker.runtime_string(),
            equals: linker.string_equals(),
        }
    }

    pub fn emit(self, targets: &[(u32, u32, u32)]) -> (Signature, Body) {
        let mut code = Vec::new();
        field(self.wire, NAME, WIRE, &mut code);
        code.push(W::LocalSet(MESSAGE));
        for &(_, name, setter) in targets {
            code.extend([
                W::LocalGet(MESSAGE),
                W::Call(name),
                W::Call(self.equals),
                W::If(BlockType::Empty),
            ]);
            code.extend((WIRE..=MODE).map(W::LocalGet));
            code.extend([W::Call(setter), W::Return, W::End]);
        }
        code.push(W::End);
        (
            signature(self.wire, self.string),
            Body::new([PAYLOAD], code),
        )
    }
}

pub(in crate::wasm::bytecode) fn factory<R: Read + Seek>(
    target: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let wire = linker.builtin_instance(WIRE_CLASS);
    let string = linker.runtime_string();
    if linker.classes.builtin(target) == Some(Builtin::Proxy) {
        // Proxy.h is declared in the platform class but must pass the same
        // assignment checks as an application field, including readResolve.
        let mut code = vec![
            W::LocalGet(NAME_LOCAL),
            W::Call(concat::word("h", linker)),
            W::Call(linker.string_equals()),
            W::If(BlockType::Empty),
        ];
        apply_field(
            target,
            wire,
            "h",
            "Ljava/lang/reflect/InvocationHandler;",
            linker,
            &mut code,
        )?;
        // A proxy created by the runtime lives in another Wasm image. Its
        // constructor received null, so publish the actual handler here for
        // interface dispatch when the proxy invokes it in that image.
        if linker.classes.shared_builtin_state() {
            code.extend([
                W::LocalGet(REFERENCE),
                W::Call(linker.import(crate::wasm::archive_runtime::Import::PublishSharedObject)),
            ]);
        }
        code.extend([W::End, W::End]);
        return Ok((signature(wire, string), Body::new([PAYLOAD], code)));
    }
    if serialization::platform::linked(target, linker).is_some() {
        return Ok((
            signature(wire, string),
            super::super::platform::apply(target, linker)?,
        ));
    }
    let file = linker
        .classes
        .file(target)
        .expect("archive serialization class");
    let mut code = Vec::new();
    let custom = persistent::declaration(&file).is_some();
    code.extend([
        W::LocalGet(MODE),
        W::If(BlockType::Empty),
        W::LocalGet(INSTANCE),
        W::RefTestNonNull(HeapType::Concrete(target)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::End,
    ]);
    if custom {
        lookup_persistent(wire, linker, &mut code)?;
    }
    let equals = linker.string_equals();
    let excluded = if custom { STATIC } else { STATIC | TRANSIENT };
    for member in file
        .fields
        .iter()
        .filter(|field| field.access & excluded == 0)
    {
        code.extend([
            W::LocalGet(NAME_LOCAL),
            W::Call(concat::word(&member.name, linker)),
            W::Call(equals),
        ]);
        if custom {
            let member_class = linker.builtin_instance(serialization::MEMBER);
            code.extend([
                W::LocalGet(METADATA_MEMBER),
                W::Call(persistent::field_signature(member_class, linker)?),
                W::Call(concat::word(&member.descriptor, linker)),
                W::Call(equals),
                W::I32And,
            ]);
        }
        code.push(W::If(BlockType::Empty));
        apply_field(
            target,
            wire,
            &member.name,
            &member.descriptor,
            linker,
            &mut code,
        )?;
        code.extend([W::Return, W::End]);
    }
    code.push(W::End);
    let locals = if custom {
        vec![PAYLOAD, PAYLOAD, ValType::I32]
    } else {
        vec![PAYLOAD]
    };
    Ok((signature(wire, string), Body::new(locals, code)))
}

fn lookup_persistent<R: Read + Seek>(
    wire: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(wire, LOCAL_DESCRIPTOR, WIRE, code);
    code.extend([
        W::LocalGet(NAME_LOCAL),
        W::Call(virtual_call(
            serialization::DESCRIPTOR,
            "getField",
            named::FIND_FIELD,
            linker,
        )?),
        W::LocalTee(METADATA_MEMBER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(MODE),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(METADATA_MEMBER),
        W::Call(virtual_call(
            serialization::MEMBER,
            "getTypeCode",
            "()C",
            linker,
        )?),
        W::LocalSet(METADATA_KIND),
        W::LocalGet(KIND),
        W::LocalGet(METADATA_KIND),
        W::I32Ne,
    ]);
    super::is_reference(KIND, code);
    super::is_reference(METADATA_KIND, code);
    code.extend([W::I32And, W::I32Eqz, W::I32And, W::If(BlockType::Empty)]);
    invalid_field(
        wire,
        WIRE,
        "incompatible types for field ",
        Some(NAME_LOCAL),
        MESSAGE,
        linker,
        code,
    );
    code.extend([W::End, W::Return, W::End]);
    Ok(())
}

fn signature(wire: u32, string: u32) -> Signature {
    Signature {
        params: vec![
            Value::Ref(wire),
            Value::Ref(OBJECT_TYPE),
            Value::Ref(string),
            Value::Int,
            Value::Long,
            Value::Ref(OBJECT_TYPE),
            Value::Int,
        ],
        result: None,
    }
}

fn apply_field<R: Read + Seek>(
    target: u32,
    wire: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let shape = descriptor.as_bytes()[0];
    let reference = matches!(shape, b'L' | b'[');
    code.extend([W::LocalGet(MODE), W::I32Eqz, W::If(BlockType::Empty)]);
    if reference {
        super::is_reference(KIND, code);
        code.push(W::I32Eqz);
    } else {
        code.extend([W::LocalGet(KIND), W::I32Const(i32::from(shape)), W::I32Ne]);
    }
    code.push(W::If(BlockType::Empty));
    invalid_field(
        wire,
        WIRE,
        "incompatible types for field ",
        Some(NAME_LOCAL),
        MESSAGE,
        linker,
        code,
    );
    code.extend([W::End, W::Return, W::End]);

    let slot = linker.constant_field(
        target,
        &FieldRef {
            class: linker.classes.name(target).to_owned(),
            name: name.to_owned(),
            descriptor: descriptor.to_owned(),
        },
        false,
    );
    let slot = match slot {
        Ok(slot) => slot,
        Err(error) if error.is::<exceptions::LinkageFailure>() => {
            fail(
                Builtin::UnsupportedOperationException,
                "Local stream field type is unavailable",
                linker,
                code,
            );
            return Ok(());
        }
        Err(error) => return Err(error),
    };
    if let Value::Ref(expected) = slot.kind {
        code.extend([
            W::LocalGet(MODE),
            W::I32Const(1),
            W::I32And,
            W::If(BlockType::Empty),
        ]);
        if linker
            .classes
            .missing_verification_dependency(expected)
            .is_some()
        {
            fail(
                Builtin::UnsupportedOperationException,
                "Local stream field type is unavailable",
                linker,
                code,
            );
        } else {
            check_value(target, expected, name, linker, code)?;
        }
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(MODE),
        W::I32Const(CHECK),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
        W::LocalGet(INSTANCE),
        cast(target),
    ]);
    if reference {
        code.push(W::LocalGet(REFERENCE));
    } else {
        code.push(W::LocalGet(PRIMITIVE));
        match shape {
            b'J' => {}
            b'D' => code.push(W::F64ReinterpretI64),
            b'F' => code.extend([W::I32WrapI64, W::F32ReinterpretI32]),
            b'Z' => code.extend([W::I64Eqz, W::I32Eqz]),
            b'B' => code.extend([W::I32WrapI64, W::I32Extend8S]),
            b'S' => code.extend([W::I32WrapI64, W::I32Extend16S]),
            _ => code.push(W::I32WrapI64),
        }
    }
    code.push(W::StructSet {
        struct_type_index: target,
        field_index: slot.index,
    });
    Ok(())
}

fn check_value<R: Read + Seek>(
    target: u32,
    expected: u32,
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(REFERENCE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(REFERENCE),
    ]);
    linker.type_test(expected, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    let get_class = virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", linker)?;
    let get_name = virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
    let field = format!(
        " to field {}.{} of type {} in instance of ",
        linker.classes.binary_name(target),
        name,
        linker.classes.binary_name(expected),
    );
    code.extend([
        W::Call(concat::word("cannot assign instance of ", linker)),
        W::LocalGet(REFERENCE),
        W::Call(get_class),
        W::Call(get_name),
        W::Call(concat::word(&field, linker)),
        W::LocalGet(INSTANCE),
        W::Call(get_class),
        W::Call(get_name),
        W::Call(linker.concatenate_strings(4)),
        W::LocalSet(MESSAGE),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::ClassCastException),
        W::LocalGet(MESSAGE),
        code,
    );
    code.extend([W::End, W::End]);
    Ok(())
}

pub(super) fn invalid_field<R: Read + Seek>(
    wire: u32,
    descriptor: u32,
    reason: &str,
    name: Option<u32>,
    message: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(wire, NAME, descriptor, code);
    let reason = format!("; {reason}");
    code.push(W::Call(concat::word(&reason, linker)));
    if let Some(name) = name {
        code.push(W::LocalGet(name));
    }
    code.extend([
        W::Call(linker.concatenate_strings(2 + u32::from(name.is_some()))),
        W::LocalSet(message),
    ]);
    exceptions::throw_new_with_message(linker.exception(INVALID_CLASS), W::LocalGet(message), code);
}
