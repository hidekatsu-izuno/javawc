//! Persistent layout state. Component links in the GridBag constraint list
//! belong to the manager and are never part of a constraint's stream.
use super::*;
use W::*;
pub(in crate::wasm::bytecode) const FLOW: Builtin = Builtin::Desktop(FlowLayout);
pub(in crate::wasm::bytecode) const GRID: Builtin = Builtin::Desktop(GridLayout);
pub(in crate::wasm::bytecode) const BORDER: Builtin = Builtin::Desktop(BorderLayout);
pub(in crate::wasm::bytecode) const CELL: Builtin = bag::CELL;
const STREAM_ALIGN: u32 = 4;

pub(in crate::wasm::bytecode) fn slot(owner: Builtin, name: &str) -> Option<u32> {
    Some(match (owner, name) {
        (FLOW | GRID | BORDER, "hgap") => layout::HGAP,
        (FLOW | GRID | BORDER, "vgap") => layout::VGAP,
        (GRID, "rows") => layout::ROWS,
        (GRID, "cols") => layout::COLS,
        (FLOW, "align") => layout::ALIGN,
        (FLOW, "alignOnBaseline") => 3,
        (FLOW, "newAlign") => STREAM_ALIGN,
        (BORDER, _) => return border::serial_slot(name),
        (CELL, _) => {
            if let Some(i) = bag::FIELDS.iter().position(|f| f.1 == name) {
                return Some(i as u32);
            }
            13 + [
                "tempX",
                "tempY",
                "tempWidth",
                "tempHeight",
                "minWidth",
                "minHeight",
            ]
            .iter()
            .position(|&f| f == name)? as u32
        }
        _ => return None,
    })
}

// JDK 1.1 knows physical alignment only. Modern streams also store the
// orientation-sensitive value, including unknown values accepted by setAlignment.
pub(in crate::wasm::bytecode) fn flow_value(class: u32, name: &str) -> Vec<W<'static>> {
    if name == "serialVersionOnStream" {
        return vec![I32Const(1)];
    }
    let mut c = Vec::new();
    field(class, layout::ALIGN, 1, &mut c);
    if name == "align" {
        for (relative, physical) in [(3, 0), (4, 2)] {
            c.push(I32Const(physical));
            field(class, layout::ALIGN, 1, &mut c);
            c.extend([I32Const(relative), I32Ne, Select]);
        }
    }
    c
}

// Fields are read in name order. Retain align for old streams with no version.
pub(in crate::wasm::bytecode) fn restore_alignment(
    class: u32,
    instance: u32,
    version: u32,
    c: &mut Vec<W<'static>>,
) {
    c.extend([
        LocalGet(version),
        I32WrapI64,
        I32Const(1),
        I32GeS,
        If(BlockType::Empty),
        LocalGet(instance),
        cast(class),
    ]);
    field(class, STREAM_ALIGN, instance, c);
    c.extend([store(class, layout::ALIGN), End]);
}
