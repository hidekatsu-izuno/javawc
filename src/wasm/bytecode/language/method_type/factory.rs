//! Runtime creation, interning, and parameter editing for method types.

use std::io::{Read, Seek};

use anyhow::{Context, Result};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::java::classfile::MethodRef;
use crate::wasm::bytecode::{
    Body, Signature, Value, arrays::Helper as ArrayHelper, classes::OBJECT,
    language::method_type::BUILTIN, link::NULL_REF, reflection::CLASS_ID,
};

use super::{Builtin, Linker, PARAMETERS, PAYLOAD, Primitive, RETURN, exceptions, load};

const CLASS_ARRAY: &str = "[Ljava/lang/Class;";
const MAX_SLOTS: i32 = 255;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Factory {
    Empty,
    Single,
    Array,
    Leading,
    List,
    FromType,
    Generic,
    GenericArray,
}

impl Factory {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let array = linker.classes.load(CLASS_ARRAY)?;
        let create = linker.create_method_type();
        let locals = match self {
            Self::Empty | Self::Single => {
                code.push(W::LocalGet(0));
                let count = u32::from(matches!(self, Self::Single));
                if count != 0 {
                    code.push(W::LocalGet(1));
                }
                code.push(W::ArrayNewFixed {
                    array_type_index: array,
                    array_size: count,
                });
                Vec::new()
            }
            Self::Array | Self::List => {
                code.push(W::LocalGet(0));
                if matches!(self, Self::List) {
                    list_to_array(class, 1, array, 2, linker, code)?;
                    code.push(W::LocalSet(1));
                }
                nonnull(1, linker, code);
                code.push(W::Call(linker.array_helper(ArrayHelper::Clone)));
                if matches!(self, Self::List) {
                    vec![ValType::I32]
                } else {
                    Vec::new()
                }
            }
            Self::Leading => {
                const COUNT: u32 = 3;
                const RESULT: u32 = 4;
                length(2, array, linker, code);
                code.extend([
                    W::LocalTee(COUNT),
                    W::I32Const(1),
                    W::I32Add,
                    W::ArrayNewDefault(array),
                ]);
                code.push(W::LocalSet(RESULT));
                array_local(array, RESULT, code);
                code.extend([W::I32Const(0), W::LocalGet(1), W::ArraySet(array)]);
                copy(
                    array,
                    RESULT,
                    W::I32Const(1),
                    2,
                    W::I32Const(0),
                    W::LocalGet(COUNT),
                    code,
                );
                code.extend([W::LocalGet(0), W::LocalGet(RESULT)]);
                vec![ValType::I32, PAYLOAD]
            }
            Self::FromType => {
                code.push(W::LocalGet(0));
                nonnull(1, linker, code);
                method_field(class, PARAMETERS, code);
                Vec::new()
            }
            Self::Generic | Self::GenericArray => {
                let append_array = matches!(self, Self::GenericArray);
                let result = if append_array { 2 } else { 1 };
                let object = linker.class_mirror(OBJECT).1;
                check_slot_local(0, linker, code)?;
                code.push(W::LocalGet(0));
                if append_array {
                    code.extend([W::LocalGet(1), W::I32Add]);
                }
                code.push(W::LocalSet(result + 1));
                check_slot_local(result + 1, linker, code)?;
                code.extend([
                    W::Call(object),
                    W::LocalGet(result + 1),
                    W::ArrayNew(array),
                    W::LocalSet(result),
                ]);
                if append_array {
                    let object_array = linker.classes.load("[Ljava/lang/Object;")?;
                    code.extend([W::LocalGet(1), W::If(BlockType::Empty)]);
                    array_local(array, result, code);
                    code.extend([
                        W::LocalGet(0),
                        W::Call(linker.class_mirror(object_array).1),
                        W::ArraySet(array),
                        W::End,
                    ]);
                }
                code.extend([W::Call(object), W::LocalGet(result)]);
                vec![PAYLOAD, ValType::I32]
            }
        };
        code.push(W::Call(create));
        Ok(locals)
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Edit {
    Return,
    Parameter,
    Insert { list: bool, append: bool },
    Drop,
}

impl Edit {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let array = linker.classes.load(CLASS_ARRAY)?;
        let create = linker.create_method_type();
        let locals = match self {
            Self::Return => {
                code.push(W::LocalGet(1));
                load(class, PARAMETERS, code);
                Vec::new()
            }
            Self::Parameter => {
                const RESULT: u32 = 3;
                code.push(W::LocalGet(1));
                load(class, PARAMETERS, code);
                code.extend([
                    W::RefCastNonNull(HeapType::Concrete(array)),
                    W::ArrayLen,
                    W::I32GeU,
                ]);
                reject_if(Builtin::ArrayIndexOutOfBoundsException, linker, code);
                load(class, PARAMETERS, code);
                code.extend([
                    W::Call(linker.array_helper(ArrayHelper::Clone)),
                    W::LocalSet(RESULT),
                ]);
                array_local(array, RESULT, code);
                code.extend([W::LocalGet(1), W::LocalGet(2), W::ArraySet(array)]);
                load(class, RETURN, code);
                code.push(W::LocalGet(RESULT));
                vec![PAYLOAD]
            }
            Self::Insert { list, append } => insert(class, array, list, append, linker, code)?,
            Self::Drop => drop_parameters(class, array, linker, code),
        };
        code.push(W::Call(create));
        Ok(locals)
    }
}

