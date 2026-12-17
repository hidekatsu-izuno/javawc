//! Child formats may attach arbitrary guest objects. Keep those references
//! inside WasmGC and materialize the combined AttributedString only on demand.
use super::*;
use crate::wasm::bytecode::instant::static_call;

pub(super) const PENDING: u32 = 18;
const SNAPSHOT: u32 = 19;
const COPY: &str = "(Ljava/text/AttributedCharacterIterator;)V";
const INTEGER: Builtin = Builtin::Wrapper(Primitive::Int);

pub(super) fn snapshot<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = AttributedString.builtin();
    let ty = linker.builtin_instance(string);
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let arg = linker.object_constant(MessageField.builtin(), "ARGUMENT");
    // Copy before invoking another user formatter. The iterator can be a
    // subrange, and the application can mutate its source after this call.
    code.extend([
        W::StructNewDefault(ty),
        W::LocalTee(SNAPSHOT),
        W::LocalGet(FIELD),
        W::Call(constructor(class, string, ty, COPY, linker)?),
    ]);
    read(ty, SNAPSHOT, 0, code);
    code.extend([
        W::Call(virtual_call(Builtin::String, "length", "()I", linker)?),
        W::If(BlockType::Empty),
        W::Call(linker.initialize(arg.owner)),
        W::LocalGet(SNAPSHOT),
        W::GlobalGet(arg.index),
        W::LocalGet(INDEX),
        W::Call(static_call(
            class,
            INTEGER,
            "valueOf",
            "(I)Ljava/lang/Integer;",
            linker,
        )?),
        W::Call(virtual_call(
            string,
            "addAttribute",
            "(Ljava/text/AttributedCharacterIterator$Attribute;Ljava/lang/Object;)V",
            linker,
        )?),
        // Each entry contains the previous entry, output offset and run maps.
        W::LocalGet(PENDING),
        W::LocalGet(BEGIN),
        W::Call(static_call(
            class,
            INTEGER,
            "valueOf",
            "(I)Ljava/lang/Integer;",
            linker,
        )?),
    ]);
    read(ty, SNAPSHOT, 1, code);
    code.extend([
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 3,
        },
        W::LocalSet(PENDING),
        W::End,
    ]);
    read(ty, SNAPSHOT, 0, code);
    Ok(())
}

pub(super) fn finish<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = AttributedString.builtin();
    let ty = linker.builtin_instance(string);
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    let slot = |index| {
        [
            W::LocalGet(PENDING),
            cast(array),
            W::I32Const(index),
            W::ArrayGet(array),
        ]
    };
    code.extend([
        W::LocalSet(FIELD),
        W::LocalGet(PENDING),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(FIELD),
        W::Else,
        W::StructNewDefault(ty),
        W::LocalTee(SNAPSHOT),
        W::LocalGet(FIELD),
        W::Call(constructor(class, string, ty, COPY, linker)?),
        W::Loop(BlockType::Empty),
    ]);
    // The child ranges are disjoint. They already include the outer
    // argument number, so replacing their run maps preserves precedence.
    read(ty, SNAPSHOT, 1, code);
    code.push(cast(array));
    code.extend(slot(1));
    code.push(W::Call(virtual_call(INTEGER, "intValue", "()I", linker)?));
    code.extend(slot(2));
    code.extend([
        W::LocalTee(FIELD),
        cast(array),
        W::I32Const(0),
        W::LocalGet(FIELD),
        cast(array),
        W::ArrayLen,
        W::I32Const(1), // omit the end sentinel
        W::I32Sub,
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
    ]);
    code.extend(slot(0));
    code.extend([
        W::LocalTee(PENDING),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
    ]);
    merge_equal_runs(ty, array, linker, code)?;
    code.extend([
        W::LocalGet(SNAPSHOT),
        W::Call(virtual_call(
            string,
            "getIterator",
            "()Ljava/text/AttributedCharacterIterator;",
            linker,
        )?),
        W::End,
    ]);
    Ok(())
}

// MessageFormat concatenates adjacent runs with equal attributes, including
// at argument boundaries. StringCursor's unqualified run queries compare
// map identities, so share one map per run in the finished snapshot only.
fn merge_equal_runs<R: Read + Seek>(
    ty: u32,
    array: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    // Argument rendering has finished. Reuse its scratch locals.
    const MAPS: u32 = TEXT;
    const PREVIOUS: u32 = FIELD;
    const CANONICAL: u32 = NESTED;
    const CURRENT: u32 = ARGUMENT;
    const POS: u32 = INTEGRAL;
    read(ty, SNAPSHOT, 1, code);
    code.extend([
        W::LocalTee(MAPS),
        cast(array),
        W::I32Const(0),
        W::ArrayGet(array),
        W::LocalTee(PREVIOUS),
        W::LocalSet(CANONICAL),
        W::I32Const(1),
        W::LocalSet(POS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(POS),
        W::LocalGet(MAPS),
        cast(array),
        W::ArrayLen,
        W::I32Const(1),
        W::I32Sub,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(MAPS),
        cast(array),
        W::LocalGet(POS),
        W::ArrayGet(array),
        W::LocalTee(CURRENT),
        W::LocalGet(PREVIOUS),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CANONICAL),
        W::LocalGet(CURRENT),
        W::Call(virtual_call(
            Builtin::Object,
            "equals",
            "(Ljava/lang/Object;)Z",
            linker,
        )?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CURRENT),
        W::LocalSet(CANONICAL),
        W::End,
        W::LocalGet(CURRENT),
        W::LocalSet(PREVIOUS),
        W::End,
        W::LocalGet(CURRENT),
        W::LocalGet(CANONICAL),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(MAPS),
        cast(array),
        W::LocalGet(POS),
        W::LocalGet(CANONICAL),
        W::ArraySet(array),
        W::End,
        W::LocalGet(POS),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(POS),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}
