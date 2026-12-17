//! InvocationHandler for getter interfaces backed by CompositeData.
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive,
    documents::{cast, field, nonnull},
    instant::static_call,
};
use W::*;
const E: BlockType = BlockType::Empty;
const CLASS_DESC: &str = "()Ljava/lang/Class;";
const INFO: Builtin = builtin(CompositeData);
const NAME: u32 = 4;
const PROP: u32 = 5;
const OTHER: u32 = 6;
const RESULT: u32 = 7;
type Code = Vec<W<'static>>;
pub(super) fn init<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) {
    c.extend([LocalGet(1), RefIsNull, If(E)]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        Call(word("compositeData", l)),
        c,
    );
    c.extend([
        End,
        LocalGet(0),
        cast(id),
        LocalGet(1),
        StructSet {
            struct_type_index: id,
            field_index: 0,
        },
    ]);
}
pub(super) fn invoke<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let s = Builtin::String;
    let eq = virtual_call(s, "equals", TEST, l)?;
    let method = Builtin::Method;
    let get_name = virtual_call(method, "getName", TEXT, l)?;
    let name_of_class = virtual_call(Builtin::Class, "getName", TEXT, l)?;
    let obj = l.classes.load_builtin(Builtin::Object);
    l.classes.load("[Ljava/lang/Object;")?;
    let array = l.classes.reference_array().expect("Object array storage");
    nonnull(2, l, c);
    c.extend([
        LocalGet(2),
        Call(get_name),
        LocalSet(NAME),
        LocalGet(2),
        Call(virtual_call(method, "getDeclaringClass", CLASS_DESC, l)?),
        Call(l.class_mirror(obj).1),
        RefEq,
        If(E),
    ]);
    c.extend([
        LocalGet(NAME),
        Call(word("toString", l)),
        Call(eq),
        If(E),
        Call(word("Proxy[", l)),
    ]);
    field(id, 0, 0, c);
    c.extend([
        Call(l.object_to_string()?),
        Call(word("]", l)),
        Call(l.concatenate_strings(3)),
        Return,
        End,
    ]);
    c.extend([LocalGet(NAME), Call(word("hashCode", l)), Call(eq), If(E)]);
    field(id, 0, 0, c);
    c.extend([
        Call(virtual_call(Builtin::Object, "hashCode", "()I", l)?),
        I32Const(0x43444948),
        I32Add,
        Call(static_call(
            id,
            Builtin::Wrapper(Primitive::Int),
            "valueOf",
            "(I)Ljava/lang/Integer;",
            l,
        )?),
        Return,
        End,
    ]);
    c.extend([
        LocalGet(NAME),
        Call(word("equals", l)),
        Call(eq),
        If(E),
        LocalGet(3),
        cast(array),
        I32Const(0),
        ArrayGet(array),
        LocalSet(OTHER),
        Block(E),
        LocalGet(OTHER),
        RefIsNull,
        BrIf(0),
        LocalGet(1),
        Call(l.object_class_function()),
        LocalGet(OTHER),
        Call(l.object_class_function()),
        RefEq,
        I32Eqz,
        BrIf(0),
        LocalGet(OTHER),
        Call(static_call(
            id,
            Builtin::Proxy,
            "getInvocationHandler",
            "(Ljava/lang/Object;)Ljava/lang/reflect/InvocationHandler;",
            l,
        )?),
        LocalTee(OTHER),
    ]);
    l.type_test(id, c);
    c.extend([I32Eqz, BrIf(0)]);
    field(id, 0, 0, c);
    field(id, 0, OTHER, c);
    c.extend([
        Call(virtual_call(Builtin::Object, "equals", TEST, l)?),
        LocalSet(RESULT),
        End,
        LocalGet(RESULT),
        Call(static_call(
            id,
            Builtin::Wrapper(Primitive::Boolean),
            "valueOf",
            "(Z)Ljava/lang/Boolean;",
            l,
        )?),
        Return,
        End,
        LocalGet(2),
        LocalGet(0),
        LocalGet(3),
        Call(virtual_call(
            method,
            "invoke",
            "(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        Return,
        End,
    ]);
    // Derive a property only for non-void, no-argument accessors. The "is"
    // prefix additionally requires the primitive boolean return type.
    let starts = virtual_call(s, "startsWith", "(Ljava/lang/String;)Z", l)?;
    let substring = virtual_call(s, "substring", "(I)Ljava/lang/String;", l)?;
    c.extend([
        Block(E),
        Block(E),
        LocalGet(2),
        Call(virtual_call(method, "getParameterCount", "()I", l)?),
        BrIf(0),
        LocalGet(2),
        Call(virtual_call(method, "getReturnType", CLASS_DESC, l)?),
        Call(name_of_class),
        LocalTee(OTHER),
        Call(word("void", l)),
        Call(eq),
        BrIf(0),
        LocalGet(NAME),
        LocalGet(NAME),
        Call(word("get", l)),
        Call(starts),
        If(BlockType::Result(ValType::I32)),
        I32Const(3),
        Else,
        LocalGet(NAME),
        Call(word("is", l)),
        Call(starts),
        I32Eqz,
        BrIf(1),
        LocalGet(OTHER),
        Call(word("boolean", l)),
        Call(eq),
        I32Eqz,
        BrIf(1),
        I32Const(2),
        End,
        Call(substring),
        LocalTee(PROP),
        Call(virtual_call(s, "length", "()I", l)?),
        BrIf(1),
        End,
        Call(word("Method is not getter: ", l)),
        LocalGet(NAME),
        Call(l.concatenate_strings(2)),
        LocalSet(OTHER),
    ]);
    let illegal = l.exception(Builtin::IllegalArgumentException);
    exceptions::throw_new_with_message(illegal, LocalGet(OTHER), c);
    c.push(End);
    let contains = virtual_call(INFO, "containsKey", "(Ljava/lang/String;)Z", l)?;
    let get = virtual_call(INFO, "get", "(Ljava/lang/String;)Ljava/lang/Object;", l)?;
    for local in [PROP, OTHER] {
        if local == OTHER {
            c.extend([
                LocalGet(PROP),
                Call(static_call(
                    id,
                    Builtin::by_name("java/beans/Introspector").unwrap(),
                    "decapitalize",
                    "(Ljava/lang/String;)Ljava/lang/String;",
                    l,
                )?),
                LocalSet(OTHER),
            ]);
        }
        field(id, 0, 0, c);
        c.extend([LocalGet(local), Call(contains), If(E)]);
        field(id, 0, 0, c);
        c.extend([LocalGet(local), Call(get), Return, End]);
    }
    c.extend([
        Call(word("No CompositeData item ", l)),
        LocalGet(PROP),
        LocalGet(PROP),
        LocalGet(OTHER),
        Call(eq),
        If(BlockType::Result(PAYLOAD)),
        Call(word("", l)),
        Else,
        Call(word(" or ", l)),
        LocalGet(OTHER),
        Call(l.concatenate_strings(2)),
        End,
        Call(word(" to match ", l)),
        LocalGet(NAME),
        Call(l.concatenate_strings(5)),
        LocalSet(OTHER),
    ]);
    exceptions::throw_new_with_message(illegal, LocalGet(OTHER), c);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}
