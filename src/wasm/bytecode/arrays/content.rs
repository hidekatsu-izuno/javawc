//! Array value comparison and hashing with Java element semantics.

use std::io::{Read, Seek};

use super::*;
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        boxing::Primitive, concat, documents, exceptions::Builtin, link::Linker, sam::COMPARATOR,
    },
};

const EQUALS: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Z";
const HASH: &str = "(Ljava/lang/Object;)I";
const DEEP_EQUALS: &str = "([Ljava/lang/Object;[Ljava/lang/Object;)Z";
const DEEP_HASH: &str = "([Ljava/lang/Object;)I";
const COMPARATOR_EQUALS: &str = "([Ljava/lang/Object;[Ljava/lang/Object;Ljava/util/Comparator;)Z";
const COMPARATOR_RANGE: &str =
    "([Ljava/lang/Object;II[Ljava/lang/Object;IILjava/util/Comparator;)Z";

#[derive(Clone, Copy)]
struct Array {
    primitive: Option<Primitive>,
    equality: &'static str,
    range: &'static str,
    hash: &'static str,
    fill: &'static str,
    fill_range: &'static str,
}

macro_rules! primitive {
    ($type:ident, $descriptor:literal) => {
        Array {
            primitive: Some(Primitive::$type),
            equality: concat!("([", $descriptor, "[", $descriptor, ")Z"),
            range: concat!("([", $descriptor, "II[", $descriptor, "II)Z"),
            hash: concat!("([", $descriptor, ")I"),
            fill: concat!("([", $descriptor, $descriptor, ")V"),
            fill_range: concat!("([", $descriptor, "II", $descriptor, ")V"),
        }
    };
}

const REFERENCES: Array = Array {
    primitive: None,
    equality: DEEP_EQUALS,
    range: "([Ljava/lang/Object;II[Ljava/lang/Object;II)Z",
    hash: DEEP_HASH,
    fill: "([Ljava/lang/Object;Ljava/lang/Object;)V",
    fill_range: "([Ljava/lang/Object;IILjava/lang/Object;)V",
};
const ARRAYS: &[Array] = &[
    REFERENCES,
    primitive!(Boolean, "Z"),
    primitive!(Byte, "B"),
    primitive!(Char, "C"),
    primitive!(Short, "S"),
    primitive!(Int, "I"),
    primitive!(Long, "J"),
    primitive!(Float, "F"),
    primitive!(Double, "D"),
];

