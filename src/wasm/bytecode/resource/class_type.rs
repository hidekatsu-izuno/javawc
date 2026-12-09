//! Type queries on Java class mirrors.

mod nesting;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{ANNOTATION, ENUM, INTERFACE},
    wasm::archive_runtime::Import,
};

use super::super::{
    Body, Signature, Value,
    classes::{Classes, OBJECT},
    concat,
    documents::{nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD, TAG},
    link::{Linker, NULL_REF},
    reflection::{CLASS_ID, Kind},
};

use super::lookup::{COMPONENT, DEFINING_LOADER, SIMPLE_NAME, SUPERCLASS, load_named};
use Builtin as Class;

pub(in crate::wasm::bytecode) use nesting::{linked_canonical_name, linked_enclosure};

const NAME: u32 = 2;
pub(in crate::wasm::bytecode) const FLAGS: u32 = 5;
pub(in crate::wasm::bytecode) const CLASS_KIND: u32 = 6;
pub(crate) const RECORD: i32 = 1;
pub(crate) const SEALED: i32 = crate::wasm::dynamic_class::SEALED_CLASS_KIND;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    AssignableFrom,
    AsSubclass,
    IsInstance,
    Cast,
    IsInterface,
    IsAnnotation,
    IsAnnotationPresent,
    IsEnum,
    IsRecord,
    IsSealed,
    IsPrimitive,
    IsArray,
    ComponentType(bool),
    ArrayType,
    Superclass,
    GetPackage,
    PackageName,
    DesiredAssertionStatus,
    ToString,
    TypeName,
    SimpleName,
    CanonicalName,
    EnclosingClass(bool),
    EnclosingExecutable(Kind),
    IsMemberClass,
    IsLocalClass,
    IsAnonymousClass,
    IsHidden,
    NewInstance,
    ProtectionDomain,
}

impl Method {
    runtime_methods! {
        class, name, descriptor => Self;
        (Class::Class, "isAssignableFrom", "(Ljava/lang/Class;)Z") => Self::AssignableFrom,
        (Class::Class, "asSubclass", "(Ljava/lang/Class;)Ljava/lang/Class;") => Self::AsSubclass,
        (Class::Class, "isInstance", "(Ljava/lang/Object;)Z") => Self::IsInstance,
        (Class::Class, "cast", "(Ljava/lang/Object;)Ljava/lang/Object;") => Self::Cast,
        (Class::Class, "isInterface", "()Z") => Self::IsInterface,
        (Class::Class, "isAnnotation", "()Z") => Self::IsAnnotation,
        (Class::Class, "isAnnotationPresent", "(Ljava/lang/Class;)Z") => Self::IsAnnotationPresent,
        (Class::Class, "isEnum", "()Z") => Self::IsEnum,
        (Class::Class, "isRecord", "()Z") => Self::IsRecord,
        (Class::Class, "isSealed", "()Z") => Self::IsSealed,
        (Class::Class, "isPrimitive", "()Z") => Self::IsPrimitive,
        (Class::Class, "isArray", "()Z") => Self::IsArray,
        (Class::Class, "getComponentType", "()Ljava/lang/Class;") => Self::ComponentType(false),
        (Class::Class, "componentType", "()Ljava/lang/Class;") => Self::ComponentType(true),
        (Class::Class, "arrayType", "()Ljava/lang/Class;") => Self::ArrayType,
        (Class::Class, "getSuperclass", "()Ljava/lang/Class;") => Self::Superclass,
        (Class::Class, "getPackage", "()Ljava/lang/Package;") => Self::GetPackage,
        (Class::Class, "getPackageName", "()Ljava/lang/String;") => Self::PackageName,
        (Class::Class, "desiredAssertionStatus", "()Z") => Self::DesiredAssertionStatus,
        (Class::Class, "toString", "()Ljava/lang/String;") => Self::ToString,
        (Class::Class, "getTypeName", "()Ljava/lang/String;") => Self::TypeName,
        (Class::Class, "getSimpleName", "()Ljava/lang/String;") => Self::SimpleName,
        (Class::Class, "getCanonicalName", "()Ljava/lang/String;") => Self::CanonicalName,
        (Class::Class, "getEnclosingClass", "()Ljava/lang/Class;") => Self::EnclosingClass(false),
        (Class::Class, "getDeclaringClass", "()Ljava/lang/Class;") => Self::EnclosingClass(true),
        (Class::Class, "getEnclosingMethod", "()Ljava/lang/reflect/Method;") => Self::EnclosingExecutable(Kind::Method),
        (Class::Class, "getEnclosingConstructor", "()Ljava/lang/reflect/Constructor;") => Self::EnclosingExecutable(Kind::Constructor),
        (Class::Class, "isMemberClass", "()Z") => Self::IsMemberClass,
        (Class::Class, "isLocalClass", "()Z") => Self::IsLocalClass,
        (Class::Class, "isAnonymousClass", "()Z") => Self::IsAnonymousClass,
        (Class::Class, "isHidden", "()Z") => Self::IsHidden,
        (Class::Class, "newInstance", "()Ljava/lang/Object;") => Self::NewInstance,
        (Class::Class, "getProtectionDomain", "()Ljava/security/ProtectionDomain;") => Self::ProtectionDomain,
    }

