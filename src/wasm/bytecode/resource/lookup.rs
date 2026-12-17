//! Class.forName and canonical array mirrors.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::{archive_runtime::Import, dynamic_class},
};

use super::{
    super::{
        Body, Signature, Value,
        arrays::Component,
        boxing::Primitive,
        concat,
        documents::{field, nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD, TAG},
        language,
        link::{Linker, NULL_REF},
        reflection::CLASS_ID,
        standard,
    },
    LOADER_SCOPE,
    class_type::{ARRAY_ACCESS_MODIFIERS, ARRAY_MODIFIERS, MODIFIERS},
};

pub(in crate::wasm::bytecode) const CALLER_DESCRIPTOR: &str =
    "(Ljava/lang/String;)Ljava/lang/Class;";
pub(in crate::wasm::bytecode) const LOADER_DESCRIPTOR: &str =
    "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;";

pub(in crate::wasm::bytecode) const MODULE_DESCRIPTOR: &str =
    "(Ljava/lang/Module;Ljava/lang/String;)Ljava/lang/Class;";

pub(in crate::wasm::bytecode) const COMPONENT: u32 = dynamic_class::MIRROR_COMPONENT;
pub(in crate::wasm::bytecode) const ARRAY_CACHE: u32 = 9;
pub(in crate::wasm::bytecode) const RANK: u32 = 10;
pub(in crate::wasm::bytecode) const SUPERCLASS: u32 = dynamic_class::MIRROR_SUPERCLASS;
pub(in crate::wasm::bytecode) const DEFINING_LOADER: u32 = dynamic_class::MIRROR_LOADER;
pub(super) const SIMPLE_NAME: u32 = 13;
pub(in crate::wasm::bytecode) const PACKAGE_NAME: u32 = 14;
pub(in crate::wasm::bytecode) const ENCLOSING: u32 = 15;
pub(super) const CANONICAL_NAME: u32 = dynamic_class::MIRROR_CANONICAL_NAME;
pub(in crate::wasm::bytecode) const NAME: u32 = 2;
pub(super) const PACKAGE_PREFIX: u32 = 1;
pub(in crate::wasm::bytecode) const MODULE: u32 = 4;
const DYNAMIC_ARRAY: i32 = i32::MAX;

pub(in crate::wasm::bytecode) fn is_caller_for_name(method: &MethodRef) -> bool {
    method.class == Builtin::Class.name()
        && method.name == "forName"
        && method.descriptor == CALLER_DESCRIPTOR
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Caller,
    Loader,
    Module,
    Primitive,
}

impl Method {
    pub fn since(self) -> u16 {
        match self {
            Self::Module => 9,
            Self::Primitive => 22,
            _ => 8,
        }
    }

