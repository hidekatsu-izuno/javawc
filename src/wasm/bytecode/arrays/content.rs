//! Array value comparison and hashing with Java element semantics.

mod order;
mod reference;

use std::io::{Read, Seek};

use super::*;
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        boxing::Primitive,
        concat, documents,
        exceptions::Builtin,
        link::{Linker, NULL_REF},
        sam::COMPARATOR,
        streams,
    },
};

const EQUALS: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Z";
const HASH: &str = "(Ljava/lang/Object;)I";
const DEEP_EQUALS: &str = "([Ljava/lang/Object;[Ljava/lang/Object;)Z";
const DEEP_HASH: &str = "([Ljava/lang/Object;)I";
const COMPARATOR_EQUALS: &str = "([Ljava/lang/Object;[Ljava/lang/Object;Ljava/util/Comparator;)Z";
const COMPARATOR_RANGE: &str =
    "([Ljava/lang/Object;II[Ljava/lang/Object;IILjava/util/Comparator;)Z";
const SORT: &[(&str, bool, bool)] = &[
    ("([Ljava/lang/Object;)V", false, false),
    ("([Ljava/lang/Object;II)V", true, false),
    ("([Ljava/lang/Object;Ljava/util/Comparator;)V", false, true),
    ("([Ljava/lang/Object;IILjava/util/Comparator;)V", true, true),
];

// Natural-order parallelSort erases T to Comparable, unlike sort(Object[]).
const PARALLEL_SORT: &[(&str, bool, bool)] = &[
    ("([Ljava/lang/Comparable;)V", false, false),
    ("([Ljava/lang/Comparable;II)V", true, false),
    SORT[2],
    SORT[3],
];

#[derive(Clone, Copy)]
struct Array {
    primitive: Option<Primitive>,
    equality: &'static str,
    range: &'static str,
    hash: &'static str,
    fill: &'static str,
    fill_range: &'static str,
    comparison: Option<[&'static str; 2]>,
    ordering: Option<order::Overloads>,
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
            comparison: Some([
                concat!("([", $descriptor, "[", $descriptor, ")I"),
                concat!("([", $descriptor, "II[", $descriptor, "II)I"),
            ]),
            ordering: if matches!(Primitive::$type, Primitive::Boolean) {
                None
            } else {
                Some(order::Overloads {
                    sort: [
                        concat!("([", $descriptor, ")V"),
                        concat!("([", $descriptor, "II)V"),
                    ],
                    search: [
                        concat!("([", $descriptor, $descriptor, ")I"),
                        concat!("([", $descriptor, "II", $descriptor, ")I"),
                    ],
                })
            },
        }
    };
}

mod generate;

