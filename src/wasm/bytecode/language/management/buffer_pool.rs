//! Per-instance NIO pool estimates. Count original storage, never slices
//! or duplicate views. WasmGC does not report when individual arrays die,
//! so these totals currently include unreclaimed allocation history.
use super::*;
use crate::wasm::bytecode::Value;

const BEAN: Builtin = Builtin::Language(LanguageClass::Management(BufferPoolBean));
const POOLS: [&str; 2] = ["direct", "mapped"];

fn metric<R: Read + Seek>(pool: &str, kind: &str, l: &mut Linker<R>) -> u32 {
    let i = usize::from(pool == "mapped");
    let j = match kind {
        "count" => 0,
        "capacity" => 1,
        "empty" => 2,
        _ => unreachable!(),
    };
    if let Some(slot) = l.nio_pool_metrics[i][j] {
        return slot;
    }
    let slot = l.builtin_global(&format!("java/nio/BufferPool/{pool}/{kind}"), Value::Long);
    l.nio_pool_metrics[i][j] = Some(slot);
    slot
}

pub(in crate::wasm::bytecode) fn allocated<R: Read + Seek>(
    mapped: bool,
    size: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let pool = POOLS[mapped as usize];
    let count = metric(pool, "count", l);
    let capacity = metric(pool, "capacity", l);
    if mapped {
        c.extend([
            W::LocalGet(size),
            W::I64Eqz,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
    }
    c.extend([
        W::GlobalGet(count),
        W::I64Const(1),
        W::I64Add,
        W::GlobalSet(count),
        W::GlobalGet(capacity),
        W::LocalGet(size),
    ]);
    if !mapped {
        c.push(W::I64ExtendI32U);
    }
    c.extend([W::I64Add, W::GlobalSet(capacity)]);
    if mapped {
        c.push(W::End);
    } else {
        // OpenJDK reserves at least one byte per direct allocation, even
        // when the logical capacity is zero. No references are retained.
        let empty = metric(pool, "empty", l);
        c.extend([
            W::LocalGet(size),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::GlobalGet(empty),
            W::I64Const(1),
            W::I64Add,
            W::GlobalSet(empty),
            W::End,
        ]);
    }
}

pub(super) fn list<R: Read + Seek>(
    caller: u32,
    local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let add = thread_info::new_list(caller, local, l, c)?;
    for (index, pool) in POOLS.iter().enumerate() {
        let slot = l.object_constant(BEAN, pool).index;
        c.extend([
            W::GlobalGet(slot),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::I32Const(index as i32),
            W::StructNew(l.builtin_instance(BEAN)),
            W::GlobalSet(slot),
            W::End,
            W::LocalGet(local),
            W::GlobalGet(slot),
            W::Call(add),
            W::Drop,
        ]);
    }
    c.push(W::LocalGet(local));
    Ok(())
}

pub(super) fn read<R: Read + Seek>(
    class: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    field(class, 0, 0, c);
    let result = if matches!(name, "getName" | "getObjectName") {
        PAYLOAD
    } else {
        ValType::I64
    };
    c.push(W::If(BlockType::Result(result)));
    for pool in POOLS.into_iter().rev() {
        match name {
            "getName" => c.push(W::Call(word(pool, l))),
            "getObjectName" => {
                object_name::known(&format!("java.nio:type=BufferPool,name={pool}"), l, c)?
            }
            "getCount" => c.push(W::GlobalGet(metric(pool, "count", l))),
            "getMemoryUsed" | "getTotalCapacity" => {
                c.push(W::GlobalGet(metric(pool, "capacity", l)));
                if pool == "direct" && name == "getMemoryUsed" {
                    c.extend([W::GlobalGet(metric(pool, "empty", l)), W::I64Add]);
                }
            }
            _ => unreachable!(),
        }
        if pool == "mapped" {
            c.push(W::Else);
        }
    }
    c.push(W::End);
    Ok(())
}
