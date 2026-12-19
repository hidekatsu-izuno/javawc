//! Explicit StringConcatFactory calls. The normal javac invokedynamic
//! path remains specialized in bytecode/concat.rs.
use super::*;
use crate::wasm::bytecode::{collections, standard};

pub(super) const OWNER: Builtin = Builtin::Language(Class::StringConcatFactory);
pub(super) const SIMPLE: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;)Ljava/lang/invoke/CallSite;";
pub(super) const RECIPE: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/invoke/CallSite;";
const EMPTY: BlockType = BlockType::Empty;

fn reject<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(EMPTY));
    throw(Builtin::StringConcatException, l, c);
    c.push(W::End);
}

fn increment(index: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
    ]);
}

fn scan(recipe: u32, index: u32, ch: u32, chars: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::I32Const(0),
        W::LocalSet(index),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(index),
        W::LocalGet(recipe),
        cast(chars),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(recipe),
        cast(chars),
        W::LocalGet(index),
        W::ArrayGetU(chars),
        W::LocalSet(ch),
    ]);
    increment(index, c);
}

pub(super) fn create<R: Read + Seek>(
    constants: bool,
    caller: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let first = if constants { 5 } else { 3 };
    let (recipe, snapshot, temp, argc, slots, index, ch, args, values, count) = (
        first,
        first + 1,
        first + 2,
        first + 3,
        first + 4,
        first + 5,
        first + 6,
        first + 7,
        first + 8,
        first + 9,
    );
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let chars = l.classes.load("[C")?;
    let mt = method_type::BUILTIN;
    let string = l.classes.load_builtin(Builtin::String);
    for local in 0..first {
        nonnull(local, l, c);
    }
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            super::super::lookup::BUILTIN,
            "lookupModes",
            "()I",
            l,
        )?),
        W::I32Const(2),
        W::I32And,
        W::I32Eqz,
    ]);
    reject(l, c);
    c.extend([
        W::LocalGet(2),
        W::Call(virtual_call(mt, "returnType", "()Ljava/lang/Class;", l)?),
        W::Call(l.class_mirror(string).1),
        W::Call(virtual_call(
            Builtin::Class,
            "isAssignableFrom",
            "(Ljava/lang/Class;)Z",
            l,
        )?),
        W::I32Eqz,
    ]);
    reject(l, c);
    c.extend([
        W::LocalGet(2),
        W::Call(virtual_call(mt, "parameterCount", "()I", l)?),
        W::LocalTee(argc),
        W::LocalSet(slots),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(index),
        W::LocalGet(argc),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(2),
        W::LocalGet(index),
        W::Call(virtual_call(
            mt,
            "parameterType",
            "(I)Ljava/lang/Class;",
            l,
        )?),
        W::LocalTee(temp),
        W::Call(l.primitive_mirror(Primitive::Long).1),
        W::RefEq,
        W::LocalGet(temp),
        W::Call(l.primitive_mirror(Primitive::Double).1),
        W::RefEq,
        W::I32Or,
        W::LocalGet(slots),
        W::I32Add,
        W::LocalSet(slots),
    ]);
    increment(index, c);
    c.extend([
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(slots),
        W::I32Const(200),
        W::I32GtU,
    ]);
    reject(l, c);
    if constants {
        c.push(W::LocalGet(3));
        c.extend(standard::backing(l.runtime_string(), chars));
        c.extend([
            W::LocalSet(recipe),
            W::LocalGet(4),
            cast(array),
            W::ArrayLen,
            W::LocalSet(count),
        ]);
    } else {
        c.extend([
            W::I32Const(1),
            W::LocalGet(argc),
            W::ArrayNew(chars),
            W::LocalSet(recipe),
        ]);
    }
    // Freeze the rendered constants at linkage. Entry zero holds UTF-16 recipe units.
    c.extend([
        W::LocalGet(count),
        W::I32Const(1),
        W::I32Add,
        W::ArrayNewDefault(array),
        W::LocalTee(snapshot),
        cast(array),
        W::I32Const(0),
        W::LocalGet(recipe),
        W::ArraySet(array),
    ]);
    if constants {
        scan(recipe, index, ch, chars, c);
        c.extend([W::LocalGet(ch), W::I32Const(1), W::I32Eq, W::If(EMPTY)]);
        increment(args, c);
        c.extend([
            W::End,
            W::LocalGet(ch),
            W::I32Const(2),
            W::I32Eq,
            W::If(EMPTY),
            W::LocalGet(values),
            W::LocalGet(count),
            W::I32GeU,
        ]);
        reject(l, c);
        c.extend([
            W::LocalGet(4),
            cast(array),
            W::LocalGet(values),
            W::ArrayGet(array),
            W::LocalSet(temp),
        ]);
        nonnull(temp, l, c);
        increment(values, c);
        c.extend([
            W::LocalGet(snapshot),
            cast(array),
            W::LocalGet(values),
            W::LocalGet(temp),
            W::Call(static_call(
                caller,
                Builtin::String,
                "valueOf",
                "(Ljava/lang/Object;)Ljava/lang/String;",
                l,
            )?),
            W::ArraySet(array),
            W::End,
            W::Br(0),
            W::End,
            W::End,
            W::LocalGet(args),
            W::LocalGet(argc),
            W::I32Ne,
            W::LocalGet(values),
            W::LocalGet(count),
            W::I32Ne,
            W::I32Or,
        ]);
        reject(l, c);
    }
    c.extend([
        W::LocalGet(2),
        W::LocalGet(snapshot),
        W::I32Const(CONCAT_SITE),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(l.builtin_instance(HANDLE)),
        W::I32Const(1),
        W::StructNew(l.builtin_instance(Builtin::Language(Class::ConstantCallSite))),
    ]);
    let mut locals = vec![PAYLOAD; 3];
    locals.extend([ValType::I32; 7]);
    Ok(locals)
}

