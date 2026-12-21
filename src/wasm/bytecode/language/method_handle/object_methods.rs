//! Direct ObjectMethods.bootstrap calls. Unlike javac's indy sites, callers
//! can supply arbitrary getter handles and choose the component order.
use super::*;
use crate::wasm::bytecode::{classes::OBJECT, collections};
use W::*;
const E: BlockType = BlockType::Empty;
const EQ: i32 = CONCAT_SITE + 1;
const HASH: i32 = EQ + 1;
const TEXT: i32 = HASH + 1;
pub(super) const LAST: i32 = TEXT;
const MT: Builtin = method_type::BUILTIN;
const SB: Builtin = Builtin::StringBuilder;
type Code = Vec<W<'static>>;

fn reject<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) {
    c.push(If(E));
    throw(Builtin::IllegalArgumentException, l, c);
    c.push(End);
}

fn get(arr: u32, local: u32, index: i32, c: &mut Code) {
    c.extend([LocalGet(local), cast(arr), I32Const(index), ArrayGet(arr)]);
}

fn fixed(array: u32, size: u32) -> W<'static> {
    ArrayNewFixed {
        array_type_index: array,
        array_size: size,
    }
}

pub(super) fn create<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let handles = l.classes.load("[Ljava/lang/invoke/MethodHandle;")?;
    let strings = l.classes.load("[Ljava/lang/String;")?;
    let classes = l.classes.load("[Ljava/lang/Class;")?;
    let handle = l.builtin_instance(HANDLE);
    let (len, i, getter, kind, mt, names, snapshot, site) = (6, 7, 8, 9, 10, 11, 12, 13);
    for n in 0..6 {
        nonnull(n, l, c);
    }
    c.extend([
        LocalGet(5),
        cast(handles),
        ArrayLen,
        LocalTee(len),
        ArrayNewDefault(array),
        LocalSet(snapshot),
        Block(E),
        Loop(E),
        LocalGet(i),
        LocalGet(len),
        I32GeU,
        BrIf(1),
        LocalGet(5),
        cast(handles),
        LocalGet(i),
        ArrayGet(handles),
        LocalSet(getter),
    ]);
    nonnull(getter, l, c);
    field(handle, TYPE, getter, c);
    c.extend([
        LocalTee(mt),
        Call(virtual_call(MT, "parameterCount", "()I", l)?),
        I32Const(1),
        I32Ne,
    ]);
    reject(l, c);
    c.extend([
        LocalGet(mt),
        I32Const(0),
        Call(virtual_call(MT, "parameterType", "(I)Ljava/lang/Class;", l)?),
        LocalGet(3),
        RefEq,
        I32Eqz,
        LocalGet(mt),
        Call(virtual_call(MT, "returnType", "()Ljava/lang/Class;", l)?),
        Call(VOID.mirror(l)),
        RefEq,
        I32Or,
    ]);
    reject(l, c);
    c.extend([
        LocalGet(snapshot),
        cast(array),
        LocalGet(i),
        LocalGet(getter),
        ArraySet(array),
        LocalGet(i),
        I32Const(1),
        I32Add,
        LocalSet(i),
        Br(0),
        End,
        End,
    ]);
    let method = l.classes.load_builtin(MT);
    c.push(LocalGet(2));
    l.type_test(method, c);
    c.extend([
        LocalTee(site),
        I32Eqz,
        If(E),
        LocalGet(2),
        Call(Type::Reference(handle).mirror(l)),
        RefEq,
        I32Eqz,
    ]);
    reject(l, c);
    c.push(End);
    let string = l.classes.load_builtin(Builtin::String);
    for (name, k, result) in [
        ("equals", EQ, Type::Primitive(Primitive::Boolean)),
        ("hashCode", HASH, Type::Primitive(Primitive::Int)),
        ("toString", TEXT, Type::Reference(string)),
    ] {
        c.extend([
            LocalGet(1),
            Call(concat::word(name, l)),
            Call(l.string_equals()),
            If(E),
            I32Const(k),
            LocalSet(kind),
            Call(result.mirror(l)),
            LocalGet(3),
        ]);
        if k == EQ {
            c.extend([
                Call(Type::Reference(OBJECT).mirror(l)),
                fixed(classes, 2),
                Call(static_call(
                    class,
                    MT,
                    "methodType",
                    "(Ljava/lang/Class;[Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
                    l,
                )?),
            ]);
        } else {
            c.push(Call(static_call(
                class,
                MT,
                "methodType",
                "(Ljava/lang/Class;Ljava/lang/Class;)Ljava/lang/invoke/MethodType;",
                l,
            )?));
        }
        c.extend([LocalSet(mt), End]);
    }
    c.extend([LocalGet(kind), I32Eqz]);
    reject(l, c);
    c.extend([
        LocalGet(site),
        If(E),
        LocalGet(mt),
        LocalGet(2),
        Call(virtual_call(MT, "equals", "(Ljava/lang/Object;)Z", l)?),
        I32Eqz,
    ]);
    reject(l, c);
    c.extend([
        End,
        LocalGet(kind),
        I32Const(TEXT),
        I32Eq,
        If(E),
        LocalGet(4),
        Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        If(BlockType::Result(PAYLOAD)),
        I32Const(0),
        ArrayNewDefault(strings),
        Else,
        LocalGet(4),
        Call(concat::word(";", l)),
        Call(virtual_call(
            Builtin::String,
            "split",
            "(Ljava/lang/String;)[Ljava/lang/String;",
            l,
        )?),
        End,
        LocalTee(names),
        cast(strings),
        ArrayLen,
        LocalGet(len),
        I32Ne,
    ]);
    reject(l, c);
    c.extend([
        End,
        LocalGet(mt),
        LocalGet(3),
        LocalGet(names),
        LocalGet(snapshot),
        fixed(array, 3),
        LocalGet(kind),
        I32Const(0),
        RefNull(NULL_REF),
        StructNew(handle),
        LocalSet(getter),
        LocalGet(site),
        If(BlockType::Result(PAYLOAD)),
        LocalGet(getter),
        I32Const(1),
        StructNew(l.builtin_instance(Builtin::Language(Class::ConstantCallSite))),
        Else,
        LocalGet(getter),
        End,
    ]);
    Ok(vec![
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}

pub(super) fn dispatch<R: Read + Seek>(
    class: u32,
    array: u32,
    locals: &mut Vec<ValType>,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let base = 3 + locals.len() as u32;
    let (target, owner, names, getters, x, y, getter, builder, v) = (
        base,
        base + 1,
        base + 2,
        base + 3,
        base + 4,
        base + 5,
        base + 6,
        base + 7,
        base + 8,
    );
    let (kind, len, i, hash) = (base + 9, base + 10, base + 11, base + 12);
    let strings = l.classes.load("[Ljava/lang/String;")?;
    locals.extend([PAYLOAD; 9]);
    locals.extend([ValType::I32; 4]);
    let boolean = static_call(
        class,
        Builtin::Wrapper(Primitive::Boolean),
        "valueOf",
        "(Z)Ljava/lang/Boolean;",
        l,
    )?;
    let int = static_call(
        class,
        Builtin::Wrapper(Primitive::Int),
        "valueOf",
        "(I)Ljava/lang/Integer;",
        l,
    )?;
    let (sb, init) = collections::constructor(class, SB, "()V", l)?;
    let append = virtual_call(
        SB,
        "append",
        "(Ljava/lang/Object;)Ljava/lang/StringBuilder;",
        l,
    )?;
    field(class, KIND, 0, c);
    c.extend([
        LocalTee(kind),
        I32Const(EQ),
        I32Sub,
        I32Const(2),
        I32LeU,
        If(E),
    ]);
    field(class, TARGET, 0, c);
    c.push(LocalSet(target));
    for (index, local) in [(0, owner), (1, names), (2, getters)] {
        get(array, target, index, c);
        c.push(LocalSet(local));
    }
    get(array, 1, 0, c);
    c.extend([
        LocalSet(x),
        LocalGet(getters),
        cast(array),
        ArrayLen,
        LocalSet(len),
        I32Const(0),
        LocalSet(i),
        I32Const(0),
        LocalSet(hash),
        LocalGet(kind),
        I32Const(EQ),
        I32Eq,
        If(E),
    ]);
    get(array, 1, 1, c);
    c.extend([
        LocalTee(y),
        LocalGet(x),
        RefEq,
        If(E),
        I32Const(1),
        Call(boolean),
        Return,
        End,
        LocalGet(owner),
        LocalGet(y),
        Call(virtual_call(
            Builtin::Class,
            "isInstance",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        I32Eqz,
        If(E),
        I32Const(0),
        Call(boolean),
        Return,
        End,
        End,
        LocalGet(kind),
        I32Const(TEXT),
        I32Eq,
        If(E),
        StructNewDefault(sb),
        LocalTee(builder),
        Call(init),
        LocalGet(builder),
        LocalGet(owner),
        Call(virtual_call(
            Builtin::Class,
            "getSimpleName",
            "()Ljava/lang/String;",
            l,
        )?),
        Call(append),
        Call(concat::word("[", l)),
        Call(append),
        Drop,
        End,
        Block(E),
        Loop(E),
        LocalGet(i),
        LocalGet(len),
        I32GeU,
        BrIf(1),
        LocalGet(getters),
        cast(array),
        // Each equality guard wraps the previous one, so the last
        // component is compared first. Hashing and rendering run forward.
        LocalGet(len),
        I32Const(1),
        I32Sub,
        LocalGet(i),
        I32Sub,
        LocalGet(i),
        LocalGet(kind),
        I32Const(EQ),
        I32Eq,
        Select,
        ArrayGet(array),
        LocalSet(getter),
    ]);
    let invoke = |arg, c: &mut Code, l: &mut Linker<R>| {
        c.extend([LocalGet(getter), LocalGet(arg), fixed(array, 1)]);
        field(class, TYPE, getter, c);
        c.push(Call(l.handle_dispatch()));
    };
    invoke(x, c, l);
    c.extend([
        LocalSet(v),
        LocalGet(kind),
        I32Const(EQ),
        I32Eq,
        If(E),
        LocalGet(v),
    ]);
    invoke(y, c, l);
    c.extend([
        Call(static_call(
            class,
            Builtin::Objects,
            "equals",
            "(Ljava/lang/Object;Ljava/lang/Object;)Z",
            l,
        )?),
        I32Eqz,
        If(E),
        I32Const(0),
        Call(boolean),
        Return,
        End,
        Else,
        LocalGet(kind),
        I32Const(HASH),
        I32Eq,
        If(E),
        LocalGet(hash),
        I32Const(31),
        I32Mul,
        LocalGet(v),
        Call(static_call(
            class,
            Builtin::Objects,
            "hashCode",
            "(Ljava/lang/Object;)I",
            l,
        )?),
        I32Add,
        LocalSet(hash),
        Else,
        LocalGet(i),
        If(E),
        LocalGet(builder),
        Call(concat::word(", ", l)),
        Call(append),
        Drop,
        End,
        LocalGet(builder),
        LocalGet(names),
        cast(strings),
        LocalGet(i),
        ArrayGet(strings),
        Call(append),
        Call(concat::word("=", l)),
        Call(append),
        LocalGet(v),
        Call(append),
        Drop,
        End,
        End,
        LocalGet(i),
        I32Const(1),
        I32Add,
        LocalSet(i),
        Br(0),
        End,
        End,
        LocalGet(kind),
        I32Const(EQ),
        I32Eq,
        If(E),
        I32Const(1),
        Call(boolean),
        Return,
        End,
        LocalGet(kind),
        I32Const(HASH),
        I32Eq,
        If(E),
        LocalGet(hash),
        Call(int),
        Return,
        End,
        LocalGet(builder),
        Call(concat::word("]", l)),
        Call(append),
        Call(virtual_call(SB, "toString", "()Ljava/lang/String;", l)?),
        Return,
        End,
    ]);
    Ok(())
}