    pub(super) fn find(class: Builtin, name: &str, descriptor: &str) -> Option<Self> {
        Self::operation(class, name, descriptor)
    }

    pub(super) fn signatures(class: Builtin) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::PackageName => 9,
            Self::IsRecord => 16,
            Self::IsHidden => 15,
            Self::IsSealed => 17,
            Self::ComponentType(true) | Self::ArrayType => 12,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::PackageName => {
                code.extend(field(class, 0, super::lookup::PACKAGE_NAME));
                Vec::new()
            }
            Self::GetPackage => {
                code.extend([W::LocalGet(0), W::Call(linker.class_package())]);
                Vec::new()
            }
            Self::AssignableFrom | Self::AsSubclass => {
                let subclass = matches!(self, Self::AsSubclass);
                let (actual, target) = if subclass { (0, 1) } else { (1, 0) };
                nonnull(1, linker, &mut code);
                code.extend([
                    W::LocalGet(actual),
                    W::LocalGet(target),
                    W::Call(linker.class_assignable()),
                ]);
                if subclass {
                    code.extend([W::If(BlockType::Empty), W::LocalGet(0), W::Return, W::End]);
                    class_string(class, linker, &mut code);
                    cast_exception(2, linker, &mut code);
                    vec![PAYLOAD]
                } else {
                    Vec::new()
                }
            }
            Self::IsInstance | Self::Cast => {
                let cast = matches!(self, Self::Cast);
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    if cast { W::LocalGet(1) } else { W::I32Const(0) },
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::Object,
                        "getClass",
                        "()Ljava/lang/Class;",
                        linker,
                    )?),
                    W::LocalSet(2),
                ]);
                code.extend([
                    W::LocalGet(2),
                    W::LocalGet(0),
                    W::Call(linker.class_assignable()),
                ]);
                if cast {
                    code.extend([W::If(BlockType::Empty), W::LocalGet(1), W::Return, W::End]);
                    code.push(W::Call(concat::word("Cannot cast ", linker)));
                    code.extend(field(class, 2, NAME));
                    code.push(W::Call(concat::word(" to ", linker)));
                    code.extend(field(class, 0, NAME));
                    code.push(W::Call(linker.concatenate_strings(4)));
                    cast_exception(2, linker, &mut code);
                }
                vec![PAYLOAD]
            }
            Self::IsInterface | Self::IsAnnotation => {
                let flag = if matches!(self, Self::IsInterface) {
                    INTERFACE
                } else {
                    ANNOTATION
                };
                test_class_flag(class, flag, &mut code);
                Vec::new()
            }
            Self::IsAnnotationPresent => {
                super::super::annotation::presence::emit(class, linker, &mut code)
            }
            Self::IsEnum => {
                let enum_class = linker.classes.load_builtin(Builtin::Enum);
                let mirror = linker.class_mirror(enum_class).1;
                test_class_flag(class, ENUM, &mut code);
                code.extend(field(class, 0, SUPERCLASS));
                code.extend([W::Call(mirror), W::RefEq, W::I32And]);
                Vec::new()
            }
            Self::IsRecord | Self::IsSealed => {
                let kind = if matches!(self, Self::IsRecord) {
                    RECORD
                } else {
                    SEALED
                };
                code.extend(field(class, 0, CLASS_KIND));
                code.extend([W::I32Const(kind), W::I32And, W::I32Const(kind), W::I32Eq]);
                Vec::new()
            }
            Self::IsArray => {
                code.extend(field(class, 0, COMPONENT));
                code.extend([W::RefIsNull, W::I32Eqz]);
                Vec::new()
            }
            Self::ComponentType(_) => {
                code.extend(field(class, 0, COMPONENT));
                Vec::new()
            }
            Self::Superclass => {
                code.extend(field(class, 0, SUPERCLASS));
                Vec::new()
            }
            Self::ArrayType => {
                code.extend([W::LocalGet(0), W::Call(linker.array_class())]);
                Vec::new()
            }
            Self::IsPrimitive => {
                code.extend(field(class, 0, CLASS_ID));
                code.extend([W::I32Const(0), W::I32LtS]);
                Vec::new()
            }
            Self::DesiredAssertionStatus => super::assertions::desired(class, linker, &mut code)?,
            Self::ToString => {
                class_string(class, linker, &mut code);
                Vec::new()
            }
            Self::TypeName => {
                type_name(class, linker, &mut code);
                vec![PAYLOAD, ValType::I32]
            }
            Self::SimpleName => {
                simple_name(class, linker, &mut code)?;
                vec![PAYLOAD]
            }
            Self::CanonicalName => nesting::canonical_name(class, linker, &mut code)?,
            Self::EnclosingClass(declaring) => {
                nesting::enclosing_class(class, declaring, linker, &mut code)?
            }
            Self::EnclosingExecutable(kind) => {
                code.extend([W::LocalGet(0), W::Call(linker.enclosing_executable(kind))]);
                Vec::new()
            }
            Self::IsMemberClass | Self::IsLocalClass | Self::IsAnonymousClass | Self::IsHidden => {
                nesting::test(self, class, linker, &mut code)?;
                Vec::new()
            }
            Self::ProtectionDomain => {
                code.extend(field(
                    class,
                    0,
                    super::super::security_domain::MIRROR_DOMAIN,
                ));
                Vec::new()
            }
            Self::NewInstance => unreachable!("Class.newInstance requires the Java caller"),
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn simple_name<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::archive_runtime::Import;

    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let read_defined = linker.import(Import::DefinedClassSimpleName);
    let component_name = virtual_call(
        Builtin::Class,
        "getSimpleName",
        "()Ljava/lang/String;",
        linker,
    )?;
    let suffix = concat::word("[]", linker);
    let concat = linker.concatenate_strings(2);
    code.extend(field(class, 0, SIMPLE_NAME));
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
    ]);
    code.extend(field(class, 0, COMPONENT));
    code.extend([
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    code.extend(field(class, 0, CLASS_ID));
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(read_defined),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::Else,
        W::LocalGet(1),
        W::Call(component_name),
        W::Call(suffix),
        W::Call(concat),
        W::End,
        W::LocalTee(1),
        W::StructSet {
            struct_type_index: class,
            field_index: SIMPLE_NAME,
        },
        W::End,
    ]);
    if linker.classes.target_release() <= 8 {
        code.push(W::LocalGet(1));
        code.extend(field(class, 0, NAME));
        code.extend([W::Call(linker.string_equals()), W::If(BlockType::Empty)]);
        code.extend(field(class, 0, NAME));
        code.extend([W::Return, W::End]);
        code.extend(field(string, 1, 0));
        code.push(W::StructNew(string));
    } else {
        code.push(W::LocalGet(1));
    }
    Ok(())
}

