//! Explicit SwitchBootstraps calls use runtime labels. javac invokedynamic
//! sites keep the specialized lowering in bytecode/switch.rs.
use super::*;
use crate::wasm::bytecode::{arrays::Helper as ArrayHelper, http};
use crate::wasm::bytecode::{class_file::Class as Api, exceptions::TAG};
use wasm_encoder::HeapType;

const ENUM_DESC: Builtin = Builtin::ClassFileApi(Api::EnumDesc);

pub(super) const OWNER: Builtin = Builtin::Language(Class::SwitchBootstraps);
pub(super) const DESC: &str = "(Ljava/lang/invoke/MethodHandles$Lookup;Ljava/lang/String;Ljava/lang/invoke/MethodType;[Ljava/lang/Object;)Ljava/lang/invoke/CallSite;";
const TYPE_SWITCH: i32 = FORMAT_TEMPLATE + 1;
const MAPPED_ENUM: i32 = TYPE_SWITCH + 1;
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
    // A caller may supply a covariant array such as String[].
    let storage = l.classes.reference_array().expect("Object[] storage");
    let (selector, snapshot, label, len, i) = (4, 5, 6, 7, 8);
    let modern = l.classes.target_release() >= 25;
    let names = 9;
    nonnull(2, l, c);
    if modern && !enums {
        // Java 25 reads the selector before checking the signature.
        c.extend([W::LocalGet(2), W::I32Const(0), W::Call(parameter), W::Drop]);
    }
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
    if !enums && !modern {
        c.extend([
            W::LocalGet(selector),
            W::Call(virtual_call(Builtin::Class, "isPrimitive", "()Z", l)?),
        ]);
        reject(l, c);
    }
    nonnull(3, l, c);
    c.extend([W::LocalGet(3), cast(storage), W::ArrayLen, W::LocalSet(len)]);
    if enums && modern {
        c.extend([
            W::LocalGet(len),
            W::If(EMPTY),
            W::LocalGet(len),
            W::ArrayNewDefault(array),
            W::LocalSet(names),
            W::End,
        ]);
    }
    c.extend([
        // Tail slots hold the caller lookup and the optional ordinal map.
        W::LocalGet(len),
        W::I32Const(2),
        W::I32Add,
        W::ArrayNewDefault(array),
        W::LocalTee(snapshot),
        cast(array),
        W::LocalGet(len),
        W::LocalGet(0),
        W::ArraySet(array),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(i),
        W::LocalGet(len),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(3),
        cast(storage),
        W::LocalGet(i),
        W::ArrayGet(storage),
        W::LocalSet(label),
    ]);
    let string = l.classes.load_builtin(Builtin::String);
    c.push(W::LocalGet(label));
    l.type_test(string, c);
    if enums {
        c.push(W::If(EMPTY));
        if modern {
            c.extend([
                W::LocalGet(names),
                W::RefIsNull,
                W::I32Eqz,
                W::If(EMPTY),
                W::LocalGet(names),
                cast(array),
                W::LocalGet(i),
                W::LocalGet(label),
                W::ArraySet(array),
                W::End,
            ]);
        }
        // Convert names at bootstrap so illegal names fail before invocation.
        let owner = l.classes.load_builtin(OWNER);
        c.extend([
            W::LocalGet(selector),
            W::Call(virtual_call(
                Builtin::Class,
                "describeConstable",
                "()Ljava/util/Optional;",
                l,
            )?),
            W::Call(virtual_call(
                Builtin::Http(http::Class::Optional),
                "get",
                "()Ljava/lang/Object;",
                l,
            )?),
            W::LocalGet(label),
            W::Call(static_call(
                owner,
                ENUM_DESC,
                "of",
                "(Ljava/lang/constant/ClassDesc;Ljava/lang/String;)Ljava/lang/Enum$EnumDesc;",
                l,
            )?),
            W::LocalSet(label),
        ]);
        if modern {
            // JDK 25 replaces elements of a clone with the original array type.
            c.extend([
                W::LocalGet(3),
                W::LocalGet(label),
                W::Call(l.array_helper(ArrayHelper::Store)),
            ]);
        }
        c.extend([
            W::Else,
            W::LocalGet(label),
            W::LocalGet(selector),
            W::RefEq,
            W::I32Eqz,
        ]);
        reject(l, c);
        c.extend([W::RefNull(NULL_REF), W::LocalSet(names), W::End]);
    } else {
        for kind in [Builtin::Class, INT, ENUM_DESC] {
            let id = l.classes.load_builtin(kind);
            c.push(W::LocalGet(label));
            l.type_test(id, c);
            c.push(W::I32Or);
        }
        c.push(W::I32Eqz);
        reject(l, c);
    }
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
        W::LocalGet(snapshot),
        cast(array),
        W::LocalGet(len),
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(names),
        W::ArraySet(array),
        W::LocalGet(2),
        W::LocalGet(snapshot),
        W::I32Const(TYPE_SWITCH),
        W::I32Const(MAPPED_ENUM),
        W::LocalGet(names),
        W::RefIsNull,
        W::Select,
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::StructNew(l.builtin_instance(HANDLE)),
        W::I32Const(1),
        W::StructNew(l.builtin_instance(Builtin::Language(Class::ConstantCallSite))),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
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
        W::I32Const(2),
        W::I32Sub,
        W::LocalSet(len),
        W::LocalGet(1),
        cast(array),
        W::I32Const(1),
        W::ArrayGet(array),
        W::Call(int_value),
        W::LocalSet(index),
        W::LocalGet(1),
        cast(array),
        W::I32Const(0),
        W::ArrayGet(array),
        W::LocalSet(value),
        W::Block(EMPTY),
    ]);
    if l.classes.target_release() >= 25 {
        field(class, KIND, 0, c);
        c.extend([
            W::I32Const(MAPPED_ENUM),
            W::I32Eq,
            W::If(EMPTY),
            W::LocalGet(value),
            W::RefIsNull,
            W::If(EMPTY),
            W::I32Const(-1),
            W::LocalSet(index),
            W::Br(2),
            W::End,
            W::LocalGet(index),
            W::I32Eqz,
            W::If(EMPTY),
        ]);
        mapped_index(array, labels, value, len, index, locals, l, c)?;
        c.extend([W::Br(2), W::End, W::End]);
    }
    c.extend([
        W::LocalGet(index),
        W::LocalGet(len),
        W::I32GtU,
        W::If(EMPTY),
    ]);
    throw(Builtin::IndexOutOfBoundsException, l, c);
    c.extend([
        W::End,
        W::LocalGet(value),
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
            W::BrIf(4),
            W::End,
        ]);
    }
    c.extend([W::Else, W::LocalGet(label)]);
    let string = l.classes.load_builtin(Builtin::String);
    l.type_test(string, c);
    c.extend([
        W::If(EMPTY),
        W::LocalGet(label),
        W::LocalGet(value),
        W::Call(virtual_call(
            Builtin::String,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        W::BrIf(4),
        W::Else,
    ]);
    let scratch = 3 + locals.len() as u32;
    locals.push(PAYLOAD);
    enum_match(array, labels, value, label, index, len, scratch, l, c)?;
    c.extend([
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

// The snapshot holds an unresolved descriptor, the resolved singleton, or
// null for a failed lookup. A different selector class must leave it unresolved.
fn enum_match<R: Read + Seek>(
    array: u32,
    labels: u32,
    value: u32,
    label: u32,
    index: u32,
    len: u32,
    scratch: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let desc = l.classes.load_builtin(ENUM_DESC);
    let enum_class = l.classes.load_builtin(Builtin::Enum);
    let lookup = [
        W::LocalGet(labels),
        cast(array),
        W::LocalGet(len),
        W::ArrayGet(array),
    ];
    c.push(W::LocalGet(label));
    l.type_test(desc, c);
    c.extend([W::If(EMPTY), W::LocalGet(value)]);
    l.type_test(enum_class, c);
    c.extend([
        W::If(EMPTY),
        W::Block(EMPTY),
        W::Block(BlockType::Result(PAYLOAD)),
        W::Block(BlockType::Result(PAYLOAD)),
        W::TryTable(
            EMPTY,
            std::borrow::Cow::Borrowed(&[wasm_encoder::Catch::One { tag: TAG, label: 0 }]),
        ),
        W::LocalGet(label),
        W::Call(virtual_call(
            Builtin::ClassFileApi(Api::DynamicConstantDesc),
            "constantType",
            "()Ljava/lang/constant/ClassDesc;",
            l,
        )?),
    ]);
    c.extend_from_slice(&lookup);
    c.extend([
        W::Call(virtual_call(
            Builtin::ClassFileApi(Api::ConstantDesc),
            "resolveConstantDesc",
            "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Object;",
            l,
        )?),
        W::LocalGet(value),
        W::Call(virtual_call(
            Builtin::Enum,
            "getDeclaringClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::RefEq,
        W::I32Eqz,
        W::BrIf(3),
        W::LocalGet(label),
    ]);
    c.extend_from_slice(&lookup);
    c.extend([
        W::Call(virtual_call(
            ENUM_DESC,
            "resolveConstantDesc",
            "(Ljava/lang/invoke/MethodHandles$Lookup;)Ljava/lang/Enum;",
            l,
        )?),
        W::Br(2),
        W::End,
        W::Unreachable,
        W::End,
        W::LocalTee(scratch),
        W::RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::IllegalArgumentException),
        )),
        W::LocalGet(scratch),
        W::RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::ReflectiveOperationException),
        )),
        W::I32Or,
        W::I32Eqz,
        W::If(EMPTY),
        W::LocalGet(scratch),
        W::Throw(TAG),
        W::End,
        W::RefNull(NULL_REF),
        W::End,
        W::LocalSet(label),
        W::LocalGet(labels),
        cast(array),
        W::LocalGet(index),
        W::LocalGet(label),
        W::ArraySet(array),
        W::End,
        W::End,
        W::End,
        W::LocalGet(label),
        W::LocalGet(value),
        W::RefEq,
    ]);
    Ok(())
}

