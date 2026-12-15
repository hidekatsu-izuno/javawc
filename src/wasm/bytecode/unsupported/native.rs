//! Guest-owned native allocations. A live block occupies one 4 GiB address
//! window. No address supplied by Java is ever used as a host pointer.
use super::*;
use crate::wasm::bytecode::{
    documents::virtual_call,
    foreign::{self, Class as F},
    instant::static_call,
    link::NULL_REF,
};
const OWNER: Builtin = Builtin::Unsupported(Allocation);
const DATA: u32 = 0;
const BASE: u32 = 1;
const NEXT: u32 = 2;
const ARENA: u32 = 3;
const HELPER: u16 = PUBLIC | STATIC | crate::java::classfile::SYNTHETIC;
pub(super) const HELPERS: &[Entry] = &[
    ("head", "()Ljava/lang/Object;", HELPER),
    ("reserve", "(J)Ljava/lang/Object;", HELPER),
    ("lookup", "(JZ)Ljava/lang/Object;", HELPER),
    ("read", "(Ljava/lang/Object;I)I", HELPER),
    ("write", "(Ljava/lang/Object;II)V", HELPER),
    ("capacity", "(Ljava/lang/Object;)J", HELPER),
];

fn call<R: Read + Seek>(name: &str, l: &mut Linker<R>) -> Result<u32> {
    let desc = HELPERS.iter().find(|e| e.0 == name).unwrap().1;
    let owner = l.classes.load_builtin(OWNER);
    static_call(owner, OWNER, name, desc, l)
}

pub(super) fn byte<R: Read + Seek>(write: bool, l: &mut Linker<R>) -> Result<u32> {
    call(if write { "write" } else { "read" }, l)
}
fn reject<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(W::End);
}

