//! Stable identity hashes for the WasmGC object hierarchy.

use std::{
    collections::BTreeMap,
    io::{Read, Seek},
};

use wasm_encoder::{
    AbstractHeapType, BlockType, CodeSection, Function, FunctionSection, HeapType,
    Instruction as W, RefType, TypeSection, ValType,
};

use super::{
    Body,
    arrays::ARRAY_HEAP,
    classes::{Classes, OBJECT},
};

// The layout is finalized after reachability analysis. Method bodies otherwise
// address payload fields without accounting for this optional object header.
const HEADER: u32 = u32::MAX;
const HEADER_HEAP: HeapType = HeapType::Abstract {
    shared: false,
    ty: AbstractHeapType::I31,
};
pub(super) const HEADER_TYPE: ValType = ValType::Ref(RefType {
    nullable: true,
    heap_type: HEADER_HEAP,
});

pub(super) struct Layout {
    enabled: bool,
    first_constructor: u32,
    constructors: BTreeMap<u32, u32>,
}

impl Layout {
    pub fn new(enabled: bool, first_constructor: u32) -> Self {
        Self {
            enabled,
            first_constructor,
            constructors: BTreeMap::new(),
        }
    }

    pub fn instruction(&mut self, instruction: W<'static>) -> W<'static> {
        if !self.enabled {
            return instruction;
        }
        let field = |index| if index == HEADER { 0 } else { index + 1 };
        match instruction {
            W::StructNew(class) if class != super::threads::scheduler::ENTRY => {
                let next = self.first_constructor + self.constructors.len() as u32;
                W::Call(*self.constructors.entry(class).or_insert(next))
            }
            W::StructGet {
                struct_type_index,
                field_index,
            } if struct_type_index != super::threads::scheduler::ENTRY => W::StructGet {
                struct_type_index,
                field_index: field(field_index),
            },
            W::StructGetS {
                struct_type_index,
                field_index,
            } if struct_type_index != super::threads::scheduler::ENTRY => W::StructGetS {
                struct_type_index,
                field_index: field(field_index),
            },
            W::StructGetU {
                struct_type_index,
                field_index,
            } if struct_type_index != super::threads::scheduler::ENTRY => W::StructGetU {
                struct_type_index,
                field_index: field(field_index),
            },
            W::StructSet {
                struct_type_index,
                field_index,
            } if struct_type_index != super::threads::scheduler::ENTRY => W::StructSet {
                struct_type_index,
                field_index: field(field_index),
            },
            instruction => instruction,
        }
    }

    pub fn emit<R: Read + Seek>(
        &self,
        classes: &Classes<R>,
        extra_types: u32,
        types: &mut TypeSection,
        functions: &mut FunctionSection,
        code: &mut CodeSection,
    ) {
        let mut constructors: Vec<_> = self.constructors.iter().collect();
        constructors.sort_unstable_by_key(|&(_, index)| index);
        for (&class, &index) in constructors {
            let fields: Vec<_> = classes.field_types(class).collect();
            let result = ValType::Ref(RefType {
                nullable: false,
                heap_type: HeapType::Concrete(class),
            });
            types.ty().function(fields.iter().copied(), [result]);
            functions.function(classes.count() + extra_types + index);
            let mut body = Function::new([]);
            body.instruction(&W::RefNull(HEADER_HEAP));
            for field in 0..fields.len() as u32 {
                body.instruction(&W::LocalGet(field));
            }
            body.instruction(&W::StructNew(class));
            body.instruction(&W::End);
            code.function(&body);
        }
    }
}

pub(super) fn hash(counter: u32, mut code: Vec<W<'static>>) -> Body {
    let object = HeapType::Concrete(OBJECT);
    code.extend([
        W::LocalGet(0),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::RefTestNonNull(object),
        W::I32Eqz,
        W::If(BlockType::Empty),
        // Arrays are native GC arrays rather than Object structs. Their length is immutable.
        W::LocalGet(0),
        W::RefCastNonNull(ARRAY_HEAP),
        W::ArrayLen,
        W::I32Const(0x9e3779b9_u32 as i32),
        W::I32Mul,
        W::Return,
        W::End,
        W::LocalGet(0),
        W::RefCastNonNull(object),
        W::StructGet {
            struct_type_index: OBJECT,
            field_index: HEADER,
        },
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::RefCastNonNull(object),
        W::GlobalGet(counter),
        W::RefI31,
        W::LocalTee(1),
        W::StructSet {
            struct_type_index: OBJECT,
            field_index: HEADER,
        },
        W::GlobalGet(counter),
        W::I32Const(1),
        W::I32Add,
        W::GlobalSet(counter),
        W::End,
        W::LocalGet(1),
        W::RefAsNonNull,
        W::I31GetU,
        W::End,
    ]);
    Body::new([HEADER_TYPE], code)
}
