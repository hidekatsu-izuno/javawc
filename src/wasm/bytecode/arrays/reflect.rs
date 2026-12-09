//! The public java.lang.reflect.Array API over the same storage used by bytecode.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{MethodRef, PUBLIC, STATIC},
    wasm::bytecode::{
        boxing::Primitive,
        concat, documents,
        exceptions::{self, Builtin},
        link::Linker,
        reflection::CLASS_ID,
        resource::lookup::{COMPONENT, RANK},
    },
};

use super::{ARRAY_HEAP, Body, Component, Helper, PAYLOAD, Signature, Value, check_index};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create(bool),
    Length,
    Get(Option<Primitive>),
    Set(Option<Primitive>),
}

impl Method {
    const METHODS: &[(&str, &str, Self)] = &[
        (
            "newInstance",
            "(Ljava/lang/Class;I)Ljava/lang/Object;",
            Self::Create(false),
        ),
        (
            "newInstance",
            "(Ljava/lang/Class;[I)Ljava/lang/Object;",
            Self::Create(true),
        ),
        ("getLength", "(Ljava/lang/Object;)I", Self::Length),
        (
            "get",
            "(Ljava/lang/Object;I)Ljava/lang/Object;",
            Self::Get(None),
        ),
        (
            "set",
            "(Ljava/lang/Object;ILjava/lang/Object;)V",
            Self::Set(None),
        ),
        (
            "getBoolean",
            "(Ljava/lang/Object;I)Z",
            Self::Get(Some(Primitive::Boolean)),
        ),
        (
            "getByte",
            "(Ljava/lang/Object;I)B",
            Self::Get(Some(Primitive::Byte)),
        ),
        (
            "getShort",
            "(Ljava/lang/Object;I)S",
            Self::Get(Some(Primitive::Short)),
        ),
        (
            "getChar",
            "(Ljava/lang/Object;I)C",
            Self::Get(Some(Primitive::Char)),
        ),
        (
            "getInt",
            "(Ljava/lang/Object;I)I",
            Self::Get(Some(Primitive::Int)),
        ),
        (
            "getLong",
            "(Ljava/lang/Object;I)J",
            Self::Get(Some(Primitive::Long)),
        ),
        (
            "getFloat",
            "(Ljava/lang/Object;I)F",
            Self::Get(Some(Primitive::Float)),
        ),
        (
            "getDouble",
            "(Ljava/lang/Object;I)D",
            Self::Get(Some(Primitive::Double)),
        ),
        (
            "setBoolean",
            "(Ljava/lang/Object;IZ)V",
            Self::Set(Some(Primitive::Boolean)),
        ),
        (
            "setByte",
            "(Ljava/lang/Object;IB)V",
            Self::Set(Some(Primitive::Byte)),
        ),
        (
            "setShort",
            "(Ljava/lang/Object;IS)V",
            Self::Set(Some(Primitive::Short)),
        ),
        (
            "setChar",
            "(Ljava/lang/Object;IC)V",
            Self::Set(Some(Primitive::Char)),
        ),
        (
            "setInt",
            "(Ljava/lang/Object;II)V",
            Self::Set(Some(Primitive::Int)),
        ),
        (
            "setLong",
            "(Ljava/lang/Object;IJ)V",
            Self::Set(Some(Primitive::Long)),
        ),
        (
            "setFloat",
            "(Ljava/lang/Object;IF)V",
            Self::Set(Some(Primitive::Float)),
        ),
        (
            "setDouble",
            "(Ljava/lang/Object;ID)V",
            Self::Set(Some(Primitive::Double)),
        ),
    ];

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::METHODS
            .iter()
            .find_map(|&(member, signature, method)| {
                ((name, descriptor) == (member, signature)).then_some(method)
            })
    }

    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::METHODS
            .iter()
            .map(|&(name, descriptor, _)| (name, descriptor))
    }

    pub const ACCESS: u16 = PUBLIC | STATIC;

    pub fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Create(multi) => create(multi, linker, &mut code)?,
            Self::Length | Self::Get(_) | Self::Set(_) => {
                documents::nonnull(0, linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::RefTestNonNull(ARRAY_HEAP),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                illegal_argument(Some("Argument is not an array"), linker, &mut code);
                code.push(W::End);
                if matches!(self, Self::Length) {
                    code.extend([W::LocalGet(0), W::RefCastNonNull(ARRAY_HEAP), W::ArrayLen]);
                } else {
                    check_index(
                        0,
                        1,
                        linker.exception(Builtin::ArrayIndexOutOfBoundsException),
                        &mut code,
                    );
                    self.access_element(linker, &mut code)?;
                }
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }

    fn access_element<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        let (target, write) = match self {
            Self::Get(target) => (target, false),
            Self::Set(source) => (source, true),
            _ => unreachable!("array element operation"),
        };
        linker.classes.load("[Ljava/lang/Object;")?;
        let reference = linker.classes.reference_array().unwrap();
        begin_if_array(reference, code);
        if target.is_some() {
            let message = if linker.classes.target_release() == 8 {
                "Argument is not an array"
            } else {
                "Argument is not an array of primitive type"
            };
            illegal_argument(Some(message), linker, code);
        } else {
            if write {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(2),
                    W::Call(linker.array_helper(Helper::StoreFits)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                illegal_argument(Some("array element type mismatch"), linker, code);
                code.push(W::End);
                element_address(reference, code);
                code.extend([W::LocalGet(2), W::ArraySet(reference)]);
            } else {
                element_address(reference, code);
                code.push(W::ArrayGet(reference));
            }
            code.push(W::Return);
        }
        code.push(W::End);

        for primitive in Primitive::VALUES {
            let descriptor = primitive.descriptor();
            let heap = linker.classes.load(&format!("[{descriptor}"))?;
            let compatible = target.is_none_or(|other| {
                if write {
                    other.widens_to(primitive)
                } else {
                    primitive.widens_to(other)
                }
            });
            if !compatible {
                continue;
            }
            begin_if_array(heap, code);
            if write {
                match target {
                    Some(source) => {
                        element_address(heap, code);
                        code.push(W::LocalGet(2));
                        source.convert(primitive, code);
                        code.extend([W::ArraySet(heap), W::Return]);
                    }
                    None => store_boxed(primitive, heap, linker, code),
                }
            } else {
                element_address(heap, code);
                code.push(Component::Primitive(descriptor.as_bytes()[0]).get(heap));
                if let Some(target) = target {
                    primitive.convert(target, code);
                } else {
                    code.push(W::Call(linker.wrapper_factory(primitive)));
                }
                code.push(W::Return);
            }
            code.push(W::End);
        }
        illegal_argument(Some("argument type mismatch"), linker, code);
        Ok(())
    }
}

