use super::super::{boxing::Primitive, collections};
use super::*;

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    map: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TABLE: u32 = 4;
    const LENGTH: u32 = 5;
    const INDEX: u32 = 6;
    const VALUE: u32 = 7;
    const RESULT: u32 = 8;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let entry = linker.import(Import::CalendarNameEntry);
    let mut locals = vec![ValType::Ref(RefType::EXTERNREF), ValType::I32, ValType::I32];
    // Calendar validates the field and base style before checking the locale.
    code.extend([
        W::LocalGet(1),
        W::I32Const(17),
        W::I32GeU,
        W::LocalGet(2),
        W::I32Const(!0x8000),
        W::I32And,
        W::LocalTee(INDEX),
        W::I32Const(4),
        W::I32GtU,
        W::I32Or,
    ]);
    if linker.classes.target_release() >= 11 {
        code.extend([W::LocalGet(INDEX), W::I32Const(3), W::I32Eq, W::I32Or]);
    }
    if !map {
        code.extend([W::LocalGet(INDEX), W::I32Eqz, W::I32Or]);
    }
    code.push(W::If(BlockType::Empty));
    throw(Builtin::IllegalArgumentException, linker, code);
    code.push(W::End);
    nonnull(3, linker, code);
    field(class, STATE, 0, code);
    code.extend([
        W::RefAsNonNull,
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::RefCastNonNull(STRUCT),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::I32Const(i32::from(map)),
        W::Call(linker.import(Import::CalendarNames)),
        W::LocalSet(LENGTH),
        W::LocalTee(TABLE),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(super::super::link::NULL_REF),
        W::Return,
        W::End,
    ]);
    if !map {
        // Use virtual get so subclasses and non-lenient calendars participate.
        let get = virtual_call(Class::Calendar.builtin(), "get", "(I)I", linker)?;
        code.extend([
            W::LocalGet(TABLE),
            W::RefAsNonNull,
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(get),
            W::I32Const(0),
            W::ArrayNewDefault(chars),
            W::Call(entry),
            W::Drop,
            W::LocalTee(VALUE),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::RefNull(super::super::link::NULL_REF),
            W::Return,
            W::End,
            W::LocalGet(VALUE),
            W::RefCastNonNull(HeapType::Concrete(chars)),
            W::StructNew(string),
        ]);
        locals.push(PAYLOAD);
        return Ok(locals);
    }
    locals.extend([ValType::I32, PAYLOAD]);
    let (hash, init) = collections::constructor(
        class,
        Builtin::Collections(collections::Class::HashMap),
        "()V",
        linker,
    )?;
    let put = virtual_call(
        Builtin::Collections(collections::Class::Map),
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    let boxed = static_call(
        class,
        Builtin::Wrapper(Primitive::Int),
        "valueOf",
        "(I)Ljava/lang/Integer;",
        linker,
    )?;
    code.extend([
        W::StructNewDefault(hash),
        W::LocalTee(RESULT),
        W::Call(init),
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(LENGTH),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(RESULT),
        W::LocalGet(TABLE),
        W::RefAsNonNull,
        W::LocalGet(INDEX),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(entry),
        W::LocalSet(VALUE),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::LocalGet(VALUE),
        W::Call(boxed),
        W::Call(put),
        W::Drop,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(RESULT),
    ]);
    Ok(locals)
}
