//! Explicit SwitchBootstraps calls use runtime labels. javac invokedynamic
//! sites keep the specialized lowering in bytecode/switch.rs.
use super::*;

pub(super) const OWNER: Builtin = Builtin::Language(Class::SwitchBootstraps);
pub(super) const DESC: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;[Ljava/lang/Object;)Ljava/lang/invoke/CallSite;";
const TYPE_SWITCH: i32 = FORMAT_TEMPLATE + 1;
const ENUM_SWITCH: i32 = TYPE_SWITCH + 1;
const INT: Builtin = Builtin::Wrapper(Primitive::Int);
const EMPTY: BlockType = BlockType::Empty;

fn reject<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(EMPTY));
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(W::End);
}

pub(super) fn create<R: Read + Seek>(
    enums: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let mt = method_type::BUILTIN;
    let parameter = virtual_call(mt, "parameterType", "(I)Ljava/lang/Class;", l)?;
    let int = l.primitive_mirror(Primitive::Int).1;
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let (selector, snapshot, label, len, i) = (4, 5, 6, 7, 8);
    nonnull(2, l, c);
    c.extend([
        W::LocalGet(2),
        W::Call(virtual_call(mt, "parameterCount", "()I", l)?),
        W::I32Const(2),
        W::I32Ne,
    ]);
    reject(l, c);
    c.extend([
        W::LocalGet(2),
        W::Call(virtual_call(mt, "returnType", "()Ljava/lang/Class;", l)?),
        W::Call(int),
        W::RefEq,
        W::LocalGet(2),
        W::I32Const(1),
        W::Call(parameter),
        W::Call(int),
        W::RefEq,
        W::I32And,
        W::I32Eqz,
    ]);
    reject(l, c);
    c.extend([
        W::LocalGet(2),
        W::I32Const(0),
        W::Call(parameter),
        W::LocalSet(selector),
    ]);
    if enums {
        c.extend([
            W::LocalGet(selector),
            W::Call(virtual_call(Builtin::Class, "isEnum", "()Z", l)?),
            W::I32Eqz,
        ]);
        reject(l, c);
    }
    nonnull(3, l, c);
    c.extend([
        W::LocalGet(3),
        cast(array),
        W::ArrayLen,
        W::LocalTee(len),
        W::ArrayNewDefault(array),
        W::LocalSet(snapshot),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(i),
        W::LocalGet(len),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(3),
        cast(array),
        W::LocalGet(i),
        W::ArrayGet(array),
        W::LocalSet(label),
    ]);
    let string = l.classes.load_builtin(Builtin::String);
    c.push(W::LocalGet(label));
    l.type_test(string, c);
    if enums {
        c.extend([
            W::LocalGet(label),
            W::LocalGet(selector),
            W::RefEq,
            W::I32Or,
        ]);
    } else {
        for kind in [Builtin::Class, INT] {
            let id = l.classes.load_builtin(kind);
            c.push(W::LocalGet(label));
            l.type_test(id, c);
            c.push(W::I32Or);
        }
    }
    c.push(W::I32Eqz);
    reject(l, c);
    c.extend([
        W::LocalGet(snapshot),
        cast(array),
        W::LocalGet(i),
        W::LocalGet(label),
        W::ArraySet(array),
        W::LocalGet(i),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(i),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(2),
        W::LocalGet(snapshot),
        W::I32Const(if enums { ENUM_SWITCH } else { TYPE_SWITCH }),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(l.builtin_instance(HANDLE)),
        W::I32Const(1),
        W::StructNew(l.builtin_instance(Builtin::Language(Class::ConstantCallSite))),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, ValType::I32])
}

pub(super) fn dispatch<R: Read + Seek>(
    class: u32,
    array: u32,
    locals: &mut Vec<ValType>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let labels = 3 + locals.len() as u32;
    let (value, label, index, len) = (labels + 1, labels + 2, labels + 3, labels + 4);
    locals.extend([PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, ValType::I32]);
    field(class, KIND, 0, c);
    c.extend([
        W::I32Const(TYPE_SWITCH),
        W::I32Sub,
        W::I32Const(1),
        W::I32LeU,
        W::If(EMPTY),
    ]);
    field(class, TARGET, 0, c);
    let int_value = virtual_call(INT, "intValue", "()I", l)?;
    c.extend([
        W::LocalTee(labels),
        cast(array),
        W::ArrayLen,
        W::LocalSet(len),
        W::LocalGet(1),
        cast(array),
        W::I32Const(1),
        W::ArrayGet(array),
        W::Call(int_value),
        W::LocalTee(index),
        W::LocalGet(len),
        W::I32GtU,
        W::If(EMPTY),
    ]);
    throw(Builtin::IndexOutOfBoundsException, l, c);
    c.extend([
        W::End,
        W::LocalGet(1),
        cast(array),
        W::I32Const(0),
        W::ArrayGet(array),
        W::LocalTee(value),
        W::RefIsNull,
        W::If(EMPTY),
        W::I32Const(-1),
        W::LocalSet(index),
        W::Else,
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(index),
        W::LocalGet(len),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(labels),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalSet(label),
    ]);
    let mirror = l.classes.load_builtin(Builtin::Class);
    c.push(W::LocalGet(label));
    l.type_test(mirror, c);
    c.extend([
        W::If(EMPTY),
        W::LocalGet(label),
        W::LocalGet(value),
        W::Call(virtual_call(
            Builtin::Class,
            "isInstance",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::BrIf(2),
        W::Else,
    ]);
    field(class, KIND, 0, c);
    c.extend([
        W::I32Const(ENUM_SWITCH),
        W::I32Eq,
        W::If(EMPTY),
        W::LocalGet(label),
        W::LocalGet(value),
        W::Call(virtual_call(
            Builtin::Enum,
            "name",
            "()Ljava/lang/String;",
            l,
        )?),
        W::Call(l.string_equals()),
        W::BrIf(3),
        W::Else,
    ]);
    let integer = l.classes.load_builtin(INT);
    c.push(W::LocalGet(label));
    l.type_test(integer, c);
    c.push(W::If(EMPTY));
    for (ty, name, desc) in [
        (Builtin::Number, "intValue", "()I"),
        (Builtin::Wrapper(Primitive::Char), "charValue", "()C"),
    ] {
        let id = l.classes.load_builtin(ty);
        c.push(W::LocalGet(value));
        l.type_test(id, c);
        c.extend([
            W::If(EMPTY),
            W::LocalGet(value),
            W::Call(virtual_call(ty, name, desc, l)?),
            W::LocalGet(label),
            W::Call(int_value),
            W::I32Eq,
            W::BrIf(5),
            W::End,
        ]);
    }
    c.extend([
        W::Else,
        W::LocalGet(label),
        W::LocalGet(value),
        W::Call(virtual_call(
            Builtin::String,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::BrIf(4),
        W::End,
        W::End,
        W::End,
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::End,
        W::LocalGet(index),
        W::Call(static_call(
            class,
            INT,
            "valueOf",
            "(I)Ljava/lang/Integer;",
            l,
        )?),
        W::Return,
        W::End,
    ]);
    Ok(())
}