fn begin_if_array(heap: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(heap)),
        W::If(BlockType::Empty),
    ]);
}

fn element_address(heap: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(heap)),
        W::LocalGet(1),
    ]);
}

fn store_boxed<R: Read + Seek>(
    target: Primitive,
    heap: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
    illegal_argument(None, linker, code);
    code.push(W::End);
    for primitive in Primitive::VALUES
        .into_iter()
        .filter(|&source| source.widens_to(target))
    {
        let boxed = linker.classes.load_builtin(Builtin::Wrapper(primitive));
        code.extend([
            W::LocalGet(2),
            W::RefTestNonNull(HeapType::Concrete(boxed)),
            W::If(BlockType::Empty),
        ]);
        element_address(heap, code);
        documents::field(boxed, 0, 2, code);
        primitive.convert(target, code);
        code.extend([W::ArraySet(heap), W::Return, W::End]);
    }
    illegal_argument(Some("argument type mismatch"), linker, code);
}

fn illegal_argument<R: Read + Seek>(
    message: Option<&str>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.exception(Builtin::IllegalArgumentException);
    if let Some(message) = message {
        exceptions::throw_new_with_message(class, W::Call(concat::word(message, linker)), code);
    } else {
        code.extend(exceptions::throw_new(class));
    }
}

