//! Maps Java descriptor numbers to owned WASI resources within an adapter instance.

use wasm_encoder::{
    BlockType, CodeSection, CompositeInnerType, CompositeType, ConstExpr, FieldType,
    FunctionSection, GlobalSection, GlobalType, HeapType, Instruction as W, RefType, StorageType,
    StructType, SubType, TypeSection, ValType,
};

use super::body;

const OPEN_FILE: u32 = 0;
const ENTRY: u32 = 1;
const NEXT_ID: u32 = 1;
const HEAD: u32 = 2;
const ID: u32 = 0;
const RESOURCE: u32 = 1;
const NEXT: u32 = 2;
const OPEN: u32 = 3;
const POSITION: u32 = 0;
const REFERENCES: u32 = 1;
const FIRST_FILE: i32 = 3;
const NO_SPACE: i32 = -2 - 23;
const BAD_DESCRIPTOR: i32 = -9;
pub(super) const STILL_OPEN: i32 = -2;
pub(super) const REF: ValType = ValType::Ref(RefType {
    nullable: true,
    heap_type: HeapType::Concrete(ENTRY),
});

pub(super) fn get_resource() -> W<'static> {
    W::StructGet {
        struct_type_index: ENTRY,
        field_index: RESOURCE,
    }
}

pub(super) fn types(types: &mut TypeSection) {
    let structure = |fields: &[(ValType, bool)]| SubType {
        is_final: true,
        supertype_idxs: Vec::new(),
        composite_type: CompositeType {
            inner: CompositeInnerType::Struct(StructType {
                fields: fields
                    .iter()
                    .map(|&(ty, mutable)| FieldType {
                        element_type: StorageType::Val(ty),
                        mutable,
                    })
                    .collect(),
            }),
            shared: false,
            descriptor: None,
            describes: None,
        },
    };
    let open = ValType::Ref(RefType {
        nullable: false,
        heap_type: HeapType::Concrete(OPEN_FILE),
    });
    types
        .ty()
        .rec([structure(&[(ValType::I64, true), (ValType::I32, true)])]);
    types.ty().rec([structure(&[
        (ValType::I32, false),
        (ValType::I32, false),
        (REF, true),
        (open, false),
    ])]);
}

pub(super) fn globals(globals: &mut GlobalSection) {
    for (val_type, init) in [
        (ValType::I32, ConstExpr::i32_const(FIRST_FILE)),
        (REF, ConstExpr::ref_null(HeapType::Concrete(ENTRY))),
    ] {
        globals.global(
            GlobalType {
                val_type,
                mutable: true,
                shared: false,
            },
            &init,
        );
    }
}

pub(super) fn functions(
    types: &mut TypeSection,
    functions: &mut FunctionSection,
    code: &mut CodeSection,
    drop_resource: u32,
    find_entry: u32,
) {
    functions.function(types.len());
    types.ty().function([ValType::I32], [ValType::I32]);
    // Cap IDs below the signed boundary and never reuse them after closing.
    code.function(&body(
        [ValType::I32],
        [
            W::GlobalGet(NEXT_ID),
            W::LocalTee(1),
            W::I32Const(i32::MAX),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(drop_resource),
            W::I32Const(NO_SPACE),
            W::Return,
            W::End,
            W::LocalGet(1),
            W::LocalGet(0),
            W::GlobalGet(HEAD),
            W::I64Const(0),
            W::I32Const(1),
            W::StructNew(OPEN_FILE),
            W::StructNew(ENTRY),
            W::GlobalSet(HEAD),
            W::LocalGet(1),
            W::I32Const(1),
            W::I32Add,
            W::GlobalSet(NEXT_ID),
            W::LocalGet(1),
        ],
    ));

    functions.function(types.len());
    types.ty().function([ValType::I32; 2], [ValType::I32]);
    let get = |field_index| W::StructGet {
        struct_type_index: ENTRY,
        field_index,
    };
    code.function(&body(
        [REF, ValType::I32],
        [
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(find_entry),
            W::LocalTee(2),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(-1),
            W::Return,
            W::End,
            W::LocalGet(1),
            W::If(BlockType::Empty),
            W::LocalGet(2),
            get_open(),
            W::LocalGet(2),
            get_open(),
            references(),
            W::I32Const(1),
            W::I32Sub,
            W::LocalTee(3),
            set_references(),
            W::LocalGet(3),
            W::If(BlockType::Empty),
            W::I32Const(STILL_OPEN),
            W::Return,
            W::End,
            W::End,
            W::LocalGet(2),
            get(RESOURCE),
        ],
    ));

    functions.function(types.len());
    types.ty().function([ValType::I32; 2], [REF]);
    // Unlink a taken entry before the caller drops its resource.
    code.function(&body(
        [REF, REF],
        [
            W::GlobalGet(HEAD),
            W::LocalSet(3),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(3),
            W::RefIsNull,
            W::BrIf(1),
            W::LocalGet(3),
            get(ID),
            W::LocalGet(0),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(3),
            get(NEXT),
            W::GlobalSet(HEAD),
            W::Else,
            W::LocalGet(2),
            W::LocalGet(3),
            get(NEXT),
            W::StructSet {
                struct_type_index: ENTRY,
                field_index: NEXT,
            },
            W::End,
            W::End,
            W::LocalGet(3),
            W::Return,
            W::End,
            W::LocalGet(3),
            W::LocalTee(2),
            get(NEXT),
            W::LocalSet(3),
            W::Br(0),
            W::End,
            W::End,
            W::RefNull(HeapType::Concrete(ENTRY)),
        ],
    ));
}

pub(super) fn duplicate(find_entry: u32) -> wasm_encoder::Function {
    body(
        [REF, ValType::I32],
        [
            W::LocalGet(0),
            W::I32Const(0),
            W::Call(find_entry),
            W::LocalTee(1),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(BAD_DESCRIPTOR),
            W::Return,
            W::End,
            W::GlobalGet(NEXT_ID),
            W::LocalTee(2),
            W::I32Const(i32::MAX),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I32Const(-24), // EMFILE
            W::Return,
            W::End,
            W::LocalGet(1),
            get_open(),
            W::LocalGet(1),
            get_open(),
            references(),
            W::I32Const(1),
            W::I32Add,
            set_references(),
            W::LocalGet(2),
            W::LocalGet(1),
            get_resource(),
            W::GlobalGet(HEAD),
            W::LocalGet(1),
            get_open(),
            W::StructNew(ENTRY),
            W::GlobalSet(HEAD),
            W::LocalGet(2),
            W::I32Const(1),
            W::I32Add,
            W::GlobalSet(NEXT_ID),
            W::LocalGet(2),
        ],
    )
}

pub(super) fn get_open() -> W<'static> {
    W::StructGet {
        struct_type_index: ENTRY,
        field_index: OPEN,
    }
}

pub(super) fn get_position() -> W<'static> {
    W::StructGet {
        struct_type_index: OPEN_FILE,
        field_index: POSITION,
    }
}

pub(super) fn set_position() -> W<'static> {
    W::StructSet {
        struct_type_index: OPEN_FILE,
        field_index: POSITION,
    }
}

fn references() -> W<'static> {
    W::StructGet {
        struct_type_index: OPEN_FILE,
        field_index: REFERENCES,
    }
}

fn set_references() -> W<'static> {
    W::StructSet {
        struct_type_index: OPEN_FILE,
        field_index: REFERENCES,
    }
}
