//! Resizing and borrowing native segments keeps the Java scope separate from
//! the allocation guard. The latter never authorizes bytes outside an array.
use super::*;
use crate::java::classfile::SYNTHETIC;

pub(super) const VISIBLE: u32 = 6;
pub(super) const OCCUPIED: u32 = 9;
const VIEW: &str = "(Ljava/lang/foreign/MemorySegment;JLjava/lang/foreign/MemorySegment$Scope;Z)Ljava/lang/foreign/MemorySegment;";
const RESIZE: &str = "(J)Ljava/lang/foreign/MemorySegment;";
const BORROW: &str =
    "(Ljava/lang/foreign/Arena;Ljava/util/function/Consumer;)Ljava/lang/foreign/MemorySegment;";
const BOTH: &str =
    "(JLjava/lang/foreign/Arena;Ljava/util/function/Consumer;)Ljava/lang/foreign/MemorySegment;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Abstract,
    Resize,
    Borrow,
    Both,
    View,
}
impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Segment, "reinterpret", RESIZE | BORROW | BOTH) => Self::Abstract,
        (Heap, "reinterpret", RESIZE) => Self::Resize,
        (Heap, "reinterpret", BORROW) => Self::Borrow,
        (Heap, "reinterpret", BOTH) => Self::Both,
        (Heap, "reinterpretView", VIEW) => Self::View,
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | match self {
                Self::Abstract => ABSTRACT,
                Self::View => STATIC | SYNTHETIC,
                _ => 0,
            }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let heap = l.builtin_instance(Builtin::Foreign(Heap));
        let sc = l.builtin_instance(Builtin::Foreign(HeapScope));
        if matches!(self, Self::Abstract) {
            c.push(W::Unreachable);
            return Ok(vec![]);
        }
        if matches!(self, Self::View) {
            return view(heap, sc, l, c);
        }
        let borrow = match self {
            Self::Borrow => Some(1),
            Self::Both => Some(2),
            _ => None,
        };
        let scope = borrow.map_or(2, |n| n + 2);
        let length = scope + 1;
        if let Some(arg) = borrow {
            nonnull(arg, l, c);
            c.extend([
                W::LocalGet(arg),
                W::Call(virtual_call(
                    Builtin::Foreign(Arena),
                    "scope",
                    "()Ljava/lang/foreign/MemorySegment$Scope;",
                    l,
                )?),
            ]);
        } else {
            pointers::public_scope(heap, l, c)?;
        }
        c.push(W::LocalSet(scope));
        if matches!(self, Self::Borrow) {
            field(heap, SIZE, 0, c);
            c.push(W::I64ExtendI32U);
        } else {
            c.push(W::LocalGet(1));
        }
        c.extend([W::LocalTee(length), W::I64Const(0), W::I64LtS]);
        reject(Builtin::IllegalArgumentException, l, c);
        native(heap, 0, l, c);
        c.push(W::I32Eqz);
        reject(Builtin::UnsupportedOperationException, l, c);
        c.extend([
            W::LocalGet(scope),
            W::Call(scope_check_function(l)?),
            W::LocalGet(length),
            W::I64Const(i32::MAX as i64),
            W::I64GtU,
        ]);
        reject(Builtin::UnsupportedOperationException, l, c);
        let make = static_call(class, Builtin::Foreign(Heap), "reinterpretView", VIEW, l)?;
        let mut locals = vec![PAYLOAD, ValType::I64];
        if let Some(arg) = borrow {
            let action = arg + 1;
            let cleanup = length + 1;
            locals.push(PAYLOAD);
            c.extend([W::LocalGet(action), W::RefIsNull, W::I32Eqz]);
            c.push(W::LocalGet(scope));
            pointers::global_scope(l, c)?;
            c.extend([
                W::RefEq,
                W::I32Eqz,
                W::I32And,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::LocalGet(length),
            ]);
            pointers::global_scope(l, c)?;
            c.extend([W::I32Const(0), W::Call(make), W::LocalSet(cleanup)]);
            field(sc, 3, scope, c);
            c.push(W::If(BlockType::Empty));
            cleanup::register(sc, scope, Some(action), cleanup, l, c);
            c.push(W::Else);
            // A view of this arena's own allocation would otherwise retain the
            // referent through its allocation guard. Detach only this fresh
            // cleanup view. Its backing array, bounds and status are unchanged.
            let guard = cleanup + 1;
            locals.push(PAYLOAD);
            field(heap, SCOPE, cleanup, c);
            c.push(W::LocalSet(guard));
            field(sc, pointers::OWNER, guard, c);
            c.extend([W::LocalGet(scope), W::RefEq, W::If(BlockType::Empty)]);
            for slot in [pointers::OWNER, pointers::TARGETS] {
                c.extend([
                    W::LocalGet(guard),
                    cast(sc),
                    W::RefNull(NULL_REF),
                    W::StructSet {
                        struct_type_index: sc,
                        field_index: slot,
                    },
                ]);
            }
            c.push(W::End);
            cleanup::register_auto(sc, scope, Some(action), cleanup, l, c)?;
            c.extend([W::End, W::End]);
        }
        c.extend([W::LocalGet(0), W::LocalGet(length), W::LocalGet(scope)]);
        field(heap, READ_ONLY, 0, c);
        c.push(W::Call(make));
        Ok(locals)
    }
}