impl Array {
    fn layout<R: Read + Seek>(self, linker: &mut Linker<R>) -> Result<(u32, Component)> {
        if let Some(primitive) = self.primitive {
            let descriptor = primitive.descriptor();
            let class = linker.classes.load(&format!("[{descriptor}"))?;
            Ok((class, Component::Primitive(descriptor.as_bytes()[0])))
        } else {
            linker.classes.load("[Ljava/lang/Object;")?;
            Ok((
                linker
                    .classes
                    .reference_array()
                    .context("reference array type")?,
                Component::Reference(OBJECT),
            ))
        }
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Method {
    array: Array,
    kind: Kind,
}

#[derive(Clone, Copy)]
enum Kind {
    Equal { range: bool, comparator: bool },
    DeepEqual,
    Hash,
    DeepHash,
    Fill { range: bool },
}

impl Method {
    pub(in crate::wasm::bytecode) fn find(name: &str, descriptor: &str) -> Option<Self> {
        let operation = match (name, descriptor) {
            ("deepEquals", DEEP_EQUALS) => Some(Kind::DeepEqual),
            ("deepHashCode", DEEP_HASH) => Some(Kind::DeepHash),
            ("equals", COMPARATOR_EQUALS) => Some(Kind::Equal {
                range: false,
                comparator: true,
            }),
            ("equals", COMPARATOR_RANGE) => Some(Kind::Equal {
                range: true,
                comparator: true,
            }),
            _ => None,
        };
        if let Some(kind) = operation {
            return Some(Self {
                array: REFERENCES,
                kind,
            });
        }
        ARRAYS.iter().find_map(|&array| {
            let kind = match name {
                "equals" if descriptor == array.equality => Kind::Equal {
                    range: false,
                    comparator: false,
                },
                "equals" if descriptor == array.range => Kind::Equal {
                    range: true,
                    comparator: false,
                },
                "hashCode" if descriptor == array.hash => Kind::Hash,
                "fill" if descriptor == array.fill => Kind::Fill { range: false },
                "fill" if descriptor == array.fill_range => Kind::Fill { range: true },
                _ => return None,
            };
            Some(Self { array, kind })
        })
    }

    pub(in crate::wasm::bytecode) fn signatures()
    -> impl Iterator<Item = (&'static str, &'static str)> {
        ARRAYS
            .iter()
            .flat_map(|array| {
                [
                    ("equals", array.equality),
                    ("equals", array.range),
                    ("hashCode", array.hash),
                    ("fill", array.fill),
                    ("fill", array.fill_range),
                ]
            })
            .chain([
                ("equals", COMPARATOR_EQUALS),
                ("equals", COMPARATOR_RANGE),
                ("deepEquals", DEEP_EQUALS),
                ("deepHashCode", DEEP_HASH),
            ])
    }

    pub(in crate::wasm::bytecode) fn since(self) -> u16 {
        if matches!(
            self.kind,
            Kind::Equal { range: true, .. }
                | Kind::Equal {
                    comparator: true,
                    ..
                }
        ) {
            9
        } else {
            8
        }
    }

    pub(in crate::wasm::bytecode) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self.kind {
            Kind::Equal { range, comparator } => {
                equal(self.array, range, comparator, false, linker, code)
            }
            Kind::DeepEqual => equal(self.array, false, false, true, linker, code),
            Kind::Hash => hash(self.array, false, linker, code),
            Kind::DeepHash => hash(self.array, true, linker, code),
            Kind::Fill { range } => fill(self.array, range, linker, code),
        }
    }
}

fn fill<R: Read + Seek>(
    array: Array,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let value = if range { 3 } else { 1 };
    let length = value + 1;
    let (heap, _) = array.layout(linker)?;
    if range {
        check_range(0, 1, 2, length, length + 1, linker, code)?;
        code.extend([W::LocalGet(2), W::LocalGet(1), W::I32Sub]);
    } else {
        documents::nonnull(0, linker, code);
        array_length(0, code);
    }
    code.extend([
        W::LocalTee(length),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    if array.primitive.is_none() {
        code.extend([
            W::LocalGet(0),
            W::LocalGet(value),
            W::Call(linker.array_helper(Helper::Store)),
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(heap)),
        if range {
            W::LocalGet(1)
        } else {
            W::I32Const(0)
        },
        W::LocalGet(value),
        W::LocalGet(length),
        W::ArrayFill(heap),
    ]);
    let mut locals = vec![ValType::I32];
    locals.extend(range.then_some(PAYLOAD));
    Ok(locals)
}

fn equal<R: Read + Seek>(
    array: Array,
    range: bool,
    comparator: bool,
    deep: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let right = if range { 3 } else { 1 };
    let params = if range { 6 } else { 2 };
    let length = params + u32::from(comparator);
    let index = length + 1;
    let detail = length + 2;
    // Java 8 calls equals on a non-null reference even when both elements are identical.
    let legacy_references = array.primitive.is_none()
        && !deep
        && !range
        && !comparator
        && linker.classes.target_release() == 8;
    let (heap, component) = array.layout(linker)?;
    if comparator {
        documents::nonnull(params, linker, code);
    }
    if range {
        check_range(0, 1, 2, index, detail, linker, code)?;
        check_range(right, 4, 5, index, detail, linker, code)?;
        code.extend([W::I32Const(0), W::LocalSet(index)]);
        code.extend([
            W::LocalGet(2),
            W::LocalGet(1),
            W::I32Sub,
            W::LocalTee(length),
            W::LocalGet(5),
            W::LocalGet(4),
            W::I32Sub,
        ]);
    } else {
        code.extend([W::LocalGet(0), W::LocalGet(right), W::RefEq]);
        return_if(1, code);
        code.extend([
            W::LocalGet(0),
            W::RefIsNull,
            W::LocalGet(right),
            W::RefIsNull,
            W::I32Or,
        ]);
        return_if(0, code);
        array_length(0, code);
        code.push(W::LocalTee(length));
        array_length(right, code);
    }
    code.push(W::I32Ne);
    return_if(0, code);

    let float_conversion = match array.primitive {
        Some(primitive @ (Primitive::Float | Primitive::Double)) => {
            let (name, descriptor) = if primitive == Primitive::Float {
                ("floatToIntBits", "(F)I")
            } else {
                ("doubleToLongBits", "(D)J")
            };
            Some(static_call(primitive.wrapper(), name, descriptor, linker)?)
        }
        _ => None,
    };
    loop_start(index, length, code);
    if comparator {
        code.push(W::LocalGet(params));
    }
    for local in [0, right] {
        code.extend([
            W::LocalGet(local),
            W::RefCastNonNull(HeapType::Concrete(heap)),
            W::LocalGet(index),
        ]);
        if range {
            code.extend([W::LocalGet(local + 1), W::I32Add]);
        }
        code.push(component.get(heap));
        if let Some(conversion) = float_conversion {
            code.push(W::Call(conversion));
        }
    }
    if comparator {
        code.push(W::Call(documents::virtual_call(
            Builtin::Sam(COMPARATOR),
            COMPARATOR.method,
            COMPARATOR.descriptor,
            linker,
        )?));
    } else {
        match array.primitive {
            Some(Primitive::Long | Primitive::Double) => code.push(W::I64Ne),
            Some(_) => code.push(W::I32Ne),
            None if legacy_references => {
                let left = detail;
                let right = detail + 1;
                code.extend([
                    W::LocalSet(right),
                    W::LocalTee(left),
                    W::RefIsNull,
                    W::If(BlockType::Result(ValType::I32)),
                    W::LocalGet(right),
                    W::RefIsNull,
                    W::Else,
                    W::LocalGet(left),
                    W::LocalGet(right),
                    W::Call(documents::virtual_call(
                        Builtin::Object,
                        "equals",
                        "(Ljava/lang/Object;)Z",
                        linker,
                    )?),
                    W::End,
                    W::I32Eqz,
                ]);
            }
            None => {
                let name = if deep { "deepEquals" } else { "equals" };
                code.extend([
                    W::Call(static_call("java/util/Objects", name, EQUALS, linker)?),
                    W::I32Eqz,
                ]);
            }
        }
    }
    return_if(0, code);
    loop_end(index, code);
    code.push(W::I32Const(1));
    let mut locals = vec![ValType::I32; 2];
    locals.extend(range.then_some(PAYLOAD));
    if legacy_references {
        locals.extend([PAYLOAD; 2]);
    }
    Ok(locals)
}

fn hash<R: Read + Seek>(
    array: Array,
    deep: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LENGTH: u32 = 1;
    const INDEX: u32 = 2;
    const HASH_CODE: u32 = 3;
    const ELEMENT: u32 = 4;
    let (heap, component) = array.layout(linker)?;
    code.extend([W::LocalGet(0), W::RefIsNull]);
    return_if(0, code);
    array_length(0, code);
    code.extend([W::LocalSet(LENGTH), W::I32Const(1), W::LocalSet(HASH_CODE)]);
    loop_start(INDEX, LENGTH, code);
    code.extend([
        W::LocalGet(HASH_CODE),
        W::I32Const(31),
        W::I32Mul,
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(heap)),
        W::LocalGet(INDEX),
        component.get(heap),
    ]);
    match array.primitive {
        Some(
            primitive @ (Primitive::Boolean
            | Primitive::Long
            | Primitive::Float
            | Primitive::Double),
        ) => {
            let descriptor = format!("({})I", primitive.descriptor());
            code.push(W::Call(static_call(
                primitive.wrapper(),
                "hashCode",
                &descriptor,
                linker,
            )?));
        }
        Some(_) => {}
        None if deep => {
            code.push(W::LocalSet(ELEMENT));
            code.push(W::Block(BlockType::Result(ValType::I32)));
            for child in ARRAYS {
                let (heap, _) = child.layout(linker)?;
                let name = if child.primitive.is_none() {
                    "deepHashCode"
                } else {
                    "hashCode"
                };
                let hash = arrays_call(name, child.hash, linker)?;
                code.extend([
                    W::LocalGet(ELEMENT),
                    W::RefTestNonNull(HeapType::Concrete(heap)),
                    W::If(BlockType::Empty),
                    W::LocalGet(ELEMENT),
                    W::Call(hash),
                    W::Br(1),
                    W::End,
                ]);
            }
            code.extend([
                W::LocalGet(ELEMENT),
                W::Call(static_call("java/util/Objects", "hashCode", HASH, linker)?),
                W::End,
            ]);
        }
        None => code.push(W::Call(static_call(
            "java/util/Objects",
            "hashCode",
            HASH,
            linker,
        )?)),
    }
    code.extend([W::I32Add, W::LocalSet(HASH_CODE)]);
    loop_end(INDEX, code);
    code.push(W::LocalGet(HASH_CODE));
    let mut locals = vec![ValType::I32; 3];
    locals.extend(deep.then_some(PAYLOAD));
    Ok(locals)
}

pub(in crate::wasm::bytecode) fn deep_element_equals<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([W::LocalGet(0), W::LocalGet(1), W::RefEq]);
    return_if(1, code);
    code.extend([
        W::LocalGet(0),
        W::RefIsNull,
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Or,
    ]);
    return_if(0, code);
    for child in ARRAYS {
        let (heap, _) = child.layout(linker)?;
        let name = if child.primitive.is_none() {
            "deepEquals"
        } else {
            "equals"
        };
        let equal = arrays_call(name, child.equality, linker)?;
        let heap = HeapType::Concrete(heap);
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(heap),
            W::LocalGet(1),
            W::RefTestNonNull(heap),
            W::I32And,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(equal),
            W::Return,
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(static_call("java/util/Objects", "equals", EQUALS, linker)?),
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn arrays_call<R: Read + Seek>(
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    static_call("java/util/Arrays", name, descriptor, linker)
}

fn static_call<R: Read + Seek>(
    class: &str,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        OBJECT,
        &MethodRef {
            class: class.into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}

fn array_length(array: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(array),
        W::RefCastNonNull(ARRAY_HEAP),
        W::ArrayLen,
    ]);
}

fn return_if(result: i32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::If(BlockType::Empty),
        W::I32Const(result),
        W::Return,
        W::End,
    ]);
}

