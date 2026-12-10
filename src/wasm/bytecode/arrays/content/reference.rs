//! Java 9 reference-array ordering and mismatch operations.

use super::*;
use crate::wasm::bytecode::sam::COMPARABLE;

const NATURAL: &str = "([Ljava/lang/Comparable;[Ljava/lang/Comparable;)I";
const NATURAL_RANGE: &str = "([Ljava/lang/Comparable;II[Ljava/lang/Comparable;II)I";
const PLAIN: &str = "([Ljava/lang/Object;[Ljava/lang/Object;)I";
const PLAIN_RANGE: &str = "([Ljava/lang/Object;II[Ljava/lang/Object;II)I";
const COMPARATOR_FULL: &str = "([Ljava/lang/Object;[Ljava/lang/Object;Ljava/util/Comparator;)I";
const COMPARATOR_RANGE: &str =
    "([Ljava/lang/Object;II[Ljava/lang/Object;IILjava/util/Comparator;)I";

const METHODS: &[(&str, &str, bool, bool)] = &[
    ("compare", NATURAL, false, false),
    ("compare", NATURAL_RANGE, true, false),
    ("compare", COMPARATOR_FULL, false, true),
    ("compare", COMPARATOR_RANGE, true, true),
    ("mismatch", PLAIN, false, false),
    ("mismatch", PLAIN_RANGE, true, false),
    ("mismatch", COMPARATOR_FULL, false, true),
    ("mismatch", COMPARATOR_RANGE, true, true),
];

#[derive(Clone, Copy)]
pub(super) struct Method {
    mismatch: bool,
    ranged: bool,
    comparator: bool,
}

impl Method {
    pub(super) fn find(name: &str, descriptor: &str) -> Option<Self> {
        METHODS
            .iter()
            .find(|&&(candidate, signature, _, _)| candidate == name && signature == descriptor)
            .map(|&(_, _, ranged, comparator)| Self {
                mismatch: name == "mismatch",
                ranged,
                comparator,
            })
    }

    pub(super) fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        METHODS
            .iter()
            .map(|&(name, descriptor, _, _)| (name, descriptor))
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let (right, comparator) = if self.ranged { (3, 6) } else { (1, 2) };
        let first_local = comparator + u32::from(self.comparator);
        let (left_length, right_length, common, index, result, first, second) = (
            first_local,
            first_local + 1,
            first_local + 2,
            first_local + 3,
            first_local + 4,
            first_local + 5,
            first_local + 6,
        );

        if self.comparator {
            documents::nonnull(comparator, linker, code);
        }
        if self.ranged {
            // The first array's range is validated before dereferencing the second.
            check_range(0, 1, 2, common, first, linker, code)?;
            check_range(right, 4, 5, common, first, linker, code)?;
            range_length(1, 2, left_length, code);
            range_length(4, 5, right_length, code);
        } else {
            if self.mismatch {
                documents::nonnull(0, linker, code);
                documents::nonnull(right, linker, code);
            }
            code.extend([W::LocalGet(0), W::LocalGet(right), W::RefEq]);
            return_if(if self.mismatch { -1 } else { 0 }, code);
            if !self.mismatch {
                return_if_ordered_null(0, right, code);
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
        let (heap, component) = REFERENCES.layout(linker)?;
        let equality = self.mismatch && !self.comparator;
        loop_start(index, common, code);
        for (array, value) in [(0, first), (right, second)] {
            code.extend([
                W::LocalGet(array),
                W::RefCastNonNull(HeapType::Concrete(heap)),
                W::LocalGet(index),
            ]);
            if self.ranged {
                code.extend([W::LocalGet(array + 1), W::I32Add]);
            }
            code.push(component.get(heap));
            if !equality {
                code.push(W::LocalSet(value));
            }
        }

        if equality {
            code.extend([
                W::Call(static_call("java/util/Objects", "equals", EQUALS, linker)?),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(index),
                W::Return,
                W::End,
            ]);
        } else {
            code.extend([
                W::LocalGet(first),
                W::LocalGet(second),
                W::RefEq,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            let comparison = if self.comparator {
                code.push(W::LocalGet(comparator));
                COMPARATOR
            } else {
                return_if_ordered_null(first, second, code);
                COMPARABLE
            };
            code.extend([
                W::LocalGet(first),
                W::LocalGet(second),
                W::Call(documents::virtual_call(
                    Builtin::Sam(comparison),
                    comparison.method,
                    comparison.descriptor,
                    linker,
                )?),
                W::LocalTee(result),
                W::If(BlockType::Empty),
                W::LocalGet(if self.mismatch { index } else { result }),
                W::Return,
                W::End,
                W::End,
            ]);
        }
        loop_end(index, code);

        if self.mismatch {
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
            PAYLOAD,
        ])
    }
}

fn range_length(from: u32, to: u32, length: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(to),
        W::LocalGet(from),
        W::I32Sub,
        W::LocalSet(length),
    ]);
}

fn return_if_ordered_null(first: u32, second: u32, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(first), W::RefIsNull]);
    return_if(-1, code);
    code.extend([W::LocalGet(second), W::RefIsNull]);
    return_if(1, code);
}
