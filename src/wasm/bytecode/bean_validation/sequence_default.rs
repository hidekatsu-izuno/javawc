//! Class-local redefinition of Default. Cascades always receive the requested
//! groups, not a private sequence step belonging to the declaring bean.
use super::index::{DEFAULT_GROUP, INDEX, TEMP};
use super::*;
pub(super) const REQUESTED: u32 = 18;
const STAGE: u32 = 19;
pub(super) const FAILED: u32 = 20;
const ORDER: u32 = 21;
const UNORDERED: i32 = -2;
const BEFORE_DEFAULT: i32 = -1;

// Iterate the original array, keeping the caller's order and never changing it.
fn ordinary(array: u32, default: u32, body: impl IntoIterator<Item = W<'static>>, c: &mut Code) {
    c.extend([
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(INDEX),
        W::LocalGet(REQUESTED),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(REQUESTED),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalTee(TEMP),
        W::Call(default),
        W::RefEq,
        W::I32Eqz,
        W::If(EMPTY),
    ]);
    c.extend(body);
    c.extend([
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
}

// Cascade the original groups once, even when ordinary groups run first.
pub(super) fn cascade_stage(c: &mut Code) {
    c.extend([
        W::LocalGet(STAGE),
        W::I32Eqz,
        W::LocalGet(STAGE),
        W::I32Const(UNORDERED),
        W::I32Eq,
        W::I32Or,
    ]);
}

pub(super) fn begin<R: Read + Seek>(
    steps: &[String],
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let array = l.classes.load("[Ljava/lang/Class;")?;
    let default = l.classes.load(DEFAULT_GROUP)?;
    let get_default = l.class_mirror(default).1;
    // FAILED is scratch until the first pass. Count non-Default entries
    // so only a mixed request needs a second traversal and a new array.
    c.extend([W::I32Const(0), W::LocalSet(FAILED)]);
    let increment = [
        W::LocalGet(FAILED),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(FAILED),
    ];
    ordinary(array, get_default, increment.clone(), c);
    c.extend([
        W::LocalGet(FAILED),
        W::I32Eqz,
        W::LocalGet(FAILED),
        W::LocalGet(REQUESTED),
        cast(array),
        W::ArrayLen,
        W::I32LtU,
        W::I32Or,
        W::If(EMPTY),
    ]);
    visits::ensure(l, c)?;
    for step in steps {
        let ty = l.classes.load(step)?;
        c.push(W::Call(l.class_mirror(ty).1));
    }
    c.extend([
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: steps.len() as u32,
        },
        W::LocalSet(ORDER),
        W::LocalGet(FAILED),
        W::If(EMPTY),
        W::LocalGet(FAILED),
        W::ArrayNewDefault(array),
        W::LocalSet(5),
        W::I32Const(0),
        W::LocalSet(FAILED),
    ]);
    let store = [
        W::LocalGet(5),
        cast(array),
        W::LocalGet(FAILED),
        W::LocalGet(TEMP),
        W::ArraySet(array),
    ];
    ordinary(array, get_default, store.into_iter().chain(increment), c);
    c.extend([
        W::I32Const(BEFORE_DEFAULT),
        W::LocalSet(STAGE),
        W::Else,
        W::I32Const(0),
        W::LocalSet(STAGE),
        W::End,
        W::Else,
        W::I32Const(UNORDERED),
        W::LocalSet(STAGE),
        W::End,
        W::Loop(EMPTY),
        W::I32Const(0),
        W::LocalSet(FAILED),
        W::LocalGet(STAGE),
        W::I32Const(0),
        W::I32GeS,
        W::If(EMPTY),
        W::LocalGet(ORDER),
        cast(array),
        W::LocalGet(STAGE),
        W::ArrayGet(array),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 1,
        },
        W::LocalSet(5),
        W::End,
    ]);
    Ok(())
}

pub(super) fn end(len: usize, c: &mut Code) {
    c.extend([
        W::LocalGet(FAILED),
        W::I32Eqz,
        W::LocalGet(STAGE),
        W::I32Const(len as i32 - 1),
        W::I32LtU,
        W::I32And,
        // Ordinary failures must not short-circuit the Default sequence.
        W::LocalGet(STAGE),
        W::I32Const(BEFORE_DEFAULT),
        W::I32Eq,
        W::I32Or,
        W::LocalGet(STAGE),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(STAGE),
        W::BrIf(0),
        W::End,
        W::LocalGet(REQUESTED),
        W::LocalSet(5),
    ]);
}