fn loop_start(index: u32, length: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(length),
        W::I32GeU,
        W::BrIf(1),
    ]);
}

fn loop_end(index: u32, code: &mut Vec<W<'static>>) {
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

fn check_range<R: Read + Seek>(
    array: u32,
    from: u32,
    to: u32,
    capacity: u32,
    detail: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    documents::nonnull(array, linker, code);
    array_length(array, code);
    code.push(W::LocalSet(capacity));

    let format = super::resize::integer_text(linker)?;
    code.extend([
        W::LocalGet(from),
        W::LocalGet(to),
        W::I32GtS,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::Call(concat::word("fromIndex(", linker)),
        W::LocalGet(from),
        W::Call(format),
        W::Call(concat::word(") > toIndex(", linker)),
        W::LocalGet(to),
        W::Call(format),
        W::Call(concat::word(")", linker)),
        W::Call(linker.concatenate_strings(5)),
        W::LocalSet(detail),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(detail),
        code,
    );
    code.push(W::End);

    for (index, bound, test) in [
        (from, W::I32Const(0), W::I32LtS),
        (to, W::LocalGet(capacity), W::I32GtS),
    ] {
        code.extend([
            W::LocalGet(index),
            bound,
            test,
            W::If(BlockType::Empty),
            W::Call(concat::word("Array index out of range: ", linker)),
            W::LocalGet(index),
            W::Call(format),
            W::Call(linker.concatenate_strings(2)),
            W::LocalSet(detail),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::ArrayIndexOutOfBoundsException),
            W::LocalGet(detail),
            code,
        );
        code.push(W::End);
    }
    Ok(())
}