fn view<R: Read + Seek>(
    heap: u32,
    sc: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const STORAGE: u32 = 4;
    const START: u32 = 5;
    const GUARD: u32 = 6;
    const STATUS: u32 = 7;
    // Prefer the existing backing, including automatic arenas and direct
    // buffers. Raw ofAddress values can resolve live arena allocations.
    c.extend([W::LocalGet(0), W::LocalSet(STORAGE)]);
    field(heap, 0, 0, c);
    c.extend([storage::length(l)?, W::I32Eqz, W::If(BlockType::Empty)]);
    address(heap, 0, c);
    c.extend([
        W::Call(static_call(
            heap,
            Builtin::Foreign(Heap),
            "findAllocation",
            "(J)Ljava/lang/foreign/MemorySegment;",
            l,
        )?),
        W::LocalTee(STORAGE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalSet(STORAGE),
        W::End,
        W::End,
    ]);
    address(heap, 0, c);
    field(heap, BASE, STORAGE, c);
    c.extend([W::I64Sub, W::LocalTee(START), W::LocalGet(1), W::I64Add]);
    field(heap, 0, STORAGE, c);
    c.extend([
        storage::length(l)?,
        W::I64ExtendI32U,
        W::I64GtU,
        W::If(BlockType::Empty),
        W::I32Const(pointers::UNMAPPED),
        W::LocalSet(STATUS),
        W::End,
    ]);
    field(heap, SCOPE, STORAGE, c);
    c.push(W::LocalSet(GUARD));
    field(sc, pointers::OWNER, GUARD, c);
    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    field(sc, pointers::OWNER, GUARD, c);
    c.extend([W::LocalSet(GUARD), W::End]);
    field(heap, 0, STORAGE, c);
    c.extend([
        W::LocalGet(START),
        W::I32WrapI64,
        W::LocalGet(1),
        W::I32WrapI64,
        W::LocalGet(3),
        W::RefNull(NULL_REF),
    ]);
    field(sc, 1, 2, c);
    c.extend([W::LocalGet(STATUS), W::I32Const(0)]);
    field(sc, pointers::TARGETS, GUARD, c);
    c.extend([W::LocalGet(GUARD), W::LocalGet(2)]);
    arena::finish_scope(sc, c);
    field(heap, BASE, STORAGE, c);
    c.push(W::StructNew(heap));
    Ok(vec![PAYLOAD, ValType::I64, PAYLOAD, ValType::I32])
}
