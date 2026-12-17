//! Arithmetic on the cyclic ISO month and weekday enums.
use super::*;
use crate::wasm::archive_runtime::gregorian::{epoch_day, month_length};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Info {
    Length,
    Min,
    Max,
    FirstDay,
    Quarter,
}

pub(super) fn cycle<R: Read + Seek>(
    kind: Class,
    class: u32,
    subtract: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let period = kind.enum_names().unwrap().len() as i32;
    field(class, 1, 0, code);
    // Reduce before subtraction so Long.MIN_VALUE works in both directions.
    code.extend([
        W::LocalGet(1),
        W::I64Const(i64::from(period)),
        W::I64RemS,
        W::I32WrapI64,
        if subtract { W::I32Sub } else { W::I32Add },
        W::I32Const(period),
        W::I32Add,
        W::I32Const(period),
        W::I32RemU,
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(2),
    ]);
    enum_at(kind, 2, linker, code);
}

pub(super) fn month<R: Read + Seek>(
    info: Info,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    // Fold the two Gregorian calendars into constants when linking.
    for ordinal in 0..abi::MONTH_NAMES.len() {
        field(class, 1, 0, code);
        code.extend([
            W::I32Const(ordinal as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        let month = ordinal as u32 + 1;
        let days = |year| match info {
            Info::FirstDay => (epoch_day(year, month, 1) - epoch_day(year, 1, 1) + 1) as i32,
            _ => month_length(year, month) as i32,
        };
        match info {
            Info::Quarter => {
                let first = abi::MONTH_NAMES[ordinal / 3 * 3];
                let slot = linker.object_constant(Class::Month.builtin(), first);
                code.push(W::GlobalGet(slot.index));
            }
            Info::Min => code.push(W::I32Const(days(2001))),
            Info::Max => code.push(W::I32Const(days(2000))),
            Info::FirstDay | Info::Length => code.extend([
                W::I32Const(days(2000)),
                W::I32Const(days(2001)),
                W::LocalGet(1),
                W::Select,
            ]),
        }
        code.extend([W::Return, W::End]);
    }
    code.push(W::Unreachable);
}