    pub fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Caller => {
                // Direct and reflective call sites substitute the defining loader.
                let (_, body) = for_name(linker.application_loader(), linker)?;
                return Ok(body);
            }
            Self::Loader => with_loader(linker, &mut code, true)?,
            Self::Module => with_module(linker, &mut code)?,
            Self::Primitive => {
                nonnull(0, linker, &mut code);
                let equals = linker.string_equals();
                for primitive in Primitive::VALUES.into_iter().chain([Primitive::Void]) {
                    code.extend([
                        W::LocalGet(0),
                        W::Call(concat::word(primitive.name(), linker)),
                        W::Call(equals),
                        W::If(BlockType::Empty),
                        W::Call(linker.primitive_mirror(primitive).1),
                        W::Return,
                        W::End,
                    ]);
                }
                code.push(W::RefNull(NULL_REF));
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(in crate::wasm::bytecode) fn without_initialization<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<Body> {
    let mut code = Vec::new();
    let locals = with_loader(linker, &mut code, false)?;
    code.push(W::End);
    Ok(Body::new(locals, code))
}

pub(in crate::wasm::bytecode) fn for_name<R: Read + Seek>(
    scope: u8,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let string = linker.runtime_string();
    let class = linker.builtin_instance(Builtin::Class);
    let target = linker.for_name_lookup();
    let loader = if scope == 0 {
        W::RefNull(NULL_REF)
    } else {
        W::Call(linker.loader(scope))
    };
    Ok((
        Signature {
            params: vec![Value::Ref(string)],
            result: Some(Value::Ref(class)),
        },
        Body::new(
            [],
            [
                W::LocalGet(0),
                W::I32Const(1),
                loader,
                W::Call(target),
                W::End,
            ]
            .into(),
        ),
    ))
}

pub(in crate::wasm::bytecode) fn for_name_literal<R: Read + Seek>(
    scope: u8,
    target: u32,
    linker: &mut Linker<R>,
) -> (Signature, Body) {
    const NAME: u32 = 0;
    const RESULT: u32 = 1;
    const LOADER: u32 = 2;
    let string = linker.runtime_string();
    let (class, mirror) = linker.lookup_mirror(target);
    let mut code = Vec::new();
    nonnull(NAME, linker, &mut code);
    let locals = if scope == 0 {
        code.extend([W::Call(mirror), W::LocalSet(RESULT)]);
        vec![PAYLOAD]
    } else {
        let loader = linker.loader(scope);
        let find = linker.find_loaded_class();
        code.extend([
            W::Call(loader),
            W::LocalTee(LOADER),
            W::LocalGet(NAME),
            W::Call(find),
            W::LocalTee(RESULT),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Call(mirror),
            W::LocalSet(RESULT),
            W::End,
        ]);
        // An already initiated runtime definition still wins over the archive definition.
        verify_and_record_name(NAME, LOADER, RESULT, linker, &mut code);
        vec![PAYLOAD; 2]
    };
    code.extend([
        W::LocalGet(RESULT),
        W::Call(linker.initialize_mirror()),
        W::LocalGet(RESULT),
        W::End,
    ]);
    (
        Signature {
            params: vec![Value::Ref(string)],
            result: Some(class),
        },
        Body::new(locals, code),
    )
}

pub(in crate::wasm::bytecode) fn for_name_absent<R: Read + Seek>(
    scope: u8,
    linker: &mut Linker<R>,
) -> (Signature, Body) {
    const NAME: u32 = 0;
    const RESULT: u32 = 1;
    const ID: u32 = 2;
    let string = linker.runtime_string();
    let mirror = linker.builtin_instance(Builtin::Class);
    let mut code = Vec::new();
    nonnull(NAME, linker, &mut code);
    let locals = if scope == 0 {
        missing(NAME, linker, &mut code);
        Vec::new()
    } else {
        // A runtime definition already initiated by the caller's loader still wins.
        code.extend([
            W::Call(linker.loader(scope)),
            W::LocalGet(NAME),
            W::Call(linker.find_loaded_class()),
            W::LocalTee(RESULT),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        code.extend([
            W::LocalGet(NAME),
            W::Call(linker.loader_step(super::delegation::Step::Absent(scope))),
            W::Return,
        ]);
        code.push(W::End);
        field(mirror, CLASS_ID, RESULT, &mut code);
        code.extend([
            W::LocalTee(ID),
            W::I32Const(dynamic_class::CLASS_ID_BASE),
            W::I32GeS,
            W::If(BlockType::Empty),
            W::LocalGet(ID),
            W::Call(linker.initialize_defined_class()),
            W::End,
            W::LocalGet(RESULT),
        ]);
        vec![PAYLOAD, ValType::I32]
    };
    code.push(W::End);
    (
        Signature {
            params: vec![Value::Ref(string)],
            result: Some(Value::Ref(mirror)),
        },
        Body::new(locals, code),
    )
}

pub(in crate::wasm::bytecode) fn for_name_set<R: Read + Seek>(
    targets: Vec<(u32, u32)>,
    absent: Option<u32>,
    linker: &mut Linker<R>,
) -> (Signature, Body) {
    let string = linker.runtime_string();
    let class = linker.builtin_instance(Builtin::Class);
    let equals = linker.string_equals();
    let mut code = Vec::new();
    nonnull(0, linker, &mut code);
    for (literal, function) in targets {
        code.extend([
            W::LocalGet(0),
            W::Call(literal),
            W::Call(equals),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(function),
            W::Return,
            W::End,
        ]);
    }
    if let Some(absent) = absent {
        code.extend([W::LocalGet(0), W::Call(absent)]);
    } else {
        missing(0, linker, &mut code);
    }
    code.push(W::End);
    (
        Signature {
            params: vec![Value::Ref(string)],
            result: Some(Value::Ref(class)),
        },
        Body::new([], code),
    )
}

/// Normalize a legacy binary name at the lookup boundary. Ordinary string
/// values (including shared constant-pool literals) keep their original text.
pub(super) fn remap_name<R: Read + Seek>(
    local: u32,
    resource: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if !linker.classes.servlet_namespace_remapped() {
        return Ok(());
    }
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(local),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    code.extend(standard::text(local, string, chars));
    code.extend([W::ArrayLen, W::I32Const(6), W::I32LeU, W::BrIf(0)]);
    // Avoid crossing the host boundary for common java.* and application names.
    for (index, unit) in [
        (0, b'j'),
        (4, b'x'),
        (5, if resource { b'/' } else { b'.' }),
    ] {
        code.extend(standard::text(local, string, chars));
        code.extend([
            W::I32Const(index),
            W::ArrayGetU(chars),
            W::I32Const(i32::from(unit)),
            W::I32Ne,
            W::BrIf(0),
        ]);
    }
    if let Some(aliases) = linker.classes.jakarta_aliases.clone() {
        let spelling = |name: &str| {
            if resource {
                format!("{name}.class")
            } else {
                name.replace('/', ".")
            }
        };
        for (legacy, canonical) in aliases.iter() {
            code.extend([
                W::LocalGet(local),
                W::Call(concat::word(&spelling(legacy), linker)),
                W::Call(linker.string_equals()),
                W::If(BlockType::Empty),
                W::Call(concat::word(&spelling(canonical), linker)),
                W::LocalSet(local),
                W::Br(1),
                W::End,
            ]);
        }
    }
    code.extend(standard::text(local, string, chars));
    code.extend([
        W::I32Const(i32::from(resource)),
        W::Call(linker.import(Import::JakartaAlias)),
        W::BrOnNull(0),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::LocalSet(local),
        W::End,
    ]);
    Ok(())
}

fn with_loader<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
    initialize: bool,
) -> Result<Vec<ValType>> {
    let (rank, primitive, component_name, result) = (3, 4, 5, 6);
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    nonnull(0, linker, code);
    code.extend(standard::text(0, string, chars));
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::ClassLookupParts)),
        W::LocalSet(component_name),
        W::LocalSet(primitive),
        W::LocalTee(rank),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    // Newer JDKs supply a bounded diagnostic for oversized VM symbols.
    code.extend([
        W::LocalGet(component_name),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(component_name),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::LocalSet(0),
    ]);
    missing(0, linker, code);
    code.push(W::End);
    // A slash in the original spelling is rejected before dot conversion.
    let index = virtual_call(Builtin::String, "indexOf", "(I)I", linker)?;
    code.extend([
        W::LocalGet(0),
        W::I32Const(47),
        W::Call(index),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    native_missing(linker, code)?;
    code.push(W::End);
    missing(0, linker, code);
    code.extend([
        W::End,
        W::LocalGet(rank),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    remap_name(0, false, linker, code)?;
    load_for_name(0, result, linker, code)?;
    if initialize {
        code.extend([
            W::LocalGet(1),
            W::If(BlockType::Empty),
            W::LocalGet(result),
            W::Call(linker.initialize_mirror()),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(result),
        W::Return,
        W::End,
        W::LocalGet(primitive),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(component_name),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::LocalSet(component_name),
    ]);
    remap_name(component_name, false, linker, code)?;
    load_for_name(component_name, result, linker, code)?;
    code.push(W::Else);
    for value in Primitive::VALUES {
        code.extend([
            W::LocalGet(primitive),
            W::I32Const(i32::from(value.descriptor().as_bytes()[0])),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::Call(linker.primitive_mirror(value).1),
            W::LocalSet(result),
            W::End,
        ]);
    }
    code.extend([
        W::End,
        W::Loop(BlockType::Empty),
        W::LocalGet(result),
        W::Call(linker.array_class()),
        W::LocalSet(result),
        W::LocalGet(rank),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(rank),
        W::BrIf(0),
        W::End,
        W::LocalGet(result),
    ]);
    Ok(vec![ValType::I32, ValType::I32, PAYLOAD, PAYLOAD])
}

fn with_module<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (loader, result) = (2, 3);
    let module = Builtin::Language(language::Class::Module);
    let class_loader = virtual_call(
        module,
        "getClassLoader",
        "()Ljava/lang/ClassLoader;",
        linker,
    )?;
    let loader_class = linker.classes.load_builtin(Builtin::ClassLoader);
    let load = super::loader_method(linker, loader_class, "loadClass", MODULE_DESCRIPTOR)?;
    nonnull(0, linker, code);
    nonnull(1, linker, code);
    remap_name(1, false, linker, code)?;
    code.extend([
        W::LocalGet(0),
        W::Call(class_loader),
        W::LocalTee(loader),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(loader),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(load),
        W::Return,
        W::End,
    ]);
    resolve_module_member(1, W::I32Const(0), result, linker, code);
    check_module(0, result, linker, code);
    code.push(W::LocalGet(result));
    Ok(vec![PAYLOAD; 2])
}

// ClassLoader.loadClass(Module, String) runs under the per-name monitor.
// No parent delegation or class initialization takes place on this path.
pub(super) fn load_module_class<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (loader, module, name, result, scope) = (0, 1, 2, 3, 4);
    let module_name = virtual_call(
        Builtin::Language(language::Class::Module),
        "getName",
        "()Ljava/lang/String;",
        linker,
    )?;
    let find = super::loader_method(
        linker,
        class,
        "findClass",
        "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Class;",
    )?;
    code.extend([
        W::LocalGet(loader),
        W::LocalGet(name),
        W::Call(linker.find_loaded_class()),
        W::LocalTee(result),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    field(class, LOADER_SCOPE, loader, code);
    code.extend([W::LocalTee(scope), W::If(BlockType::Empty)]);
    // Built-in loaders search the linked module table. User loaders dispatch
    // the protected overload, which may also define the class on demand.
    resolve_module_member(name, W::LocalGet(scope), result, linker, code);
    check_module(module, result, linker, code);
    record_initiation(name, loader, result, linker, code);
    code.extend([
        W::LocalGet(result),
        W::Return,
        W::Else,
        W::LocalGet(loader),
        W::LocalGet(module),
        W::Call(module_name),
        W::LocalGet(name),
        W::Call(find),
        W::LocalTee(result),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::End,
        W::End,
    ]);
    check_module(module, result, linker, code);
    code.push(W::LocalGet(result));
    Ok(vec![PAYLOAD, ValType::I32])
}

fn check_module<R: Read + Seek>(
    module: u32,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(
        linker.builtin_instance(Builtin::Class),
        MODULE,
        result,
        code,
    );
    code.extend([
        W::LocalGet(module),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
}

fn resolve_module_member<R: Read + Seek>(
    name: u32,
    scope: W<'static>,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(name),
        scope,
        W::Call(linker.resolve_class()),
        W::LocalSet(result),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    let missing = linker.exception(Builtin::ClassNotFoundException);
    code.extend([
        W::LocalTee(result),
        W::RefTestNonNull(HeapType::Concrete(missing)),
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(result),
        W::Throw(TAG),
        W::End,
    ]);
}

// Native lookup failures report the original request in internal notation,
// including all array dimensions. Exceptions thrown by a Java loader retain
// the message and stack trace supplied by that loader.
fn native_missing<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let replace = virtual_call(Builtin::String, "replace", "(CC)Ljava/lang/String;", linker)?;
    code.extend([
        W::LocalGet(0),
        W::I32Const(46),
        W::I32Const(47),
        W::Call(replace),
        W::LocalSet(0),
    ]);
    missing(0, linker, code);
    Ok(())
}

fn load_for_name<R: Read + Seek>(
    name: u32,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    const LOADER: u32 = 2;
    code.extend([
        W::LocalGet(LOADER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(name),
        W::I32Const(0),
        W::Call(linker.resolve_class()),
        W::LocalSet(result),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(result),
        W::RefTestNonNull(HeapType::Concrete(
            linker.exception(Builtin::ClassNotFoundException),
        )),
        W::If(BlockType::Empty),
    ]);
    native_missing(linker, code)?;
    code.extend([W::End, W::LocalGet(result), W::Throw(TAG), W::End, W::Else]);
    delegate(name, LOADER, result, linker, code)?;
    code.extend([
        W::LocalSet(result),
        W::End,
        W::LocalGet(result),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
    ]);
    let mirror = linker.builtin_instance(Builtin::Class);
    invalid_loader_result(mirror, name, result, linker, code);
    code.extend([W::End, W::If(BlockType::Empty)]);
    native_missing(linker, code)?;
    code.push(W::End);
    record_initiation(name, LOADER, result, linker, code);
    Ok(())
}

fn delegate<R: Read + Seek>(
    name: u32,
    loader: u32,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let load = virtual_call(Builtin::ClassLoader, "loadClass", CALLER_DESCRIPTOR, linker)?;
    code.extend([
        W::LocalGet(loader),
        W::LocalGet(name),
        W::Call(linker.find_loaded_class()),
        W::LocalTee(result),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(loader),
        W::LocalGet(name),
        W::Call(load),
        W::Else,
        W::LocalGet(result),
        W::End,
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn load_named<R: Read + Seek>(
    name: u32,
    loader: u32,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let resolve = linker.resolve_class();
    code.extend([
        W::LocalGet(loader),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(name),
        W::I32Const(0),
        W::Call(resolve),
        W::Else,
    ]);
    delegate(name, loader, result, linker, code)?;
    code.extend([
        W::End,
        W::LocalTee(result),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    missing(name, linker, code);
    code.push(W::End);
    verify_and_record_name(name, loader, result, linker, code);
    Ok(())
}

// ClassLoader.loadClass must return a reference class with the requested
// binary name. A primitive mirror can share that spelling (e.g. "int").
fn invalid_loader_result<R: Read + Seek>(
    mirror: u32,
    name: u32,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    field(mirror, CLASS_ID, result, code);
    code.extend([W::I32Const(0), W::I32LtS]);
    field(mirror, NAME, result, code);
    code.extend([
        W::LocalGet(name),
        W::Call(linker.string_equals()),
        W::I32Eqz,
        W::I32Or,
    ]);
}

fn verify_and_record_name<R: Read + Seek>(
    name: u32,
    loader: u32,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let mirror = linker.builtin_instance(Builtin::Class);
    invalid_loader_result(mirror, name, result, linker, code);
    code.push(W::If(BlockType::Empty));
    missing(name, linker, code);
    code.push(W::End);
    record_initiation(name, loader, result, linker, code);
}

fn record_initiation<R: Read + Seek>(
    name: u32,
    loader: u32,
    result: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(loader),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(loader),
        W::LocalGet(name),
        W::LocalGet(result),
        W::Call(linker.record_class_initiation()),
        W::End,
    ]);
}

pub(super) fn missing<R: Read + Seek>(
    name: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(exceptions::new_throwable(
        linker.exception(Builtin::ClassNotFoundException),
        W::RefNull(NULL_REF),
        W::LocalGet(name),
        true,
    ));
    code.push(W::Throw(TAG));
}

pub(in crate::wasm::bytecode) struct ArrayClass {
    mirror: u32,
    shared_id: Option<u32>,
    left: u32,
    reference_start: u32,
    reference_end: u32,
    concat_two: u32,
    concat_three: u32,
    default_domain: u32,
    superclass: u32,
    primitive_names: [(Primitive, u32); 8],
    invalid_component: u32,
    unsupported: u32,
    invalid_detail: u32,
    registry: Option<language::instrumentation::loaded::Registry>,
}

impl ArrayClass {
    pub fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Self {
        Self {
            mirror: linker.builtin_instance(Builtin::Class),
            shared_id: linker.shared_array_mirror_id(),
            left: concat::word("[", linker),
            reference_start: concat::word("[L", linker),
            reference_end: concat::word(";", linker),
            concat_two: linker.concatenate_strings(2),
            concat_three: linker.concatenate_strings(3),
            default_domain: linker.bootstrap_domain(),
            superclass: linker.class_mirror(super::super::classes::OBJECT).1,
            primitive_names: Primitive::VALUES
                .map(|value| (value, concat::word(value.descriptor(), linker))),
            invalid_component: linker.exception(Builtin::IllegalArgumentException),
            unsupported: linker.exception(Builtin::UnsupportedOperationException),
            registry: linker.agent_classes,
            invalid_detail: concat::word("java.lang.IllegalArgumentException", linker),
        }
    }

    pub fn signature(&self) -> Signature {
        Signature {
            params: vec![Value::Ref(self.mirror)],
            result: Some(Value::Ref(self.mirror)),
        }
    }

    pub fn emit(
        self,
        compiled: impl Iterator<Item = (Component, u32, Option<(i32, u32)>)>,
    ) -> Body {
        let (id, name, array) = (1, 2, 3);
        let mut code = Vec::new();
        field(self.mirror, CLASS_ID, 0, &mut code);
        code.push(W::LocalSet(id));
        for (component, factory, mirror) in compiled {
            match component {
                Component::Primitive(ty) => code.extend([
                    W::LocalGet(id),
                    W::I32Const(Primitive::of(ty).expect("primitive").mirror_id()),
                    W::I32Eq,
                ]),
                Component::Reference(_) => {
                    // Calling every candidate factory would initiate unrelated
                    // archive classes, including the leaves of nested arrays.
                    // IDs filter candidates. Only mirror identity proves a match.
                    let (expected, read) = mirror.expect("component mirror");
                    code.extend([
                        W::LocalGet(id),
                        W::I32Const(expected),
                        W::I32Eq,
                        W::If(BlockType::Result(ValType::I32)),
                        W::LocalGet(0),
                        W::Call(read),
                        W::RefEq,
                        W::Else,
                        W::I32Const(0),
                        W::End,
                    ]);
                }
            }
            code.extend([W::If(BlockType::Empty), W::Call(factory), W::Return, W::End]);
        }
        field(self.mirror, ARRAY_CACHE, 0, &mut code);
        code.extend([
            W::LocalTee(array),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(array),
            W::Return,
            W::End,
        ]);
        code.extend([
            W::LocalGet(id),
            W::I32Const(Primitive::Void.mirror_id()),
            W::I32Eq,
        ]);
        field(self.mirror, RANK, 0, &mut code);
        code.extend([
            W::I32Const(255),
            W::I32Eq,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::new_throwable(
            self.unsupported,
            W::StructNewDefault(self.invalid_component),
            W::Call(self.invalid_detail),
            true,
        ));
        code.extend([W::Throw(TAG), W::End]);

        code.extend([W::Block(BlockType::Result(PAYLOAD))]);
        for (primitive, literal) in self.primitive_names {
            code.extend([
                W::LocalGet(id),
                W::I32Const(primitive.mirror_id()),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::Call(self.left),
                W::Call(literal),
                W::Call(self.concat_two),
                W::Br(1),
                W::End,
            ]);
        }
        field(self.mirror, COMPONENT, 0, &mut code);
        code.extend([
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::Call(self.reference_start),
        ]);
        field(self.mirror, NAME, 0, &mut code);
        code.extend([
            W::Call(self.reference_end),
            W::Call(self.concat_three),
            W::Else,
            W::Call(self.left),
        ]);
        field(self.mirror, NAME, 0, &mut code);
        code.extend([W::Call(self.concat_two), W::End, W::End, W::LocalSet(name)]);

        code.extend([
            W::LocalGet(0),
            W::RefCastNonNull(HeapType::Concrete(self.mirror)),
        ]);
        field(self.mirror, 0, 0, &mut code);
        field(self.mirror, PACKAGE_PREFIX, 0, &mut code);
        code.push(W::LocalGet(name));
        if let Some(shared_id) = self.shared_id {
            code.extend([W::LocalGet(0), W::Call(shared_id)]);
        } else {
            code.push(W::I32Const(DYNAMIC_ARRAY));
        }
        field(self.mirror, MODULE, 0, &mut code);
        code.extend([
            W::I32Const(0),
            W::I32Const(0),
            W::Call(self.default_domain),
            W::LocalGet(0),
            W::RefNull(NULL_REF),
        ]);
        field(self.mirror, RANK, 0, &mut code);
        code.extend([W::I32Const(1), W::I32Add, W::Call(self.superclass)]);
        field(self.mirror, DEFINING_LOADER, 0, &mut code);
        code.push(W::RefNull(NULL_REF));
        field(self.mirror, PACKAGE_NAME, 0, &mut code);
        code.extend([W::RefNull(NULL_REF), W::RefNull(NULL_REF)]);
        field(self.mirror, MODIFIERS, 0, &mut code);
        code.extend([
            W::I32Const(i32::from(ARRAY_ACCESS_MODIFIERS)),
            W::I32And,
            W::I32Const(i32::from(ARRAY_MODIFIERS)),
            W::I32Or,
            W::RefNull(NULL_REF),
            W::StructNew(self.mirror),
            W::LocalTee(array),
            W::StructSet {
                struct_type_index: self.mirror,
                field_index: ARRAY_CACHE,
            },
        ]);
        if let Some(registry) = self.registry {
            registry.record(W::LocalGet(array), &mut code);
        }
        code.extend([W::LocalGet(array), W::End]);
        Body::new([ValType::I32, PAYLOAD, PAYLOAD], code)
    }
}

/// Source locations of the overloads in the reference builds. The stripped
/// Java 17 image has no SourceFile or LineNumberTable for java.lang.Class.
pub(in crate::wasm::bytecode) fn lookup_frames(
    release: u16,
    explicit_loader: bool,
) -> Vec<crate::wasm::archive_runtime::stack_trace::PlatformFrame> {
    let lines: &[i32] = match (release, explicit_loader) {
        (8, false) => &[264],
        (8, true) => &[348],
        (11, false) => &[315],
        (11, true) => &[398],
        (21, false) => &[421, 412],
        (21, true) => &[534, 513],
        (25, false) => &[467, 458],
        (25, true) => &[547],
        _ => &[-1],
    };
    std::iter::once(-2)
        .chain(lines.iter().copied())
        .map(|line| {
            platform_frame(
                release,
                "java.lang.Class",
                if line == -2 { "forName0" } else { "forName" },
                (lines != [-1]).then(|| "Class.java".into()),
                line,
            )
        })
        .collect()
}

pub(in crate::wasm::bytecode) fn platform_frame(
    release: u16,
    class: &str,
    method: &str,
    file: Option<String>,
    line: i32,
) -> crate::wasm::archive_runtime::stack_trace::PlatformFrame {
    let version = crate::java::platform::system_modules(release)
        .and_then(|modules| modules.descriptors.get("java.base"))
        .and_then(|descriptor| descriptor.file.version.as_deref());
    crate::wasm::archive_runtime::stack_trace::PlatformFrame {
        loader: None,
        class: class.into(),
        method: method.into(),
        file,
        line,
        module: (release >= 9).then(|| "java.base".into()),
        version: version.map(str::to_owned),
    }
}