pub(super) fn helper<R: Read + Seek>(
    name: &str,
    l: &mut Linker<R>,
    mut c: Vec<W<'static>>,
) -> Result<Body> {
    let block = l.builtin_instance(OWNER);
    let bytes = l.classes.load("[B")?;
    let mut locals = vec![];
    match name {
        "head" => {
            let global =
                l.builtin_global("javawc/internal/UnsafeAllocation/head", Value::Ref(block));
            c.extend([
                W::GlobalGet(global),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::StructNewDefault(block),
                W::GlobalSet(global),
                W::End,
                W::GlobalGet(global),
            ]);
        }
        "reserve" => {
            locals.extend([PAYLOAD, PAYLOAD, PAYLOAD]);
            c.extend([W::LocalGet(0), W::I64Const(0), W::I64LtS]);
            reject(l, &mut c);
            c.extend([
                W::LocalGet(0),
                W::I64Const(i32::MAX.into()),
                W::I64GtU,
                W::If(BlockType::Empty),
            ]);
            throw(Builtin::OutOfMemoryError, l, &mut c);
            c.extend([W::End, W::Call(call("head", l)?), W::LocalSet(1)]);
            if l.classes.target_release() >= 22 {
                // One closeable owner per allocation. Foreign views of the
                // same numeric address see writes and are retired on free.
                let arena = Builtin::Foreign(F::Arena);
                let heap = l.classes.load_builtin(Builtin::Foreign(F::Heap));
                c.extend([
                    W::Call(static_call(
                        block,
                        arena,
                        "ofShared",
                        "()Ljava/lang/foreign/Arena;",
                        l,
                    )?),
                    W::LocalTee(2),
                    W::LocalGet(0),
                    W::I64Const(8),
                    W::Call(virtual_call(
                        Builtin::Foreign(F::Allocator),
                        "allocate",
                        "(JJ)Ljava/lang/foreign/MemorySegment;",
                        l,
                    )?),
                    W::LocalSet(3),
                ]);
                field(heap, 0, 3, &mut c);
                field(heap, 5, 3, &mut c);
            } else {
                let next = l.builtin_global("javawc/internal/UnsafeAllocation/next", Value::Long);
                c.extend([
                    W::GlobalGet(next),
                    W::I64Const(1 << 32),
                    W::I64Add,
                    W::GlobalSet(next),
                    W::GlobalGet(next),
                    W::I64Eqz,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::OutOfMemoryError, l, &mut c);
                c.extend([
                    W::End,
                    W::LocalGet(0),
                    W::I32WrapI64,
                    W::ArrayNewDefault(bytes),
                    W::GlobalGet(next),
                ]);
            }
            field(block, NEXT, 1, &mut c);
            c.extend([
                W::LocalGet(2),
                W::StructNew(block),
                W::LocalSet(3),
                W::LocalGet(1),
                cast(block),
                W::LocalGet(3),
                W::StructSet {
                    struct_type_index: block,
                    field_index: NEXT,
                },
                W::LocalGet(3),
            ]);
        }
        "lookup" => {
            locals.extend([PAYLOAD, PAYLOAD]);
            c.extend([
                W::Call(call("head", l)?),
                W::LocalSet(2),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
            ]);
            field(block, NEXT, 2, &mut c);
            c.extend([W::LocalTee(3), W::RefIsNull, W::BrIf(1)]);
            field(block, BASE, 3, &mut c);
            c.extend([
                W::LocalGet(0),
                W::I64Const(!0xffff_ffffi64),
                W::I64And,
                W::I64Eq,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::I32WrapI64,
            ]);
            reject(l, &mut c);
            if l.classes.target_release() >= 22 {
                field(block, ARENA, 3, &mut c);
                c.push(W::Call(virtual_call(
                    Builtin::Foreign(F::Arena),
                    "close",
                    "()V",
                    l,
                )?));
            }
            c.extend([W::LocalGet(2), cast(block)]);
            field(block, NEXT, 3, &mut c);
            c.extend([
                W::StructSet {
                    struct_type_index: block,
                    field_index: NEXT,
                },
                W::End,
                W::LocalGet(3),
                W::Return,
                W::End,
                W::LocalGet(3),
                W::LocalSet(2),
                W::Br(0),
                W::End,
                W::End,
            ]);
            if l.classes.target_release() >= 22 {
                // Borrow existing arena byte storage, never its ownership.
                let owner = Builtin::Foreign(F::Heap);
                let heap = l.classes.load_builtin(owner);
                c.extend([
                    W::LocalGet(1),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Call(static_call(
                        block,
                        owner,
                        "findAllocation",
                        "(J)Ljava/lang/foreign/MemorySegment;",
                        l,
                    )?),
                    W::LocalTee(3),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                field(heap, 4, 3, &mut c);
                c.push(W::Call(foreign::scope_check_function(l)?));
                field(heap, 0, 3, &mut c);
                c.extend([
                    W::RefTestNonNull(HeapType::Concrete(bytes)),
                    W::If(BlockType::Empty),
                ]);
                field(heap, 0, 3, &mut c);
                field(heap, 5, 3, &mut c);
                c.extend([
                    W::RefNull(NULL_REF),
                    W::RefNull(NULL_REF),
                    W::StructNew(block),
                    W::Return,
                    W::End,
                    W::End,
                    W::End,
                ]);
            }
            throw(Builtin::IllegalArgumentException, l, &mut c);
        }
        "capacity" => {
            for (d, shift) in [
                ("[B", 0),
                ("[C", 1),
                ("[S", 1),
                ("[I", 2),
                ("[F", 2),
                ("[J", 3),
                ("[D", 3),
            ] {
                let array = l.classes.load(d)?;
                c.extend([
                    W::LocalGet(0),
                    W::RefTestNonNull(HeapType::Concrete(array)),
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    cast(array),
                    W::ArrayLen,
                    W::I64ExtendI32U,
                    W::I64Const(shift),
                    W::I64Shl,
                    W::Return,
                    W::End,
                ]);
            }
            throw(Builtin::IllegalArgumentException, l, &mut c);
        }
        "read" | "write" => {
            let write = name == "write";
            c.extend([
                W::LocalGet(0),
                W::RefTestNonNull(HeapType::Concrete(bytes)),
                W::If(BlockType::Empty),
                W::LocalGet(0),
                cast(bytes),
                W::LocalGet(1),
            ]);
            if write {
                c.extend([W::LocalGet(2), W::ArraySet(bytes)]);
            } else {
                c.push(W::ArrayGetU(bytes));
            }
            c.extend([W::Return, W::End]);
            foreign::primitive_bytes(write, l, &mut c)?;
            throw(Builtin::IllegalArgumentException, l, &mut c);
        }
        _ => unreachable!(),
    }
    c.push(W::End);
    Ok(Body::new(locals, c))
}

pub(super) fn resolve<R: Read + Seek>(
    base: Option<u32>,
    address: u32,
    length: u32,
    storage: u32,
    index: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let block = l.classes.load_builtin(OWNER);
    if let Some(base) = base {
        c.extend([W::LocalGet(base), W::RefIsNull, W::If(BlockType::Empty)]);
    }
    c.extend([
        W::LocalGet(address),
        W::I32Const(0),
        W::Call(call("lookup", l)?),
        W::LocalSet(storage),
    ]);
    field(block, DATA, storage, c);
    c.extend([
        W::LocalSet(storage),
        W::LocalGet(address),
        W::I32WrapI64,
        W::LocalSet(index),
    ]);
    if let Some(base) = base {
        c.extend([
            W::Else,
            W::LocalGet(base),
            W::LocalSet(storage),
            W::LocalGet(address),
            W::I64Const(16),
            W::I64Sub,
            W::I64Const(u32::MAX.into()),
            W::I64GtU,
        ]);
        reject(l, c);
        c.extend([
            W::LocalGet(address),
            W::I32WrapI64,
            W::I32Const(16),
            W::I32Sub,
            W::LocalSet(index),
            W::End,
        ]);
    }
    c.extend([W::LocalGet(length), W::I64Const(u32::MAX.into()), W::I64GtU]);
    reject(l, c);
    c.extend([
        W::LocalGet(index),
        W::I64ExtendI32U,
        W::LocalGet(length),
        W::I64Add,
        W::LocalGet(storage),
        W::Call(call("capacity", l)?),
        W::I64GtU,
    ]);
    reject(l, c);
    c.extend([
        W::LocalGet(index),
        W::I64ExtendI32U,
        W::LocalGet(length),
        W::I64Add,
        W::I64Const(1 << 32),
        W::I64GtU,
    ]);
    reject(l, c);
    Ok(())
}

pub(super) fn allocation<R: Read + Seek>(
    name: &str,
    l: &mut Linker<R>,
    mut c: Vec<W<'static>>,
) -> Result<Body> {
    let block = l.classes.load_builtin(OWNER);
    let mut locals = vec![];
    if name == "freeMemory" {
        c.extend([
            W::LocalGet(1),
            W::I64Eqz,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::I32Const(1),
            W::Call(call("lookup", l)?),
            W::Drop,
            W::End,
        ]);
    } else {
        let resize = name == "reallocateMemory";
        let size = if resize { 2 } else { 1 };
        let new = size + 1;
        locals.push(PAYLOAD);
        if resize {
            locals.push(PAYLOAD);
            c.extend([
                W::LocalGet(1),
                W::I64Eqz,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::I32WrapI64,
            ]);
            reject(l, &mut c);
            c.extend([
                W::LocalGet(1),
                W::I32Const(0),
                W::Call(call("lookup", l)?),
                W::LocalSet(new + 1),
            ]);
            if l.classes.target_release() >= 22 {
                field(block, ARENA, new + 1, &mut c);
                c.push(W::RefIsNull);
                reject(l, &mut c);
            }
            c.push(W::End);
        }
        c.extend([W::LocalGet(size), W::I64Eqz, W::If(BlockType::Empty)]);
        if resize {
            c.extend([
                W::LocalGet(1),
                W::I64Eqz,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::I32Const(1),
                W::Call(call("lookup", l)?),
                W::Drop,
                W::End,
            ]);
        }
        c.extend([
            W::I64Const(0),
            W::Return,
            W::End,
            W::LocalGet(size),
            W::Call(call("reserve", l)?),
            W::LocalSet(new),
        ]);
        if resize {
            let bytes = l.classes.load("[B")?;
            let len = new + 2;
            locals.push(ValType::I32);
            c.extend([
                W::LocalGet(new + 1),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            for node in [new, new + 1] {
                field(block, DATA, node, &mut c);
                c.extend([cast(bytes), W::I32Const(0)]);
            }
            field(block, DATA, new + 1, &mut c);
            c.extend([
                cast(bytes),
                W::ArrayLen,
                W::LocalTee(len),
                W::LocalGet(size),
                W::I32WrapI64,
                W::LocalGet(len),
                W::LocalGet(size),
                W::I32WrapI64,
                W::I32LtU,
                W::Select,
                W::ArrayCopy {
                    array_type_index_dst: bytes,
                    array_type_index_src: bytes,
                },
                W::LocalGet(1),
                W::I32Const(1),
                W::Call(call("lookup", l)?),
                W::Drop,
                W::End,
            ]);
        }
        field(block, BASE, new, &mut c);
    }
    c.push(W::End);
    Ok(Body::new(locals, c))
}
