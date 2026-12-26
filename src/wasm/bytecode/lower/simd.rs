//! Linear-memory staging and Wasm `v128` SIMD lowering for dense numeric loops.
//!
//! Recognizes simple counted loops over hoisted `double[]`, `float[]`, and `int[]`
//! arrays (AXPY, in-place vector/scalar arithmetic, and 3-array element-wise ops).
//! When nested inside a pure numeric structured loop (such as matrix multiply),
//! all accessed primitive arrays are staged into a private scratch linear memory
//! once before the outer loop and flushed back once after the outer loop exits,
//! letting the inner loop execute 2×-unrolled `v128` loads/ops/stores with zero
//! bounds checks. Standalone 1-level loops use tiled 16 KiB staging in the same
//! initial 64 KiB scratch page.

use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Seek},
};

use wasm_encoder::{BlockType, Instruction as W, MemArg, ValType};

use crate::{
    java::classfile::Number,
    wasm::archive_runtime::Import,
};

use super::{
    Comparison, Component, Element, Frame, Linker, Locals, Location, Op, Value, structured,
};

/// Maximum cumulative bytes staged for an outer numeric loop nest (64 pages = 4 MiB).
pub(in crate::wasm::bytecode) const MAX_STAGE_PAGES: u64 = 64;
const MAX_STAGE_BYTES: i32 = (MAX_STAGE_PAGES as i32) * 65536;
/// Byte slice per staged array in standalone tiled mode (3 × 16 KiB = 48 KiB <= 1 page).
const TILE_BYTES: i32 = 16384;
/// Minimum element count to amortize standalone tiled staging.
const STANDALONE_MIN_ELEMENTS: i32 = 32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ElemKind {
    Double,
    Float,
    Int,
}

impl ElemKind {
    pub(super) fn from_component(component: Component) -> Option<Self> {
        match component {
            Component::Primitive(b'D') => Some(Self::Double),
            Component::Primitive(b'F') => Some(Self::Float),
            Component::Primitive(b'I') => Some(Self::Int),
            _ => None,
        }
    }

    fn from_element(element: Element) -> Option<Self> {
        match element {
            Element::Primitive(b'D') => Some(Self::Double),
            Element::Primitive(b'F') => Some(Self::Float),
            Element::Primitive(b'I') => Some(Self::Int),
            _ => None,
        }
    }

    pub(super) fn code(self) -> i32 {
        match self {
            Self::Double => i32::from(b'D'),
            Self::Float => i32::from(b'F'),
            Self::Int => i32::from(b'I'),
        }
    }

    pub(super) fn value(self) -> Value {
        match self {
            Self::Double => Value::Double,
            Self::Float => Value::Float,
            Self::Int => Value::Int,
        }
    }

    pub(super) fn val_type(self) -> ValType {
        match self {
            Self::Double => ValType::F64,
            Self::Float => ValType::F32,
            Self::Int => ValType::I32,
        }
    }

    fn elem_size(self) -> i32 {
        match self {
            Self::Double => 8,
            Self::Float | Self::Int => 4,
        }
    }

    pub(super) fn shift(self) -> i32 {
        match self {
            Self::Double => 3,
            Self::Float | Self::Int => 2,
        }
    }

    pub(super) fn align(self) -> u32 {
        match self {
            Self::Double => 3,
            Self::Float | Self::Int => 2,
        }
    }

    fn lanes(self) -> i32 {
        match self {
            Self::Double => 2,
            Self::Float | Self::Int => 4,
        }
    }

    fn tile_elements(self) -> i32 {
        TILE_BYTES / self.elem_size()
    }

    fn mem_arg(self, offset: u64) -> MemArg {
        MemArg {
            offset,
            align: self.align(),
            target: wasm_encoder::MemArgTarget::Memory(0),
            ordering: None,
        }
    }

