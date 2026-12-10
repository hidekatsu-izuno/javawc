//! Signature-polymorphic access through byte-array and field VarHandles.

pub(in crate::wasm::bytecode) mod fields;

use std::io::{Read, Seek};

use anyhow::{Context, Result, ensure};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{ABSTRACT, FINAL, MethodRef, NATIVE, PUBLIC, STATIC, VARARGS},
    wasm::bytecode::{
        Body, Signature, Value,
        boxing::Primitive,
        classes::OBJECT,
        collections, concat,
        documents::{field, nonnull},
        exceptions::{self, Builtin, PAYLOAD},
        link::{Linker, NULL_REF},
        nio::{
            self,
            primitive::{self, Kind},
        },
        reflection::Type,
    },
};

use super::Class;

const HANDLES: Builtin = Builtin::Language(Class::MethodHandles);
pub(in crate::wasm::bytecode) const HANDLE: Builtin = Builtin::Language(Class::VarHandle);
const VIEW: Builtin = Builtin::Language(Class::ByteArrayVarHandle);
const ORDER: Builtin = Builtin::Nio(nio::Class::ByteOrder);
const FACTORY: &str = "(Ljava/lang/Class;Ljava/nio/ByteOrder;)Ljava/lang/invoke/VarHandle;";
const ERASED_GET: &str = "([Ljava/lang/Object;)Ljava/lang/Object;";
const ERASED_SET: &str = "([Ljava/lang/Object;)V";
const HANDLE_RESULT: &str = "()Ljava/lang/invoke/VarHandle;";
const KIND: u32 = 0;
const LITTLE: u32 = 1;
const EXACT: u32 = 2;
const WRONG_TYPE: Builtin = Builtin::WrongMethodTypeException;
const VOID: Type = Type::Primitive(Primitive::Void);
const VIEWS: [(Primitive, Kind); 6] = [
    (Primitive::Char, Kind::Char),
    (Primitive::Short, Kind::Short),
    (Primitive::Int, Kind::Int),
    (Primitive::Long, Kind::Long),
    (Primitive::Float, Kind::Float),
    (Primitive::Double, Kind::Double),
];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Factory,
    ErasedAccess,
    VariableType,
    CoordinateTypes,
    Description,
    HasExactBehavior,
    InvokeBehavior(bool, bool),
    FieldBehavior(bool),
}

impl Method {
    const METHODS: &[(&str, &str, Self)] = &[
        ("get", ERASED_GET, Self::ErasedAccess),
        ("set", ERASED_SET, Self::ErasedAccess),
        ("varType", "()Ljava/lang/Class;", Self::VariableType),
        (
            "coordinateTypes",
            "()Ljava/util/List;",
            Self::CoordinateTypes,
        ),
        ("toString", "()Ljava/lang/String;", Self::Description),
        ("hasInvokeExactBehavior", "()Z", Self::HasExactBehavior),
        (
            "withInvokeExactBehavior",
            HANDLE_RESULT,
            Self::InvokeBehavior(true, false),
        ),
        (
            "withInvokeBehavior",
            HANDLE_RESULT,
            Self::InvokeBehavior(false, false),
        ),
    ];

    pub(super) fn find(builtin: Builtin, name: &str, descriptor: &str) -> Option<Self> {
        if builtin == HANDLES {
            return ((name, descriptor) == ("byteArrayViewVarHandle", FACTORY))
                .then_some(Self::Factory);
        }
        if matches!(builtin, HANDLE | VIEW | fields::FIELD_HANDLE) {
            let method = Self::METHODS
                .iter()
                .find_map(|&(name_, descriptor_, method)| {
                    ((name, descriptor) == (name_, descriptor_)).then_some(method)
                })?;
            return match (builtin, method) {
                (VIEW, Self::InvokeBehavior(exact, _)) => Some(Self::InvokeBehavior(exact, true)),
                (fields::FIELD_HANDLE, Self::InvokeBehavior(exact, _)) => {
                    Some(Self::FieldBehavior(exact))
                }
                (HANDLE, _) => Some(method),
                _ => None,
            };
        }
        None
    }

