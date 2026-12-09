//! OpenJDK's Unix environment native over the guest's WASI environment.

mod component;

use wasm_encoder::MemArg;

pub(super) use component::{Host, MODULE, link};

fn word(offset: u64) -> MemArg {
    MemArg {
        offset,
        align: 2,
        target: wasm_encoder::MemArgTarget::Memory(0),
        ordering: None,
    }
}

fn byte() -> MemArg {
    MemArg {
        align: 0,
        ..word(0)
    }
}
