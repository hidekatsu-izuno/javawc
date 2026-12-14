//! Serialized arrays over the same WasmGC storage and class mirrors as bytecode.

use super::*;
use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        arrays::Helper as ArrayHelper, boxing::Primitive, reflection::CLASS_ID, resource::lookup,
        standard,
    },
};

pub(in crate::wasm::bytecode) struct LinkedClasses {
    string: u32,
    class: u32,
    equals: u32,
    missing: u32,
    primitives: Vec<(u32, u32)>,
}

impl LinkedClasses {
    pub fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Self {
        Self {
            string: linker.runtime_string(),
            class: linker.builtin_instance(Builtin::Class),
            equals: linker.string_equals(),
            missing: linker.exception(Builtin::ClassNotFoundException),
            primitives: Primitive::VALUES
                .into_iter()
                .chain([Primitive::Void])
                .map(|ty| {
                    (
                        concat::word(ty.name(), linker),
                        linker.primitive_mirror(ty).1,
                    )
                })
                .collect(),
        }
    }

    pub fn emit(self, targets: &[(u32, u32)]) -> (Signature, Body) {
        let mut code = Vec::new();
        for &(name, mirror) in targets.iter().chain(&self.primitives) {
            code.extend([
                W::LocalGet(0),
                W::Call(name),
                W::Call(self.equals),
                W::If(BlockType::Empty),
                W::Call(mirror),
                W::Return,
                W::End,
            ]);
        }
        exceptions::throw_new_with_message(self.missing, W::LocalGet(0), &mut code);
        code.push(W::End);
        (
            Signature {
                params: vec![Value::Ref(self.string)],
                result: Some(Value::Ref(self.class)),
            },
            Body::new([], code),
        )
    }
}

pub(super) fn resolve<R: Read + Seek>(linker: &mut Linker<R>) -> Result<(Signature, Body)> {
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let class = linker.builtin_instance(Builtin::Class);
    let (rank, primitive, component, mirror) = (1, 2, 3, 4);
    let mut code = Vec::from(standard::text(0, string, chars));
    code.extend([
        W::Call(linker.import(Import::ClassNameParts)),
        W::LocalSet(component),
        W::LocalSet(primitive),
        W::LocalTee(rank),
        W::I32Const(0),
        W::I32LeS,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::ClassNotFoundException),
        W::LocalGet(0),
        &mut code,
    );
    code.extend([
        W::End,
        W::LocalGet(primitive),
        W::I32Eqz,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(component),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(component),
    ]);
    lookup::remap_name(component, false, linker, &mut code)?;
    code.extend([
        W::LocalGet(component),
        W::Call(linker.object_graph(Helper::LinkedClass)),
        W::Else,
        W::Block(BlockType::Result(PAYLOAD)),
    ]);
    for ty in Primitive::VALUES {
        code.extend([
            W::LocalGet(primitive),
            W::I32Const(i32::from(ty.descriptor().as_bytes()[0])),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::Call(linker.primitive_mirror(ty).1),
            W::Br(1),
            W::End,
        ]);
    }
    exceptions::throw_new_with_message(
        linker.exception(Builtin::ClassNotFoundException),
        W::LocalGet(0),
        &mut code,
    );
    code.extend([
        W::End,
        W::End,
        W::LocalSet(mirror),
        W::Loop(BlockType::Empty),
        W::LocalGet(mirror),
        W::Call(linker.array_class()),
        W::LocalSet(mirror),
        W::LocalGet(rank),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(rank),
        W::BrIf(0),
        W::End,
        W::LocalGet(mirror),
        W::End,
    ]);
    Ok((
        Signature {
            params: vec![Value::Ref(string)],
            result: Some(Value::Ref(class)),
        },
        Body::new([ValType::I32, ValType::I32, PAYLOAD, PAYLOAD], code),
    ))
}

