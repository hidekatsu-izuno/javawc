//! Adapted VarHandles produced by MethodHandles VarHandle combinators:
//! filterValue, filterCoordinates, insertCoordinates, permuteCoordinates,
//! collectCoordinates, and dropCoordinates.
use super::*;
use crate::wasm::bytecode::{
    documents::{cast, virtual_call},
    instant::static_call,
};

pub(in crate::wasm::bytecode) const ADAPTED: Builtin = Builtin::Language(Class::AdaptedVarHandle);

// Inherited from VarHandle: 0 = KIND, 1 = LITTLE, 2 = EXACT.
pub(super) const VAR_TYPE: u32 = 3;
pub(super) const COORDINATES: u32 = 4;
pub(super) const MODES: u32 = 5;
const ADAPTER_KIND: u32 = 6;
const TARGET: u32 = 7;
const POS: u32 = 8;
const ARG1: u32 = 9;
const ARG2: u32 = 10;
pub(super) const FIELD_COUNT: u32 = 11;

pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    PAYLOAD,
];

const FILTER_VALUE: i32 = 0;
const FILTER_COORDINATES: i32 = 1;
const INSERT_COORDINATES: i32 = 2;
const PERMUTE_COORDINATES: i32 = 3;
const COLLECT_COORDINATES: i32 = 4;
const DROP_COORDINATES: i32 = 5;

const MH: Builtin = super::super::method_handle::HANDLE;
const MT: Builtin = super::super::method_type::BUILTIN;
const LIST: Builtin = Builtin::Collections(collections::Class::List);

pub(super) const FILTER_VALUE_DESC: &str =
    "(Ljava/lang/invoke/VarHandle;Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodHandle;)Ljava/lang/invoke/VarHandle;";
pub(super) const FILTER_COORDS_DESC: &str =
    "(Ljava/lang/invoke/VarHandle;I[Ljava/lang/invoke/MethodHandle;)Ljava/lang/invoke/VarHandle;";
pub(super) const INSERT_COORDS_DESC: &str =
    "(Ljava/lang/invoke/VarHandle;I[Ljava/lang/Object;)Ljava/lang/invoke/VarHandle;";
pub(super) const PERMUTE_COORDS_DESC: &str =
    "(Ljava/lang/invoke/VarHandle;Ljava/util/List;[I)Ljava/lang/invoke/VarHandle;";
pub(super) const COLLECT_COORDS_DESC: &str =
    "(Ljava/lang/invoke/VarHandle;ILjava/lang/invoke/MethodHandle;)Ljava/lang/invoke/VarHandle;";
pub(super) const DROP_COORDS_DESC: &str =
    "(Ljava/lang/invoke/VarHandle;I[Ljava/lang/Class;)Ljava/lang/invoke/VarHandle;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Combinator {
    FilterValue,
    FilterCoordinates,
    InsertCoordinates,
    PermuteCoordinates,
    CollectCoordinates,
    DropCoordinates,
}

impl Combinator {
    pub(super) const METHODS: &[(&str, &str, Self)] = &[
        ("filterValue", FILTER_VALUE_DESC, Self::FilterValue),
        ("filterCoordinates", FILTER_COORDS_DESC, Self::FilterCoordinates),
        ("insertCoordinates", INSERT_COORDS_DESC, Self::InsertCoordinates),
        ("permuteCoordinates", PERMUTE_COORDS_DESC, Self::PermuteCoordinates),
        ("collectCoordinates", COLLECT_COORDS_DESC, Self::CollectCoordinates),
        ("dropCoordinates", DROP_COORDS_DESC, Self::DropCoordinates),
    ];

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | STATIC
            | match self {
                Self::FilterCoordinates
                | Self::InsertCoordinates
                | Self::PermuteCoordinates
                | Self::DropCoordinates => VARARGS,
                Self::FilterValue | Self::CollectCoordinates => 0,
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::FilterValue => emit_filter_value(class, linker, code),
            Self::FilterCoordinates => emit_filter_coordinates(class, linker, code),
            Self::InsertCoordinates => emit_insert_coordinates(class, linker, code),
            Self::PermuteCoordinates => emit_permute_coordinates(class, linker, code),
            Self::CollectCoordinates => emit_collect_coordinates(class, linker, code),
            Self::DropCoordinates => emit_drop_coordinates(class, linker, code),
        }
    }
}