const REFERENCES: Array = Array {
    primitive: None,
    equality: DEEP_EQUALS,
    range: "([Ljava/lang/Object;II[Ljava/lang/Object;II)Z",
    hash: DEEP_HASH,
    fill: "([Ljava/lang/Object;Ljava/lang/Object;)V",
    fill_range: "([Ljava/lang/Object;IILjava/lang/Object;)V",
    comparison: None,
    ordering: None,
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

    fn supports_unsigned(self) -> bool {
        matches!(
            self.primitive,
            Some(Primitive::Byte | Primitive::Short | Primitive::Int | Primitive::Long)
        )
    }

    fn comparison_signatures(self) -> impl Iterator<Item = (&'static str, &'static str)> {
        self.comparison
            .into_iter()
            .flatten()
            .flat_map(move |descriptor| {
                ["compare", "mismatch", "compareUnsigned"]
                    .into_iter()
                    .filter(move |&name| name != "compareUnsigned" || self.supports_unsigned())
                    .map(move |name| (name, descriptor))
            })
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
    Sort { range: bool, comparator: bool },
    Generate(generate::Operation),
    Order(order::Method),
    Compare { range: bool, mode: Comparison },
    ReferenceComparison(reference::Method),
}

#[derive(Clone, Copy)]
enum Comparison {
    Signed,
    Unsigned,
    Mismatch,
}

impl Method {
    pub(in crate::wasm::bytecode) fn find(name: &str, descriptor: &str) -> Option<Self> {
        if matches!(name, "setAll" | "parallelSetAll" | "parallelPrefix") {
            return generate::find(name, descriptor);
        }
        if let Some(comparison) = reference::Method::find(name, descriptor) {
            return Some(Self {
                array: REFERENCES,
                kind: Kind::ReferenceComparison(comparison),
            });
        }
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
            ("sort" | "parallelSort", descriptor) => {
                let methods = if name == "sort" { SORT } else { PARALLEL_SORT };
                methods.iter().find_map(|&(signature, range, comparator)| {
                    (signature == descriptor).then_some(Kind::Sort { range, comparator })
                })
            }
            ("binarySearch", descriptor) => order::reference_search(descriptor).map(Kind::Order),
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
                "sort" | "parallelSort" | "binarySearch" => {
                    Kind::Order(array.ordering?.find(name, descriptor)?)
                }
                "compare" | "compareUnsigned" | "mismatch" => {
                    let [full, range] = array.comparison?;
                    if descriptor != full && descriptor != range {
                        return None;
                    }
                    let mode = match name {
                        "compare" => Comparison::Signed,
                        "compareUnsigned" if array.supports_unsigned() => Comparison::Unsigned,
                        "mismatch" => Comparison::Mismatch,
                        _ => return None,
                    };
                    Kind::Compare {
                        range: descriptor == range,
                        mode,
                    }
                }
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
            .chain(
                ARRAYS
                    .iter()
                    .copied()
                    .flat_map(Array::comparison_signatures),
            )
            .chain([
                ("equals", COMPARATOR_EQUALS),
                ("equals", COMPARATOR_RANGE),
                ("deepEquals", DEEP_EQUALS),
                ("deepHashCode", DEEP_HASH),
            ])
            .chain(
                PARALLEL_SORT
                    .iter()
                    .map(|&(descriptor, _, _)| ("parallelSort", descriptor)),
            )
            .chain(SORT.iter().map(|&(descriptor, _, _)| ("sort", descriptor)))
            .chain(
                ARRAYS
                    .iter()
                    .filter_map(|array| array.ordering)
                    .flat_map(order::Overloads::signatures),
            )
            .chain(
                order::REFERENCE_SEARCH
                    .iter()
                    .map(|&(descriptor, _, _)| ("binarySearch", descriptor)),
            )
            .chain(generate::signatures())
            .chain(reference::Method::signatures())
    }

    pub(in crate::wasm::bytecode) fn since(self) -> u16 {
        if matches!(
            self.kind,
            Kind::Equal { range: true, .. }
                | Kind::Equal {
                    comparator: true,
                    ..
                }
                | Kind::Compare { .. }
                | Kind::ReferenceComparison(_)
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
            Kind::Sort { range, comparator } => sort(range, comparator, linker, code),
            Kind::Generate(method) => method.emit(self.array, linker, code),
            Kind::Order(method) => method.emit(self.array, linker, code),
            Kind::Compare { range, mode } => compare(self.array, range, mode, linker, code),
            Kind::ReferenceComparison(comparison) => comparison.emit(linker, code),
        }
    }
}

fn compare<R: Read + Seek>(
    array: Array,
    range: bool,
    mode: Comparison,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let right = if range { 3 } else { 1 };
    let left_length = if range { 6 } else { 2 };
    let (right_length, common, index, result, detail) = (
        left_length + 1,
        left_length + 2,
        left_length + 3,
        left_length + 4,
        left_length + 5,
    );
    let mismatch = matches!(mode, Comparison::Mismatch);
    let unsigned = matches!(mode, Comparison::Unsigned);
    if range {
        check_range(0, 1, 2, common, detail, linker, code)?;
        check_range(right, 4, 5, common, detail, linker, code)?;
        code.extend([
            W::LocalGet(2),
            W::LocalGet(1),
            W::I32Sub,
            W::LocalSet(left_length),
            W::LocalGet(5),
            W::LocalGet(4),
            W::I32Sub,
            W::LocalSet(right_length),
        ]);
    } else {
        if mismatch {
            documents::nonnull(0, linker, code);
            documents::nonnull(right, linker, code);
        }
        code.extend([W::LocalGet(0), W::LocalGet(right), W::RefEq]);
        return_if(if mismatch { -1 } else { 0 }, code);
        if !mismatch {
            code.extend([W::LocalGet(0), W::RefIsNull]);
            return_if(-1, code);
            code.extend([W::LocalGet(right), W::RefIsNull]);
            return_if(1, code);
        }
        array_length(0, code);
        code.push(W::LocalSet(left_length));
        array_length(right, code);
        code.push(W::LocalSet(right_length));
    }
    code.extend([
        W::LocalGet(left_length),
        W::LocalGet(right_length),
        W::LocalGet(left_length),
        W::LocalGet(right_length),
        W::I32LtU,
        W::Select,
        W::LocalSet(common),
    ]);
    let (heap, component) = array.layout(linker)?;
    let primitive = array.primitive.expect("primitive array comparison");
    let bulk_compare = linker.import(crate::wasm::archive_runtime::Import::ComparePrimitiveArrays);
    code.extend([
        W::LocalGet(common),
        W::I32Const(32),
        W::I32GeU,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(heap)),
        if range {
            W::LocalGet(1)
        } else {
            W::I32Const(0)
        },
        W::LocalGet(right),
        W::RefCastNonNull(HeapType::Concrete(heap)),
        if range {
            W::LocalGet(4)
        } else {
            W::I32Const(0)
        },
        W::LocalGet(common),
        W::I32Const(i32::from(primitive.descriptor().as_bytes()[0])),
        W::I32Const(match mode {
            Comparison::Mismatch => 0,
            Comparison::Signed => 1,
            Comparison::Unsigned => 2,
        }),
        W::Call(bulk_compare),
        W::LocalTee(result),
    ]);
    if mismatch {
        code.extend([
            W::I32Const(-1),
            W::I32Ne,
            W::If(BlockType::Empty),
            W::LocalGet(result),
            W::Return,
            W::End,
            W::LocalGet(common),
            W::I32Const(-1),
            W::LocalGet(left_length),
            W::LocalGet(right_length),
            W::I32Ne,
            W::Select,
            W::Return,
            W::End,
        ]);
    } else {
        code.extend([
            W::If(BlockType::Empty),
            W::LocalGet(result),
            W::Return,
            W::End,
            W::LocalGet(left_length),
            W::LocalGet(right_length),
            W::I32Sub,
            W::Return,
            W::End,
        ]);
    }
    loop_start(index, common, code);
    for local in [0, right] {
        code.extend([
            W::LocalGet(local),
            W::RefCastNonNull(HeapType::Concrete(heap)),
            W::LocalGet(index),
        ]);
        if range {
            code.extend([W::LocalGet(local + 1), W::I32Add]);
        }
        if unsigned {
            match primitive {
                Primitive::Byte | Primitive::Short => code.push(W::ArrayGetU(heap)),
                Primitive::Int => {
                    code.extend([component.get(heap), W::I32Const(i32::MIN), W::I32Xor])
                }
                Primitive::Long => {
                    code.extend([component.get(heap), W::I64Const(i64::MIN), W::I64Xor])
                }
                _ => unreachable!("unsigned array component"),
            }
        } else {
            code.push(component.get(heap));
        }
    }
    match primitive {
        Primitive::Boolean | Primitive::Byte | Primitive::Char | Primitive::Short => {
            code.push(W::I32Sub);
        }
        _ => {
            let descriptor = format!("({0}{0})I", primitive.descriptor());
            code.push(W::Call(static_call(
                primitive.wrapper(),
                "compare",
                &descriptor,
                linker,
            )?));
        }
    }
    code.extend([
        W::LocalTee(result),
        W::If(BlockType::Empty),
        W::LocalGet(if mismatch { index } else { result }),
        W::Return,
        W::End,
    ]);
    loop_end(index, code);
    if mismatch {
        code.extend([
            W::LocalGet(common),
            W::I32Const(-1),
            W::LocalGet(left_length),
            W::LocalGet(right_length),
            W::I32Ne,
            W::Select,
        ]);
    } else {
        code.extend([
            W::LocalGet(left_length),
            W::LocalGet(right_length),
            W::I32Sub,
        ]);
    }
    Ok(vec![
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}

fn sort<R: Read + Seek>(
    range: bool,
    comparator: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let comparator_index = if range { 3 } else { 1 };
    let mut locals = Vec::new();
    if range {
        let length = comparator_index + u32::from(comparator);
        check_range(0, 1, 2, length, length + 1, linker, code)?;
        locals.extend([ValType::I32, PAYLOAD]);
        code.extend([W::LocalGet(0), W::LocalGet(1), W::LocalGet(2)]);
    } else {
        documents::nonnull(0, linker, code);
        code.extend([W::LocalGet(0), W::I32Const(0)]);
        array_length(0, code);
    }
    code.extend([
        if comparator {
            W::LocalGet(comparator_index)
        } else {
            W::RefNull(NULL_REF)
        },
        W::Call(linker.stream_helper(streams::Helper::Sort)),
    ]);
    Ok(locals)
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

    if let Some(primitive) = array.primitive {
        let bulk_compare =
            linker.import(crate::wasm::archive_runtime::Import::ComparePrimitiveArrays);
        code.extend([
            W::LocalGet(length),
            W::I32Const(32),
            W::I32GeU,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::RefCastNonNull(HeapType::Concrete(heap)),
            if range {
                W::LocalGet(1)
            } else {
                W::I32Const(0)
            },
            W::LocalGet(right),
            W::RefCastNonNull(HeapType::Concrete(heap)),
            if range {
                W::LocalGet(4)
            } else {
                W::I32Const(0)
            },
            W::LocalGet(length),
            W::I32Const(i32::from(primitive.descriptor().as_bytes()[0])),
            W::I32Const(0),
            W::Call(bulk_compare),
            W::I32Const(-1),
            W::I32Eq,
            W::Return,
            W::End,
        ]);
    }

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
    if let Some(primitive) = array.primitive {
        let bulk_hash = linker.import(crate::wasm::archive_runtime::Import::HashPrimitiveArray);
        code.extend([
            W::LocalGet(LENGTH),
            W::I32Const(32),
            W::I32GeU,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::RefCastNonNull(HeapType::Concrete(heap)),
            W::I32Const(i32::from(primitive.descriptor().as_bytes()[0])),
            W::Call(bulk_hash),
            W::Return,
            W::End,
        ]);
    }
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
