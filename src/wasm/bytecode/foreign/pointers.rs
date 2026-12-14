//! Address values are guest integers. A table owned by the storing scope
//! keeps the corresponding WasmGC allocations reachable across segment views.
//! Unknown addresses carry metadata only and never become host pointers.
use super::*;
use wasm_encoder::HeapType;

pub(super) const TARGETS: u32 = 4;
pub(super) const OWNER: u32 = 5;
pub(super) const UNMAPPED: i32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    OfAddress,
    Retain,
    Resolve,
}
impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Segment, "ofAddress", "(J)Ljava/lang/foreign/MemorySegment;") => Self::OfAddress,
        (Heap, "retainAddress", "(Ljava/lang/foreign/MemorySegment;Ljava/lang/foreign/MemorySegment;)V") => Self::Retain,
        (Heap, "resolveAddress", "(Ljava/lang/foreign/MemorySegment;JLjava/lang/foreign/MemoryLayout;)Ljava/lang/foreign/MemorySegment;") => Self::Resolve,
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | STATIC
            | if matches!(self, Self::OfAddress) {
                0
            } else {
                crate::java::classfile::SYNTHETIC
            }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        _class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let heap = l.builtin_instance(Builtin::Foreign(Heap));
        let sc = l.classes.load_builtin(Builtin::Foreign(HeapScope));
        let array = l.classes.load("[B")?;
        match self {
            Self::OfAddress => {
                raw(heap, array, 0, l, c)?;
                Ok(vec![])
            }
            Self::Retain => {
                let entry = l.builtin_instance(Builtin::Foreign(AddressEntry));
                // A numeric address without storage cannot authorize a later read.
                field(heap, 0, 1, c);
                c.extend([
                    storage::length(l)?,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                field(heap, SCOPE, 0, c);
                c.push(W::LocalSet(2));
                field(sc, TARGETS, 2, c);
                c.extend([
                    W::LocalSet(3),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(3),
                    W::RefIsNull,
                    W::BrIf(1),
                ]);
                field(entry, 0, 3, c);
                c.push(W::LocalSet(4));
                field(heap, 0, 4, c);
                field(heap, 0, 1, c);
                c.extend([W::RefEq, W::If(BlockType::Empty), W::Return, W::End]);
                field(entry, 1, 3, c);
                c.extend([
                    W::LocalSet(3),
                    W::Br(0),
                    W::End,
                    W::End,
                    W::LocalGet(2),
                    cast(sc),
                    W::LocalGet(1),
                ]);
                field(sc, TARGETS, 2, c);
                c.extend([
                    W::StructNew(entry),
                    W::StructSet {
                        struct_type_index: sc,
                        field_index: TARGETS,
                    },
                ]);
                Ok(vec![PAYLOAD; 3])
            }
            Self::Resolve => resolve(heap, sc, array, l, c),
        }
    }
}

pub(super) fn global_scope<R: Read + Seek>(
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let owner = Builtin::Foreign(Arena);
    let class = l.classes.load_builtin(owner);
    let arena = l.builtin_instance(Builtin::Foreign(ArenaImpl));
    c.extend([
        W::Call(static_call(
            class,
            owner,
            "global",
            "()Ljava/lang/foreign/Arena;",
            l,
        )?),
        cast(arena),
        W::StructGet {
            struct_type_index: arena,
            field_index: 0,
        },
    ]);
    Ok(())
}
fn raw<R: Read + Seek>(
    heap: u32,
    array: u32,
    index: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::I32Const(0),
        W::ArrayNewDefault(array),
        W::I32Const(0),
        W::I32Const(0),
        W::I32Const(0),
    ]);
    global_scope(l, c)?;
    c.extend([W::LocalGet(index), W::StructNew(heap)]);
    Ok(())
}