pub(super) fn dispatch<R: Read + Seek>(
    class: u32,
    array: u32,
    locals: &mut Vec<ValType>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let start = 3 + locals.len() as u32;
    let (recipe, builder, index, ch, args, values) =
        (start, start + 1, start + 2, start + 3, start + 4, start + 5);
    locals.extend([
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        ValType::I32,
    ]);
    let chars = l.classes.load("[C")?;
    let sb = Builtin::StringBuilder;
    let (ty, init) = collections::constructor(class, sb, "()V", l)?;
    let append = virtual_call(
        sb,
        "append",
        "(Ljava/lang/Object;)Ljava/lang/StringBuilder;",
        l,
    )?;
    field(class, KIND, 0, c);
    c.extend([
        W::I32Const(CONCAT_SITE),
        W::I32Eq,
        W::If(EMPTY),
        W::StructNewDefault(ty),
        W::LocalTee(builder),
        W::Call(init),
    ]);
    field(class, TARGET, 0, c);
    c.extend([
        cast(array),
        W::I32Const(0),
        W::ArrayGet(array),
        W::LocalSet(recipe),
    ]);
    scan(recipe, index, ch, chars, c);
    c.extend([
        W::LocalGet(ch),
        W::I32Const(1),
        W::I32Eq,
        W::If(EMPTY),
        W::LocalGet(builder),
        W::LocalGet(1),
        cast(array),
        W::LocalGet(args),
        W::ArrayGet(array),
        W::Call(append),
        W::Drop,
    ]);
    increment(args, c);
    c.extend([
        W::Br(1),
        W::End,
        W::LocalGet(ch),
        W::I32Const(2),
        W::I32Eq,
        W::If(EMPTY),
    ]);
    increment(values, c);
    c.push(W::LocalGet(builder));
    field(class, TARGET, 0, c);
    c.extend([
        cast(array),
        W::LocalGet(values),
        W::ArrayGet(array),
        W::Call(append),
        W::Drop,
        W::Br(1),
        W::End,
        W::LocalGet(builder),
        W::LocalGet(ch),
        W::Call(virtual_call(
            sb,
            "append",
            "(C)Ljava/lang/StringBuilder;",
            l,
        )?),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(builder),
        W::Call(virtual_call(sb, "toString", "()Ljava/lang/String;", l)?),
        W::Return,
        W::End,
    ]);
    Ok(())
}