pub(in crate::wasm::bytecode) fn new_instance<R: Read + Seek>(
    class: u32,
    lookup: u32,
    construct: u32,
    linker: &mut Linker<R>,
) -> Result<Body> {
    const CONSTRUCTOR: u32 = 1;
    const CAUSE: u32 = 2;
    const MESSAGE: u32 = 3;
    let mut code = Vec::new();
    nonnull(0, linker, &mut code);
    code.extend(field(class, 0, CLASS_ID));
    code.extend([W::I32Const(class as i32), W::I32Eq, W::If(BlockType::Empty)]);
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::IllegalAccessException),
        W::RefNull(NULL_REF),
        W::Call(concat::word(
            "Can not call newInstance() on the Class for java.lang.Class",
            linker,
        )),
        true,
    ));
    code.extend([W::Throw(TAG), W::End, W::Block(BlockType::Empty)]);
    exceptions::open_catch(&mut code);
    code.extend([
        W::LocalGet(0),
        W::RefNull(NULL_REF),
        W::Call(lookup),
        W::LocalSet(CONSTRUCTOR),
        W::Br(2),
    ]);
    exceptions::close_catch(&mut code);
    rethrow_unless(CAUSE, Builtin::NoSuchMethodException, linker, &mut code);
    code.extend(field(class, 0, NAME));
    code.push(W::LocalSet(MESSAGE));
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::InstantiationException),
        W::LocalGet(CAUSE),
        W::LocalGet(MESSAGE),
        true,
    ));
    code.extend([W::Throw(TAG), W::End]);

    exceptions::open_catch(&mut code);
    code.extend([
        W::LocalGet(CONSTRUCTOR),
        W::RefNull(NULL_REF),
        W::Call(construct),
        W::Return,
    ]);
    exceptions::close_catch(&mut code);
    rethrow_unless(CAUSE, Builtin::InvocationTargetException, linker, &mut code);
    let cause = virtual_call(
        Builtin::Throwable,
        "getCause",
        "()Ljava/lang/Throwable;",
        linker,
    )?;
    code.extend([W::LocalGet(CAUSE), W::Call(cause), W::Throw(TAG), W::End]);
    Ok(Body::new([PAYLOAD; 3], code))
}