fn create<R: Read + Seek>(
    multi: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const DIMENSIONS: u32 = 2;
    const INDEX: u32 = 3;
    const LENGTH: u32 = 4;
    let detail = if multi { 5 } else { 2 };
    let runtime = linker.dynamic_arrays()?;
    let next_class = linker.array_class();
    let new_array = linker.array_helper(Helper::NewByClass);
    let format = (linker.classes.target_release() > 8)
        .then(|| {
            linker.call(
                runtime.mirror,
                &MethodRef {
                    class: Primitive::Int.wrapper().into(),
                    name: "toString".into(),
                    descriptor: "(I)Ljava/lang/String;".into(),
                },
                false,
            )
        })
        .transpose()?;
    let negative = linker.exception(Builtin::NegativeArraySizeException);
    documents::nonnull(0, linker, code);
    if !multi {
        check_dimension(1, negative, format, detail, code);
        validate_rank(runtime.mirror, W::I32Const(1), linker, code);
        code.extend([
            W::LocalGet(0),
            W::Call(next_class),
            W::LocalGet(1),
            W::Call(new_array),
        ]);
        return Ok(format.map(|_| PAYLOAD).into_iter().collect());
    }

    documents::nonnull(1, linker, code);
    let ints = linker.classes.load("[I")?;
    code.extend([
        W::LocalGet(1),
        W::RefCastNonNull(HeapType::Concrete(ints)),
        W::ArrayLen,
        W::LocalTee(DIMENSIONS),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    illegal_argument(None, linker, code);
    code.push(W::End);
    validate_rank(runtime.mirror, W::LocalGet(DIMENSIONS), linker, code);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(DIMENSIONS),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        W::RefCastNonNull(HeapType::Concrete(ints)),
        W::LocalGet(INDEX),
        W::ArrayGet(ints),
        W::LocalSet(LENGTH),
    ]);
    check_dimension(LENGTH, negative, format, detail, code);
    code.extend([
        W::LocalGet(0),
        W::Call(next_class),
        W::LocalSet(0),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(0),
        W::LocalGet(1),
        W::I32Const(0),
        W::Call(linker.array_helper(Helper::MultiByClass)),
    ]);
    Ok([ValType::I32; 3]
        .into_iter()
        .chain(format.map(|_| PAYLOAD))
        .collect())
}

fn check_dimension(
    local: u32,
    negative: u32,
    format: Option<u32>,
    detail: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    if let Some(format) = format {
        code.extend([W::LocalGet(local), W::Call(format), W::LocalSet(detail)]);
        exceptions::throw_new_with_message(negative, W::LocalGet(detail), code);
    } else {
        code.extend(exceptions::throw_new(negative));
    }
    code.push(W::End);
}

fn validate_rank<R: Read + Seek>(
    mirror: u32,
    dimensions: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    documents::field(mirror, CLASS_ID, 0, code);
    code.extend([W::I32Const(Primitive::Void.mirror_id()), W::I32Eq]);
    code.extend([dimensions, W::I32Const(255)]);
    documents::field(mirror, RANK, 0, code);
    code.extend([W::I32Sub, W::I32GtU, W::I32Or, W::If(BlockType::Empty)]);
    illegal_argument(None, linker, code);
    code.push(W::End);
}

pub(in crate::wasm::bytecode) fn allocate_dimensions<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<Body> {
    const LENGTH: u32 = 3;
    const ARRAY: u32 = 4;
    const INDEX: u32 = 5;
    const COMPONENT_CLASS: u32 = 6;
    let runtime = linker.dynamic_arrays()?;
    let ints = linker.classes.load("[I")?;
    let storage = linker.classes.reference_array().unwrap();
    let mut code = vec![
        W::LocalGet(1),
        W::RefCastNonNull(HeapType::Concrete(ints)),
        W::LocalGet(2),
        W::ArrayGet(ints),
        W::LocalSet(LENGTH),
        W::LocalGet(0),
        W::LocalGet(LENGTH),
        W::Call(linker.array_helper(Helper::NewByClass)),
        W::LocalSet(ARRAY),
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(2),
        W::LocalGet(1),
        W::RefCastNonNull(ARRAY_HEAP),
        W::ArrayLen,
        W::I32LtU,
        W::If(BlockType::Empty),
    ];
    documents::field(runtime.mirror, COMPONENT, 0, &mut code);
    code.extend([
        W::LocalSet(COMPONENT_CLASS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ARRAY),
        W::RefCastNonNull(HeapType::Concrete(storage)),
        W::LocalGet(INDEX),
        W::LocalGet(COMPONENT_CLASS),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(linker.array_helper(Helper::MultiByClass)),
        W::ArraySet(storage),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::LocalGet(ARRAY),
        W::End,
    ]);
    Ok(Body::new(
        [ValType::I32, PAYLOAD, ValType::I32, PAYLOAD],
        code,
    ))
}

pub(in crate::wasm::bytecode) fn allocate_signature() -> Signature {
    use crate::wasm::bytecode::classes::OBJECT;
    Signature {
        params: vec![Value::Ref(OBJECT), Value::Ref(OBJECT), Value::Int],
        result: Some(Value::Ref(OBJECT)),
    }
}
