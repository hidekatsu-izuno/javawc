//! Residency and writeback controls for file-backed segments and their slices.
use super::*;
use crate::wasm::{
    archive_runtime::{Import, filesystem::mapping as abi},
    bytecode::{concat::word, exceptions::throw_new_with_message, nio},
};
use wasm_encoder::HeapType;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Abstract,
    IsMapped,
    Control(i32),
}

impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Segment, "isMapped" | "isLoaded", "()Z") => Self::Abstract,
        (Segment, "load" | "unload" | "force", "()V") => Self::Abstract,
        (Heap, "isMapped", "()Z") => Self::IsMapped,
        (Heap, "isLoaded", "()Z") => Self::Control(abi::IS_LOADED),
        (Heap, "load", "()V") => Self::Control(abi::LOAD),
        (Heap, "unload", "()V") => Self::Control(abi::UNLOAD),
        (Heap, "force", "()V") => Self::Control(abi::FORCE),
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        if matches!(self, Self::Abstract) {
            c.push(W::Unreachable);
            return Ok(vec![]);
        }
        let storage = l
            .classes
            .load_builtin(Builtin::Nio(nio::Class::MappedStorage));
        field(class, 0, 0, c);
        c.push(W::RefTestNonNull(HeapType::Concrete(storage)));
        c.push(W::If(BlockType::Result(ValType::I32)));
        field(class, 0, 0, c);
        c.extend([
            cast(storage),
            W::StructGet {
                struct_type_index: storage,
                field_index: nio::mapping::HAS_CONTROLS,
            },
            W::Else,
            W::I32Const(0),
            W::End,
        ]);
        let Self::Control(operation) = self else {
            // Mapping identity remains available after arena close.
            return Ok(vec![]);
        };
        c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        throw_new_with_message(
            l.exception(Builtin::UnsupportedOperationException),
            W::Call(word("Not a mapped segment", l)),
            c,
        );
        c.push(W::End);

        // Empty mappings have no unmapper in OpenJDK. Empty slices of real
        // mappings, on the other hand, still participate in scope checks.
        field(class, 0, 0, c);
        c.push(W::LocalSet(1));
        field(storage, 1, 1, c);
        c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        if operation == abi::IS_LOADED {
            c.push(W::I32Const(1));
        }
        c.extend([W::Return, W::End]);
        check_segment(class, 0, l, c)?;
        field(storage, 0, 1, c);
        c.extend([W::RefAsNonNull, W::I32Const(operation)]);
        field(class, OFFSET, 0, c);
        field(class, SIZE, 0, c);
        c.extend([
            W::Call(l.import(Import::NioMappedControl)),
            W::LocalTee(2),
            W::I32Const(0),
            W::I32LtS,
        ]);
        nio::mapping::reject_status(l, c);
        if operation == abi::IS_LOADED {
            c.push(W::LocalGet(2));
        }
        Ok(vec![PAYLOAD, ValType::I32])
    }
}
