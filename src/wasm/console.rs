//! Transfers bytes between Java heap arrays and WASI standard streams.

mod adapter;
pub(super) mod terminal;

use wasm_encoder::{ComponentBuilder, ComponentTypeRef, MemArg, PrimitiveValType, ValType};

use super::{Result, component};

pub(super) const MODULE: &str = "javawc:runtime/stdio";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Host {
    Read,
    ReadByte,
    Write,
    WriteByte,
}

impl Host {
    pub const ALL: [Self; 4] = [Self::Read, Self::ReadByte, Self::Write, Self::WriteByte];

    pub fn name(self) -> &'static str {
        match self {
            Self::Read => "javawc-stdio-read",
            Self::ReadByte => "javawc-stdio-read-byte",
            Self::Write => "javawc-stdio-write",
            Self::WriteByte => "javawc-stdio-write-byte",
        }
    }

    fn parameters(self) -> usize {
        match self {
            Self::Read | Self::ReadByte => 1,
            Self::Write | Self::WriteByte => 2,
        }
    }

    fn has_result(self) -> bool {
        self != Self::WriteByte
    }

    fn signature(self) -> (&'static [ValType], &'static [ValType]) {
        (
            &[ValType::I32; 2][..self.parameters()],
            &[ValType::I32][..usize::from(self.has_result())],
        )
    }

    pub fn component_import(self, builder: &mut ComponentBuilder) -> u32 {
        let (ty, mut encoder) = builder.type_function(None);
        component::encode_signature(
            &mut encoder,
            &[PrimitiveValType::S32; 2][..self.parameters()],
            self.has_result().then_some(PrimitiveValType::S32),
        );
        let function = builder.import(self.name(), ComponentTypeRef::Func(ty));
        builder.lower_func(None, function, [])
    }
}

pub(super) fn link(app: Vec<u8>, enabled: bool) -> Result<Vec<u8>> {
    if !enabled {
        return Ok(app);
    }
    component::link_adapter(
        app,
        "javawc-stdio",
        adapter::build()?,
        Host::ALL.into_iter().map(Host::name),
    )
}

fn mem(offset: u64, align: u32) -> MemArg {
    MemArg {
        offset,
        align,
        target: wasm_encoder::MemArgTarget::Memory(0),
        ordering: None,
    }
}