fn insert<R: Read + Seek>(
    class: u32,
    array: u32,
    list: bool,
    append: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let source = if append { 1 } else { 2 };
    let old = source + 1;
    let old_count = source + 2;
    let added = source + 3;
    let position = source + 4;
    let result = source + 5;
    if list {
        list_to_array(class, source, array, added, linker, code)?;
        code.push(W::LocalSet(source));
    }
    load(class, PARAMETERS, code);
    code.push(W::LocalSet(old));
    array_local(array, old, code);
    code.extend([W::ArrayLen, W::LocalTee(old_count)]);
    if !append {
        code.extend([W::Drop, W::LocalGet(1)]);
    }
    code.extend([W::LocalTee(position), W::LocalGet(old_count), W::I32GtU]);
    reject_if(Builtin::IndexOutOfBoundsException, linker, code);
    length(source, array, linker, code);
    // OpenJDK checks the inserted array separately before combining the two
    // signatures. Only 128 or more parameters can exceed 255 slots on their own.
    code.extend([
        W::LocalTee(added),
        W::I32Const(MAX_SLOTS / 2),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    scan_parameters(source, array, result + 1, None, linker, code)?;
    code.push(W::End);
    code.extend([
        W::LocalGet(added),
        W::LocalGet(old_count),
        W::I32Add,
        W::ArrayNewDefault(array),
    ]);
    code.push(W::LocalSet(result));
    copy(
        array,
        result,
        W::I32Const(0),
        old,
        W::I32Const(0),
        W::LocalGet(position),
        code,
    );
    copy(
        array,
        result,
        W::LocalGet(position),
        source,
        W::I32Const(0),
        W::LocalGet(added),
        code,
    );
    code.extend([
        W::LocalGet(position),
        W::LocalGet(added),
        W::I32Add,
        W::LocalSet(added),
    ]);
    code.extend([
        W::LocalGet(old_count),
        W::LocalGet(position),
        W::I32Sub,
        W::LocalSet(old_count),
    ]);
    copy(
        array,
        result,
        W::LocalGet(added),
        old,
        W::LocalGet(position),
        W::LocalGet(old_count),
        code,
    );
    load(class, RETURN, code);
    code.push(W::LocalGet(result));
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
    ])
}

fn drop_parameters<R: Read + Seek>(
    class: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    const OLD: u32 = 3;
    const TAIL: u32 = 4;
    const RESULT: u32 = 5;
    load(class, PARAMETERS, code);
    code.push(W::LocalSet(OLD));
    code.extend([W::LocalGet(1), W::LocalGet(2), W::I32GtU]);
    reject_if(Builtin::IndexOutOfBoundsException, linker, code);
    code.push(W::LocalGet(2));
    array_local(array, OLD, code);
    code.extend([W::ArrayLen, W::I32GtU]);
    reject_if(Builtin::IndexOutOfBoundsException, linker, code);
    array_local(array, OLD, code);
    code.extend([
        W::ArrayLen,
        W::LocalGet(2),
        W::I32Sub,
        W::LocalTee(TAIL),
        W::LocalGet(1),
        W::I32Add,
        W::ArrayNewDefault(array),
        W::LocalSet(RESULT),
    ]);
    copy(
        array,
        RESULT,
        W::I32Const(0),
        OLD,
        W::I32Const(0),
        W::LocalGet(1),
        code,
    );
    copy(
        array,
        RESULT,
        W::LocalGet(1),
        OLD,
        W::LocalGet(2),
        W::LocalGet(TAIL),
        code,
    );
    load(class, RETURN, code);
    code.push(W::LocalGet(RESULT));
    vec![PAYLOAD, ValType::I32, PAYLOAD]
}