    pub(super) fn scalar_load(self, offset: u64) -> W<'static> {
        let m = self.mem_arg(offset);
        match self {
            Self::Double => W::F64Load(m),
            Self::Float => W::F32Load(m),
            Self::Int => W::I32Load(m),
        }
    }

    pub(super) fn scalar_store(self, offset: u64) -> W<'static> {
        let m = self.mem_arg(offset);
        match self {
            Self::Double => W::F64Store(m),
            Self::Float => W::F32Store(m),
            Self::Int => W::I32Store(m),
        }
    }

    fn scalar_op(self, op: BinOp) -> W<'static> {
        match (self, op) {
            (Self::Double, BinOp::Add) => W::F64Add,
            (Self::Double, BinOp::Sub) => W::F64Sub,
            (Self::Double, BinOp::Mul) => W::F64Mul,
            (Self::Float, BinOp::Add) => W::F32Add,
            (Self::Float, BinOp::Sub) => W::F32Sub,
            (Self::Float, BinOp::Mul) => W::F32Mul,
            (Self::Int, BinOp::Add) => W::I32Add,
            (Self::Int, BinOp::Sub) => W::I32Sub,
            (Self::Int, BinOp::Mul) => W::I32Mul,
        }
    }

    fn splat(self) -> W<'static> {
        match self {
            Self::Double => W::F64x2Splat,
            Self::Float => W::F32x4Splat,
            Self::Int => W::I32x4Splat,
        }
    }

    fn vec_op(self, op: BinOp) -> W<'static> {
        match (self, op) {
            (Self::Double, BinOp::Add) => W::F64x2Add,
            (Self::Double, BinOp::Sub) => W::F64x2Sub,
            (Self::Double, BinOp::Mul) => W::F64x2Mul,
            (Self::Float, BinOp::Add) => W::F32x4Add,
            (Self::Float, BinOp::Sub) => W::F32x4Sub,
            (Self::Float, BinOp::Mul) => W::F32x4Mul,
            (Self::Int, BinOp::Add) => W::I32x4Add,
            (Self::Int, BinOp::Sub) => W::I32x4Sub,
            (Self::Int, BinOp::Mul) => W::I32x4Mul,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Limit {
    Const(i32),
    Local(u16),
    ArrayLen(u16),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum BinOp {
    Add,
    Sub,
    Mul,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct ArrayIdx {
    pub array_slot: u16,
    pub base_slot: Option<u16>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum KernelOp {
    Axpy {
        dst: ArrayIdx,
        src: ArrayIdx,
        alpha_slot: u16,
        op: BinOp,
    },
    InPlaceBin {
        dst: ArrayIdx,
        src: ArrayIdx,
        op: BinOp,
    },
    InPlaceScalar {
        dst: ArrayIdx,
        alpha_slot: u16,
        op: BinOp,
    },
    Bin {
        dst: ArrayIdx,
        lhs: ArrayIdx,
        rhs: ArrayIdx,
        op: BinOp,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct InnerKernel {
    pub idx_slot: u16,
    pub limit: Limit,
    pub inclusive: bool,
    pub elem: ElemKind,
    pub op: KernelOp,
}

#[derive(Clone, Copy)]
pub(super) struct StagedArray {
    pub slot: u16,
    pub elem: ElemKind,
    pub ref_local: u32,
    pub len_local: u32,
    pub mem_base_local: u32,
    pub written: bool,
}

pub(super) struct StagedLoop {
    pub exit_block: usize,
    pub active_local: u32,
    pub arrays: Vec<StagedArray>,
}

impl StagedLoop {
    pub(super) fn find(&self, slot: u16) -> Option<StagedArray> {
        self.arrays.iter().copied().find(|a| a.slot == slot)
    }

    pub(super) fn emit_flush<R: Read + Seek>(
        &self,
        link: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        if !self.arrays.iter().any(|a| a.written) {
            return;
        }
        let stage_out = link.import(Import::StageArrayFromMemory);
        code.extend([W::LocalGet(self.active_local), W::If(BlockType::Empty)]);
        for a in &self.arrays {
            if a.written {
                code.extend([
                    W::LocalGet(a.ref_local),
                    W::RefAsNonNull,
                    W::I32Const(0),
                    W::LocalGet(a.len_local),
                    W::LocalGet(a.mem_base_local),
                    W::I32Const(a.elem.code()),
                    W::Call(stage_out),
                ]);
            }
        }
        code.push(W::End);
    }
}

fn match_iadd(op: &Op) -> bool {
    matches!(
        op,
        Op::Numeric {
            left: Value::Int,
            right: Some(Value::Int),
            output: Value::Int,
            instructions,
        } if matches!(instructions.as_slice(), [W::I32Add])
    )
}

fn match_binop(op: &Op, elem: ElemKind) -> Option<BinOp> {
    let Op::Numeric {
        left,
        right: Some(right),
        output,
        instructions,
    } = op
    else {
        return None;
    };
    let expected = elem.value();
    if *left != expected || *right != expected || *output != expected {
        return None;
    }
    match (elem, instructions.as_slice()) {
        (ElemKind::Double, [W::F64Add])
        | (ElemKind::Float, [W::F32Add])
        | (ElemKind::Int, [W::I32Add]) => Some(BinOp::Add),
        (ElemKind::Double, [W::F64Sub])
        | (ElemKind::Float, [W::F32Sub])
        | (ElemKind::Int, [W::I32Sub]) => Some(BinOp::Sub),
        (ElemKind::Double, [W::F64Mul])
        | (ElemKind::Float, [W::F32Mul])
        | (ElemKind::Int, [W::I32Mul]) => Some(BinOp::Mul),
        _ => None,
    }
}

fn parse_array_idx(ops: &[(usize, Op)], idx_slot: u16) -> Option<(ArrayIdx, &[(usize, Op)])> {
    if let [(_, Op::Load(Value::Ref(_), arr)), (_, Op::Load(Value::Int, b)), (_, Op::Load(Value::Int, j)), (_, add), rest @ ..] =
        ops
        && match_iadd(add)
    {
        if *j == idx_slot && *b != idx_slot {
            return Some((
                ArrayIdx {
                    array_slot: *arr,
                    base_slot: Some(*b),
                },
                rest,
            ));
        }
        if *b == idx_slot && *j != idx_slot {
            return Some((
                ArrayIdx {
                    array_slot: *arr,
                    base_slot: Some(*j),
                },
                rest,
            ));
        }
    }
    if let [(_, Op::Load(Value::Ref(_), arr)), (_, Op::Load(Value::Int, j)), rest @ ..] = ops
        && *j == idx_slot
    {
        return Some((
            ArrayIdx {
                array_slot: *arr,
                base_slot: None,
            },
            rest,
        ));
    }
    None
}

impl InnerKernel {
    /// Detect a vectorizable 2-block counted loop `for (int j = ...; j < limit; j++)`
    /// where `header` tests `j < limit` (or `j <= limit`) and `tail == header + 1`
    /// runs the straight-line element-wise body.
    pub(super) fn detect(
        instructions: &[(usize, Op)],
        starts: &[usize],
        leaders: &[usize],
        labels: &BTreeMap<usize, u32>,
        header: usize,
        tail: usize,
    ) -> Option<Self> {
        if tail != header + 1 || tail + 1 >= starts.len() {
            return None;
        }
        let exit_offset = leaders[tail + 1];
        let header_ops = &instructions[starts[header]..starts[tail]];
        let (idx_slot, limit, inclusive) = match header_ops {
            [
                (_, Op::Load(Value::Int, j)),
                (_, Op::Constant(Number::Int(n))),
                (
                    _,
                    Op::Branch {
                        target,
                        comparison:
                            Comparison::Int {
                                instruction,
                                unary: false,
                            },
                    },
                ),
            ] if *target == exit_offset && labels.get(target) == Some(&(tail as u32 + 1)) => {
                let inclusive = match instruction {
                    W::I32GeS => false,
                    W::I32GtS => true,
                    _ => return None,
                };
                (*j, Limit::Const(*n), inclusive)
            }
            [
                (_, Op::Load(Value::Int, j)),
                (_, Op::Load(Value::Int, lim)),
                (
                    _,
                    Op::Branch {
                        target,
                        comparison:
                            Comparison::Int {
                                instruction,
                                unary: false,
                            },
                    },
                ),
            ] if *lim != *j
                && *target == exit_offset
                && labels.get(target) == Some(&(tail as u32 + 1)) =>
            {
                let inclusive = match instruction {
                    W::I32GeS => false,
                    W::I32GtS => true,
                    _ => return None,
                };
                (*j, Limit::Local(*lim), inclusive)
            }
            [
                (_, Op::Load(Value::Int, j)),
                (_, Op::Load(Value::Ref(_), arr)),
                (_, Op::ArrayLength),
                (
                    _,
                    Op::Branch {
                        target,
                        comparison:
                            Comparison::Int {
                                instruction,
                                unary: false,
                            },
                    },
                ),
            ] if *target == exit_offset && labels.get(target) == Some(&(tail as u32 + 1)) => {
                let inclusive = match instruction {
                    W::I32GeS => false,
                    W::I32GtS => true,
                    _ => return None,
                };
                (*j, Limit::ArrayLen(*arr), inclusive)
            }
            _ => return None,
        };

        let body_end = starts.get(tail + 1).copied().unwrap_or(instructions.len());
        let body = &instructions[starts[tail]..body_end];
        if body.len() < 6 {
            return None;
        }
        let [core @ .., (_, Op::Increment(inc_slot, 1)), (_, Op::Jump(back))] = body else {
            return None;
        };
        if *inc_slot != idx_slot || *back != leaders[header] {
            return None;
        }

        let (dst, rest) = parse_array_idx(core, idx_slot)?;

        // Pattern group 1: in-place `dup2; *aload; ...; *astore`
        if let [
            (_, Op::Duplicate { width: 2, beneath: 0 }),
            (_, Op::ArrayAccess { element, write: false }),
            rest @ ..,
            (_, Op::ArrayAccess { element: write_elem, write: true }),
        ] = rest
            && element == write_elem
            && let Some(elem) = ElemKind::from_element(*element)
        {
            let expected_val = elem.value();
            // 1a: `alpha * b[bIdx] (+|-)`
            if let [(_, Op::Load(val, alpha)), after_alpha @ ..] = rest
                && *val == expected_val
                && (*val != Value::Int || *alpha != idx_slot)
                && let Some((src, after_src)) = parse_array_idx(after_alpha, idx_slot)
                && let [
                    (_, Op::ArrayAccess { element: src_elem, write: false }),
                    (_, mul_op),
                    (_, add_op),
                ] = after_src
                && src_elem == element
                && match_binop(mul_op, elem) == Some(BinOp::Mul)
                && let Some(op @ (BinOp::Add | BinOp::Sub)) = match_binop(add_op, elem)
            {
                return Some(Self {
                    idx_slot,
                    limit,
                    inclusive,
                    elem,
                    op: KernelOp::Axpy {
                        dst,
                        src,
                        alpha_slot: *alpha,
                        op,
                    },
                });
            }
            // 1b: `b[bIdx] * alpha (+|-)`
            if let Some((src, after_src)) = parse_array_idx(rest, idx_slot)
                && let [
                    (_, Op::ArrayAccess { element: src_elem, write: false }),
                    (_, Op::Load(val, alpha)),
                    (_, mul_op),
                    (_, add_op),
                ] = after_src
                && src_elem == element
                && *val == expected_val
                && (*val != Value::Int || *alpha != idx_slot)
                && match_binop(mul_op, elem) == Some(BinOp::Mul)
                && let Some(op @ (BinOp::Add | BinOp::Sub)) = match_binop(add_op, elem)
            {
                return Some(Self {
                    idx_slot,
                    limit,
                    inclusive,
                    elem,
                    op: KernelOp::Axpy {
                        dst,
                        src,
                        alpha_slot: *alpha,
                        op,
                    },
                });
            }
            // 1c: `b[bIdx] (+|-|*)`
            if let Some((src, after_src)) = parse_array_idx(rest, idx_slot)
                && let [
                    (_, Op::ArrayAccess { element: src_elem, write: false }),
                    (_, bin_op),
                ] = after_src
                && src_elem == element
                && let Some(op) = match_binop(bin_op, elem)
            {
                return Some(Self {
                    idx_slot,
                    limit,
                    inclusive,
                    elem,
                    op: KernelOp::InPlaceBin { dst, src, op },
                });
            }
            // 1d: `alpha (+|-|*)`
            if let [(_, Op::Load(val, alpha)), (_, bin_op)] = rest
                && *val == expected_val
                && (*val != Value::Int || *alpha != idx_slot)
                && let Some(op) = match_binop(bin_op, elem)
            {
                return Some(Self {
                    idx_slot,
                    limit,
                    inclusive,
                    elem,
                    op: KernelOp::InPlaceScalar {
                        dst,
                        alpha_slot: *alpha,
                        op,
                    },
                });
            }
        }

        // Pattern group 2: `c[cIdx] = a[aIdx] (+|-|*) b[bIdx]`
        if let Some((lhs, after_lhs)) = parse_array_idx(rest, idx_slot)
            && let [(_, Op::ArrayAccess { element: lhs_elem, write: false }), after_lhs_load @ ..] =
                after_lhs
            && let Some(elem) = ElemKind::from_element(*lhs_elem)
            && let Some((rhs, after_rhs)) = parse_array_idx(after_lhs_load, idx_slot)
            && let [
                (_, Op::ArrayAccess { element: rhs_elem, write: false }),
                (_, bin_op),
                (_, Op::ArrayAccess { element: dst_elem, write: true }),
            ] = after_rhs
            && rhs_elem == lhs_elem
            && dst_elem == lhs_elem
            && let Some(op) = match_binop(bin_op, elem)
        {
            return Some(Self {
                idx_slot,
                limit,
                inclusive,
                elem,
                op: KernelOp::Bin { dst, lhs, rhs, op },
            });
        }

        None
    }

    fn array_slots(self) -> Vec<u16> {
        let mut slots = Vec::with_capacity(3);
        match self.op {
            KernelOp::Axpy { dst, src, .. } | KernelOp::InPlaceBin { dst, src, .. } => {
                slots.push(dst.array_slot);
                slots.push(src.array_slot);
            }
            KernelOp::InPlaceScalar { dst, .. } => {
                slots.push(dst.array_slot);
            }
            KernelOp::Bin { dst, lhs, rhs, .. } => {
                slots.push(dst.array_slot);
                slots.push(lhs.array_slot);
                slots.push(rhs.array_slot);
            }
        }
        if let Limit::ArrayLen(arr) = self.limit {
            slots.push(arr);
        }
        slots
    }

    fn all_hoisted_matching<R: Read + Seek>(
        self,
        frame: &Frame,
        hoisted: &BTreeMap<u16, (structured::HoistedArray, usize)>,
        link: &Linker<R>,
    ) -> bool {
        let check_elem = |slot: u16| -> bool {
            if !hoisted.contains_key(&slot) {
                return false;
            }
            let Some(Some(Value::Ref(class))) = frame.locals.get(usize::from(slot)) else {
                return false;
            };
            link.classes
                .component(*class)
                .and_then(ElemKind::from_component)
                == Some(self.elem)
        };
        match self.op {
            KernelOp::Axpy { dst, src, .. } | KernelOp::InPlaceBin { dst, src, .. } => {
                if !check_elem(dst.array_slot) || !check_elem(src.array_slot) {
                    return false;
                }
            }
            KernelOp::InPlaceScalar { dst, .. } => {
                if !check_elem(dst.array_slot) {
                    return false;
                }
            }
            KernelOp::Bin { dst, lhs, rhs, .. } => {
                if !check_elem(dst.array_slot)
                    || !check_elem(lhs.array_slot)
                    || !check_elem(rhs.array_slot)
                {
                    return false;
                }
            }
        }
        if let Limit::ArrayLen(arr) = self.limit
            && !hoisted.contains_key(&arr)
        {
            return false;
        }
        true
    }
}

/// Analyze an outer structured loop `(block, tail)` for whole-nest linear-memory staging.
/// Returns `Some(StagedLoop)` and emits the preheader staging code if eligible.
#[allow(clippy::too_many_arguments)]
pub(super) fn try_stage_outer_loop<R: Read + Seek>(
    block: usize,
    tail: usize,
    instructions: &[(usize, Op)],
    starts: &[usize],
    leaders: &[usize],
    labels: &BTreeMap<usize, u32>,
    frames: &BTreeMap<usize, Frame>,
    frame: &Frame,
    structured: &structured::Emitter,
    hoisted_arrays: &BTreeMap<u16, (structured::HoistedArray, usize)>,
    locals: &mut Locals,
    link: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Option<StagedLoop> {
    if tail + 1 >= starts.len() || crate::wasm::split::enabled() {
        return None;
    }
    let exit_block = tail + 1;
    // Require empty operand stack at the loop exit so flushing on entry to `exit_block`
    // sees a clean Wasm operand stack.
    if frames
        .get(&leaders[exit_block])
        .is_some_and(|f| !f.stack.is_empty())
    {
        return None;
    }

    // At a merge, a reference carried on the operand stack can lose its
    // local origin. A scalar access would then bypass the staged copy.
    if leaders[block..=tail].iter().any(|pc| {
        frames.get(pc).is_some_and(|f| {
            f.stack.iter().any(|v| matches!(v, Value::Ref(_) | Value::Null))
        })
    }) {
        return None;
    }

    // Must contain at least one inner `InnerKernel` strictly inside `(block + 1)..=tail`.
    let mut has_inner_kernel = false;
    for sub in (block + 1)..=tail {
        if let Some(sub_tail) = structured.loop_tail(sub)
            && sub_tail <= tail
            && let Some(kernel) =
                InnerKernel::detect(instructions, starts, leaders, labels, sub, sub_tail)
            && kernel
                .array_slots()
                .iter()
                .all(|s| hoisted_arrays.contains_key(s))
        {
            has_inner_kernel = true;
            break;
        }
    }
    if !has_inner_kernel {
        return None;
    }

    // Verify the entire outer loop nest is pure numeric array code with a single exit at `exit_block`.
    let loop_start = starts[block];
    let loop_end = starts.get(tail + 1).copied().unwrap_or(instructions.len());
    let loop_ops = &instructions[loop_start..loop_end];
    let mut read_slots = BTreeSet::new();
    let mut written_slots = BTreeSet::new();
    let mut last_ref_load: Option<u16> = None;
    for (_, op) in loop_ops {
        match op {
            Op::Call { .. }
            | Op::InvokeDynamic(_)
            | Op::New { .. }
            | Op::NewArray(_)
            | Op::NewReferenceArray { .. }
            | Op::MultiArray { .. }
            | Op::Field { .. }
            | Op::Cast { .. }
            // Division and remainder can throw before the normal write-back.
            | Op::Divide { .. }
            | Op::Throw
            | Op::Monitor(_)
            | Op::Return(_)
            | Op::Switch(_)
            | Op::Jsr { .. }
            | Op::Ret(_)
            | Op::EnterSubroutine { .. }
            | Op::Store(Value::Ref(_), _)
            | Op::ArrayAccess {
                element: Element::Reference,
                ..
            } => return None,
            Op::Jump(target) | Op::Branch { target, .. } => {
                let target_block = *labels.get(target)? as usize;
                if target_block < block || target_block > exit_block {
                    return None;
                }
            }
            Op::Load(Value::Ref(_), slot) => {
                read_slots.insert(*slot);
                last_ref_load = Some(*slot);
            }
            Op::ArrayAccess { write: true, .. } => {
                // Track conservatively: mark any hoisted array with matching element type as written.
                if let Some(slot) = last_ref_load {
                    written_slots.insert(slot);
                }
            }
            _ => {}
        }
    }

    // Also inspect all `InnerKernel`s inside `block..=tail` to mark their exact `dst` slots written,
    // and conservatively mark any hoisted slot whose element type appears in a `write: true` op.
    let mut written_elems = BTreeSet::new();
    for (_, op) in loop_ops {
        if let Op::ArrayAccess {
            element,
            write: true,
        } = *op
            && let Some(kind) = ElemKind::from_element(element)
        {
            written_elems.insert(kind as u8);
        }
    }

    let mut staged_arrays = Vec::new();
    for slot in read_slots {
        // An unstaged reference might alias a staged array or throw on
        // null before the writes from earlier iterations have been flushed.
        let &(hoisted, _) = hoisted_arrays.get(&slot)?;
        let Some(Some(Value::Ref(class))) = frame.locals.get(usize::from(slot)) else {
            continue;
        };
        let Some(elem) = link
            .classes
            .component(*class)
            .and_then(ElemKind::from_component)
        else {
            continue;
        };
        let written = written_slots.contains(&slot) || written_elems.contains(&(elem as u8));
        staged_arrays.push(StagedArray {
            slot,
            elem,
            ref_local: hoisted.ref_local,
            len_local: hoisted.len_local,
            mem_base_local: locals.fresh_i32(),
            written,
        });
    }
    if staged_arrays.is_empty() || !link.request_scratch_memory() {
        return None;
    }

    let active_local = locals.fresh_i32();
    let total_local = locals.fresh_i32();
    let pages_local = locals.fresh_i32();
    let stage_in = link.import(Import::StageArrayToMemory);

    // Compute aligned linear-memory byte layout and verify size + no writable aliasing.
    code.extend([
        W::I32Const(1),
        W::LocalSet(active_local),
        W::I32Const(0),
        W::LocalSet(total_local),
    ]);
    for a in &staged_arrays {
        let max_elems = MAX_STAGE_BYTES / a.elem.elem_size();
        code.extend([
            W::LocalGet(total_local),
            W::LocalSet(a.mem_base_local),
            W::LocalGet(a.len_local),
            W::I32Const(max_elems),
            W::I32GtU,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::LocalSet(active_local),
            W::Else,
            W::LocalGet(total_local),
            W::LocalGet(a.len_local),
            W::I32Const(a.elem.shift()),
            W::I32Shl,
            W::I32Add,
            W::I32Const(15),
            W::I32Add,
            W::I32Const(!15),
            W::I32And,
            W::LocalTee(total_local),
            W::I32Const(MAX_STAGE_BYTES),
            W::I32GtU,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::LocalSet(active_local),
            W::End,
            W::End,
        ]);
    }
    // Check that no writable staged array aliases any other staged array.
    for (i, a) in staged_arrays.iter().enumerate() {
        if !a.written {
            continue;
        }
        for (j, b) in staged_arrays.iter().enumerate() {
            if i == j {
                continue;
            }
            code.extend([
                W::LocalGet(a.ref_local),
                W::LocalGet(b.ref_local),
                W::RefEq,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::LocalSet(active_local),
                W::End,
            ]);
        }
    }
    // Ensure scratch linear memory has enough pages, then bulk-stage all arrays in.
    code.extend([
        W::LocalGet(active_local),
        W::If(BlockType::Empty),
        W::LocalGet(total_local),
        W::I32Const(65535),
        W::I32Add,
        W::I32Const(16),
        W::I32ShrU,
        W::LocalTee(pages_local),
        W::MemorySize(0),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::LocalGet(pages_local),
        W::MemorySize(0),
        W::I32Sub,
        W::MemoryGrow(0),
        W::I32Const(-1),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::LocalSet(active_local),
        W::End,
        W::End,
        W::LocalGet(active_local),
        W::If(BlockType::Empty),
    ]);
    for a in &staged_arrays {
        code.extend([
            W::LocalGet(a.ref_local),
            W::RefAsNonNull,
            W::I32Const(0),
            W::LocalGet(a.len_local),
            W::LocalGet(a.mem_base_local),
            W::I32Const(a.elem.code()),
            W::Call(stage_in),
        ]);
    }
    code.extend([W::End, W::End]);

    Some(StagedLoop {
        exit_block,
        active_local,
        arrays: staged_arrays,
    })
}

/// Leave a success flag on the stack. Only called after bounds and alias checks.
pub(super) fn parallel_int<R: Read + Seek>(
    link: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
    ticket: u32,
    count: u32,
    op: BinOp,
    operands: impl FnOnce(&mut Vec<W<'static>>),
) {
    use crate::wasm::archive_runtime::parallel_int as abi;
    code.extend([
        W::LocalGet(count),
        W::I32Const((2 * abi::GRAIN) as i32),
        W::I32GeU,
        W::If(BlockType::Result(ValType::I32)),
        W::Call(link.single_threaded_scan()),
        W::If(BlockType::Result(ValType::I32)),
    ]);
    operands(code);
    code.extend([
        W::LocalGet(count),
        W::I32Const(match op {
            BinOp::Add => abi::ADD,
            BinOp::Sub => abi::SUB,
            BinOp::Mul => abi::MUL,
        }),
        W::Call(link.import(Import::TimedParallelIntArray)),
        W::Else,
        W::I32Const(0),
        W::End,
        W::Else,
        W::I32Const(0),
        W::End,
    ]);
    super::array_loop::committed(ticket, code);
}

/// Emit a preheader `v128` SIMD fast path for an `InnerKernel` right before its `W::Loop`.
/// When the fast path runs, it advances `idx_slot` to `end_excl` so the immediately
/// following scalar loop header exits in a single check. If any precondition fails
/// (OOB, overflow, alias, or small standalone count), `idx_slot` is untouched and
/// the original scalar loop executes with exact JVM semantics.
#[allow(clippy::too_many_arguments)]
pub(super) fn try_emit_inner_kernel<R: Read + Seek>(
    block: usize,
    tail: usize,
    instructions: &[(usize, Op)],
    starts: &[usize],
    leaders: &[usize],
    labels: &BTreeMap<usize, u32>,
    frame: &Frame,
    hoisted_arrays: &BTreeMap<u16, (structured::HoistedArray, usize)>,
    staged_loop: Option<&StagedLoop>,
    locals: &mut Locals,
    link: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if !frame.stack.is_empty() || crate::wasm::split::enabled() {
        return;
    }
    let Some(kernel) = InnerKernel::detect(instructions, starts, leaders, labels, block, tail)
    else {
        return;
    };
    if !kernel.all_hoisted_matching(frame, hoisted_arrays, link) {
        return;
    }

    // Never overwrite an outer loop's scratch memory with a standalone
    // kernel. The limit array is read only for its length.
    let use_outer_stage = staged_loop.is_some();
    if let Some(stage) = staged_loop {
        let in_stage = |idx: ArrayIdx| stage.find(idx.array_slot).is_some();
        let complete = match kernel.op {
            KernelOp::Axpy { dst, src, .. } | KernelOp::InPlaceBin { dst, src, .. } => {
                in_stage(dst) && in_stage(src)
            }
            KernelOp::InPlaceScalar { dst, .. } => in_stage(dst),
            KernelOp::Bin { dst, lhs, rhs, .. } => in_stage(dst) && in_stage(lhs) && in_stage(rhs),
        };
        if !complete {
            return;
        }
    } else if !link.request_scratch_memory() {
        return;
    }

    let elem = kernel.elem;
    let j_local = locals.index(Location::Java(kernel.idx_slot), Value::Int);
    let end_local = locals.fresh_i32();
    let count_local = locals.fresh_i32();
    let ok_local = locals.fresh_i32();

    // Start fast-path guard.
    code.extend([W::I32Const(1), W::LocalSet(ok_local)]);
    if use_outer_stage {
        let active = staged_loop.unwrap().active_local;
        code.extend([W::LocalGet(active), W::LocalSet(ok_local)]);
    }

    // Compute `end_excl` and check `j < end_excl`.
    match kernel.limit {
        Limit::Const(n) => code.push(W::I32Const(n)),
        Limit::Local(slot) => {
            code.push(W::LocalGet(locals.index(Location::Java(slot), Value::Int)))
        }
        Limit::ArrayLen(arr_slot) => {
            let h = hoisted_arrays[&arr_slot].0;
            code.push(W::LocalGet(h.len_local));
        }
    }
    if kernel.inclusive {
        code.extend([
            W::LocalTee(end_local),
            W::I32Const(i32::MAX),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::LocalSet(ok_local),
            W::Else,
            W::LocalGet(end_local),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(end_local),
            W::End,
        ]);
    } else {
        code.push(W::LocalSet(end_local));
    }

    // Check `j < end_excl` (and for standalone mode, `count >= STANDALONE_MIN_ELEMENTS`).
    code.extend([
        W::LocalGet(j_local),
        W::LocalGet(end_local),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::LocalSet(ok_local),
        W::Else,
        W::LocalGet(end_local),
        W::LocalGet(j_local),
        W::I32Sub,
        W::LocalTee(count_local),
        W::I32Const(if use_outer_stage {
            1
        } else {
            STANDALONE_MIN_ELEMENTS
        }),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::LocalSet(ok_local),
        W::End,
        W::End,
    ]);

    // Helper: check `0 <= base + j && base + end_excl <= arr_len` using i64 (overflow-free),
    // and store `start_idx = base + j` into a fresh i32 local.
    let mut emit_range_check = |idx: ArrayIdx, code: &mut Vec<W<'static>>| -> u32 {
        let start_local = locals.fresh_i32();
        let len_local = hoisted_arrays[&idx.array_slot].0.len_local;
        if let Some(base_slot) = idx.base_slot {
            let base_local = locals.index(Location::Java(base_slot), Value::Int);
            code.extend([
                W::LocalGet(base_local),
                W::I64ExtendI32S,
                W::LocalGet(j_local),
                W::I64ExtendI32S,
                W::I64Add,
                W::I64Const(0),
                W::I64LtS,
                W::LocalGet(base_local),
                W::I64ExtendI32S,
                W::LocalGet(end_local),
                W::I64ExtendI32S,
                W::I64Add,
                W::LocalGet(len_local),
                W::I64ExtendI32U,
                W::I64GtS,
                W::I32Or,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::LocalSet(ok_local),
                W::End,
                W::LocalGet(base_local),
                W::LocalGet(j_local),
                W::I32Add,
                W::LocalSet(start_local),
            ]);
        } else {
            code.extend([
                W::LocalGet(j_local),
                W::I32Const(0),
                W::I32LtS,
                W::LocalGet(end_local),
                W::LocalGet(len_local),
                W::I32GtU,
                W::I32Or,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::LocalSet(ok_local),
                W::End,
                W::LocalGet(j_local),
                W::LocalSet(start_local),
            ]);
        }
        start_local
    };

    // Staging checks distinct slots only. Two ranges of the same slot may
    // overlap with a displacement, so check those even in a staged loop.
    let emit_alias_check = |dst_ref: u32,
                            dst_start: u32,
                            other_ref: u32,
                            other_start: u32,
                            code: &mut Vec<W<'static>>| {
        code.extend([
            W::LocalGet(dst_ref),
            W::LocalGet(other_ref),
            W::RefEq,
            W::If(BlockType::Empty),
            W::LocalGet(dst_start),
            W::LocalGet(other_start),
            W::I32Ne,
            W::LocalGet(dst_start),
            W::LocalGet(count_local),
            W::I32Add,
            W::LocalGet(other_start),
            W::I32GtS,
            W::I32And,
            W::LocalGet(other_start),
            W::LocalGet(count_local),
            W::I32Add,
            W::LocalGet(dst_start),
            W::I32GtS,
            W::I32And,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::LocalSet(ok_local),
            W::End,
            W::End,
        ]);
    };

    match kernel.op {
        KernelOp::Axpy {
            dst,
            src,
            alpha_slot,
            op,
        } => {
            let dst_start = emit_range_check(dst, code);
            let src_start = emit_range_check(src, code);
            let dst_h = hoisted_arrays[&dst.array_slot].0;
            let src_h = hoisted_arrays[&src.array_slot].0;
            if !use_outer_stage || dst.array_slot == src.array_slot {
                emit_alias_check(dst_h.ref_local, dst_start, src_h.ref_local, src_start, code);
            }
            let alpha_local = locals.index(Location::Java(alpha_slot), elem.value());
            let v_alpha = locals.fresh_v128();
            let dst_ptr = locals.fresh_i32();
            let src_ptr = locals.fresh_i32();
            let rem = locals.fresh_i32();

            code.extend([
                W::LocalGet(ok_local),
                W::If(BlockType::Empty),
                W::LocalGet(alpha_local),
                elem.splat(),
                W::LocalSet(v_alpha),
            ]);
            if use_outer_stage {
                let staged = staged_loop.unwrap();
                let dst_mem = staged.find(dst.array_slot).unwrap().mem_base_local;
                let src_mem = staged.find(src.array_slot).unwrap().mem_base_local;
                code.extend([
                    W::LocalGet(dst_mem),
                    W::LocalGet(dst_start),
                    W::I32Const(elem.shift()),
                    W::I32Shl,
                    W::I32Add,
                    W::LocalSet(dst_ptr),
                    W::LocalGet(src_mem),
                    W::LocalGet(src_start),
                    W::I32Const(elem.shift()),
                    W::I32Shl,
                    W::I32Add,
                    W::LocalSet(src_ptr),
                    W::LocalGet(count_local),
                    W::LocalSet(rem),
                ]);
                emit_v128_axpy(elem, op, dst_ptr, src_ptr, v_alpha, alpha_local, rem, code);
            } else {
                let stage_in = link.import(Import::StageArrayToMemory);
                let stage_out = link.import(Import::StageArrayFromMemory);
                let done = locals.fresh_i32();
                let tile = locals.fresh_i32();
                let tile_cap = elem.tile_elements();
                code.extend([
                    W::I32Const(0),
                    W::LocalSet(done),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(done),
                    W::LocalGet(count_local),
                    W::I32GeS,
                    W::BrIf(1),
                    W::LocalGet(count_local),
                    W::LocalGet(done),
                    W::I32Sub,
                    W::LocalTee(tile),
                    W::I32Const(tile_cap),
                    W::I32GtS,
                    W::If(BlockType::Empty),
                    W::I32Const(tile_cap),
                    W::LocalSet(tile),
                    W::End,
                    // Stage dst -> [0..), src -> [TILE_BYTES..)
                    W::LocalGet(dst_h.ref_local),
                    W::RefAsNonNull,
                    W::LocalGet(dst_start),
                    W::LocalGet(done),
                    W::I32Add,
                    W::LocalGet(tile),
                    W::I32Const(0),
                    W::I32Const(elem.code()),
                    W::Call(stage_in),
                    W::LocalGet(src_h.ref_local),
                    W::RefAsNonNull,
                    W::LocalGet(src_start),
                    W::LocalGet(done),
                    W::I32Add,
                    W::LocalGet(tile),
                    W::I32Const(TILE_BYTES),
                    W::I32Const(elem.code()),
                    W::Call(stage_in),
                    W::I32Const(0),
                    W::LocalSet(dst_ptr),
                    W::I32Const(TILE_BYTES),
                    W::LocalSet(src_ptr),
                    W::LocalGet(tile),
                    W::LocalSet(rem),
                ]);
                emit_v128_axpy(elem, op, dst_ptr, src_ptr, v_alpha, alpha_local, rem, code);
                code.extend([
                    W::LocalGet(dst_h.ref_local),
                    W::RefAsNonNull,
                    W::LocalGet(dst_start),
                    W::LocalGet(done),
                    W::I32Add,
                    W::LocalGet(tile),
                    W::I32Const(0),
                    W::I32Const(elem.code()),
                    W::Call(stage_out),
                    W::LocalGet(done),
                    W::LocalGet(tile),
                    W::I32Add,
                    W::LocalSet(done),
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
            }
            code.extend([
                W::LocalGet(end_local),
                W::LocalSet(j_local),
                W::End,
            ]);
        }
        KernelOp::InPlaceBin { dst, src, op } => {
            let dst_start = emit_range_check(dst, code);
            let src_start = emit_range_check(src, code);
            let dst_h = hoisted_arrays[&dst.array_slot].0;
            let src_h = hoisted_arrays[&src.array_slot].0;
            if !use_outer_stage || dst.array_slot == src.array_slot {
                emit_alias_check(dst_h.ref_local, dst_start, src_h.ref_local, src_start, code);
            }
            let dst_ptr = locals.fresh_i32();
            let src_ptr = locals.fresh_i32();
            let rem = locals.fresh_i32();
            code.extend([W::LocalGet(ok_local), W::If(BlockType::Empty)]);
            if use_outer_stage {
                let staged = staged_loop.unwrap();
                let dst_mem = staged.find(dst.array_slot).unwrap().mem_base_local;
                let src_mem = staged.find(src.array_slot).unwrap().mem_base_local;
                code.extend([
                    W::LocalGet(dst_mem),
                    W::LocalGet(dst_start),
                    W::I32Const(elem.shift()),
                    W::I32Shl,
                    W::I32Add,
                    W::LocalSet(dst_ptr),
                    W::LocalGet(src_mem),
                    W::LocalGet(src_start),
                    W::I32Const(elem.shift()),
                    W::I32Shl,
                    W::I32Add,
                    W::LocalSet(src_ptr),
                    W::LocalGet(count_local),
                    W::LocalSet(rem),
                ]);
                emit_v128_bin(elem, op, dst_ptr, dst_ptr, src_ptr, rem, true, code);
            } else {
                let ticket = (elem == ElemKind::Int).then(|| locals.fresh_i32());
                if let Some(ticket) = ticket {
                    parallel_int(link, code, ticket, count_local, op, |code| {
                        for (array, start) in [
                            (dst_h.ref_local, dst_start),
                            (dst_h.ref_local, dst_start),
                            (src_h.ref_local, src_start),
                        ] {
                            code.extend([W::LocalGet(array), W::RefAsNonNull, W::LocalGet(start)]);
                        }
                    });
                    // Keep the existing tiled kernel if the host declined.
                    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                }
                let stage_in = link.import(Import::StageArrayToMemory);
                let stage_out = link.import(Import::StageArrayFromMemory);
                let done = locals.fresh_i32();
                let tile = locals.fresh_i32();
                let tile_cap = elem.tile_elements();
                code.extend([
                    W::I32Const(0),
                    W::LocalSet(done),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(done),
                    W::LocalGet(count_local),
                    W::I32GeS,
                    W::BrIf(1),
                    W::LocalGet(count_local),
                    W::LocalGet(done),
                    W::I32Sub,
                    W::LocalTee(tile),
                    W::I32Const(tile_cap),
                    W::I32GtS,
                    W::If(BlockType::Empty),
                    W::I32Const(tile_cap),
                    W::LocalSet(tile),
                    W::End,
                    W::LocalGet(dst_h.ref_local),
                    W::RefAsNonNull,
                    W::LocalGet(dst_start),
                    W::LocalGet(done),
                    W::I32Add,
                    W::LocalGet(tile),
                    W::I32Const(0),
                    W::I32Const(elem.code()),
                    W::Call(stage_in),
                    W::LocalGet(src_h.ref_local),
                    W::RefAsNonNull,
                    W::LocalGet(src_start),
                    W::LocalGet(done),
                    W::I32Add,
                    W::LocalGet(tile),
                    W::I32Const(TILE_BYTES),
                    W::I32Const(elem.code()),
                    W::Call(stage_in),
                    W::I32Const(0),
                    W::LocalSet(dst_ptr),
                    W::I32Const(TILE_BYTES),
                    W::LocalSet(src_ptr),
                    W::LocalGet(tile),
                    W::LocalSet(rem),
                ]);
                emit_v128_bin(elem, op, dst_ptr, dst_ptr, src_ptr, rem, true, code);
                code.extend([
                    W::LocalGet(dst_h.ref_local),
                    W::RefAsNonNull,
                    W::LocalGet(dst_start),
                    W::LocalGet(done),
                    W::I32Add,
                    W::LocalGet(tile),
                    W::I32Const(0),
                    W::I32Const(elem.code()),
                    W::Call(stage_out),
                    W::LocalGet(done),
                    W::LocalGet(tile),
                    W::I32Add,
                    W::LocalSet(done),
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
                if let Some(ticket) = ticket {
                    code.push(W::End);
                    super::array_loop::finish(link, ticket, code);
                }
            }
            code.extend([W::LocalGet(end_local), W::LocalSet(j_local), W::End]);
        }
        KernelOp::InPlaceScalar {
            dst,
            alpha_slot,
            op,
        } => {
            let dst_start = emit_range_check(dst, code);
            let dst_h = hoisted_arrays[&dst.array_slot].0;
            let alpha_local = locals.index(Location::Java(alpha_slot), elem.value());
            let v_alpha = locals.fresh_v128();
            let dst_ptr = locals.fresh_i32();
            let rem = locals.fresh_i32();
            code.extend([
                W::LocalGet(ok_local),
                W::If(BlockType::Empty),
                W::LocalGet(alpha_local),
                elem.splat(),
                W::LocalSet(v_alpha),
            ]);
            if use_outer_stage {
                let dst_mem = staged_loop
                    .unwrap()
                    .find(dst.array_slot)
                    .unwrap()
                    .mem_base_local;
                code.extend([
                    W::LocalGet(dst_mem),
                    W::LocalGet(dst_start),
                    W::I32Const(elem.shift()),
                    W::I32Shl,
                    W::I32Add,
                    W::LocalSet(dst_ptr),
                    W::LocalGet(count_local),
                    W::LocalSet(rem),
                ]);
                emit_v128_scalar(elem, op, dst_ptr, v_alpha, alpha_local, rem, code);
            } else {
                let stage_in = link.import(Import::StageArrayToMemory);
                let stage_out = link.import(Import::StageArrayFromMemory);
                let done = locals.fresh_i32();
                let tile = locals.fresh_i32();
                let tile_cap = elem.tile_elements();
                code.extend([
                    W::I32Const(0),
                    W::LocalSet(done),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(done),
                    W::LocalGet(count_local),
                    W::I32GeS,
                    W::BrIf(1),
                    W::LocalGet(count_local),
                    W::LocalGet(done),
                    W::I32Sub,
                    W::LocalTee(tile),
                    W::I32Const(tile_cap),
                    W::I32GtS,
                    W::If(BlockType::Empty),
                    W::I32Const(tile_cap),
                    W::LocalSet(tile),
                    W::End,
                    W::LocalGet(dst_h.ref_local),
                    W::RefAsNonNull,
                    W::LocalGet(dst_start),
                    W::LocalGet(done),
                    W::I32Add,
                    W::LocalGet(tile),
                    W::I32Const(0),
                    W::I32Const(elem.code()),
                    W::Call(stage_in),
                    W::I32Const(0),
                    W::LocalSet(dst_ptr),
                    W::LocalGet(tile),
                    W::LocalSet(rem),
                ]);
                emit_v128_scalar(elem, op, dst_ptr, v_alpha, alpha_local, rem, code);
                code.extend([
                    W::LocalGet(dst_h.ref_local),
                    W::RefAsNonNull,
                    W::LocalGet(dst_start),
                    W::LocalGet(done),
                    W::I32Add,
                    W::LocalGet(tile),
                    W::I32Const(0),
                    W::I32Const(elem.code()),
                    W::Call(stage_out),
                    W::LocalGet(done),
                    W::LocalGet(tile),
                    W::I32Add,
                    W::LocalSet(done),
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
            }
            code.extend([W::LocalGet(end_local), W::LocalSet(j_local), W::End]);
        }
        KernelOp::Bin { dst, lhs, rhs, op } => {
            let dst_start = emit_range_check(dst, code);
            let lhs_start = emit_range_check(lhs, code);
            let rhs_start = emit_range_check(rhs, code);
            let dst_h = hoisted_arrays[&dst.array_slot].0;
            let lhs_h = hoisted_arrays[&lhs.array_slot].0;
            let rhs_h = hoisted_arrays[&rhs.array_slot].0;
            if !use_outer_stage || dst.array_slot == lhs.array_slot {
                emit_alias_check(dst_h.ref_local, dst_start, lhs_h.ref_local, lhs_start, code);
            }
            if !use_outer_stage || dst.array_slot == rhs.array_slot {
                emit_alias_check(dst_h.ref_local, dst_start, rhs_h.ref_local, rhs_start, code);
            }
            let dst_ptr = locals.fresh_i32();
            let lhs_ptr = locals.fresh_i32();
            let rhs_ptr = locals.fresh_i32();
            let rem = locals.fresh_i32();
            code.extend([W::LocalGet(ok_local), W::If(BlockType::Empty)]);
            if use_outer_stage {
                let staged = staged_loop.unwrap();
                let dst_mem = staged.find(dst.array_slot).unwrap().mem_base_local;
                let lhs_mem = staged.find(lhs.array_slot).unwrap().mem_base_local;
                let rhs_mem = staged.find(rhs.array_slot).unwrap().mem_base_local;
                code.extend([
                    W::LocalGet(dst_mem),
                    W::LocalGet(dst_start),
                    W::I32Const(elem.shift()),
                    W::I32Shl,
                    W::I32Add,
                    W::LocalSet(dst_ptr),
                    W::LocalGet(lhs_mem),
                    W::LocalGet(lhs_start),
                    W::I32Const(elem.shift()),
                    W::I32Shl,
                    W::I32Add,
                    W::LocalSet(lhs_ptr),
                    W::LocalGet(rhs_mem),
                    W::LocalGet(rhs_start),
                    W::I32Const(elem.shift()),
                    W::I32Shl,
                    W::I32Add,
                    W::LocalSet(rhs_ptr),
                    W::LocalGet(count_local),
                    W::LocalSet(rem),
                ]);
                emit_v128_bin(elem, op, dst_ptr, lhs_ptr, rhs_ptr, rem, false, code);
            } else {
                let ticket = (elem == ElemKind::Int).then(|| locals.fresh_i32());
                if let Some(ticket) = ticket {
                    parallel_int(link, code, ticket, count_local, op, |code| {
                        for (array, start) in [
                            (dst_h.ref_local, dst_start),
                            (lhs_h.ref_local, lhs_start),
                            (rhs_h.ref_local, rhs_start),
                        ] {
                            code.extend([W::LocalGet(array), W::RefAsNonNull, W::LocalGet(start)]);
                        }
                    });
                    // Keep the existing tiled kernel if the host declined.
                    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                }
                let stage_in = link.import(Import::StageArrayToMemory);
                let stage_out = link.import(Import::StageArrayFromMemory);
                let done = locals.fresh_i32();
                let tile = locals.fresh_i32();
                let tile_cap = elem.tile_elements();
                code.extend([
                    W::I32Const(0),
                    W::LocalSet(done),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(done),
                    W::LocalGet(count_local),
                    W::I32GeS,
                    W::BrIf(1),
                    W::LocalGet(count_local),
                    W::LocalGet(done),
                    W::I32Sub,
                    W::LocalTee(tile),
                    W::I32Const(tile_cap),
                    W::I32GtS,
                    W::If(BlockType::Empty),
                    W::I32Const(tile_cap),
                    W::LocalSet(tile),
                    W::End,
                    W::LocalGet(lhs_h.ref_local),
                    W::RefAsNonNull,
                    W::LocalGet(lhs_start),
                    W::LocalGet(done),
                    W::I32Add,
                    W::LocalGet(tile),
                    W::I32Const(TILE_BYTES),
                    W::I32Const(elem.code()),
                    W::Call(stage_in),
                    W::LocalGet(rhs_h.ref_local),
                    W::RefAsNonNull,
                    W::LocalGet(rhs_start),
                    W::LocalGet(done),
                    W::I32Add,
                    W::LocalGet(tile),
                    W::I32Const(TILE_BYTES * 2),
                    W::I32Const(elem.code()),
                    W::Call(stage_in),
                    W::I32Const(0),
                    W::LocalSet(dst_ptr),
                    W::I32Const(TILE_BYTES),
                    W::LocalSet(lhs_ptr),
                    W::I32Const(TILE_BYTES * 2),
                    W::LocalSet(rhs_ptr),
                    W::LocalGet(tile),
                    W::LocalSet(rem),
                ]);
                emit_v128_bin(elem, op, dst_ptr, lhs_ptr, rhs_ptr, rem, false, code);
                code.extend([
                    W::LocalGet(dst_h.ref_local),
                    W::RefAsNonNull,
                    W::LocalGet(dst_start),
                    W::LocalGet(done),
                    W::I32Add,
                    W::LocalGet(tile),
                    W::I32Const(0),
                    W::I32Const(elem.code()),
                    W::Call(stage_out),
                    W::LocalGet(done),
                    W::LocalGet(tile),
                    W::I32Add,
                    W::LocalSet(done),
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
                if let Some(ticket) = ticket {
                    code.push(W::End);
                    super::array_loop::finish(link, ticket, code);
                }
            }
            code.extend([W::LocalGet(end_local), W::LocalSet(j_local), W::End]);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_v128_axpy(
    elem: ElemKind,
    op: BinOp,
    dst_ptr: u32,
    src_ptr: u32,
    v_alpha: u32,
    alpha_local: u32,
    rem: u32,
    code: &mut Vec<W<'static>>,
) {
    let lanes = elem.lanes();
    let emit_vec_step = |off: u64, code: &mut Vec<W<'static>>| {
        let m = elem.mem_arg(off);
        code.extend([
            W::LocalGet(dst_ptr),
            W::LocalGet(dst_ptr),
            W::V128Load(m),
            W::LocalGet(v_alpha),
            W::LocalGet(src_ptr),
            W::V128Load(m),
            elem.vec_op(BinOp::Mul),
            elem.vec_op(op),
            W::V128Store(m),
        ]);
    };
    // 2×-unrolled v128 loop (32 bytes / iter: 4 doubles or 8 floats/ints)
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(rem),
        W::I32Const(lanes * 2),
        W::I32LtU,
        W::BrIf(1),
    ]);
    emit_vec_step(0, code);
    emit_vec_step(16, code);
    code.extend([
        W::LocalGet(dst_ptr),
        W::I32Const(32),
        W::I32Add,
        W::LocalSet(dst_ptr),
        W::LocalGet(src_ptr),
        W::I32Const(32),
        W::I32Add,
        W::LocalSet(src_ptr),
        W::LocalGet(rem),
        W::I32Const(lanes * 2),
        W::I32Sub,
        W::LocalSet(rem),
        W::Br(0),
        W::End,
        W::End,
    ]);
    // 1× v128 tail
    code.extend([
        W::LocalGet(rem),
        W::I32Const(lanes),
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    emit_vec_step(0, code);
    code.extend([
        W::LocalGet(dst_ptr),
        W::I32Const(16),
        W::I32Add,
        W::LocalSet(dst_ptr),
        W::LocalGet(src_ptr),
        W::I32Const(16),
        W::I32Add,
        W::LocalSet(src_ptr),
        W::LocalGet(rem),
        W::I32Const(lanes),
        W::I32Sub,
        W::LocalSet(rem),
        W::End,
    ]);
    // Scalar tail
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(rem),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(dst_ptr),
        W::LocalGet(dst_ptr),
        elem.scalar_load(0),
        W::LocalGet(alpha_local),
        W::LocalGet(src_ptr),
        elem.scalar_load(0),
        elem.scalar_op(BinOp::Mul),
        elem.scalar_op(op),
        elem.scalar_store(0),
        W::LocalGet(dst_ptr),
        W::I32Const(elem.elem_size()),
        W::I32Add,
        W::LocalSet(dst_ptr),
        W::LocalGet(src_ptr),
        W::I32Const(elem.elem_size()),
        W::I32Add,
        W::LocalSet(src_ptr),
        W::LocalGet(rem),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(rem),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

#[allow(clippy::too_many_arguments)]
fn emit_v128_bin(
    elem: ElemKind,
    op: BinOp,
    dst_ptr: u32,
    lhs_ptr: u32,
    rhs_ptr: u32,
    rem: u32,
    in_place: bool,
    code: &mut Vec<W<'static>>,
) {
    let lanes = elem.lanes();
    let emit_vec_step = |off: u64, code: &mut Vec<W<'static>>| {
        let m = elem.mem_arg(off);
        code.extend([
            W::LocalGet(dst_ptr),
            W::LocalGet(lhs_ptr),
            W::V128Load(m),
            W::LocalGet(rhs_ptr),
            W::V128Load(m),
            elem.vec_op(op),
            W::V128Store(m),
        ]);
    };
    let advance = |bytes: i32, code: &mut Vec<W<'static>>| {
        code.extend([
            W::LocalGet(dst_ptr),
            W::I32Const(bytes),
            W::I32Add,
            W::LocalSet(dst_ptr),
        ]);
        if !in_place {
            code.extend([
                W::LocalGet(lhs_ptr),
                W::I32Const(bytes),
                W::I32Add,
                W::LocalSet(lhs_ptr),
            ]);
        }
        code.extend([
            W::LocalGet(rhs_ptr),
            W::I32Const(bytes),
            W::I32Add,
            W::LocalSet(rhs_ptr),
        ]);
    };
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(rem),
        W::I32Const(lanes * 2),
        W::I32LtU,
        W::BrIf(1),
    ]);
    emit_vec_step(0, code);
    emit_vec_step(16, code);
    advance(32, code);
    code.extend([
        W::LocalGet(rem),
        W::I32Const(lanes * 2),
        W::I32Sub,
        W::LocalSet(rem),
        W::Br(0),
        W::End,
        W::End,
    ]);
    code.extend([
        W::LocalGet(rem),
        W::I32Const(lanes),
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    emit_vec_step(0, code);
    advance(16, code);
    code.extend([
        W::LocalGet(rem),
        W::I32Const(lanes),
        W::I32Sub,
        W::LocalSet(rem),
        W::End,
    ]);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(rem),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(dst_ptr),
        W::LocalGet(lhs_ptr),
        elem.scalar_load(0),
        W::LocalGet(rhs_ptr),
        elem.scalar_load(0),
        elem.scalar_op(op),
        elem.scalar_store(0),
    ]);
    advance(elem.elem_size(), code);
    code.extend([
        W::LocalGet(rem),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(rem),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

fn emit_v128_scalar(
    elem: ElemKind,
    op: BinOp,
    dst_ptr: u32,
    v_alpha: u32,
    alpha_local: u32,
    rem: u32,
    code: &mut Vec<W<'static>>,
) {
    let lanes = elem.lanes();
    let emit_vec_step = |off: u64, code: &mut Vec<W<'static>>| {
        let m = elem.mem_arg(off);
        code.extend([
            W::LocalGet(dst_ptr),
            W::LocalGet(dst_ptr),
            W::V128Load(m),
            W::LocalGet(v_alpha),
            elem.vec_op(op),
            W::V128Store(m),
        ]);
    };
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(rem),
        W::I32Const(lanes * 2),
        W::I32LtU,
        W::BrIf(1),
    ]);
    emit_vec_step(0, code);
    emit_vec_step(16, code);
    code.extend([
        W::LocalGet(dst_ptr),
        W::I32Const(32),
        W::I32Add,
        W::LocalSet(dst_ptr),
        W::LocalGet(rem),
        W::I32Const(lanes * 2),
        W::I32Sub,
        W::LocalSet(rem),
        W::Br(0),
        W::End,
        W::End,
    ]);
    code.extend([
        W::LocalGet(rem),
        W::I32Const(lanes),
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    emit_vec_step(0, code);
    code.extend([
        W::LocalGet(dst_ptr),
        W::I32Const(16),
        W::I32Add,
        W::LocalSet(dst_ptr),
        W::LocalGet(rem),
        W::I32Const(lanes),
        W::I32Sub,
        W::LocalSet(rem),
        W::End,
    ]);
    code.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(rem),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(dst_ptr),
        W::LocalGet(dst_ptr),
        elem.scalar_load(0),
        W::LocalGet(alpha_local),
        elem.scalar_op(op),
        elem.scalar_store(0),
        W::LocalGet(dst_ptr),
        W::I32Const(elem.elem_size()),
        W::I32Add,
        W::LocalSet(dst_ptr),
        W::LocalGet(rem),
        W::I32Const(1),
        W::I32Sub,
        W::LocalSet(rem),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_matmul_daxpy_inner_loop() {
        let iadd = Op::Numeric {
            left: Value::Int,
            right: Some(Value::Int),
            output: Value::Int,
            instructions: vec![W::I32Add],
        };
        let dmul = Op::Numeric {
            left: Value::Double,
            right: Some(Value::Double),
            output: Value::Double,
            instructions: vec![W::F64Mul],
        };
        let dadd = Op::Numeric {
            left: Value::Double,
            right: Some(Value::Double),
            output: Value::Double,
            instructions: vec![W::F64Add],
        };
        let ops = vec![
            // Block 0 (header at 152): if (j >= 160) goto 186
            (152, Op::Load(Value::Int, 9)),
            (154, Op::Constant(Number::Int(160))),
            (
                157,
                Op::Branch {
                    target: 186,
                    comparison: Comparison::Int {
                        instruction: W::I32GeS,
                        unary: false,
                    },
                },
            ),
            // Block 1 (body at 160): c[iRow + j] += aik * b[kRow + j]; j++; goto 152
            (160, Op::Load(Value::Ref(0), 2)),
            (161, Op::Load(Value::Int, 4)),
            (163, Op::Load(Value::Int, 9)),
            (165, iadd.clone()),
            (
                166,
                Op::Duplicate {
                    width: 2,
                    beneath: 0,
                },
            ),
            (
                167,
                Op::ArrayAccess {
                    element: Element::Primitive(b'D'),
                    write: false,
                },
            ),
            (168, Op::Load(Value::Double, 6)),
            (170, Op::Load(Value::Ref(0), 1)),
            (171, Op::Load(Value::Int, 8)),
            (173, Op::Load(Value::Int, 9)),
            (175, iadd),
            (
                176,
                Op::ArrayAccess {
                    element: Element::Primitive(b'D'),
                    write: false,
                },
            ),
            (177, dmul),
            (178, dadd),
            (
                179,
                Op::ArrayAccess {
                    element: Element::Primitive(b'D'),
                    write: true,
                },
            ),
            (180, Op::Increment(9, 1)),
            (183, Op::Jump(152)),
            // Block 2 (exit at 186)
            (186, Op::Nop),
        ];
        let starts = [0, 3, 20];
        let leaders = [152, 160, 186];
        let labels = BTreeMap::from([(152, 0), (160, 1), (186, 2)]);
        let kernel = InnerKernel::detect(&ops, &starts, &leaders, &labels, 0, 1)
            .expect("should detect matmul DAXPY kernel");
        assert_eq!(kernel.idx_slot, 9);
        assert_eq!(kernel.limit, Limit::Const(160));
        assert!(!kernel.inclusive);
        assert_eq!(kernel.elem, ElemKind::Double);
        assert_eq!(
            kernel.op,
            KernelOp::Axpy {
                dst: ArrayIdx {
                    array_slot: 2,
                    base_slot: Some(4)
                },
                src: ArrayIdx {
                    array_slot: 1,
                    base_slot: Some(8)
                },
                alpha_slot: 6,
                op: BinOp::Add,
            }
        );
    }
}
