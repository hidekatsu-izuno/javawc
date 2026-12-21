//! Signature-polymorphic access through array, byte view, field and segment VarHandles.

pub(in crate::wasm::bytecode) mod lazy;
pub(in crate::wasm::bytecode) mod adapt;
mod view;
mod desc;
use view::{View, ViewAccess};
pub(in crate::wasm::bytecode) mod fields;
pub(in crate::wasm::bytecode) mod modes;
pub(in crate::wasm::bytecode) const MODE: Builtin = Builtin::Language(Class::VarHandleAccessMode);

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
use crate::wasm::archive_runtime::Import;

const HANDLES: Builtin = Builtin::Language(Class::MethodHandles);
pub(in crate::wasm::bytecode) const HANDLE: Builtin = Builtin::Language(Class::VarHandle);
pub(in crate::wasm::bytecode) const SEGMENT_HANDLE: Builtin =
    Builtin::Language(Class::SegmentVarHandle);
const SEGMENT_COORDINATES: u32 = 5;
const SEGMENT_VARIABLE: u32 = 6;
const SEGMENT_MODES: u32 = 7;
const ARRAY: Builtin = Builtin::Language(Class::ArrayVarHandle);
pub(in crate::wasm::bytecode) const ARRAY_FACTORY: &str =
    "(Ljava/lang/Class;)Ljava/lang/invoke/VarHandle;";
const BUFFER_VIEW: Builtin = Builtin::Language(Class::ByteBufferVarHandle);
const BUFFER: Builtin = Builtin::Nio(nio::Class::ByteBuffer);
const VIEW: Builtin = Builtin::Language(Class::ByteArrayVarHandle);
const ORDER: Builtin = Builtin::Nio(nio::Class::ByteOrder);
const FACTORY: &str = "(Ljava/lang/Class;Ljava/nio/ByteOrder;)Ljava/lang/invoke/VarHandle;";
const ERASED_GET: &str = "([Ljava/lang/Object;)Ljava/lang/Object;";
const ERASED_BOOLEAN: &str = "([Ljava/lang/Object;)Z";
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
    Factory(Builtin),
    Fence(Import),
    ArrayFactory,
    ArrayBehavior(bool),
    ErasedAccess,
    ModeValues,
    ModeValueOf,
    FromMethod,
    MethodName,
    Supported,
    ModeType,
    ToMethodHandle,
    VariableType,
    CoordinateTypes,
    Description,
    DescribeConstable,
    Descriptor(desc::Operation),
    HasExactBehavior,
    InvokeBehavior(bool, bool),
    FieldBehavior(bool),
    SegmentBehavior(bool),
    AdaptedBehavior(bool),
    Adapt(adapt::Combinator),
    CheckFilter,
}