fn list_to_array<R: Read + Seek>(
    class: u32,
    list: u32,
    array: u32,
    size_local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let size = MethodRef {
        class: "java/util/List".into(),
        name: "size".into(),
        descriptor: "()I".into(),
    };
    let method = MethodRef {
        class: "java/util/List".into(),
        name: "toArray".into(),
        descriptor: "([Ljava/lang/Object;)[Ljava/lang/Object;".into(),
    };
    nonnull(list, linker, code);
    code.push(W::Call(linker.virtual_call(class, &size, true)?.0));
    code.push(W::LocalSet(size_local));
    check_slot_local(size_local, linker, code)?;
    code.extend([
        W::LocalGet(list),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 0,
        },
        W::Call(linker.virtual_call(class, &method, true)?.0),
    ]);
    linker.checked_cast(array, list, code);
    Ok(())
}

pub(super) fn equality<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    load(class, RETURN, code);
    code.push(W::LocalGet(1));
    method_field(class, RETURN, code);
    code.extend([
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    load(class, PARAMETERS, code);
    code.push(W::LocalGet(1));
    method_field(class, PARAMETERS, code);
    let arrays = MethodRef {
        class: "java/util/Arrays".into(),
        name: "equals".into(),
        descriptor: "([Ljava/lang/Object;[Ljava/lang/Object;)Z".into(),
    };
    code.push(W::Call(linker.call(class, &arrays, false)?));
    Ok(())
}

pub(in crate::wasm::bytecode) fn intern<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(BUILTIN);
    let map = linker.builtin_instance(Builtin::Collections(
        crate::wasm::bytecode::collections::Class::HashMap,
    ));
    // A descriptor resolved by a dynamically linked image must return the
    // same MethodType as its caller. Keys compare actual class mirrors so
    // unrelated classes with the same name under different loaders stay distinct.
    let global = linker.builtin_global("java/lang/invoke/MethodType/intern", Value::Ref(map));
    let constructor = MethodRef {
        class: "java/util/HashMap".into(),
        name: "<init>".into(),
        descriptor: "()V".into(),
    };
    let initialize = linker
        .construct(class, &constructor, map, map)?
        .context("HashMap constructor")?;
    let put = MethodRef {
        class: "java/util/HashMap".into(),
        name: "putIfAbsent".into(),
        descriptor: "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;".into(),
    };
    let put = linker.virtual_call(class, &put, false)?.0;
    let code = vec![
        W::GlobalGet(global),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::Call(linker.initialize(map)),
        W::StructNewDefault(map),
        W::LocalTee(1),
        W::Call(initialize),
        W::LocalGet(1),
        W::GlobalSet(global),
        W::End,
        W::GlobalGet(global),
        W::LocalGet(0),
        W::LocalGet(0),
        W::Call(put),
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(0),
        W::Else,
        W::LocalGet(1),
        W::End,
        W::End,
    ];
    Ok((
        Signature {
            params: vec![Value::Ref(class)],
            result: Some(Value::Ref(class)),
        },
        Body::new([PAYLOAD], code),
    ))
}

pub(in crate::wasm::bytecode) fn create<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    const INDEX: u32 = 2;
    const SLOTS: u32 = 3;
    const CLASS: u32 = 4;
    const ID: u32 = 5;
    const PRIMITIVES: u32 = 6;
    const WRAPPERS: u32 = 7;
    let class = linker.builtin_instance(BUILTIN);
    let mirror = linker.classes.load_builtin(Builtin::Class);
    let array = linker.classes.load(CLASS_ARRAY)?;
    let mut code = Vec::new();
    nonnull(0, linker, &mut code);
    code.extend([W::LocalSet(CLASS), W::LocalGet(CLASS)]);
    mirror_id(mirror, &mut code);
    code.push(W::LocalSet(ID));
    flags(ID, PRIMITIVES, WRAPPERS, true, linker, &mut code);
    scan_parameters(
        1,
        array,
        INDEX,
        Some((PRIMITIVES, WRAPPERS)),
        linker,
        &mut code,
    )?;
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::LocalGet(PRIMITIVES),
        W::LocalGet(WRAPPERS),
        W::LocalGet(SLOTS),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::StructNew(class),
        W::Call(linker.intern_method_type()),
        W::End,
    ]);
    let signature = Signature {
        params: vec![Value::Ref(mirror), Value::Ref(array)],
        result: Some(Value::Ref(class)),
    };
    Ok((
        signature,
        Body::new(
            [
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                ValType::I32,
            ],
            code,
        ),
    ))
}