// A constants-only enum switch with restart zero uses ordinals. Build the
// mapping on the first non-null call, after enum initialization. Publish the
// complete array so a concurrent invocation can never see a partial map.
fn mapped_index<R: Read + Seek>(
    array: u32,
    labels: u32,
    value: u32,
    len: u32,
    index: u32,
    locals: &mut Vec<ValType>,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let names = 3 + locals.len() as u32;
    let (constants, map, ordinal, name) = (names + 1, names + 2, names + 3, names + 4);
    locals.extend([PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD]);
    let ints = l.classes.load("[I")?;
    let storage = l.classes.reference_array().expect("Object[] storage");
    let slot = [
        W::LocalGet(labels),
        cast(array),
        W::LocalGet(len),
        W::I32Const(1),
        W::I32Add,
    ];
    c.extend_from_slice(&slot);
    c.extend([
        W::ArrayGet(array),
        W::LocalTee(names),
        W::RefTestNonNull(HeapType::Concrete(ints)),
        W::If(EMPTY),
        W::LocalGet(names),
        W::LocalSet(map),
        W::Else,
        W::LocalGet(value),
        W::Call(virtual_call(
            Builtin::Enum,
            "getDeclaringClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::Call(virtual_call(
            Builtin::Class,
            "getEnumConstants",
            "()[Ljava/lang/Object;",
            l,
        )?),
        W::LocalTee(constants),
        cast(storage),
        W::ArrayLen,
        W::ArrayNewDefault(ints),
        W::LocalSet(map),
        W::I32Const(0),
        W::LocalSet(ordinal),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(ordinal),
        W::LocalGet(map),
        cast(ints),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(constants),
        cast(storage),
        W::LocalGet(ordinal),
        W::ArrayGet(storage),
        W::Call(virtual_call(
            Builtin::Enum,
            "name",
            "()Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(name),
        W::I32Const(0),
        W::LocalSet(index),
        W::Block(EMPTY),
        W::Loop(EMPTY),
        W::LocalGet(index),
        W::LocalGet(len),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(names),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalGet(name),
        W::Call(l.string_equals()),
        W::BrIf(1),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(map),
        cast(ints),
        W::LocalGet(ordinal),
        W::LocalGet(index),
        W::ArraySet(ints),
        W::LocalGet(ordinal),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(ordinal),
        W::Br(0),
        W::End,
        W::End,
    ]);
    c.extend_from_slice(&slot);
    c.extend([
        W::LocalGet(map),
        W::ArraySet(array),
        W::End,
        W::LocalGet(map),
        cast(ints),
        W::LocalGet(value),
        W::Call(virtual_call(Builtin::Enum, "ordinal", "()I", l)?),
        W::ArrayGet(ints),
        W::LocalSet(index),
    ]);
    Ok(())
}
