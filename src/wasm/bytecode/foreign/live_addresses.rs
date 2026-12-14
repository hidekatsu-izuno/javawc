//! Resolve numeric guest addresses while their arena owns the underlying storage.
//! Automatic arenas must not acquire a strong reference from this registry.
use super::*;
use crate::java::classfile::SYNTHETIC;
use crate::wasm::bytecode::Value as Slot;

const SEGMENT: u32 = 0;
const NEXT: u32 = 1;
const CLOSEABLE: u32 = 3;
const HEAD: &str = "()Ljava/lang/Object;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Head,
    Register,
    Forget,
    Find,
}

impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Heap, "allocationHead", HEAD) => Self::Head,
        (Heap, "registerAllocation", "(Ljava/lang/foreign/MemorySegment;)Ljava/lang/foreign/MemorySegment;") => Self::Register,
        (Heap, "forgetAllocations", "(Ljava/lang/foreign/MemorySegment$Scope;)V") => Self::Forget,
        (Heap, "findAllocation", "(J)Ljava/lang/foreign/MemorySegment;") => Self::Find,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC | STATIC | SYNTHETIC
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let entry = l.builtin_instance(Builtin::Foreign(LiveEntry));
        if matches!(self, Self::Head) {
            // One generated method owns the global slot. The sentinel lets
            // removal update the same link for the first and later entries.
            let head = l.builtin_global("java/lang/foreign/liveAllocations", Slot::Ref(entry));
            c.extend([
                W::GlobalGet(head),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::RefNull(NULL_REF),
                W::RefNull(NULL_REF),
                W::StructNew(entry),
                W::GlobalSet(head),
                W::End,
                W::GlobalGet(head),
            ]);
            return Ok(vec![]);
        }
        let heap = l.classes.load_builtin(Builtin::Foreign(Heap));
        let head = static_call(class, Builtin::Foreign(Heap), "allocationHead", HEAD, l)?;
        if matches!(self, Self::Register) {
            let scope = l.classes.load_builtin(Builtin::Foreign(HeapScope));
            let arena = l.classes.load_builtin(Builtin::Foreign(ArenaImpl));
            let global = l.foreign_memory().1;
            const OWNER: u32 = 1;
            const FIRST: u32 = 2;
            field(heap, SIZE, 0, c);
            c.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::Return,
                W::End,
            ]);
            field(heap, SCOPE, 0, c);
            c.push(W::LocalSet(OWNER));
            field(scope, CLOSEABLE, OWNER, c);
            c.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                // A non-closeable arena may be global or automatic. Avoid
                // creating the global arena merely to test its identity.
                W::GlobalGet(global),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::Return,
                W::End,
                W::GlobalGet(global),
                cast(arena),
                W::StructGet {
                    struct_type_index: arena,
                    field_index: 0,
                },
                W::LocalGet(OWNER),
                W::RefEq,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::Return,
                W::End,
                W::End,
                W::Call(head),
                W::LocalTee(FIRST),
                cast(entry),
                W::LocalGet(0),
            ]);
            field(entry, NEXT, FIRST, c);
            c.extend([
                W::StructNew(entry),
                W::StructSet {
                    struct_type_index: entry,
                    field_index: NEXT,
                },
                W::LocalGet(0),
            ]);
            return Ok(vec![PAYLOAD; 2]);
        }

        const PREV: u32 = 1;
        const NODE: u32 = 2;
        const ALLOCATION: u32 = 3;
        c.extend([
            W::Call(head),
            W::LocalSet(PREV),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
        ]);
        field(entry, NEXT, PREV, c);
        c.extend([W::LocalTee(NODE), W::RefIsNull, W::BrIf(1)]);
        field(entry, SEGMENT, NODE, c);
        c.push(W::LocalSet(ALLOCATION));
        if matches!(self, Self::Find) {
            // Mapped allocations can start partway into a page.
            c.push(W::LocalGet(0));
            address(heap, ALLOCATION, c);
            c.push(W::I64Sub);
            field(heap, SIZE, ALLOCATION, c);
            c.extend([
                W::I64ExtendI32U,
                W::I64LtU,
                W::If(BlockType::Empty),
                W::LocalGet(ALLOCATION),
                W::Return,
                W::End,
            ]);
        } else {
            field(heap, SCOPE, ALLOCATION, c);
            c.extend([
                W::LocalGet(0),
                W::RefEq,
                W::If(BlockType::Empty),
                W::LocalGet(PREV),
                cast(entry),
            ]);
            field(entry, NEXT, NODE, c);
            c.extend([
                W::StructSet {
                    struct_type_index: entry,
                    field_index: NEXT,
                },
                // Keep the same predecessor for adjacent matches.
                W::Br(1),
                W::End,
            ]);
        }
        c.extend([
            W::LocalGet(NODE),
            W::LocalSet(PREV),
            W::Br(0),
            W::End,
            W::End,
        ]);
        if matches!(self, Self::Find) {
            c.push(W::RefNull(NULL_REF));
        }
        Ok(vec![PAYLOAD; 3])
    }
}
