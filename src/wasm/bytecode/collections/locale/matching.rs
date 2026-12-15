//! Marshal Java collections without depending on a particular List implementation.
use super::*;
use crate::wasm::bytecode::{documents::virtual_call, link::NULL_REF};

pub(super) fn emit<R: Read + Seek>(
    tags: bool,
    lookup: bool,
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let temp = if explicit { 3 } else { 2 };
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let candidate = if tags {
        string
    } else {
        linker.builtin_instance(Builtin::Collections(Locale))
    };
    let range = linker.builtin_instance(Builtin::Collections(LanguageRange));
    let collection = Builtin::Collections(Class::Collection);
    let empty = virtual_call(collection, "isEmpty", "()Z", linker)?;
    // Short circuit in priority order, including an empty priority list with
    // a null second argument. Each empty filter result must remain mutable.
    for arg in 0..2 {
        nonnull(arg, linker, code);
        code.extend([W::LocalGet(arg), W::Call(empty), W::If(BlockType::Empty)]);
        if lookup {
            code.push(W::RefNull(NULL_REF));
        } else {
            let list = linker.builtin_instance(Builtin::Collections(Class::ArrayList));
            code.extend([
                W::I32Const(0),
                W::I32Const(0),
                W::ArrayNewDefault(objects),
                W::I32Const(0),
                W::StructNew(list),
            ]);
        }
        code.extend([W::Return, W::End]);
    }
    for (arg, ty) in [(0, range), (1, candidate)] {
        snapshot(arg, ty, temp, linker, code)?;
    }
    code.extend([W::LocalGet(0), cast(objects), W::LocalGet(1), cast(objects)]);
    if explicit {
        // A null mode falls through to ignoring extended ranges in LocaleMatcher.
        code.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(2),
            W::Else,
        ]);
        code.extend(get(linker.classes.load_builtin(Builtin::Enum), 1, 2));
        code.push(W::End);
    } else {
        code.push(W::I32Const(if lookup { 5 } else { 0 }));
    }
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        if tags {
            W::RefNull(HeapType::Concrete(string))
        } else {
            W::StructNewDefault(candidate)
        },
        W::StructNewDefault(string),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::I32Const(0),
        W::ArrayNewDefault(objects),
        W::Call(linker.import(Import::LocaleMatch)),
        W::LocalSet(temp),
        W::LocalSet(0),
        W::LocalGet(temp),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    range::invalid(temp, chars, string, linker, code);
    code.push(W::End);
    if lookup {
        code.extend([
            W::LocalGet(0),
            cast(objects),
            W::ArrayLen,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(0),
            cast(objects),
            W::I32Const(0),
            W::ArrayGet(objects),
            W::Else,
            W::RefNull(NULL_REF),
            W::End,
        ]);
    } else {
        let list = linker.builtin_instance(Builtin::Collections(Class::ArrayList));
        code.extend([
            W::I32Const(0),
            W::LocalGet(0),
            W::LocalGet(0),
            cast(objects),
            W::ArrayLen,
            W::StructNew(list),
        ]);
    }
    Ok(vec![PAYLOAD, ValType::I32])
}

// Replace a Collection local with a checked Object[] before crossing the host
// boundary. The two scratch locals hold a reference and the array index.
pub(super) fn snapshot<R: Read + Seek>(
    arg: u32,
    ty: u32,
    temp: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let index = temp + 1;
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let collection = Builtin::Collections(Class::Collection);
    let snapshot = virtual_call(collection, "toArray", "()[Ljava/lang/Object;", linker)?;
    code.extend([
        W::LocalGet(arg),
        W::Call(snapshot),
        W::LocalSet(arg),
        W::I32Const(0),
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(arg),
        cast(objects),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(arg),
        cast(objects),
        W::LocalGet(index),
        W::ArrayGet(objects),
    ]);
    linker.checked_cast(ty, temp, code);
    code.push(W::Drop);
    nonnull(temp, linker, code);
    code.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}