/// Extract `target.coordinateTypes()` into a freshly allocated `Class<?>[]`.
fn read_coords<R: Read + Seek>(
    target: u32,
    list_local: u32,
    arr_local: u32,
    len_local: u32,
    idx_local: u32,
    classes: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let coords = virtual_call(HANDLE, "coordinateTypes", "()Ljava/util/List;", linker)?;
    let size = virtual_call(LIST, "size", "()I", linker)?;
    let get = virtual_call(LIST, "get", "(I)Ljava/lang/Object;", linker)?;
    code.extend([
        W::LocalGet(target),
        W::Call(coords),
        W::LocalTee(list_local),
        W::Call(size),
        W::LocalTee(len_local),
        W::ArrayNewDefault(classes),
        W::LocalSet(arr_local),
        W::I32Const(0),
        W::LocalSet(idx_local),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(idx_local),
        W::LocalGet(len_local),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(arr_local),
        cast(classes),
        W::LocalGet(idx_local),
        W::LocalGet(list_local),
        W::LocalGet(idx_local),
        W::Call(get),
        W::ArraySet(classes),
        W::LocalGet(idx_local),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(idx_local),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

/// Compute the 31-bit supported AccessMode mask for `target` into `mask_local`.
fn compute_modes<R: Read + Seek>(
    class: u32,
    target: u32,
    modes_arr_local: u32,
    idx_local: u32,
    mask_local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let mode_array = linker.classes.load("[Ljava/lang/invoke/VarHandle$AccessMode;")?;
    let values = static_call(
        class,
        MODE,
        "values",
        "()[Ljava/lang/invoke/VarHandle$AccessMode;",
        linker,
    )?;
    let supported = virtual_call(
        HANDLE,
        "isAccessModeSupported",
        "(Ljava/lang/invoke/VarHandle$AccessMode;)Z",
        linker,
    )?;
    code.extend([
        W::Call(values),
        W::LocalSet(modes_arr_local),
        W::I32Const(0),
        W::LocalSet(mask_local),
        W::I32Const(0),
        W::LocalSet(idx_local),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(idx_local),
        W::I32Const(modes::NAMES.len() as i32),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(target),
        W::LocalGet(modes_arr_local),
        cast(mode_array),
        W::LocalGet(idx_local),
        W::ArrayGet(mode_array),
        W::Call(supported),
        W::If(BlockType::Empty),
        W::LocalGet(mask_local),
        W::I32Const(1),
        W::LocalGet(idx_local),
        W::I32Shl,
        W::I32Or,
        W::LocalSet(mask_local),
        W::End,
        W::LocalGet(idx_local),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(idx_local),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

/// Push `target.hasInvokeExactBehavior()` (or 0 before Java 16).
fn push_exact<R: Read + Seek>(
    target: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if linker.classes.target_release() >= 16 {
        let exact = virtual_call(HANDLE, "hasInvokeExactBehavior", "()Z", linker)?;
        code.extend([W::LocalGet(target), W::Call(exact)]);
    } else {
        code.push(W::I32Const(0));
    }
    Ok(())
}

/// Push `target.withInvokeBehavior()` (or `target` before Java 16).
fn push_normalized_target<R: Read + Seek>(
    target: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::LocalGet(target));
    if linker.classes.target_release() >= 16 {
        let with_behavior = virtual_call(HANDLE, "withInvokeBehavior", HANDLE_RESULT, linker)?;
        code.push(W::Call(with_behavior));
    }
    Ok(())
}

fn emit_filter_value<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Params: 0 = target, 1 = filterToTarget, 2 = filterFromTarget
    const TO_TYPE: u32 = 3;
    const FROM_TYPE: u32 = 4;
    const TARGET_VAR: u32 = 5;
    const NEW_VAR: u32 = 6;
    const PCOUNT: u32 = 7;
    const IDX: u32 = 8;
    const OLD_COORDS: u32 = 9;
    const NEW_COORDS: u32 = 10;
    const K: u32 = 11;
    const MASK: u32 = 12;
    const TEMP: u32 = 13;

    let classes = linker.classes.load("[Ljava/lang/Class;")?;
    let mh_type = virtual_call(MH, "type", "()Ljava/lang/invoke/MethodType;", linker)?;
    let mh_fixed = virtual_call(MH, "asFixedArity", "()Ljava/lang/invoke/MethodHandle;", linker)?;
    let pcount = virtual_call(MT, "parameterCount", "()I", linker)?;
    let ptype = virtual_call(MT, "parameterType", "(I)Ljava/lang/Class;", linker)?;
    let rtype = virtual_call(MT, "returnType", "()Ljava/lang/Class;", linker)?;
    let vh_var = virtual_call(HANDLE, "varType", "()Ljava/lang/Class;", linker)?;

    nonnull(0, linker, code);
    nonnull(1, linker, code);
    nonnull(2, linker, code);

    code.extend([
        W::LocalGet(1),
        W::Call(mh_type),
        W::LocalSet(TO_TYPE),
        W::LocalGet(2),
        W::Call(mh_type),
        W::LocalSet(FROM_TYPE),
        W::LocalGet(0),
        W::Call(vh_var),
        W::LocalSet(TARGET_VAR),
        // Require parameterCount >= 1 and equal parameterCount
        W::LocalGet(TO_TYPE),
        W::Call(pcount),
        W::LocalTee(PCOUNT),
        W::I32Const(1),
        W::I32LtS,
        W::LocalGet(FROM_TYPE),
        W::Call(pcount),
        W::LocalGet(PCOUNT),
        W::I32Ne,
        W::I32Or,
        // toType.returnType() == targetVar
        W::LocalGet(TO_TYPE),
        W::Call(rtype),
        W::LocalGet(TARGET_VAR),
        W::RefEq,
        W::I32Eqz,
        W::I32Or,
    ]);
    reject(Builtin::IllegalArgumentException, linker, code);

    code.extend([
        // fromType.parameterType(0) == targetVar
        W::LocalGet(FROM_TYPE),
        W::I32Const(0),
        W::Call(ptype),
        W::LocalGet(TARGET_VAR),
        W::RefEq,
        W::I32Eqz,
        // newVar = fromType.returnType() == toType.parameterType(0) && != void
        W::LocalGet(FROM_TYPE),
        W::Call(rtype),
        W::LocalTee(NEW_VAR),
        W::LocalGet(TO_TYPE),
        W::I32Const(0),
        W::Call(ptype),
        W::RefEq,
        W::I32Eqz,
        W::I32Or,
        W::LocalGet(NEW_VAR),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
        W::I32Or,
    ]);
    reject(Builtin::IllegalArgumentException, linker, code);

    // Check trailing parameter types match: i = 1..PCOUNT
    code.extend([
        W::I32Const(1),
        W::LocalSet(IDX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(IDX),
        W::LocalGet(PCOUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(TO_TYPE),
        W::LocalGet(IDX),
        W::Call(ptype),
        W::LocalGet(FROM_TYPE),
        W::LocalGet(IDX),
        W::Call(ptype),
        W::RefEq,
        W::I32Eqz,
    ]);
    reject(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::LocalGet(IDX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(IDX),
        W::Br(0),
        W::End,
        W::End,
    ]);

    // Read target coordinates and append extra filter parameter types (1..PCOUNT).
    read_coords(0, TEMP, OLD_COORDS, K, IDX, classes, linker, code)?;
    code.extend([
        W::LocalGet(K),
        W::LocalGet(PCOUNT),
        W::I32Add,
        W::I32Const(1),
        W::I32Sub,
        W::ArrayNewDefault(classes),
        W::LocalTee(NEW_COORDS),
        cast(classes),
        W::I32Const(0),
        W::LocalGet(OLD_COORDS),
        cast(classes),
        W::I32Const(0),
        W::LocalGet(K),
        W::ArrayCopy {
            array_type_index_dst: classes,
            array_type_index_src: classes,
        },
        W::I32Const(1),
        W::LocalSet(IDX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(IDX),
        W::LocalGet(PCOUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(NEW_COORDS),
        cast(classes),
        W::LocalGet(K),
        W::LocalGet(IDX),
        W::I32Add,
        W::I32Const(1),
        W::I32Sub,
        W::LocalGet(TO_TYPE),
        W::LocalGet(IDX),
        W::Call(ptype),
        W::ArraySet(classes),
        W::LocalGet(IDX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(IDX),
        W::Br(0),
        W::End,
        W::End,
    ]);

    compute_modes(class, 0, TEMP, IDX, MASK, linker, code)?;
    // filterValue disables numeric/bitwise read-modify-write modes (Add, Bits).
    let allowed = modes::group_mask(&[
        modes::Group::Load,
        modes::Group::Write,
        modes::Group::Compare,
        modes::Group::Exchange,
        modes::Group::Set,
    ]);
    code.extend([
        W::LocalGet(MASK),
        W::I32Const(allowed),
        W::I32And,
        W::LocalSet(MASK),
    ]);

    code.extend([W::I32Const(-3), W::I32Const(0)]);
    push_exact(0, linker, code)?;
    code.extend([
        W::LocalGet(NEW_VAR),
        W::LocalGet(NEW_COORDS),
        W::LocalGet(MASK),
        W::I32Const(FILTER_VALUE),
    ]);
    push_normalized_target(0, linker, code)?;
    code.extend([
        W::LocalGet(PCOUNT),
        W::I32Const(1),
        W::I32Sub,
        W::LocalGet(1),
        W::Call(mh_fixed),
        W::LocalGet(2),
        W::Call(mh_fixed),
        W::StructNew(linker.builtin_instance(ADAPTED)),
    ]);

    Ok(vec![
        PAYLOAD,     // 3 TO_TYPE
        PAYLOAD,     // 4 FROM_TYPE
        PAYLOAD,     // 5 TARGET_VAR
        PAYLOAD,     // 6 NEW_VAR
        ValType::I32, // 7 PCOUNT
        ValType::I32, // 8 IDX
        PAYLOAD,     // 9 OLD_COORDS
        PAYLOAD,     // 10 NEW_COORDS
        ValType::I32, // 11 K
        ValType::I32, // 12 MASK
        PAYLOAD,     // 13 TEMP
    ])
}

fn emit_filter_coordinates<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Params: 0 = target, 1 = pos, 2 = filters (MethodHandle[])
    const OLD_COORDS: u32 = 3;
    const K: u32 = 4;
    const FLEN: u32 = 5;
    const IDX: u32 = 6;
    const SNAP: u32 = 7;
    const FILTER: u32 = 8;
    const FT: u32 = 9;
    const ANY: u32 = 10;
    const MASK: u32 = 11;
    const TEMP: u32 = 12;

    let classes = linker.classes.load("[Ljava/lang/Class;")?;
    let mh_array = linker.classes.load("[Ljava/lang/invoke/MethodHandle;")?;
    let mh_type = virtual_call(MH, "type", "()Ljava/lang/invoke/MethodType;", linker)?;
    let mh_fixed = virtual_call(MH, "asFixedArity", "()Ljava/lang/invoke/MethodHandle;", linker)?;
    let pcount = virtual_call(MT, "parameterCount", "()I", linker)?;
    let ptype = virtual_call(MT, "parameterType", "(I)Ljava/lang/Class;", linker)?;
    let rtype = virtual_call(MT, "returnType", "()Ljava/lang/Class;", linker)?;
    let vh_var = virtual_call(HANDLE, "varType", "()Ljava/lang/Class;", linker)?;

    nonnull(0, linker, code);
    nonnull(2, linker, code);
    read_coords(0, TEMP, OLD_COORDS, K, IDX, classes, linker, code)?;

    code.extend([
        W::LocalGet(2),
        cast(mh_array),
        W::ArrayLen,
        W::LocalSet(FLEN),
        // Reject pos < 0, pos > K, or flen > K - pos
        W::LocalGet(1),
        W::LocalGet(K),
        W::I32GtU,
        W::LocalGet(FLEN),
        W::LocalGet(K),
        W::LocalGet(1),
        W::I32Sub,
        W::I32GtU,
        W::I32Or,
    ]);
    reject(Builtin::IllegalArgumentException, linker, code);

    code.extend([
        W::LocalGet(FLEN),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
        W::LocalGet(FLEN),
        W::ArrayNewDefault(mh_array),
        W::LocalSet(SNAP),
        W::I32Const(0),
        W::LocalSet(IDX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(IDX),
        W::LocalGet(FLEN),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(2),
        cast(mh_array),
        W::LocalGet(IDX),
        W::ArrayGet(mh_array),
        W::LocalTee(FILTER),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::LocalSet(ANY),
        W::LocalGet(FILTER),
        W::Call(mh_type),
        W::LocalTee(FT),
        W::Call(pcount),
        W::I32Const(1),
        W::I32Ne,
        W::LocalGet(FT),
        W::Call(rtype),
        W::LocalGet(OLD_COORDS),
        cast(classes),
        W::LocalGet(1),
        W::LocalGet(IDX),
        W::I32Add,
        W::ArrayGet(classes),
        W::RefEq,
        W::I32Eqz,
        W::I32Or,
    ]);
    reject(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::LocalGet(OLD_COORDS),
        cast(classes),
        W::LocalGet(1),
        W::LocalGet(IDX),
        W::I32Add,
        W::LocalGet(FT),
        W::I32Const(0),
        W::Call(ptype),
        W::ArraySet(classes),
        W::LocalGet(SNAP),
        cast(mh_array),
        W::LocalGet(IDX),
        W::LocalGet(FILTER),
        W::Call(mh_fixed),
        W::ArraySet(mh_array),
        W::End,
        W::LocalGet(IDX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(IDX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(ANY),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
    ]);

    compute_modes(class, 0, TEMP, IDX, MASK, linker, code)?;
    code.extend([W::I32Const(-3), W::I32Const(0)]);
    push_exact(0, linker, code)?;
    code.extend([
        W::LocalGet(0),
        W::Call(vh_var),
        W::LocalGet(OLD_COORDS),
        W::LocalGet(MASK),
        W::I32Const(FILTER_COORDINATES),
    ]);
    push_normalized_target(0, linker, code)?;
    code.extend([
        W::LocalGet(1),
        W::LocalGet(SNAP),
        W::RefNull(NULL_REF),
        W::StructNew(linker.builtin_instance(ADAPTED)),
    ]);

    Ok(vec![
        PAYLOAD,     // 3 OLD_COORDS
        ValType::I32, // 4 K
        ValType::I32, // 5 FLEN
        ValType::I32, // 6 IDX
        PAYLOAD,     // 7 SNAP
        PAYLOAD,     // 8 FILTER
        PAYLOAD,     // 9 FT
        ValType::I32, // 10 ANY
        ValType::I32, // 11 MASK
        PAYLOAD,     // 12 TEMP
    ])
}

fn emit_insert_coordinates<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Params: 0 = target, 1 = pos, 2 = values (Object[])
    const OLD_COORDS: u32 = 3;
    const K: u32 = 4;
    const VLEN: u32 = 5;
    const IDX: u32 = 6;
    const SNAP: u32 = 7;
    const NEW_COORDS: u32 = 8;
    const MASK: u32 = 9;
    const TEMP: u32 = 10;

    let classes = linker.classes.load("[Ljava/lang/Class;")?;
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let storage = linker
        .classes
        .reference_array()
        .expect("reference array storage");
    let vh_var = virtual_call(HANDLE, "varType", "()Ljava/lang/Class;", linker)?;

    nonnull(0, linker, code);
    nonnull(2, linker, code);
    read_coords(0, TEMP, OLD_COORDS, K, IDX, classes, linker, code)?;

    code.extend([
        W::LocalGet(2),
        cast(storage),
        W::ArrayLen,
        W::LocalSet(VLEN),
        W::LocalGet(1),
        W::LocalGet(K),
        W::I32GtU,
        W::LocalGet(VLEN),
        W::LocalGet(K),
        W::LocalGet(1),
        W::I32Sub,
        W::I32GtU,
        W::I32Or,
    ]);
    reject(Builtin::IllegalArgumentException, linker, code);

    code.extend([
        W::LocalGet(VLEN),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
        // Snapshot values into Object[]
        W::LocalGet(VLEN),
        W::ArrayNewDefault(objects),
        W::LocalTee(SNAP),
        cast(objects),
        W::I32Const(0),
        W::LocalGet(2),
        cast(storage),
        W::I32Const(0),
        W::LocalGet(VLEN),
        W::ArrayCopy {
            array_type_index_dst: objects,
            array_type_index_src: storage,
        },
        // Validate values eagerly using MethodHandles.insertArguments on empty((OLD_COORDS)void)
        W::Call(VOID.mirror(linker)),
        W::LocalGet(OLD_COORDS),
        W::Call(static_call(
            class,
            MT,
            "methodType",
            "(Ljava/lang/Class;[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
            linker,
        )?),
        W::Call(static_call(
            class,
            HANDLES,
            "empty",
            "(Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/MethodHandle;",
            linker,
        )?),
        W::LocalGet(1),
        W::LocalGet(SNAP),
        W::Call(static_call(
            class,
            HANDLES,
            "insertArguments",
            "(Ljava/lang/invoke/MethodHandle;I[Ljava/lang/Object;)Ljava/lang/invoke/MethodHandle;",
            linker,
        )?),
        W::Drop,
        // Build newCoords = OLD_COORDS[0..pos] + OLD_COORDS[pos+vlen..K]
        W::LocalGet(K),
        W::LocalGet(VLEN),
        W::I32Sub,
        W::ArrayNewDefault(classes),
        W::LocalTee(NEW_COORDS),
        cast(classes),
        W::I32Const(0),
        W::LocalGet(OLD_COORDS),
        cast(classes),
        W::I32Const(0),
        W::LocalGet(1),
        W::ArrayCopy {
            array_type_index_dst: classes,
            array_type_index_src: classes,
        },
        W::LocalGet(NEW_COORDS),
        cast(classes),
        W::LocalGet(1),
        W::LocalGet(OLD_COORDS),
        cast(classes),
        W::LocalGet(1),
        W::LocalGet(VLEN),
        W::I32Add,
        W::LocalGet(K),
        W::LocalGet(1),
        W::I32Sub,
        W::LocalGet(VLEN),
        W::I32Sub,
        W::ArrayCopy {
            array_type_index_dst: classes,
            array_type_index_src: classes,
        },
    ]);

    compute_modes(class, 0, TEMP, IDX, MASK, linker, code)?;
    code.extend([W::I32Const(-3), W::I32Const(0)]);
    push_exact(0, linker, code)?;
    code.extend([
        W::LocalGet(0),
        W::Call(vh_var),
        W::LocalGet(NEW_COORDS),
        W::LocalGet(MASK),
        W::I32Const(INSERT_COORDINATES),
    ]);
    push_normalized_target(0, linker, code)?;
    code.extend([
        W::LocalGet(1),
        W::LocalGet(SNAP),
        W::RefNull(NULL_REF),
        W::StructNew(linker.builtin_instance(ADAPTED)),
    ]);

    Ok(vec![
        PAYLOAD,     // 3 OLD_COORDS
        ValType::I32, // 4 K
        ValType::I32, // 5 VLEN
        ValType::I32, // 6 IDX
        PAYLOAD,     // 7 SNAP
        PAYLOAD,     // 8 NEW_COORDS
        ValType::I32, // 9 MASK
        PAYLOAD,     // 10 TEMP
    ])
}

fn emit_permute_coordinates<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Params: 0 = target, 1 = newCoordinates (List<Class<?>>), 2 = reorder (int[])
    const OLD_COORDS: u32 = 3;
    const K: u32 = 4;
    const NLEN: u32 = 5;
    const IDX: u32 = 6;
    const NEW_COORDS: u32 = 7;
    const SNAP: u32 = 8;
    const SLOT: u32 = 9;
    const MASK: u32 = 10;
    const TEMP: u32 = 11;

    let classes = linker.classes.load("[Ljava/lang/Class;")?;
    let ints = linker.classes.load("[I")?;
    let list_size = virtual_call(LIST, "size", "()I", linker)?;
    let list_get = virtual_call(LIST, "get", "(I)Ljava/lang/Object;", linker)?;
    let vh_var = virtual_call(HANDLE, "varType", "()Ljava/lang/Class;", linker)?;

    nonnull(0, linker, code);
    nonnull(1, linker, code);
    nonnull(2, linker, code);
    read_coords(0, TEMP, OLD_COORDS, K, IDX, classes, linker, code)?;

    // reorder.length == K
    code.extend([
        W::LocalGet(2),
        cast(ints),
        W::ArrayLen,
        W::LocalGet(K),
        W::I32Ne,
    ]);
    reject(Builtin::IllegalArgumentException, linker, code);

    // Snapshot newCoordinates -> Class<?>[], validating non-null and != void.class
    code.extend([
        W::LocalGet(1),
        W::Call(list_size),
        W::LocalTee(NLEN),
        W::ArrayNewDefault(classes),
        W::LocalSet(NEW_COORDS),
        W::I32Const(0),
        W::LocalSet(IDX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(IDX),
        W::LocalGet(NLEN),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(IDX),
        W::Call(list_get),
        W::LocalSet(TEMP),
    ]);
    nonnull(TEMP, linker, code);
    code.extend([
        W::LocalGet(TEMP),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
    ]);
    reject(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::LocalGet(NEW_COORDS),
        cast(classes),
        W::LocalGet(IDX),
        W::LocalGet(TEMP),
        W::ArraySet(classes),
        W::LocalGet(IDX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(IDX),
        W::Br(0),
        W::End,
        W::End,
    ]);

    // Snapshot and validate reorder[i] in 0..NLEN and newCoords[reorder[i]] == oldCoords[i]
    code.extend([
        W::LocalGet(K),
        W::ArrayNewDefault(ints),
        W::LocalSet(SNAP),
        W::I32Const(0),
        W::LocalSet(IDX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(IDX),
        W::LocalGet(K),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(2),
        cast(ints),
        W::LocalGet(IDX),
        W::ArrayGet(ints),
        W::LocalTee(SLOT),
        W::LocalGet(NLEN),
        W::I32GeU,
    ]);
    reject(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::LocalGet(NEW_COORDS),
        cast(classes),
        W::LocalGet(SLOT),
        W::ArrayGet(classes),
        W::LocalGet(OLD_COORDS),
        cast(classes),
        W::LocalGet(IDX),
        W::ArrayGet(classes),
        W::RefEq,
        W::I32Eqz,
    ]);
    reject(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::LocalGet(SNAP),
        cast(ints),
        W::LocalGet(IDX),
        W::LocalGet(SLOT),
        W::ArraySet(ints),
        W::LocalGet(IDX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(IDX),
        W::Br(0),
        W::End,
        W::End,
    ]);

    compute_modes(class, 0, TEMP, IDX, MASK, linker, code)?;
    code.extend([W::I32Const(-3), W::I32Const(0)]);
    push_exact(0, linker, code)?;
    code.extend([
        W::LocalGet(0),
        W::Call(vh_var),
        W::LocalGet(NEW_COORDS),
        W::LocalGet(MASK),
        W::I32Const(PERMUTE_COORDINATES),
    ]);
    push_normalized_target(0, linker, code)?;
    code.extend([
        W::I32Const(0),
        W::LocalGet(SNAP),
        W::RefNull(NULL_REF),
        W::StructNew(linker.builtin_instance(ADAPTED)),
    ]);

    Ok(vec![
        PAYLOAD,     // 3 OLD_COORDS
        ValType::I32, // 4 K
        ValType::I32, // 5 NLEN
        ValType::I32, // 6 IDX
        PAYLOAD,     // 7 NEW_COORDS
        PAYLOAD,     // 8 SNAP
        ValType::I32, // 9 SLOT
        ValType::I32, // 10 MASK
        PAYLOAD,     // 11 TEMP
    ])
}

fn emit_collect_coordinates<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Params: 0 = target, 1 = pos, 2 = filter (MethodHandle)
    const OLD_COORDS: u32 = 3;
    const K: u32 = 4;
    const FT: u32 = 5;
    const FPARAMS: u32 = 6;
    const FLEN: u32 = 7;
    const CONSUMED: u32 = 8; // 0 if void return, 1 otherwise
    const NEW_COORDS: u32 = 9;
    const IDX: u32 = 10;
    const MASK: u32 = 11;
    const TEMP: u32 = 12;

    let classes = linker.classes.load("[Ljava/lang/Class;")?;
    let mh_type = virtual_call(MH, "type", "()Ljava/lang/invoke/MethodType;", linker)?;
    let mh_fixed = virtual_call(MH, "asFixedArity", "()Ljava/lang/invoke/MethodHandle;", linker)?;
    let rtype = virtual_call(MT, "returnType", "()Ljava/lang/Class;", linker)?;
    let parray = virtual_call(MT, "parameterArray", "()[Ljava/lang/Class;", linker)?;
    let vh_var = virtual_call(HANDLE, "varType", "()Ljava/lang/Class;", linker)?;

    nonnull(0, linker, code);
    nonnull(2, linker, code);
    read_coords(0, TEMP, OLD_COORDS, K, IDX, classes, linker, code)?;

    code.extend([
        W::LocalGet(2),
        W::Call(mh_type),
        W::LocalTee(FT),
        W::Call(rtype),
        W::LocalTee(TEMP),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
        W::I32Eqz,
        W::LocalTee(CONSUMED),
        W::If(BlockType::Empty),
        // Non-void: pos must be in 0..K and ret == OLD_COORDS[pos]
        W::LocalGet(1),
        W::LocalGet(K),
        W::I32GeU,
    ]);
    reject(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::LocalGet(OLD_COORDS),
        cast(classes),
        W::LocalGet(1),
        W::ArrayGet(classes),
        W::LocalGet(TEMP),
        W::RefEq,
        W::I32Eqz,
    ]);
    reject(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::Else,
        // Void: pos must be in 0..=K
        W::LocalGet(1),
        W::LocalGet(K),
        W::I32GtU,
    ]);
    reject(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::End,
        W::LocalGet(FT),
        W::Call(parray),
        W::LocalTee(FPARAMS),
        cast(classes),
        W::ArrayLen,
        W::LocalSet(FLEN),
        // newCoords len = K - CONSUMED + FLEN
        W::LocalGet(K),
        W::LocalGet(CONSUMED),
        W::I32Sub,
        W::LocalGet(FLEN),
        W::I32Add,
        W::ArrayNewDefault(classes),
        W::LocalTee(NEW_COORDS),
        cast(classes),
        W::I32Const(0),
        W::LocalGet(OLD_COORDS),
        cast(classes),
        W::I32Const(0),
        W::LocalGet(1),
        W::ArrayCopy {
            array_type_index_dst: classes,
            array_type_index_src: classes,
        },
        W::LocalGet(NEW_COORDS),
        cast(classes),
        W::LocalGet(1),
        W::LocalGet(FPARAMS),
        cast(classes),
        W::I32Const(0),
        W::LocalGet(FLEN),
        W::ArrayCopy {
            array_type_index_dst: classes,
            array_type_index_src: classes,
        },
        W::LocalGet(NEW_COORDS),
        cast(classes),
        W::LocalGet(1),
        W::LocalGet(FLEN),
        W::I32Add,
        W::LocalGet(OLD_COORDS),
        cast(classes),
        W::LocalGet(1),
        W::LocalGet(CONSUMED),
        W::I32Add,
        W::LocalGet(K),
        W::LocalGet(1),
        W::I32Sub,
        W::LocalGet(CONSUMED),
        W::I32Sub,
        W::ArrayCopy {
            array_type_index_dst: classes,
            array_type_index_src: classes,
        },
    ]);

    compute_modes(class, 0, TEMP, IDX, MASK, linker, code)?;
    code.extend([W::I32Const(-3), W::I32Const(0)]);
    push_exact(0, linker, code)?;
    code.extend([
        W::LocalGet(0),
        W::Call(vh_var),
        W::LocalGet(NEW_COORDS),
        W::LocalGet(MASK),
        W::I32Const(COLLECT_COORDINATES),
    ]);
    push_normalized_target(0, linker, code)?;
    code.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(mh_fixed),
        W::RefNull(NULL_REF),
        W::StructNew(linker.builtin_instance(ADAPTED)),
    ]);

    Ok(vec![
        PAYLOAD,     // 3 OLD_COORDS
        ValType::I32, // 4 K
        PAYLOAD,     // 5 FT
        PAYLOAD,     // 6 FPARAMS
        ValType::I32, // 7 FLEN
        ValType::I32, // 8 CONSUMED
        PAYLOAD,     // 9 NEW_COORDS
        ValType::I32, // 10 IDX
        ValType::I32, // 11 MASK
        PAYLOAD,     // 12 TEMP
    ])
}

fn emit_drop_coordinates<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Params: 0 = target, 1 = pos, 2 = valueTypes (Class<?>[])
    const OLD_COORDS: u32 = 3;
    const K: u32 = 4;
    const DLEN: u32 = 5;
    const IDX: u32 = 6;
    const SNAP: u32 = 7;
    const NEW_COORDS: u32 = 8;
    const MASK: u32 = 9;
    const TEMP: u32 = 10;

    let classes = linker.classes.load("[Ljava/lang/Class;")?;
    let vh_var = virtual_call(HANDLE, "varType", "()Ljava/lang/Class;", linker)?;

    nonnull(0, linker, code);
    nonnull(2, linker, code);
    read_coords(0, TEMP, OLD_COORDS, K, IDX, classes, linker, code)?;

    code.extend([
        W::LocalGet(1),
        W::LocalGet(K),
        W::I32GtU,
    ]);
    reject(Builtin::IllegalArgumentException, linker, code);

    code.extend([
        W::LocalGet(2),
        cast(classes),
        W::ArrayLen,
        W::LocalTee(DLEN),
        W::ArrayNewDefault(classes),
        W::LocalSet(SNAP),
        W::I32Const(0),
        W::LocalSet(IDX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(IDX),
        W::LocalGet(DLEN),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(2),
        cast(classes),
        W::LocalGet(IDX),
        W::ArrayGet(classes),
        W::LocalSet(TEMP),
    ]);
    nonnull(TEMP, linker, code);
    code.extend([
        W::LocalGet(TEMP),
        W::Call(VOID.mirror(linker)),
        W::RefEq,
    ]);
    reject(Builtin::IllegalArgumentException, linker, code);
    code.extend([
        W::LocalGet(SNAP),
        cast(classes),
        W::LocalGet(IDX),
        W::LocalGet(TEMP),
        W::ArraySet(classes),
        W::LocalGet(IDX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(IDX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(DLEN),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
        // Build newCoords = OLD_COORDS[0..pos] + SNAP[0..DLEN] + OLD_COORDS[pos..K]
        W::LocalGet(K),
        W::LocalGet(DLEN),
        W::I32Add,
        W::ArrayNewDefault(classes),
        W::LocalTee(NEW_COORDS),
        cast(classes),
        W::I32Const(0),
        W::LocalGet(OLD_COORDS),
        cast(classes),
        W::I32Const(0),
        W::LocalGet(1),
        W::ArrayCopy {
            array_type_index_dst: classes,
            array_type_index_src: classes,
        },
        W::LocalGet(NEW_COORDS),
        cast(classes),
        W::LocalGet(1),
        W::LocalGet(SNAP),
        cast(classes),
        W::I32Const(0),
        W::LocalGet(DLEN),
        W::ArrayCopy {
            array_type_index_dst: classes,
            array_type_index_src: classes,
        },
        W::LocalGet(NEW_COORDS),
        cast(classes),
        W::LocalGet(1),
        W::LocalGet(DLEN),
        W::I32Add,
        W::LocalGet(OLD_COORDS),
        cast(classes),
        W::LocalGet(1),
        W::LocalGet(K),
        W::LocalGet(1),
        W::I32Sub,
        W::ArrayCopy {
            array_type_index_dst: classes,
            array_type_index_src: classes,
        },
    ]);

    compute_modes(class, 0, TEMP, IDX, MASK, linker, code)?;
    code.extend([W::I32Const(-3), W::I32Const(0)]);
    push_exact(0, linker, code)?;
    code.extend([
        W::LocalGet(0),
        W::Call(vh_var),
        W::LocalGet(NEW_COORDS),
        W::LocalGet(MASK),
        W::I32Const(DROP_COORDINATES),
    ]);
    push_normalized_target(0, linker, code)?;
    code.extend([
        W::LocalGet(1),
        W::LocalGet(SNAP),
        W::RefNull(NULL_REF),
        W::StructNew(linker.builtin_instance(ADAPTED)),
    ]);

    Ok(vec![
        PAYLOAD,     // 3 OLD_COORDS
        ValType::I32, // 4 K
        ValType::I32, // 5 DLEN
        ValType::I32, // 6 IDX
        PAYLOAD,     // 7 SNAP
        PAYLOAD,     // 8 NEW_COORDS
        ValType::I32, // 9 MASK
        PAYLOAD,     // 10 TEMP
    ])
}

/// Emit `AdaptedVarHandle.toMethodHandle(AccessMode)` inside `method_handle::variable::create`.
/// Returns locals to append to `variable::create` (starting at local 2).
pub(in crate::wasm::bytecode::language) fn to_method_handle<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Params: 0 = this (VarHandle), 1 = mode (AccessMode)
    const BASE_MH: u32 = 2;
    const KIND_ID: u32 = 3;
    const K: u32 = 4;
    const EXTRA: u32 = 5;
    const REORDER: u32 = 6;
    const IDX: u32 = 7;
    const VAL_COUNT: u32 = 8;
    const NLEN: u32 = 9;
    const BIT: u32 = 10;

    let adapted = linker.classes.load_builtin(ADAPTED);
    let mode_cls = linker.classes.load_builtin(MODE);
    let mh_cls = linker.builtin_instance(MH);
    let ints = linker.classes.load("[I")?;
    let classes = linker.classes.load("[Ljava/lang/Class;")?;
    let mh_array = linker.classes.load("[Ljava/lang/invoke/MethodHandle;")?;

    let to_mh = virtual_call(
        HANDLE,
        "toMethodHandle",
        "(Ljava/lang/invoke/VarHandle$AccessMode;)Ljava/lang/invoke/MethodHandle;",
        linker,
    )?;
    let mode_type = virtual_call(
        HANDLE,
        "accessModeType",
        "(Ljava/lang/invoke/VarHandle$AccessMode;)Ljava/lang/invoke/MethodType;",
        linker,
    )?;
    let supported = virtual_call(
        HANDLE,
        "isAccessModeSupported",
        "(Ljava/lang/invoke/VarHandle$AccessMode;)Z",
        linker,
    )?;
    let drop_args = static_call(
        adapted,
        HANDLES,
        "dropArguments",
        "(Ljava/lang/invoke/MethodHandle;I[Ljava/lang/Class;)Ljava/lang/invoke/MethodHandle;",
        linker,
    )?;
    let insert_args = static_call(
        adapted,
        HANDLES,
        "insertArguments",
        "(Ljava/lang/invoke/MethodHandle;I[Ljava/lang/Object;)Ljava/lang/invoke/MethodHandle;",
        linker,
    )?;
    let filter_args = static_call(
        adapted,
        HANDLES,
        "filterArguments",
        "(Ljava/lang/invoke/MethodHandle;I[Ljava/lang/invoke/MethodHandle;)Ljava/lang/invoke/MethodHandle;",
        linker,
    )?;
    let filter_ret = static_call(
        adapted,
        HANDLES,
        "filterReturnValue",
        "(Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodHandle;)Ljava/lang/invoke/MethodHandle;",
        linker,
    )?;
    let collect_args = static_call(
        adapted,
        HANDLES,
        "collectArguments",
        "(Ljava/lang/invoke/MethodHandle;ILjava/lang/invoke/MethodHandle;)Ljava/lang/invoke/MethodHandle;",
        linker,
    )?;
    let permute_args = static_call(
        adapted,
        HANDLES,
        "permuteArguments",
        "(Ljava/lang/invoke/MethodHandle;Ljava/lang/invoke/MethodType;[I)Ljava/lang/invoke/MethodHandle;",
        linker,
    )?;
    let mh_type = virtual_call(MH, "type", "()Ljava/lang/invoke/MethodType;", linker)?;
    let pcount = virtual_call(MT, "parameterCount", "()I", linker)?;
    let vh_coords = virtual_call(HANDLE, "coordinateTypes", "()Ljava/util/List;", linker)?;
    let list_size = virtual_call(LIST, "size", "()I", linker)?;

    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(adapted)),
        W::If(BlockType::Empty),
        // If mode is not supported on this adapted VarHandle, return UNSUPPORTED handle.
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(supported),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(mode_type),
        W::LocalGet(1),
        W::I32Const(super::super::method_handle::variable::UNSUPPORTED),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(mh_cls),
        W::Return,
        W::End,
    ]);

    // Recursively obtain target's MethodHandle for this access mode.
    field(adapted, TARGET, 0, code);
    code.extend([
        W::LocalGet(1),
        W::Call(to_mh),
        W::LocalSet(BASE_MH),
    ]);
    field(adapted, ADAPTER_KIND, 0, code);
    code.push(W::LocalSet(KIND_ID));

    // DROP_COORDINATES
    code.extend([
        W::LocalGet(KIND_ID),
        W::I32Const(DROP_COORDINATES),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(BASE_MH),
    ]);
    field(adapted, POS, 0, code);
    field(adapted, ARG1, 0, code);
    code.extend([W::Call(drop_args), W::Return, W::End]);

    // INSERT_COORDINATES
    code.extend([
        W::LocalGet(KIND_ID),
        W::I32Const(INSERT_COORDINATES),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(BASE_MH),
    ]);
    field(adapted, POS, 0, code);
    field(adapted, ARG1, 0, code);
    code.extend([W::Call(insert_args), W::Return, W::End]);

    // FILTER_COORDINATES
    code.extend([
        W::LocalGet(KIND_ID),
        W::I32Const(FILTER_COORDINATES),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(BASE_MH),
    ]);
    field(adapted, POS, 0, code);
    field(adapted, ARG1, 0, code);
    code.extend([W::Call(filter_args), W::Return, W::End]);

    // COLLECT_COORDINATES
    code.extend([
        W::LocalGet(KIND_ID),
        W::I32Const(COLLECT_COORDINATES),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(BASE_MH),
    ]);
    field(adapted, POS, 0, code);
    field(adapted, ARG1, 0, code);
    code.extend([W::Call(collect_args), W::Return, W::End]);

    // PERMUTE_COORDINATES
    code.extend([
        W::LocalGet(KIND_ID),
        W::I32Const(PERMUTE_COORDINATES),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    field(adapted, ARG1, 0, code);
    code.extend([cast(ints), W::ArrayLen, W::LocalSet(K)]);
    field(adapted, COORDINATES, 0, code);
    code.extend([
        cast(classes),
        W::ArrayLen,
        W::LocalSet(NLEN),
        W::LocalGet(BASE_MH),
        W::Call(mh_type),
        W::Call(pcount),
        W::LocalGet(K),
        W::I32Sub,
        W::LocalSet(VAL_COUNT),
        W::LocalGet(K),
        W::LocalGet(VAL_COUNT),
        W::I32Add,
        W::ArrayNewDefault(ints),
        W::LocalTee(REORDER),
        cast(ints),
        W::I32Const(0),
    ]);
    field(adapted, ARG1, 0, code);
    code.extend([
        cast(ints),
        W::I32Const(0),
        W::LocalGet(K),
        W::ArrayCopy {
            array_type_index_dst: ints,
            array_type_index_src: ints,
        },
        W::I32Const(0),
        W::LocalSet(IDX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(IDX),
        W::LocalGet(VAL_COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(REORDER),
        cast(ints),
        W::LocalGet(K),
        W::LocalGet(IDX),
        W::I32Add,
        W::LocalGet(NLEN),
        W::LocalGet(IDX),
        W::I32Add,
        W::ArraySet(ints),
        W::LocalGet(IDX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(IDX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(BASE_MH),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(mode_type),
        W::LocalGet(REORDER),
        W::Call(permute_args),
        W::Return,
        W::End,
    ]);

    // FILTER_VALUE
    field(adapted, TARGET, 0, code);
    code.extend([W::Call(vh_coords), W::Call(list_size), W::LocalSet(K)]);
    field(adapted, POS, 0, code);
    code.push(W::LocalSet(EXTRA));
    code.push(W::I32Const(1));
    field(mode_cls, 1, 1, code);
    code.extend([W::I32Shl, W::LocalSet(BIT)]);

    let load_mask = modes::group_mask(&[modes::Group::Load]);
    let write_mask = modes::group_mask(&[modes::Group::Write]);
    let compare_mask = modes::group_mask(&[modes::Group::Compare]);
    let set_mask = modes::group_mask(&[modes::Group::Set]);

    // Fast path: extra == 0 (1-parameter filters)
    code.extend([W::LocalGet(EXTRA), W::I32Eqz, W::If(BlockType::Empty)]);
    // Load: filterReturnValue(baseMh, fromTarget)
    code.extend([
        W::LocalGet(BIT),
        W::I32Const(load_mask),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(BASE_MH),
    ]);
    field(adapted, ARG2, 0, code);
    code.extend([W::Call(filter_ret), W::Return, W::End]);
    // Write: filterArguments(baseMh, K, [toTarget])
    code.extend([
        W::LocalGet(BIT),
        W::I32Const(write_mask),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(BASE_MH),
        W::LocalGet(K),
    ]);
    field(adapted, ARG1, 0, code);
    code.extend([
        W::ArrayNewFixed {
            array_type_index: mh_array,
            array_size: 1,
        },
        W::Call(filter_args),
        W::Return,
        W::End,
    ]);
    // Compare: filterArguments(baseMh, K, [toTarget, toTarget])
    code.extend([
        W::LocalGet(BIT),
        W::I32Const(compare_mask),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(BASE_MH),
        W::LocalGet(K),
    ]);
    field(adapted, ARG1, 0, code);
    field(adapted, ARG1, 0, code);
    code.extend([
        W::ArrayNewFixed {
            array_type_index: mh_array,
            array_size: 2,
        },
        W::Call(filter_args),
        W::Return,
        W::End,
    ]);
    // Set: filterReturnValue(filterArguments(baseMh, K, [toTarget]), fromTarget)
    code.extend([
        W::LocalGet(BIT),
        W::I32Const(set_mask),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(BASE_MH),
        W::LocalGet(K),
    ]);
    field(adapted, ARG1, 0, code);
    code.extend([
        W::ArrayNewFixed {
            array_type_index: mh_array,
            array_size: 1,
        },
        W::Call(filter_args),
    ]);
    field(adapted, ARG2, 0, code);
    code.extend([W::Call(filter_ret), W::Return, W::End]);
    // Exchange: filterReturnValue(filterArguments(baseMh, K, [toTarget, toTarget]), fromTarget)
    code.extend([W::LocalGet(BASE_MH), W::LocalGet(K)]);
    field(adapted, ARG1, 0, code);
    field(adapted, ARG1, 0, code);
    code.extend([
        W::ArrayNewFixed {
            array_type_index: mh_array,
            array_size: 2,
        },
        W::Call(filter_args),
    ]);
    field(adapted, ARG2, 0, code);
    code.extend([W::Call(filter_ret), W::Return, W::End]);

    // General path: extra > 0 (additional trailing coordinates shared by filters)
    // Load: collectArguments(fromTarget, 0, baseMh) -> (C..., T...) -> S
    code.extend([
        W::LocalGet(BIT),
        W::I32Const(load_mask),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    field(adapted, ARG2, 0, code);
    code.extend([
        W::I32Const(0),
        W::LocalGet(BASE_MH),
        W::Call(collect_args),
        W::Return,
        W::End,
    ]);

    // Helper for filling reorder ranges in extra > 0 cases:
    // For Write/Set/Compare/Exchange, target has (C[0..K], V1, [V2]) -> (void | Z | V).
    // If returns value (Set/Exchange), wrap with collectArguments(fromTarget, 0, baseMh) first,
    // appending T... at the end of the parameter list.
    // Then collect toTarget at K+1 (if 2 value args) and K (always).
    // Resulting params:
    //   Write:    C[0..K], S1, T[0..E]
    //   Set:      C[0..K], S1, T[0..E], T[0..E]
    //   Compare:  C[0..K], S1, T[0..E], S2, T[0..E]
    //   Exchange: C[0..K], S1, T[0..E], S2, T[0..E], T[0..E]
    // Desired public params: C[0..K], T[0..E], S1, [S2]
    //   index of C[i] = i
    //   index of T[j] = K + j
    //   index of S1   = K + E
    //   index of S2   = K + E + 1
    let returns_val_mask = modes::group_mask(&[modes::Group::Set, modes::Group::Exchange]);
    let two_vals_mask = modes::group_mask(&[modes::Group::Compare, modes::Group::Exchange]);

    // If Set/Exchange: BASE_MH = collectArguments(fromTarget, 0, BASE_MH)
    code.extend([
        W::LocalGet(BIT),
        W::I32Const(returns_val_mask),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    field(adapted, ARG2, 0, code);
    code.extend([
        W::I32Const(0),
        W::LocalGet(BASE_MH),
        W::Call(collect_args),
        W::LocalSet(BASE_MH),
        W::End,
    ]);
    // If Compare/Exchange: BASE_MH = collectArguments(BASE_MH, K + 1, toTarget)
    code.extend([
        W::LocalGet(BIT),
        W::I32Const(two_vals_mask),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(BASE_MH),
        W::LocalGet(K),
        W::I32Const(1),
        W::I32Add,
    ]);
    field(adapted, ARG1, 0, code);
    code.extend([
        W::Call(collect_args),
        W::LocalSet(BASE_MH),
        W::End,
        // Always: BASE_MH = collectArguments(BASE_MH, K, toTarget)
        W::LocalGet(BASE_MH),
        W::LocalGet(K),
    ]);
    field(adapted, ARG1, 0, code);
    code.extend([
        W::Call(collect_args),
        W::LocalTee(BASE_MH),
        W::Call(mh_type),
        W::Call(pcount),
        W::ArrayNewDefault(ints),
        W::LocalSet(REORDER),
        // Fill C[0..K] -> 0..K
        W::I32Const(0),
        W::LocalSet(IDX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(IDX),
        W::LocalGet(K),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(REORDER),
        cast(ints),
        W::LocalGet(IDX),
        W::LocalGet(IDX),
        W::ArraySet(ints),
        W::LocalGet(IDX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(IDX),
        W::Br(0),
        W::End,
        W::End,
        // Cursor NLEN = K: emit S1 (= K + EXTRA), then T[0..EXTRA] (= K + j)
        W::LocalGet(REORDER),
        cast(ints),
        W::LocalGet(K),
        W::LocalGet(K),
        W::LocalGet(EXTRA),
        W::I32Add,
        W::ArraySet(ints),
        W::LocalGet(K),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(NLEN),
    ]);
    // Emit T[0..EXTRA] at NLEN
    emit_fill_extra(ints, REORDER, NLEN, K, EXTRA, IDX, code);
    // If Compare/Exchange: emit S2 (= K + EXTRA + 1), then T[0..EXTRA]
    code.extend([
        W::LocalGet(BIT),
        W::I32Const(two_vals_mask),
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(REORDER),
        cast(ints),
        W::LocalGet(NLEN),
        W::LocalGet(K),
        W::LocalGet(EXTRA),
        W::I32Add,
        W::I32Const(1),
        W::I32Add,
        W::ArraySet(ints),
        W::LocalGet(NLEN),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(NLEN),
    ]);
    emit_fill_extra(ints, REORDER, NLEN, K, EXTRA, IDX, code);
    code.push(W::End);
    // If Set/Exchange: emit trailing T[0..EXTRA] for fromTarget
    code.extend([
        W::LocalGet(BIT),
        W::I32Const(returns_val_mask),
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    emit_fill_extra(ints, REORDER, NLEN, K, EXTRA, IDX, code);
    code.extend([
        W::End,
        W::LocalGet(BASE_MH),
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(mode_type),
        W::LocalGet(REORDER),
        W::Call(permute_args),
        W::Return,
        W::End,
    ]);

    Ok(vec![
        PAYLOAD,     // 2 BASE_MH
        ValType::I32, // 3 KIND_ID
        ValType::I32, // 4 K
        ValType::I32, // 5 EXTRA
        PAYLOAD,     // 6 REORDER
        ValType::I32, // 7 IDX
        ValType::I32, // 8 VAL_COUNT
        ValType::I32, // 9 NLEN
        ValType::I32, // 10 BIT
    ])
}

fn emit_fill_extra(
    ints: u32,
    reorder: u32,
    cursor: u32,
    k: u32,
    extra: u32,
    idx: u32,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::I32Const(0),
        W::LocalSet(idx),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(idx),
        W::LocalGet(extra),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(reorder),
        cast(ints),
        W::LocalGet(cursor),
        W::LocalGet(k),
        W::LocalGet(idx),
        W::I32Add,
        W::ArraySet(ints),
        W::LocalGet(cursor),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(cursor),
        W::LocalGet(idx),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(idx),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

/// Dispatch signature-polymorphic VarHandle access on an `AdaptedVarHandle`
/// through `toMethodHandle(AccessMode).invokeExact/invoke`.
pub(super) fn call_site<R: Read + Seek>(
    reference: &MethodRef,
    n: usize,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let ty = linker.classes.load_builtin(ADAPTED);
    let mode = linker.classes.load_builtin(MODE);
    let id = modes::ACCESS
        .iter()
        .position(|m| m.0 == reference.name)
        .unwrap();
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(ty)),
        W::If(BlockType::Empty),
        W::Call(linker.initialize(mode)),
    ]);
    field(ty, EXACT, 0, code);
    code.push(W::If(BlockType::Empty));
    for exact in [true, false] {
        code.extend([
            W::LocalGet(0),
            W::GlobalGet(linker.object_constant(MODE, modes::NAMES[id]).index),
            W::Call(virtual_call(
                HANDLE,
                "toMethodHandle",
                "(Ljava/lang/invoke/VarHandle$AccessMode;)Ljava/lang/invoke/MethodHandle;",
                linker,
            )?),
        ]);
        for arg in 1..=n {
            code.push(W::LocalGet(arg as u32));
        }
        code.extend([
            W::Call(virtual_call(
                MH,
                if exact { "invokeExact" } else { "invoke" },
                &reference.descriptor,
                linker,
            )?),
            W::Return,
            if exact { W::Else } else { W::End },
        ]);
    }
    code.push(W::End);
    Ok(())
}