    pub(super) fn signatures(
        builtin: Builtin,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        (builtin == HANDLES)
            .then_some(("byteArrayViewVarHandle", FACTORY))
            .into_iter()
            .chain(
                Self::METHODS
                    .iter()
                    .filter_map(move |&(name, descriptor, method)| {
                        (builtin == HANDLE
                            || matches!(builtin, VIEW | fields::FIELD_HANDLE)
                                && matches!(method, Self::InvokeBehavior(..)))
                        .then_some((name, descriptor))
                    }),
            )
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Description => 12,
            Self::HasExactBehavior | Self::InvokeBehavior(..) | Self::FieldBehavior(_) => 16,
            _ => 9,
        }
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | match self {
                Self::Factory => STATIC,
                Self::ErasedAccess => FINAL | NATIVE | VARARGS,
                Self::Description => FINAL,
                Self::InvokeBehavior(_, false) => ABSTRACT,
                _ => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Factory => factory(linker, code)?,
            Self::ErasedAccess => {
                let error = if linker.classes.target_release() >= 24 {
                    Builtin::UnsupportedOperationException
                } else {
                    // Earlier HotSpot versions could not bind the reflected native method.
                    Builtin::UnsatisfiedLinkError
                };
                throw(error, linker, code);
            }
            Self::HasExactBehavior => field(class, EXACT, 0, code),
            Self::InvokeBehavior(exact, true) | Self::FieldBehavior(exact) => {
                field(class, EXACT, 0, code);
                code.extend([
                    W::I32Const(i32::from(exact)),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Return,
                    W::End,
                ]);
                field(class, KIND, 0, code);
                field(class, LITTLE, 0, code);
                code.push(W::I32Const(i32::from(exact)));
                if matches!(self, Self::FieldBehavior(_)) {
                    for slot in 3..7 {
                        field(class, slot, 0, code);
                    }
                }
                code.push(W::StructNew(class));
            }
            Self::InvokeBehavior(_, false) => code.push(W::Unreachable),
            Self::CoordinateTypes => {
                fields::field_metadata(self, class, linker, code)?;
                let array = linker.classes.load("[B")?;
                code.extend([
                    W::Call(linker.class_mirror(array).1),
                    W::Call(linker.primitive_mirror(Primitive::Int).1),
                ]);
                let method = MethodRef {
                    class: Builtin::Collections(collections::Class::List).name().into(),
                    name: "of".into(),
                    descriptor: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/util/List;".into(),
                };
                code.push(W::Call(linker.call(class, &method, true)?));
            }
            Self::VariableType | Self::Description => {
                fields::field_metadata(self, class, linker, code)?;
                for (primitive, _) in VIEWS {
                    field(class, KIND, 0, code);
                    code.extend([
                        W::I32Const(primitive as i32),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                    ]);
                    if matches!(self, Self::VariableType) {
                        code.push(W::Call(linker.primitive_mirror(primitive).1));
                    } else {
                        let display = format!(
                            "VarHandle[varType={}, coord=[class [B, int]]",
                            primitive.name()
                        );
                        code.push(W::Call(concat::word(&display, linker)));
                    }
                    code.extend([W::Return, W::End]);
                }
                code.push(W::Unreachable);
            }
        }
        Ok(vec![])
    }
}