fn rethrow_unless<R: Read + Seek>(
    cause: u32,
    expected: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let heap = HeapType::Concrete(linker.exception(expected));
    code.extend([
        W::LocalTee(cause),
        W::RefTestNonNull(heap),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(cause),
        W::Throw(TAG),
        W::End,
    ]);
}

fn field(class: u32, mirror: u32, field_index: u32) -> [W<'static>; 3] {
    [
        W::LocalGet(mirror),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]
}

fn class_string<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend(field(class, 0, CLASS_ID));
    code.extend([W::I32Const(0), W::I32LtS, W::If(BlockType::Result(PAYLOAD))]);
    code.extend(field(class, 0, NAME));
    code.push(W::Else);
    test_class_flag(class, INTERFACE, code);
    code.extend([
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("interface ", linker)),
        W::Else,
        W::Call(concat::word("class ", linker)),
        W::End,
    ]);
    code.extend(field(class, 0, NAME));
    code.extend([W::Call(linker.concatenate_strings(2)), W::End]);
}

fn test_class_flag(class: u32, flag: u16, code: &mut Vec<W<'static>>) {
    code.extend(field(class, 0, FLAGS));
    code.extend([
        W::I32Const(i32::from(flag)),
        W::I32And,
        W::I32Eqz,
        W::I32Eqz,
    ]);
}

fn cast_exception<R: Read + Seek>(
    message: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::LocalSet(message));
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::ClassCastException),
        W::RefNull(NULL_REF),
        W::LocalGet(message),
        true,
    ));
    code.push(W::Throw(TAG));
}

