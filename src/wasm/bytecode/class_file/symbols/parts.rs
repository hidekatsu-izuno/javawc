//! Preserve ClassDesc references independently of the text used for resolution.
use super::*;

pub(super) const LIVE: u32 = 1;
const RETURN_TYPE: u32 = 2;
const PARAMETERS: u32 = 3;
const ARRAY_NAME: &str = "[Ljava/lang/constant/ClassDesc;";

pub(in crate::wasm::bytecode::class_file) fn empty(code: &mut Vec<W<'static>>) {
    code.extend([
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
    ]);
}

pub(super) fn get<R: Read + Seek>(
    op: i32,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let parameter = op == sym::PARAMETER;
    let array = linker.classes.load(ARRAY_NAME)?;
    let slot = if parameter { PARAMETERS } else { RETURN_TYPE };
    // query uses two scratch locals after the method arguments.
    let cache = if parameter { 4 } else { 3 };
    let value = cache + 1;
    field(class, slot, 0, code);
    code.extend([W::LocalTee(cache), W::RefIsNull, W::If(BlockType::Empty)]);
    if parameter {
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(0),
            W::Call(virtual_call(
                MethodTypeDesc.builtin(),
                "parameterCount",
                "()I",
                linker,
            )?),
            W::ArrayNewDefault(array),
            W::LocalTee(cache),
            W::StructSet {
                struct_type_index: class,
                field_index: slot,
            },
            W::End,
            W::LocalGet(1),
            W::LocalGet(cache),
            cast(array),
            W::ArrayLen,
            W::I32GeU,
            W::If(BlockType::Empty),
        ]);
        throw(Builtin::ArrayIndexOutOfBoundsException, linker, code);
        code.extend([
            W::End,
            W::LocalGet(cache),
            cast(array),
            W::LocalGet(1),
            W::ArrayGet(array),
            W::LocalTee(value),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(value),
            W::Return,
            W::End,
        ]);
    } else {
        code.extend([W::Else, W::LocalGet(cache), W::Return, W::End]);
    }
    text(class, 0, linker, code)?;
    let mut locals = query(op, linker, code)?;
    code.push(W::LocalSet(value));
    if parameter {
        code.extend([
            W::LocalGet(cache),
            cast(array),
            W::LocalGet(1),
            W::LocalGet(value),
            W::ArraySet(array),
        ]);
    } else {
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(value),
            W::StructSet {
                struct_type_index: class,
                field_index: slot,
            },
        ]);
    }
    code.push(W::LocalGet(value));
    locals.extend([PAYLOAD, PAYLOAD]);
    Ok(locals)
}

fn copy(array: u32, code: &mut Vec<W<'static>>) {
    code.push(W::ArrayCopy {
        array_type_index_dst: array,
        array_type_index_src: array,
    });
}

// The host has validated both bounds and types before this is called.
pub(super) fn emit<R: Read + Seek>(
    op: i32,
    extra: u32,
    src: u32,
    dst: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load(ARRAY_NAME)?;
    let live = op == sym::FACTORY && linker.classes.target_release() == 17;
    code.push(if live {
        W::LocalGet(extra)
    } else {
        W::RefNull(NULL_REF)
    });
    if matches!(op, sym::FACTORY | sym::FACTORY_EMPTY | sym::FACTORY_LIST) {
        code.push(W::LocalGet(0));
        match op {
            sym::FACTORY_EMPTY => code.extend([W::I32Const(0), W::ArrayNewDefault(array)]),
            sym::FACTORY if !live => {
                code.extend([
                    W::LocalGet(extra),
                    cast(array),
                    W::ArrayLen,
                    W::ArrayNewDefault(array),
                    W::LocalSet(dst),
                    W::LocalGet(dst),
                    cast(array),
                    W::I32Const(0),
                    W::LocalGet(extra),
                    cast(array),
                    W::I32Const(0),
                    W::LocalGet(extra),
                    cast(array),
                    W::ArrayLen,
                ]);
                copy(array, code);
                code.push(W::LocalGet(dst));
            }
            _ => code.push(W::LocalGet(extra)),
        }
        return Ok(());
    }
    let owner = MethodTypeDesc.builtin();
    if op == sym::CHANGE_RETURN {
        code.push(W::LocalGet(1));
    } else {
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                owner,
                "returnType",
                "()Ljava/lang/constant/ClassDesc;",
                linker,
            )?),
        ]);
    }
    // parameterArray returns a private copy that we can edit directly.
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            owner,
            "parameterArray",
            "()[Ljava/lang/constant/ClassDesc;",
            linker,
        )?),
        W::LocalSet(src),
    ]);
    if op == sym::CHANGE_PARAMETER {
        code.extend([
            W::LocalGet(src),
            cast(array),
            W::LocalGet(1),
            W::LocalGet(2),
            W::ArraySet(array),
        ]);
    }
    if !matches!(op, sym::DROP | sym::INSERT) {
        code.push(W::LocalGet(src));
        return Ok(());
    }
    let insert = op == sym::INSERT;
    let end = if insert { 1 } else { 2 };
    code.extend([W::LocalGet(src), cast(array), W::ArrayLen]);
    if insert {
        code.extend([W::LocalGet(extra), cast(array), W::ArrayLen, W::I32Add]);
    } else {
        code.extend([W::LocalGet(2), W::LocalGet(1), W::I32Sub, W::I32Sub]);
    }
    code.extend([
        W::ArrayNewDefault(array),
        W::LocalSet(dst),
        W::LocalGet(dst),
        cast(array),
        W::I32Const(0),
        W::LocalGet(src),
        cast(array),
        W::I32Const(0),
        W::LocalGet(1),
    ]);
    copy(array, code);
    if insert {
        code.extend([
            W::LocalGet(dst),
            cast(array),
            W::LocalGet(1),
            W::LocalGet(extra),
            cast(array),
            W::I32Const(0),
            W::LocalGet(extra),
            cast(array),
            W::ArrayLen,
        ]);
        copy(array, code);
    }
    code.extend([W::LocalGet(dst), cast(array), W::LocalGet(1)]);
    if insert {
        code.extend([W::LocalGet(extra), cast(array), W::ArrayLen, W::I32Add]);
    }
    code.extend([
        W::LocalGet(src),
        cast(array),
        W::LocalGet(end),
        W::LocalGet(src),
        cast(array),
        W::ArrayLen,
        W::LocalGet(end),
        W::I32Sub,
    ]);
    copy(array, code);
    code.push(W::LocalGet(dst));
    Ok(())
}