fn factory<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    nonnull(1, linker, code);
    nonnull(0, linker, code);
    let order = linker.classes.load_builtin(ORDER);
    let view = linker.builtin_instance(VIEW);
    for (primitive, _) in VIEWS {
        let array = linker
            .classes
            .load(&format!("[{}", primitive.descriptor()))?;
        code.extend([
            W::LocalGet(0),
            W::Call(linker.class_mirror(array).1),
            W::RefEq,
            W::If(BlockType::Empty),
            W::I32Const(primitive as i32),
        ]);
        field(order, 1, 1, code);
        code.extend([W::I32Const(0), W::StructNew(view), W::Return, W::End]);
    }
    let is_array = MethodRef {
        class: Builtin::Class.name().into(),
        name: "isArray".into(),
        descriptor: "()Z".into(),
    };
    code.extend([
        W::LocalGet(0),
        W::Call(linker.virtual_call(OBJECT, &is_array, false)?.0),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let to_string = MethodRef {
        class: Builtin::Class.name().into(),
        name: "toString".into(),
        descriptor: "()Ljava/lang/String;".into(),
    };
    code.extend([
        W::Call(concat::word("not an array: ", linker)),
        W::LocalGet(0),
        W::Call(linker.virtual_call(OBJECT, &to_string, false)?.0),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(0),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(0),
        code,
    );
    code.push(W::End);
    throw(Builtin::UnsupportedOperationException, linker, code);
    Ok(())
}

fn throw<R: Read + Seek>(error: Builtin, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend(exceptions::throw_new(linker.exception(error)));
}

/// A direct invokevirtual uses its own descriptor. Reflection still resolves only
/// the public native declarations with their Object[] argument.
pub(in crate::wasm::bytecode) fn is_plain_access(name: &str) -> bool {
    matches!(name, "get" | "set")
}

pub(in crate::wasm::bytecode) fn access<R: Read + Seek>(
    reference: &MethodRef,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let write = reference.name == "set";
    let (mut parameters, mut result) = reference
        .descriptor
        .strip_prefix('(')
        .and_then(|descriptor| descriptor.split_once(')'))
        .context("invalid VarHandle descriptor")?;
    let mut types = Vec::new();
    while !parameters.is_empty() {
        let parameter = Type::parse(&mut parameters, linker)?;
        ensure!(parameter != VOID, "void VarHandle parameter");
        types.push(parameter);
    }
    let return_type = Type::parse(&mut result, linker)?;
    ensure!(result.is_empty(), "invalid VarHandle return descriptor");
    let handle = linker.classes.load_builtin(HANDLE);
    let signature = Signature {
        params: std::iter::once(Value::Ref(handle))
            .chain(types.iter().filter_map(|kind| kind.value()))
            .collect(),
        result: return_type.value(),
    };
    let mut code = Vec::new();
    nonnull(0, linker, &mut code);
    let field_locals = fields::access::emit(handle, &types, return_type, write, linker, &mut code)?;
    let byte_array = linker.classes.load("[B")?;
    let arity = if write { 3 } else { 2 };
    if types.len() == arity
        && matches!(types[0], Type::Reference(_))
        && can_unbox(types[1], Primitive::Int, linker)
    {
        let array_local = arity as u32 + 3;
        let index_local = array_local + 1;
        let little_local = array_local + 2;
        let bits_local = array_local + 3;
        let integer_text = linker.call(
            OBJECT,
            &MethodRef {
                class: Builtin::String.name().into(),
                name: "valueOf".into(),
                descriptor: "(I)Ljava/lang/String;".into(),
            },
            false,
        )?;
        for (primitive, kind) in VIEWS {
            let compatible = if write {
                can_unbox(types[2], primitive, linker)
            } else {
                can_return(primitive, return_type, linker)
            };
            if !compatible {
                continue;
            }
            field(handle, KIND, 0, &mut code);
            code.extend([
                W::I32Const(primitive as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            let exact = types[0] == Type::Reference(byte_array)
                && types[1] == Type::Primitive(Primitive::Int)
                && if write {
                    types[2] == Type::Primitive(primitive) && return_type == VOID
                } else {
                    return_type == Type::Primitive(primitive)
                };
            if !exact {
                field(handle, EXACT, 0, &mut code);
                reject(WRONG_TYPE, linker, &mut code);
            }
            code.push(W::LocalGet(1));
            linker.checked_cast(byte_array, array_local, &mut code);
            code.push(W::LocalSet(array_local));
            unbox_at(types[1], Primitive::Int, 2, linker, &mut code);
            code.push(W::LocalSet(index_local));
            if write {
                unbox_at(types[2], primitive, 3, linker, &mut code);
                kind.to_bits(&mut code);
                code.push(W::LocalSet(bits_local));
            }
            nonnull(array_local, linker, &mut code);
            bounds(
                byte_array,
                [array_local, index_local, little_local],
                kind.width(),
                integer_text,
                linker,
                &mut code,
            );
            field(handle, LITTLE, 0, &mut code);
            code.push(W::LocalSet(little_local));
            primitive::packed_access(
                byte_array,
                array_local,
                index_local,
                little_local,
                write.then_some(bits_local),
                kind.width(),
                &mut code,
            );
            if write {
                default_result(return_type, &mut code);
            } else {
                kind.from_bits(&mut code);
                convert_return(primitive, return_type, linker, &mut code);
            }
            code.extend([W::Return, W::End]);
        }
        throw(WRONG_TYPE, linker, &mut code);
        code.push(W::End);
        return Ok((
            signature,
            Body::new(
                field_locals
                    .into_iter()
                    .chain([PAYLOAD, ValType::I32, ValType::I32, ValType::I64]),
                code,
            ),
        ));
    }
    throw(WRONG_TYPE, linker, &mut code);
    code.push(W::End);
    Ok((signature, Body::new(field_locals, code)))
}

fn bounds<R: Read + Seek>(
    array: u32,
    [input, index, length]: [u32; 3],
    width: i32,
    integer_text: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(input),
        W::RefCastNonNull(HeapType::Concrete(array)),
        W::ArrayLen,
        W::I32Const(width - 1),
        W::I32Sub,
        W::LocalSet(length),
        W::LocalGet(index),
        W::I32Const(0),
        W::I32LtS,
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32GeS,
        W::I32Or,
        W::If(BlockType::Empty),
        W::Call(concat::word("Index ", linker)),
        W::LocalGet(index),
        W::Call(integer_text),
        W::Call(concat::word(" out of bounds for length ", linker)),
        W::LocalGet(length),
        W::Call(integer_text),
        W::Call(linker.concatenate_strings(4)),
        W::LocalSet(input),
    ]);
    let error = if linker.classes.target_release() >= 17 {
        Builtin::ArrayIndexOutOfBoundsException
    } else {
        Builtin::IndexOutOfBoundsException
    };
    exceptions::throw_new_with_message(linker.exception(error), W::LocalGet(input), code);
    code.push(W::End);
}

fn reject<R: Read + Seek>(error: Builtin, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    throw(error, linker, code);
    code.push(W::End);
}

fn wrapper<R: Read + Seek>(primitive: Primitive, linker: &mut Linker<R>) -> u32 {
    linker.classes.load_builtin(Builtin::Wrapper(primitive))
}

fn can_unbox<R: Read + Seek>(from: Type, to: Primitive, linker: &mut Linker<R>) -> bool {
    match from {
        Type::Primitive(from) => from.widens_to(to),
        Type::Reference(from) => {
            let exact = wrapper(to, linker);
            linker.classes.is_assignable(exact, from)
                || Primitive::by_wrapper(linker.classes.name(from))
                    .is_some_and(|from| from.widens_to(to))
        }
    }
}

fn unbox_at<R: Read + Seek>(
    from: Type,
    to: Primitive,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if let Type::Primitive(from) = from {
        code.push(W::LocalGet(local));
        from.convert(to, code);
        return;
    }
    let Type::Reference(from) = from else {
        unreachable!("primitive handled above");
    };
    nonnull(local, linker, code);
    let result = to.value().expect("VarHandle variable type").wasm();
    code.push(W::Block(BlockType::Result(result)));
    for primitive in Primitive::VALUES {
        if !primitive.widens_to(to) {
            continue;
        }
        let candidate = wrapper(primitive, linker);
        if !linker.classes.is_assignable(candidate, from) {
            continue;
        }
        code.extend([
            W::LocalGet(local),
            W::RefTestNonNull(HeapType::Concrete(candidate)),
            W::If(BlockType::Empty),
        ]);
        field(candidate, 0, local, code);
        primitive.convert(to, code);
        code.extend([W::Br(1), W::End]);
    }
    throw(Builtin::ClassCastException, linker, code);
    code.push(W::End);
}

fn can_return<R: Read + Seek>(from: Primitive, to: Type, linker: &mut Linker<R>) -> bool {
    match to {
        Type::Primitive(to) => to == Primitive::Void || from.widens_to(to),
        Type::Reference(to) => {
            let source = wrapper(from, linker);
            linker.classes.is_assignable(source, to)
        }
    }
}

fn convert_return<R: Read + Seek>(
    from: Primitive,
    to: Type,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    match to {
        Type::Primitive(Primitive::Void) => code.push(W::Drop),
        Type::Primitive(to) => from.convert(to, code),
        Type::Reference(_) => code.push(W::Call(linker.wrapper_factory(from))),
    }
}

fn default_result(kind: Type, code: &mut Vec<W<'static>>) {
    if let Some(value) = kind.value() {
        code.push(match value {
            Value::Int => W::I32Const(0),
            Value::Long => W::I64Const(0),
            Value::Float => W::F32Const(0.0_f32.into()),
            Value::Double => W::F64Const(0.0_f64.into()),
            _ => W::RefNull(NULL_REF),
        });
    }
}
