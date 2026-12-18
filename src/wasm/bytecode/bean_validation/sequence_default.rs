//! Class-local redefinition of Default. Cascades always receive the requested
//! groups, not a private sequence step belonging to the declaring bean.
use super::index::DEFAULT_GROUP;
use super::*;
pub(super) const REQUESTED: u32 = 18;
pub(super) const STAGE: u32 = 19;
pub(super) const FAILED: u32 = 20;
const ORDER: u32 = 21;

pub(super) fn begin<R: Read + Seek>(
    steps: &[String],
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let array = l.classes.load("[Ljava/lang/Class;")?;
    let default = l.classes.load(DEFAULT_GROUP)?;
    let get_default = l.class_mirror(default).1;
    c.extend([
        W::LocalGet(REQUESTED),
        cast(array),
        W::ArrayLen,
        W::I32Eqz,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(REQUESTED),
        cast(array),
        W::ArrayLen,
        W::I32Const(1),
        W::I32Eq,
        W::LocalGet(REQUESTED),
        cast(array),
        W::I32Const(0),
        W::ArrayGet(array),
        W::Call(get_default),
        W::RefEq,
        W::I32And,
        W::End,
        W::If(EMPTY),
    ]);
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
        W::I32Const(0),
        W::LocalSet(STAGE),
        W::Else,
        W::I32Const(-1),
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
