//! Copy descriptor text to the host without exposing the guest object layout.
use super::*;

pub(super) fn emit<R: Read + Seek>(
    op: i32,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if op == sym::REBUILD && linker.classes.target_release() != 17 {
        field(class, 0, 0, code);
        return Ok(Vec::new());
    }
    let factory = matches!(op, sym::FACTORY | sym::FACTORY_EMPTY | sym::FACTORY_LIST);
    let names = matches!(op, sym::QUALIFIED | sym::NESTED | sym::NESTED_PATH);
    let first = match op {
        sym::FACTORY_EMPTY | sym::REBUILD => 1,
        sym::QUALIFIED | sym::NESTED | sym::FACTORY | sym::FACTORY_LIST | sym::CHANGE_RETURN => 2,
        _ => 3,
    };
    let (extra, arrays, index, item, status, result) =
        (first, first + 1, first + 2, first + 3, first + 4, first + 5);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let descriptor = |linker: &mut Linker<R>| {
        virtual_call(ClassDesc.builtin(), "descriptorString", TEXT, linker)
    };
    if op == sym::REBUILD {
        // JDK 17 keeps the original varargs array. Only those symbols need
        // to re-render the parameters when the caller mutates that array.
        field(class, parts::LIVE, 0, code);
        code.extend([W::LocalTee(extra), W::RefIsNull, W::If(BlockType::Empty)]);
        field(class, 0, 0, code);
        code.extend([W::Return, W::End]);
        field(class, 0, 0, code);
    } else if factory || op == sym::QUALIFIED {
        nonnull(0, linker, code);
        code.push(W::LocalGet(0));
        if factory {
            code.push(W::Call(descriptor(linker)?));
        }
    } else {
        text(class, 0, linker, code)?;
    }
    code.extend(standard::backing(string, chars));
    if matches!(
        op,
        sym::QUALIFIED
            | sym::NESTED
            | sym::NESTED_PATH
            | sym::CHANGE_RETURN
            | sym::CHANGE_PARAMETER
    ) {
        let single = if op == sym::CHANGE_PARAMETER { 2 } else { 1 };
        nonnull(single, linker, code);
        code.push(W::LocalGet(single));
        if !names {
            code.push(W::Call(descriptor(linker)?));
        }
        code.extend(standard::backing(string, chars));
    } else {
        code.push(W::RefNull(ARRAY_HEAP));
    }
    if matches!(
        op,
        sym::FACTORY | sym::FACTORY_LIST | sym::INSERT | sym::NESTED_PATH | sym::REBUILD
    ) {
        let source = linker.classes.load(if names {
            "[Ljava/lang/String;"
        } else {
            "[Ljava/lang/constant/ClassDesc;"
        })?;
        let target = linker.classes.load("[[C")?;
        if op != sym::REBUILD {
            let arg = if matches!(op, sym::FACTORY | sym::FACTORY_LIST) {
                1
            } else {
                2
            };
            nonnull(arg, linker, code);
            code.push(W::LocalGet(arg));
            if op == sym::FACTORY_LIST {
                code.extend([
                    W::I32Const(0),
                    W::ArrayNewDefault(source),
                    W::Call(virtual_call(
                        Builtin::Collections(Collection::List),
                        "toArray",
                        "([Ljava/lang/Object;)[Ljava/lang/Object;",
                        linker,
                    )?),
                ]);
            }
            code.push(W::LocalSet(extra));
        }
        code.extend([
            W::LocalGet(extra),
            cast(source),
            W::ArrayLen,
            W::ArrayNewDefault(target),
            W::LocalSet(arrays),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(index),
            W::LocalGet(extra),
            cast(source),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(extra),
            cast(source),
            W::LocalGet(index),
            W::ArrayGet(source),
            W::LocalSet(item),
        ]);
        nonnull(item, linker, code);
        code.extend([
            W::LocalGet(arrays),
            cast(target),
            W::LocalGet(index),
            W::LocalGet(item),
        ]);
        if !names {
            code.push(W::Call(descriptor(linker)?));
        }
        code.extend(standard::backing(string, chars));
        code.extend([
            W::ArraySet(target),
            W::LocalGet(index),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(index),
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(arrays),
            cast(target),
        ]);
    } else {
        code.push(W::RefNull(ARRAY_HEAP));
    }
    code.extend([
        W::I32Const(op),
        if matches!(op, sym::INSERT | sym::DROP | sym::CHANGE_PARAMETER) {
            W::LocalGet(1)
        } else {
            W::I32Const(0)
        },
        if op == sym::DROP {
            W::LocalGet(2)
        } else {
            W::I32Const(0)
        },
        W::Call(linker.import(Import::ComposeDescriptor)),
        W::LocalSet(result),
        W::LocalSet(status),
    ]);
    for (error, exception) in [
        (sym::BAD_OWNER, Builtin::IllegalStateException),
        (sym::BAD_RANGE, Builtin::IndexOutOfBoundsException),
        (sym::BOUNDS, Builtin::ArrayIndexOutOfBoundsException),
        (sym::INVALID, Builtin::IllegalArgumentException),
    ] {
        code.extend([
            W::LocalGet(status),
            W::I32Const(error),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        throw(exception, linker, code);
        code.push(W::End);
    }
    code.extend([W::LocalGet(result), cast(chars), W::StructNew(string)]);
    if names {
        code.push(W::StructNew(linker.builtin_instance(ClassSymbol.builtin())));
    } else if op != sym::REBUILD {
        parts::emit(op, extra, arrays, item, linker, code)?;
        code.push(W::StructNew(
            linker.builtin_instance(MethodSymbol.builtin()),
        ));
    }
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ARRAY,
    ])
}