/// Emits the type graph after the linker has discovered every reachable class.
pub(in crate::wasm::bytecode) fn assignability<R: Read + Seek>(
    classes: &Classes<R>,
    defined: Option<u32>,
) -> (Signature, Body) {
    let mirror = classes.loaded(Builtin::Class.name()).expect("class mirror");
    let rows: Vec<_> = (0..classes.count())
        .filter_map(|actual| {
            let targets: Vec<_> = classes
                .ancestors(actual)
                .skip(1)
                .filter(|&id| id != OBJECT)
                .chain(classes.superinterfaces(actual).iter().copied())
                .collect();
            (!targets.is_empty()).then_some((actual, targets))
        })
        .collect();

    // Compare one component at a time. This also covers arrays whose mirrors
    // were created at runtime, including arrays of primitive arrays.
    let (actual_id, target_id) = (2, 3);
    let mut code = vec![
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ];
    code.extend(field(mirror, 1, COMPONENT));
    code.extend([W::LocalTee(4), W::RefIsNull, W::BrIf(1)]);
    code.extend(field(mirror, 0, COMPONENT));
    code.extend([
        W::LocalTee(0),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(4),
        W::LocalSet(1),
        W::Br(0),
        W::End,
        W::End,
    ]);
    code.extend(field(mirror, 0, CLASS_ID));
    code.push(W::LocalTee(actual_id));
    code.extend(field(mirror, 1, CLASS_ID));
    code.extend([
        W::LocalTee(target_id),
        W::I32Or,
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(target_id),
        W::I32Const(OBJECT as i32),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    code.extend(field(mirror, 0, COMPONENT));
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    for builtin in [Builtin::Cloneable, Builtin::Serializable] {
        if let Some(class) = classes.loaded(builtin.name()) {
            code.extend([
                W::LocalGet(target_id),
                W::I32Const(class as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::I32Const(1),
                W::Return,
                W::End,
            ]);
        }
    }
    code.extend([W::I32Const(0), W::Return, W::End]);
    let first_defined = crate::wasm::dynamic_class::CLASS_ID_BASE;
    code.extend([
        W::LocalGet(actual_id),
        W::I32Const(first_defined),
        W::I32GeS,
        W::If(BlockType::Empty),
    ]);
    if let Some(defined) = defined {
        code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(defined), W::Return]);
    } else {
        code.push(W::Loop(BlockType::Empty));
        code.extend(field(mirror, 0, SUPERCLASS));
        code.extend([
            W::LocalTee(0),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
            W::LocalGet(0),
            W::LocalGet(1),
            W::RefEq,
            W::If(BlockType::Empty),
            W::I32Const(1),
            W::Return,
            W::End,
        ]);
        code.extend(field(mirror, 0, CLASS_ID));
        code.extend([
            W::LocalTee(actual_id),
            W::I32Const(first_defined),
            W::I32GeS,
            W::BrIf(0),
            W::End,
        ]);
    }
    code.push(W::End);
    dispatch(&rows, &mut code);
    code.push(W::End);
    let signature = Signature {
        params: vec![Value::Ref(mirror), Value::Ref(mirror)],
        result: Some(Value::Int),
    };
    (
        signature,
        Body::new([ValType::I32, ValType::I32, PAYLOAD], code),
    )
}

pub(in crate::wasm::bytecode) fn defined_assignability<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const ID: u32 = 2;
    const INDEX: u32 = 3;
    const LOADER: u32 = 4;
    const NAME: u32 = 5;
    const RESOLVED: u32 = 6;
    const TEMPLATE: u32 = 7;
    let mirror = linker.classes.load_builtin(Builtin::Class);
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let interface = linker.import(Import::DefinedClassInterface);
    let assignable = linker.class_assignable();
    let mut code = field(mirror, 0, CLASS_ID).to_vec();
    code.push(W::LocalSet(ID));
    code.extend(field(mirror, 0, DEFINING_LOADER));
    code.extend([
        W::LocalSet(LOADER),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::LocalSet(TEMPLATE),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ID),
        W::LocalGet(INDEX),
        W::LocalGet(TEMPLATE),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::Call(interface),
        W::LocalTee(NAME),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(NAME),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::LocalSet(NAME),
    ]);
    load_named(NAME, LOADER, RESOLVED, linker, &mut code)?;
    code.extend([
        W::LocalGet(RESOLVED),
        W::LocalGet(1),
        W::Call(assignable),
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    code.extend(field(mirror, 0, SUPERCLASS));
    code.extend([
        W::LocalTee(RESOLVED),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(RESOLVED),
        W::LocalGet(1),
        W::Call(assignable),
        W::End,
        W::End,
    ]);
    let signature = Signature {
        params: vec![Value::Ref(mirror); 2],
        result: Some(Value::Int),
    };
    Ok((
        signature,
        Body::new(
            [
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
            ],
            code,
        ),
    ))
}

fn dispatch(rows: &[(u32, Vec<u32>)], code: &mut Vec<W<'static>>) {
    let middle = rows.len() / 2;
    match rows {
        [] => code.push(W::I32Const(0)),
        [(actual, targets)] => {
            code.extend([
                W::LocalGet(2),
                W::I32Const(*actual as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            for &target in targets {
                code.extend([
                    W::LocalGet(3),
                    W::I32Const(target as i32),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::I32Const(1),
                    W::Return,
                    W::End,
                ]);
            }
            code.extend([W::End, W::I32Const(0)]);
        }
        _ => {
            code.extend([
                W::LocalGet(2),
                W::I32Const(rows[middle].0 as i32),
                W::I32LtU,
                W::If(BlockType::Result(wasm_encoder::ValType::I32)),
            ]);
            dispatch(&rows[..middle], code);
            code.push(W::Else);
            dispatch(&rows[middle..], code);
            code.push(W::End);
        }
    }
}

fn type_name<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    const VALUE: u32 = 1;
    const DIMENSIONS: u32 = 2;
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    code.extend(field(class, 0, COMPONENT));
    code.extend([
        W::LocalTee(VALUE),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(VALUE),
        W::LocalSet(0),
        W::LocalGet(DIMENSIONS),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(DIMENSIONS),
        W::Br(0),
        W::End,
        W::End,
    ]);
    code.extend(field(class, 0, NAME));
    code.extend([
        W::LocalSet(VALUE),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(DIMENSIONS),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(VALUE),
        W::Call(concat::word("[]", linker)),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(VALUE),
        W::LocalGet(DIMENSIONS),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(DIMENSIONS),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(VALUE),
    ]);
}