// For guarded views the public scope differs from the allocation owner.
pub(super) fn public_scope<R: Read + Seek>(
    heap: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let sc = l.classes.load_builtin(Builtin::Foreign(HeapScope));
    let visible = W::StructGet {
        struct_type_index: sc,
        field_index: reinterpret::VISIBLE,
    };
    field(heap, SCOPE, 0, c);
    c.extend([
        cast(sc),
        visible.clone(),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(heap, SCOPE, 0, c);
    c.push(W::Else);
    field(heap, SCOPE, 0, c);
    c.extend([cast(sc), visible, W::End]);
    Ok(())
}
fn resolve<R: Read + Seek>(
    heap: u32,
    sc: u32,
    array: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const LENGTH: u32 = 3;
    const ENTRY: u32 = 4;
    const TARGET: u32 = 5;
    const DELTA: u32 = 6;
    const GUARD: u32 = 7;
    let entry = l.classes.load_builtin(Builtin::Foreign(AddressEntry));
    let layout = Builtin::Foreign(Layout);
    c.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
    raw(heap, array, 1, l, c)?;
    c.extend([
        W::Return,
        W::End,
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(virtual_call(layout, "byteAlignment", "()J", l)?),
        W::I64Const(1),
        W::I64Sub,
        W::I64And,
        W::I64Eqz,
        W::I32Eqz,
    ]);
    reject(Builtin::IllegalArgumentException, l, c);
    c.extend([
        W::LocalGet(2),
        W::Call(virtual_call(layout, "byteSize", "()J", l)?),
        W::LocalTee(LENGTH),
        W::I64Const(i32::MAX as i64),
        W::I64GtU,
    ]);
    reject(Builtin::UnsupportedOperationException, l, c);
    field(heap, SCOPE, 0, c);
    c.extend([
        cast(sc),
        W::StructGet {
            struct_type_index: sc,
            field_index: TARGETS,
        },
        W::LocalSet(ENTRY),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(ENTRY),
        W::RefIsNull,
        W::BrIf(1),
    ]);
    field(entry, 0, ENTRY, c);
    c.extend([W::LocalSet(TARGET), W::LocalGet(1)]);
    field(heap, BASE, TARGET, c);
    c.extend([
        W::I64Sub,
        W::LocalTee(DELTA),
        W::I64Const(i32::MAX as i64),
        W::I64LeU,
        W::If(BlockType::Empty),
        W::LocalGet(DELTA),
        W::LocalGet(LENGTH),
        W::I64Add,
    ]);
    field(heap, 0, TARGET, c);
    c.extend([
        storage::length(l)?,
        W::I64ExtendI32U,
        W::I64LeU,
        W::If(BlockType::Empty),
    ]);
    field(heap, SCOPE, TARGET, c);
    c.push(W::LocalSet(GUARD));
    field(sc, OWNER, GUARD, c);
    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    field(sc, OWNER, GUARD, c);
    c.extend([W::LocalSet(GUARD), W::End]);
    field(heap, 0, TARGET, c);
    c.extend([
        W::LocalGet(DELTA),
        W::I32WrapI64,
        W::LocalGet(LENGTH),
        W::I32WrapI64,
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::I32Const(0),
    ]);
    field(sc, TARGETS, GUARD, c);
    c.push(W::LocalGet(GUARD));
    global_scope(l, c)?;
    arena::finish_scope(sc, c);
    field(heap, BASE, TARGET, c);
    c.extend([W::StructNew(heap), W::Return, W::End, W::End]);
    field(entry, 1, ENTRY, c);
    c.extend([W::LocalSet(ENTRY), W::Br(0), W::End, W::End]);
    // Preserve the declared length of an unmapped address (including NULL)
    // for metadata queries. The scope guard rejects access before array use.
    c.extend([
        W::I32Const(0),
        W::ArrayNewDefault(array),
        W::I32Const(0),
        W::LocalGet(LENGTH),
        W::I32WrapI64,
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::I32Const(UNMAPPED),
        W::I32Const(0),
        W::RefNull(NULL_REF),
    ]);
    global_scope(l, c)?;
    global_scope(l, c)?;
    arena::finish_scope(sc, c);
    c.extend([W::LocalGet(1), W::StructNew(heap)]);
    Ok(vec![ValType::I64, PAYLOAD, PAYLOAD, ValType::I64, PAYLOAD])
}

pub(super) fn native_identity<R: Read + Seek>(
    heap: u32,
    equals: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    native(heap, 0, l, c);
    c.push(W::If(BlockType::Empty));
    if equals {
        c.extend([
            W::LocalGet(1),
            W::RefTestNonNull(HeapType::Concrete(heap)),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::I32Const(0),
            W::Return,
            W::End,
        ]);
        native(heap, 1, l, c);
        address(heap, 0, c);
        address(heap, 1, c);
        c.extend([W::I64Eq, W::I32And]);
    } else {
        address(heap, 0, c);
        address(heap, 0, c);
        c.extend([
            W::I64Const(32),
            W::I64ShrU,
            W::I64Xor,
            W::I32WrapI64,
            W::I32Const(31),
            W::I32Mul,
            W::I32Const(961),
            W::I32Add,
        ]);
    }
    c.extend([W::Return, W::End]);
}
