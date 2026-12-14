//! Explicit arena cleanup. The scope has already been marked closed by the
//! caller, including while user code runs or if a consumer throws.
use super::*;
use crate::wasm::bytecode::{exceptions, sam};
use crate::wasm::{
    archive_runtime::{Import, filesystem::mapping as abi},
    bytecode::nio,
};
use wasm_encoder::HeapType;

const HEAD: u32 = 7;
const FIRST: u32 = 8;
const CONSUMER: u32 = 0;
const VIEW: u32 = 1;
const NEXT: u32 = 2;

// A null action is reserved for the NIO mapping owned by this arena.
// Java cleanup entries always carry a non-null Consumer and a segment.
pub(super) fn register<R: Read + Seek>(
    sc: u32,
    scope: u32,
    action: Option<u32>,
    cleanup: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    let entry = l.builtin_instance(Builtin::Foreign(CleanupEntry));
    // Confined arenas keep their first resource outside the stack.
    field(sc, 1, scope, c);
    c.extend([W::RefIsNull, W::I32Eqz]);
    field(sc, reinterpret::OCCUPIED, scope, c);
    c.extend([W::I32Eqz, W::I32And, W::If(BlockType::Empty)]);
    for slot in [FIRST, HEAD] {
        c.extend([
            W::LocalGet(scope),
            cast(sc),
            action.map(W::LocalGet).unwrap_or(W::RefNull(NULL_REF)),
            W::LocalGet(cleanup),
        ]);
        field(sc, slot, scope, c);
        c.extend([
            W::StructNew(entry),
            W::StructSet {
                struct_type_index: sc,
                field_index: slot,
            },
        ]);
        if slot == FIRST {
            c.extend([
                W::LocalGet(scope),
                cast(sc),
                W::I32Const(1),
                W::StructSet {
                    struct_type_index: sc,
                    field_index: reinterpret::OCCUPIED,
                },
                W::Else,
            ]);
        }
    }

    c.push(W::End);
}

pub(super) fn drain<R: Read + Seek>(
    arena: u32,
    sc: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SCOPE_LOCAL: u32 = 1;
    const CURRENT: u32 = 2;
    const REST: u32 = 3;
    const PRIMARY: u32 = 4;
    const FAILURE: u32 = 5;
    let entry = l.classes.load_builtin(Builtin::Foreign(CleanupEntry));
    let runtime = l.classes.load_builtin(Builtin::RuntimeException);
    let accept = virtual_call(
        Builtin::Sam(sam::CONSUMER),
        "accept",
        "(Ljava/lang/Object;)V",
        l,
    )?;
    let suppress = virtual_call(
        Builtin::Throwable,
        "addSuppressed",
        "(Ljava/lang/Throwable;)V",
        l,
    )?;

    // OpenJDK's confined arena caches the first cleanup separately. A prior
    // native allocation can occupy that slot. Other callbacks run in LIFO
    // order, as do all callbacks registered on shared arenas. Detach both
    // roots up front so even an Error leaves no callbacks on the closed scope.
    field(arena, 0, 0, c);
    c.push(W::LocalSet(SCOPE_LOCAL));
    for (slot, local) in [(FIRST, CURRENT), (HEAD, REST)] {
        field(sc, slot, SCOPE_LOCAL, c);
        c.extend([
            W::LocalSet(local),
            W::LocalGet(SCOPE_LOCAL),
            cast(sc),
            W::RefNull(NULL_REF),
            W::StructSet {
                struct_type_index: sc,
                field_index: slot,
            },
        ]);
    }
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(CURRENT),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(REST),
        W::LocalTee(CURRENT),
        W::RefIsNull,
        W::BrIf(2),
    ]);
    field(entry, NEXT, CURRENT, c);
    c.extend([W::LocalSet(REST), W::End]);

    let mapped = l
        .classes
        .load_builtin(Builtin::Nio(nio::Class::MappedStorage));
    field(entry, CONSUMER, CURRENT, c);
    c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    field(entry, VIEW, CURRENT, c);
    c.extend([
        cast(mapped),
        W::StructGet {
            struct_type_index: mapped,
            field_index: 0,
        },
        W::RefAsNonNull,
        W::I32Const(abi::RELEASE),
        W::I32Const(0),
        W::I32Const(0),
        W::Call(l.import(Import::NioMappedControl)),
        W::Drop,
        W::RefNull(NULL_REF),
        W::LocalSet(CURRENT),
        W::Br(1),
        W::End,
    ]);

    exceptions::open_catch(c);
    field(entry, CONSUMER, CURRENT, c);
    field(entry, VIEW, CURRENT, c);
    // Release this node before entering the callback, on both exit paths.
    c.extend([
        W::RefNull(NULL_REF),
        W::LocalSet(CURRENT),
        W::Call(accept),
        W::Br(2),
    ]);
    exceptions::close_catch(c);

    // Only RuntimeException is accumulated. Errors and other throwables
    // abort cleanup immediately, even when an earlier callback failed.
    c.extend([
        W::LocalTee(FAILURE),
        W::RefTestNonNull(HeapType::Concrete(runtime)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(PRIMARY),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::LocalSet(PRIMARY),
        W::Else,
        W::LocalGet(PRIMARY),
        W::LocalGet(FAILURE),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(PRIMARY),
        W::LocalGet(FAILURE),
        W::Call(suppress),
        W::End,
        W::End,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(PRIMARY),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(PRIMARY),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(vec![PAYLOAD; 5])
}