pub(super) fn read<R: Read + Seek>(
    stream: u32,
    wire: u32,
    linker: &mut Linker<R>,
) -> Result<(Signature, Body)> {
    let class = linker.builtin_instance(Builtin::Class);
    let (mirror, length, array, handle, store, grown, index, component, element) =
        (3, 4, 5, 6, 7, 8, 9, 10, 11);
    let mut code = Vec::new();
    scalar(stream, 4, linker, &mut code)?;
    code.push(W::LocalSet(length));
    let release = linker.classes.target_release();
    if release >= 21 {
        reject_negative(stream, length, element, linker, &mut code)?;
    }
    nonnull(2, linker, &mut code);
    field(wire, wire_values::MIRROR, 2, &mut code);
    code.push(W::LocalSet(mirror));
    nonnull(mirror, linker, &mut code);
    field(class, lookup::RANK, mirror, &mut code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    raise(Builtin::NullPointerException, linker, &mut code);
    code.push(W::End);
    if release < 21 {
        reject_negative(stream, length, element, linker, &mut code)?;
    }
    if release >= 9 {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(mirror),
            W::LocalGet(length),
            W::Call(linker.object_graph(Helper::Check)),
        ]);
    }
    linker.dynamic_arrays()?;
    code.extend([
        W::LocalGet(mirror),
        W::LocalGet(length),
        W::Call(linker.array_helper(ArrayHelper::NewByClass)),
        W::LocalSet(array),
    ]);
    handles::save(
        stream,
        array,
        Some(1),
        handle,
        store,
        grown,
        linker,
        &mut code,
    )?;
    field(class, lookup::COMPONENT, mirror, &mut code);
    code.push(W::LocalSet(grown));
    field(class, CLASS_ID, grown, &mut code);
    code.push(W::LocalSet(component));

    for ty in Primitive::VALUES {
        code.extend([
            W::LocalGet(component),
            W::I32Const(ty.mirror_id()),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        let heap = linker.classes.load(&format!("[{}", ty.descriptor()))?;
        if ty == Primitive::Byte {
            field(stream, FRAMING, 0, &mut code);
            code.extend([
                W::LocalGet(array),
                W::I32Const(0),
                W::LocalGet(length),
                W::Call(block_call(stream, "readRawFully", FULLY, linker)?),
            ]);
        } else {
            if let Some(source) = linker.classes.loaded(Builtin::ByteArrayInputStream.name()) {
                // The descriptor and filter checks and handle publication above
                // are shared by the block and scalar paths.
                let bulk = serialization::array_block::Block {
                    heap,
                    array,
                    length,
                    index,
                    scratch: element,
                    count: handle,
                    tag: ty.descriptor().as_bytes()[0],
                };
                let framing = linker.classes.load_builtin(BLOCK);
                field(stream, FRAMING, 0, &mut code);
                code.push(W::LocalSet(grown));
                field(framing, block::SOURCE, grown, &mut code);
                bulk.guard(source, linker, &mut code);
                bulk.require_available(linker, &mut code)?;
                bulk.transfer(false, linker, &mut code, |linker, code| {
                    code.push(W::LocalGet(grown));
                    code.extend(bulk.range());
                    code.push(W::Call(block_call(stream, "readRawFully", FULLY, linker)?));
                    Ok(())
                })?;
            }
            loop_over(index, length, &mut code);
            code.extend([W::LocalGet(array), cast(heap), W::LocalGet(index)]);
            primitive(stream, ty, linker, &mut code)?;
            code.push(W::ArraySet(heap));
            next(index, &mut code);
        }
        code.extend([W::LocalGet(array), W::Return, W::End]);
    }

    let heap = linker
        .classes
        .reference_array()
        .expect("object handle table creates reference array storage");
    loop_over(index, length, &mut code);
    code.extend([
        W::LocalGet(0),
        W::I32Const(0),
        W::Call(linker.object_graph(Helper::Read)),
        W::LocalSet(element),
        W::LocalGet(array),
        W::LocalGet(element),
        W::Call(linker.array_helper(ArrayHelper::StoreFits)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(element),
        W::Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            linker,
        )?),
        W::Call(virtual_call(
            Builtin::Class,
            "getName",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(grown),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::ArrayStoreException),
        W::LocalGet(grown),
        &mut code,
    );
    code.extend([
        W::End,
        W::LocalGet(array),
        cast(heap),
        W::LocalGet(index),
        W::LocalGet(element),
        W::ArraySet(heap),
    ]);
    next(index, &mut code);
    code.extend([W::LocalGet(array), W::End]);
    Ok((
        Signature {
            params: vec![Value::Ref(stream), Value::Int, Value::Ref(wire)],
            result: Some(Value::Ref(OBJECT_TYPE)),
        },
        Body::new(
            [
                PAYLOAD,
                ValType::I32,
                PAYLOAD,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
            ],
            code,
        ),
    ))
}

fn reject_negative<R: Read + Seek>(
    stream: u32,
    length: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(length),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    match linker.classes.target_release() {
        8 => raise(Builtin::NegativeArraySizeException, linker, code),
        9..=20 => {
            let number = linker.call(
                stream,
                &MethodRef {
                    class: Builtin::String.name().into(),
                    name: "valueOf".into(),
                    descriptor: "(I)Ljava/lang/String;".into(),
                },
                false,
            )?;
            code.extend([W::LocalGet(length), W::Call(number), W::LocalSet(scratch)]);
            exceptions::throw_new_with_message(
                linker.exception(Builtin::NegativeArraySizeException),
                W::LocalGet(scratch),
                code,
            );
        }
        _ => fail(CORRUPTED, "Array length is negative", linker, code),
    }
    code.push(W::End);
    Ok(())
}

fn primitive<R: Read + Seek>(
    stream: u32,
    ty: Primitive,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    match ty {
        Primitive::Boolean => {
            scalar(stream, 1, linker, code)?;
            code.extend([W::I32Eqz, W::I32Eqz]);
        }
        Primitive::Char | Primitive::Short => scalar(stream, 2, linker, code)?,
        Primitive::Int => scalar(stream, 4, linker, code)?,
        Primitive::Float => {
            scalar(stream, 4, linker, code)?;
            code.push(W::F32ReinterpretI32);
        }
        Primitive::Long => raw(stream, 8, linker, code)?,
        Primitive::Double => {
            raw(stream, 8, linker, code)?;
            code.push(W::F64ReinterpretI64);
        }
        Primitive::Byte | Primitive::Void => unreachable!("byte arrays are filled in bulk"),
    }
    Ok(())
}

fn loop_over(index: u32, length: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(1),
    ]);
}

fn next(index: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
}