impl Method {
    const METHODS: &[(&str, &str, Self)] = &[
        ("fullFence", "()V", Self::Fence(Import::FullFence)),
        ("acquireFence", "()V", Self::Fence(Import::AcquireFence)),
        ("releaseFence", "()V", Self::Fence(Import::ReleaseFence)),
        ("loadLoadFence", "()V", Self::Fence(Import::AcquireFence)),
        ("storeStoreFence", "()V", Self::Fence(Import::ReleaseFence)),
        (
            "isAccessModeSupported",
            "(Ljava/lang/invoke/VarHandle$AccessMode;)Z",
            Self::Supported,
        ),
        (
            "accessModeType",
            "(Ljava/lang/invoke/VarHandle$AccessMode;)Ljava/lang/invoke/MethodType;",
            Self::ModeType,
        ),
        (
            "toMethodHandle",
            "(Ljava/lang/invoke/VarHandle$AccessMode;)Ljava/lang/invoke/MethodHandle;",
            Self::ToMethodHandle,
        ),
        ("varType", "()Ljava/lang/Class;", Self::VariableType),
        (
            "coordinateTypes",
            "()Ljava/util/List;",
            Self::CoordinateTypes,
        ),
        ("describeConstable", "()Ljava/util/Optional;", Self::DescribeConstable),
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
        if builtin == adapt::ADAPTED && (name, descriptor) == adapt::CHECK_FILTER {
            return Some(Self::CheckFilter);
        }
        if builtin == desc::DESC { return desc::Operation::find(name, descriptor).map(Self::Descriptor); }
        if builtin == MODE {
            return modes::METHODS
                .iter()
                .find_map(|&(n, d, op)| ((name, descriptor) == (n, d)).then_some(op));
        }
        if builtin == HANDLE
            && modes::ACCESS
                .iter()
                .any(|&(n, d, _)| (name, descriptor) == (n, d))
        {
            return Some(Self::ErasedAccess);
        }
        if builtin == HANDLES {
            return match (name, descriptor) {
                ("byteArrayViewVarHandle", FACTORY) => Some(Self::Factory(VIEW)),
                ("byteBufferViewVarHandle", FACTORY) => Some(Self::Factory(BUFFER_VIEW)),
                ("arrayElementVarHandle", ARRAY_FACTORY) => Some(Self::ArrayFactory),
                _ => adapt::Combinator::METHODS.iter().find_map(|&(n, d, op)| {
                    ((name, descriptor) == (n, d)).then_some(Self::Adapt(op))
                }),
            };
        }
        if matches!(
            builtin,
            HANDLE | VIEW | BUFFER_VIEW | ARRAY | fields::FIELD_HANDLE | SEGMENT_HANDLE | adapt::ADAPTED
        ) {
            let method = Self::METHODS
                .iter()
                .find_map(|&(name_, descriptor_, method)| {
                    ((name, descriptor) == (name_, descriptor_)).then_some(method)
                })?;
            return match (builtin, method) {
                (ARRAY, Self::InvokeBehavior(exact, _)) => Some(Self::ArrayBehavior(exact)),
                (VIEW | BUFFER_VIEW, Self::InvokeBehavior(exact, _)) => {
                    Some(Self::InvokeBehavior(exact, true))
                }
                (fields::FIELD_HANDLE, Self::InvokeBehavior(exact, _)) => {
                    Some(Self::FieldBehavior(exact))
                }
                (SEGMENT_HANDLE, Self::InvokeBehavior(exact, _)) => {
                    Some(Self::SegmentBehavior(exact))
                }
                (adapt::ADAPTED, Self::InvokeBehavior(exact, _)) => Some(Self::AdaptedBehavior(exact)),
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
            .then_some([
                ("byteArrayViewVarHandle", FACTORY),
                ("byteBufferViewVarHandle", FACTORY),
                ("arrayElementVarHandle", ARRAY_FACTORY),
            ])
            .into_iter()
            .flatten()
            .chain((builtin == adapt::ADAPTED).then_some(adapt::CHECK_FILTER))
            .chain(adapt::Combinator::METHODS.iter().filter_map(move |&(n, d, _)| {
                (builtin == HANDLES).then_some((n, d))
            }))
            .chain(desc::Operation::signatures().filter(move |_| builtin == desc::DESC))
            .chain(
                modes::METHODS
                    .iter()
                    .filter_map(move |&(n, d, _)| (builtin == MODE).then_some((n, d))),
            )
            .chain(
                modes::ACCESS
                    .iter()
                    .filter_map(move |&(n, d, _)| (builtin == HANDLE).then_some((n, d))),
            )
            .chain(
                Self::METHODS
                    .iter()
                    .filter_map(move |&(name, descriptor, method)| {
                        (builtin == HANDLE
                            || matches!(
                                builtin,
                                VIEW | BUFFER_VIEW | ARRAY | fields::FIELD_HANDLE | SEGMENT_HANDLE | adapt::ADAPTED
                            ) && matches!(method, Self::InvokeBehavior(..)))
                        .then_some((name, descriptor))
                    }),
            )
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Description | Self::DescribeConstable | Self::Descriptor(_) => 12,
            Self::HasExactBehavior
            | Self::InvokeBehavior(..)
            | Self::ArrayBehavior(_)
            | Self::FieldBehavior(_) => 16,
            Self::SegmentBehavior(_) | Self::AdaptedBehavior(_) | Self::Adapt(_) | Self::CheckFilter => 22,
            _ => 9,
        }
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | match self {
                Self::Adapt(op) => op.flags(),
                Self::Descriptor(op) => op.flags(),
                Self::CheckFilter
                | Self::Factory(_)
                | Self::Fence(_)
                | Self::ArrayFactory
                | Self::ModeValues
                | Self::ModeValueOf
                | Self::FromMethod => STATIC,
                Self::ErasedAccess => FINAL | NATIVE | VARARGS,
                Self::Description | Self::ModeType => FINAL,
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
            Self::CheckFilter => return super::method_handle::variable::check_filter(linker, code),
            Self::Adapt(op) => return op.emit(class, linker, code),
            Self::Descriptor(op) => return op.emit(class, linker, code),
            Self::DescribeConstable => return desc::describe_constable(class, linker, code),
            Self::Fence(import) => code.push(W::Call(linker.import(import))),
            Self::ModeValues => super::super::enums::values(MODE, linker, code)?,
            Self::ModeValueOf => super::super::enums::value_of(MODE, linker, code),
            Self::MethodName | Self::FromMethod => modes::name(self, linker, code),
            Self::Supported => modes::supported(linker, code)?,
            Self::ModeType => modes::method_type(linker, code)?,
            Self::ToMethodHandle => {
                nonnull(1, linker, code);
                let locals = if linker.classes.target_release() >= 22 {
                    adapt::to_method_handle(linker, code)?
                } else {
                    Vec::new()
                };
                super::method_handle::variable::create(linker, code)?;
                return Ok(locals);
            }
            Self::Factory(kind) => factory(kind, linker, code)?,
            Self::ArrayFactory => {
                nonnull(0, linker, code);
                let component = super::super::documents::virtual_call(
                    Builtin::Class,
                    "getComponentType",
                    "()Ljava/lang/Class;",
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::Call(component),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                not_array(linker, code)?;
                code.extend([
                    W::End,
                    W::I32Const(-2),
                    W::I32Const(0),
                    W::I32Const(0),
                    W::LocalGet(0),
                    W::LocalGet(0),
                    W::Call(component),
                    W::StructNew(linker.builtin_instance(ARRAY)),
                ]);
            }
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
            Self::InvokeBehavior(exact, true)
            | Self::ArrayBehavior(exact)
            | Self::AdaptedBehavior(exact)
            | Self::SegmentBehavior(exact)
            | Self::FieldBehavior(exact) => {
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
                let end = match self {
                    Self::ArrayBehavior(_) => 5,
                    Self::FieldBehavior(_) => 7,
                    Self::AdaptedBehavior(_) => adapt::CACHE,
                    Self::SegmentBehavior(_) => SEGMENT_MODES + 1,
                    _ => 3,
                };
                for slot in 3..end {
                    field(class, slot, 0, code);
                }
                if matches!(self, Self::AdaptedBehavior(_)) {
                    adapt::finish_adapter(linker, code)?;
                } else {
                    code.push(W::StructNew(class));
                }
            }
            Self::InvokeBehavior(_, false) => code.push(W::Unreachable),
            Self::CoordinateTypes => {
                fields::field_metadata(self, class, linker, code)?;
                let array = linker.classes.load("[B")?;
                let buffer = linker.classes.load_builtin(BUFFER);
                code.extend([
                    W::LocalGet(0),
                    W::RefTestNonNull(HeapType::Concrete(linker.classes.load_builtin(BUFFER_VIEW))),
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(linker.class_mirror(buffer).1),
                    W::Else,
                    W::Call(linker.class_mirror(array).1),
                    W::End,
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
                        code.extend([
                            W::LocalGet(0),
                            W::RefTestNonNull(HeapType::Concrete(
                                linker.classes.load_builtin(BUFFER_VIEW),
                            )),
                            W::If(BlockType::Result(PAYLOAD)),
                            W::Call(concat::word(
                                &display.replace("[B", "java.nio.ByteBuffer"),
                                linker,
                            )),
                            W::Else,
                            W::Call(concat::word(&display, linker)),
                            W::End,
                        ]);
                    }
                    code.extend([W::Return, W::End]);
                }
                code.push(W::Unreachable);
            }
        }
        Ok(vec![])
    }
}

fn factory<R: Read + Seek>(
    kind: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(1, linker, code);
    nonnull(0, linker, code);
    let order = linker.classes.load_builtin(ORDER);
    let view = linker.builtin_instance(kind);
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
    not_array(linker, code)?;
    code.push(W::End);
    throw(Builtin::UnsupportedOperationException, linker, code);
    Ok(())
}

fn not_array<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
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
    Ok(())
}

fn throw<R: Read + Seek>(error: Builtin, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend(exceptions::throw_new(linker.exception(error)));
}

// Unsupported access modes identify the requested operation in Java 25.
// Factory argument failures and reflective native entry points are separate.
fn unsupported_mode<R: Read + Seek>(
    mode: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if linker.classes.target_release() >= 25 {
        exceptions::throw_new_with_message(
            linker.exception(Builtin::UnsupportedOperationException),
            W::Call(concat::word(mode, linker)),
            code,
        );
    } else {
        throw(Builtin::UnsupportedOperationException, linker, code);
    }
}

fn reject_final_write<R: Read + Seek>(
    class: u32,
    mode: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(class, fields::MODIFIERS, 0, code);
    code.extend([
        W::I32Const(i32::from(FINAL)),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    unsupported_mode(mode, linker, code);
    code.push(W::End);
}

/// A direct invokevirtual uses its own descriptor. Reflection still resolves only
/// the public native declarations with their Object[] argument.
pub(in crate::wasm::bytecode) fn is_access(name: &str) -> bool {
    modes::ACCESS.iter().any(|&(method, _, _)| method == name)
}

pub(in crate::wasm::bytecode) fn access<R: Read + Seek>(
    reference: &MethodRef,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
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
    if linker.classes.target_release() >= 22 {
        super::super::foreign::variable::call_site(reference, types.len(), linker, &mut code)?;
    }
    // Cooperative guest threads observe program order. Field and array element
    // operations are already indivisible between scheduling points.
    let (write, ordered) = match reference.name.as_str() {
        "get" => (false, false),
        "set" => (true, false),
        "getVolatile" | "getAcquire" | "getOpaque" => (false, true),
        "setVolatile" | "setRelease" | "setOpaque" => (true, true),
        _ => {
            let body =
                fields::access::update::emit(&types, return_type, &reference.name, linker, code)?;
            return Ok((signature, body));
        }
    };
    let field_locals = fields::access::emit(
        handle,
        &types,
        return_type,
        write,
        &reference.name,
        linker,
        &mut code,
    )?;
    let arity = if write { 3 } else { 2 };
    if types.len() == arity
        && matches!(types[0], Type::Reference(_))
        && can_unbox(types[1], Primitive::Int, linker)
    {
        if ordered && linker.classes.target_release() >= 25 {
            let view = linker.classes.load_builtin(VIEW);
            code.extend([
                W::LocalGet(0),
                W::RefTestNonNull(HeapType::Concrete(view)),
                W::If(BlockType::Empty),
            ]);
            unsupported_mode(&reference.name, linker, &mut code);
            code.push(W::End);
        }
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
        for view in View::both(linker)? {
            code.extend([
                W::LocalGet(0),
                W::RefTestNonNull(HeapType::Concrete(view.class)),
                W::If(BlockType::Empty),
            ]);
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
                let exact = types[0] == Type::Reference(view.receiver)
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
                linker.checked_cast(view.receiver, array_local, &mut code);
                code.push(W::LocalSet(array_local));
                unbox_at(types[1], Primitive::Int, 2, linker, &mut code);
                code.push(W::LocalSet(index_local));
                if write {
                    unbox_at(types[2], primitive, 3, linker, &mut code);
                    kind.to_bits(&mut code);
                    code.push(W::LocalSet(bits_local));
                }
                let access = ViewAccess {
                    view,
                    input: array_local,
                    index: index_local,
                    little: little_local,
                    width: kind.width(),
                };
                access.prepare(write, ordered, integer_text, linker, &mut code);
                access.bits(write.then_some(bits_local), linker, &mut code);
                if write {
                    default_result(return_type, &mut code);
                } else {
                    kind.from_bits(&mut code);
                    convert_return(primitive, return_type, linker, &mut code);
                }
                code.extend([W::Return, W::End]);
            }
            code.push(W::End);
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

fn aligned<R: Read + Seek>(
    index: u32,
    width: i32,
    text: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::I32Const(width - 1),
        W::I32And,
        W::If(BlockType::Empty),
        W::Call(concat::word("Misaligned access at index: ", linker)),
        W::LocalGet(index),
        W::Call(text),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(scratch),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalStateException),
        W::LocalGet(scratch),
        code,
    );
    code.push(W::End);
}

fn bounds<R: Read + Seek>(
    view: View,
    [input, index, length]: [u32; 3],
    width: i32,
    integer_text: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if let Some(layout) = view.buffer {
        layout.get(input, nio::LIMIT, code);
    } else {
        code.extend([
            W::LocalGet(input),
            W::RefCastNonNull(HeapType::Concrete(view.receiver)),
            W::ArrayLen,
        ]);
    }
    code.extend([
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
    let error = if view.buffer.is_none() && linker.classes.target_release() >= 17 {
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
