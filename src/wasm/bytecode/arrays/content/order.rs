//! Primitive sorting and binary searches over Java array ranges.

use super::*;
use crate::wasm::{archive_runtime::Import, bytecode::language::comparator::compare_for_search};

pub(super) const REFERENCE_SEARCH: &[(&str, bool, bool)] = &[
    ("([Ljava/lang/Object;Ljava/lang/Object;)I", false, false),
    ("([Ljava/lang/Object;IILjava/lang/Object;)I", true, false),
    (
        "([Ljava/lang/Object;Ljava/lang/Object;Ljava/util/Comparator;)I",
        false,
        true,
    ),
    (
        "([Ljava/lang/Object;IILjava/lang/Object;Ljava/util/Comparator;)I",
        true,
        true,
    ),
];

#[derive(Clone, Copy)]
pub(super) struct Overloads {
    pub sort: [&'static str; 2],
    pub search: [&'static str; 2],
}

impl Overloads {
    pub(super) fn find(self, name: &str, descriptor: &str) -> Option<Method> {
        let descriptors = if matches!(name, "sort" | "parallelSort") {
            self.sort
        } else {
            self.search
        };
        let range = descriptors.iter().position(|&item| item == descriptor)? == 1;
        Some(if matches!(name, "sort" | "parallelSort") {
            Method::Sort {
                range,
                parallel: name == "parallelSort",
            }
        } else {
            Method::Search {
                range,
                comparator: false,
            }
        })
    }

    pub(super) fn signatures(self) -> impl Iterator<Item = (&'static str, &'static str)> {
        self.sort
            .into_iter()
            .flat_map(|descriptor| [("sort", descriptor), ("parallelSort", descriptor)])
            .chain(
                self.search
                    .into_iter()
                    .map(|descriptor| ("binarySearch", descriptor)),
            )
    }
}

pub(super) fn reference_search(descriptor: &str) -> Option<Method> {
    REFERENCE_SEARCH
        .iter()
        .find_map(|&(signature, range, comparator)| {
            (signature == descriptor).then_some(Method::Search { range, comparator })
        })
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Sort { range: bool, parallel: bool },
    Search { range: bool, comparator: bool },
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        array: Array,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Sort { range, parallel } => sort(array, range, parallel, linker, code),
            Self::Search { range, comparator } => search(array, range, comparator, linker, code),
        }
    }
}

fn sort<R: Read + Seek>(
    array: Array,
    range: bool,
    parallel: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let primitive = array.primitive.expect("primitive sort");
    let (heap, _) = array.layout(linker)?;
    if range {
        check_range(0, 1, 2, 3, 4, linker, code)?;
    } else {
        documents::nonnull(0, linker, code);
    }
    code.extend([W::LocalGet(0), W::RefCastNonNull(HeapType::Concrete(heap))]);
    if range {
        code.extend([W::LocalGet(1), W::LocalGet(2)]);
    } else {
        code.push(W::I32Const(0));
        array_length(0, code);
    }
    // Byte sorting already streams directly into a fixed histogram.
    let import = if parallel && primitive != Primitive::Byte {
        Import::ParallelSortPrimitiveArray
    } else {
        Import::SortPrimitiveArray
    };
    code.extend([
        W::I32Const(i32::from(primitive.descriptor().as_bytes()[0])),
        W::Call(linker.import(import)),
    ]);
    Ok(if range {
        vec![ValType::I32, PAYLOAD]
    } else {
        Vec::new()
    })
}

fn search<R: Read + Seek>(
    array: Array,
    range: bool,
    comparator: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let key = if range { 3 } else { 1 };
    let low = key + 1 + u32::from(comparator);
    let (high, mid, order, element) = (low + 1, low + 2, low + 3, low + 4);
    let (heap, component) = array.layout(linker)?;
    if range {
        check_range(0, 1, 2, high, element, linker, code)?;
        code.extend([W::LocalGet(1), W::LocalSet(low), W::LocalGet(2)]);
    } else {
        documents::nonnull(0, linker, code);
        array_length(0, code);
    }
    code.extend([
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(high),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(low),
        W::LocalGet(high),
        W::I32GtS,
        W::BrIf(1),
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(heap)),
        W::LocalGet(low),
        W::LocalGet(high),
        W::I32Add,
        W::I32Const(1),
        W::I32ShrU,
        W::LocalTee(mid),
        component.get(heap),
    ]);
    if let Some(primitive) = array.primitive {
        code.push(W::LocalGet(key));
        if matches!(
            primitive,
            Primitive::Byte | Primitive::Char | Primitive::Short
        ) {
            code.push(W::I32Sub);
        } else {
            let descriptor = format!("({0}{0})I", primitive.descriptor());
            code.push(W::Call(static_call(
                primitive.wrapper(),
                "compare",
                &descriptor,
                linker,
            )?));
        }
    } else {
        code.push(W::LocalSet(element));
        compare_for_search(element, key, comparator.then_some(key + 1), linker, code)?;
    }
    code.extend([
        W::LocalTee(order),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(mid),
        W::Return,
        W::End,
        W::LocalGet(order),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(mid),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(low),
        W::Else,
        W::LocalGet(mid),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(high),
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(low),
        W::I32Const(-1),
        W::I32Xor,
    ]);
    Ok(vec![
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}