// Scratch locals are index, slot count, current class mirror and class ID.
fn scan_parameters<R: Read + Seek>(
    source: u32,
    array: u32,
    index: u32,
    collect_flags: Option<(u32, u32)>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let slots = index + 1;
    let component = index + 2;
    let id = index + 3;
    let mirror = linker.classes.load_builtin(Builtin::Class);
    length(source, array, linker, code);
    code.push(W::LocalSet(slots));
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
    ]);
    array_local(array, source, code);
    code.extend([W::ArrayLen, W::I32GeU, W::BrIf(1)]);
    array_local(array, source, code);
    code.extend([
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalSet(component),
    ]);
    nonnull(component, linker, code);
    mirror_id(mirror, code);
    code.extend([
        W::LocalTee(id),
        W::I32Const(Primitive::Void.mirror_id()),
        W::I32Eq,
    ]);
    code.push(W::If(BlockType::Empty));
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(super::concat::word("parameter type cannot be void", linker)),
        code,
    );
    code.push(W::End);
    if let Some((primitives, wrappers)) = collect_flags {
        flags(id, primitives, wrappers, false, linker, code);
    }
    code.extend([
        W::LocalGet(id),
        W::I32Const(Primitive::Long.mirror_id()),
        W::I32Eq,
        W::LocalGet(id),
        W::I32Const(Primitive::Double.mirror_id()),
        W::I32Eq,
        W::I32Or,
        W::LocalGet(slots),
        W::I32Add,
        W::LocalSet(slots),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    // Validate every parameter before reporting the full JVM slot count.
    check_slot_local(slots, linker, code)?;
    Ok(())
}

fn flags<R: Read + Seek>(
    id: u32,
    primitives: u32,
    wrappers: u32,
    returns: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(id),
        W::I32Const(0),
        W::I32LtS,
        W::LocalGet(primitives),
        W::I32Or,
        W::LocalSet(primitives),
    ]);
    code.push(W::LocalGet(wrappers));
    for primitive in Primitive::VALUES
        .into_iter()
        .chain(returns.then_some(Primitive::Void))
    {
        let wrapper = linker.classes.load_builtin(Builtin::Wrapper(primitive));
        code.extend([
            W::LocalGet(id),
            W::I32Const(wrapper as i32),
            W::I32Eq,
            W::I32Or,
        ]);
    }
    code.push(W::LocalSet(wrappers));
}

fn mirror_id(mirror: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::RefCastNonNull(HeapType::Concrete(mirror)),
        W::StructGet {
            struct_type_index: mirror,
            field_index: CLASS_ID,
        },
    ]);
}

fn method_field(class: u32, field: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::StructGet {
            struct_type_index: class,
            field_index: field,
        },
    ]);
}

fn nonnull<R: Read + Seek>(local: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::LocalGet(local));
    exceptions::check_nonnull(code, local, linker.exception(Builtin::NullPointerException));
}

fn length<R: Read + Seek>(
    local: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    nonnull(local, linker, code);
    code.extend([W::RefCastNonNull(HeapType::Concrete(array)), W::ArrayLen]);
}

fn array_local(array: u32, local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::RefCastNonNull(HeapType::Concrete(array)),
    ]);
}

fn reject_if<R: Read + Seek>(class: Builtin, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.push(W::If(BlockType::Empty));
    code.extend(exceptions::throw_new(linker.exception(class)));
    code.push(W::End);
}

pub(super) fn check_slot_local<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    code.extend([
        W::LocalGet(local),
        W::I32Const(MAX_SLOTS),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_detail(
        linker.exception(Builtin::IllegalArgumentException),
        [
            W::Call(super::concat::word("bad parameter count ", linker)),
            W::LocalGet(local),
            W::I64ExtendI32S,
            W::Call(linker.integral_chars()),
            W::RefCastNonNull(HeapType::Concrete(chars)),
            W::StructNew(linker.runtime_string()),
            W::Call(linker.concatenate_strings(2)),
        ],
        code,
    );
    code.push(W::End);
    Ok(())
}

fn copy(
    array: u32,
    target: u32,
    to: W<'static>,
    source: u32,
    from: W<'static>,
    len: W<'static>,
    code: &mut Vec<W<'static>>,
) {
    array_local(array, target, code);
    code.push(to);
    array_local(array, source, code);
    code.extend([
        from,
        len,
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
    ]);
}
