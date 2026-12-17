//! Indexed accessors add an int index and must agree with the array component.
use super::*;

pub(super) const INDEXED: Builtin = Builtin::Beans(IndexedPropertyDescriptor);
pub(in super::super) const READ: u32 = super::READ + FIELDS.len() as u32;
pub(in super::super) const WRITE: u32 = READ + 1;
pub(in super::super) const TYPE: u32 = READ + 2;

pub(super) fn conventional<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    validate_name(true, linker, code)?;
    let ctor = linker
        .construct(
            class,
            &reference(INDEXED, "<init>", INDEXED_NAMED),
            class,
            class,
        )?
        .expect("indexed constructor");
    code.extend([W::LocalGet(0), W::LocalGet(1), W::LocalGet(2)]);
    for prefix in ["get", "set", "get", "set"] {
        lookup::prefixed_name(prefix, 1, linker, code)?;
    }
    code.push(W::Call(ctor));
    Ok(vec![])
}

pub(super) fn init<R: Read + Seek>(
    class: u32,
    named: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let parent = linker.classes.load_builtin(PROPERTY);
    let signature = if named { NAMED_CTOR } else { METHOD_CTOR };
    let ctor = linker
        .construct(
            class,
            &reference(PROPERTY, "<init>", signature),
            parent,
            class,
        )?
        .expect("PropertyDescriptor constructor");
    let first = if named { 5 } else { 4 };
    code.extend((0..first).map(W::LocalGet));
    code.push(W::Call(ctor));
    let temp = first + 2;
    if named {
        let find = call(class, INTROSPECTOR, "findMethod", lookup::FIND, linker)?;
        let array = linker.classes.load("[Ljava/lang/Class;")?;
        let int = linker.primitive_mirror(Primitive::Int).1;
        let returns = virtual_call(Builtin::Method, "getReturnType", GET_CLASS, linker)?;
        let component = virtual_call(Builtin::Class, "getComponentType", GET_CLASS, linker)?;
        for (arg, write) in [(5, false), (6, true)] {
            code.extend([
                W::LocalGet(arg),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(2),
                W::LocalGet(arg),
                W::I32Const(if write { 2 } else { 1 }),
            ]);
            if write {
                code.extend([
                    W::LocalGet(5),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
                code.extend(get(class, super::TYPE, 0));
                code.extend([
                    W::LocalTee(temp),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                    W::LocalGet(temp),
                    W::Call(component),
                    W::End,
                    W::Else,
                    W::LocalGet(5),
                    W::Call(returns),
                    W::End,
                    W::LocalTee(temp),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                    W::Call(int),
                    W::LocalGet(temp),
                    W::ArrayNewFixed {
                        array_type_index: array,
                        array_size: 2,
                    },
                    W::End,
                ]);
            } else {
                code.extend([
                    W::Call(int),
                    W::ArrayNewFixed {
                        array_type_index: array,
                        array_size: 1,
                    },
                ]);
            }
            code.extend([
                W::Call(find),
                W::LocalTee(temp),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            missing(arg, temp + 1, linker, code)?;
            code.push(W::End);
            if write {
                code.extend([
                    W::LocalGet(temp),
                    W::Call(returns),
                    W::Call(linker.primitive_mirror(Primitive::Void).1),
                    W::RefEq,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                missing(arg, temp + 1, linker, code)?;
                code.push(W::End);
            }
            code.extend([W::LocalGet(temp), W::LocalSet(arg), W::End]);
        }
    }
    code.extend([W::LocalGet(0), W::LocalGet(first), W::LocalGet(first + 1)]);
    update_type(class, temp, linker, code)?;
    for (id, arg) in [(READ, first), (WRITE, first + 1)] {
        code.extend(set(class, id, W::LocalGet(arg)));
        set_transient(0, arg, temp, linker, code)?;
    }
    Ok(vec![PAYLOAD; 2])
}

fn update_type<R: Read + Seek>(
    class: u32,
    temp: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (check, _) = linker.special_call(
        class,
        &reference(INDEXED, "findIndexedPropertyType", FIND_TYPE),
        false,
    )?;
    code.extend([W::Call(check), W::LocalSet(temp)]);
    code.extend(set(class, TYPE, W::LocalGet(temp)));
    Ok(())
}

pub(super) fn setter<R: Read + Seek>(
    class: u32,
    write: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.push(W::LocalGet(0));
    for id in [READ, WRITE] {
        if (id == WRITE) == write {
            code.push(W::LocalGet(1));
        } else {
            code.extend(get(class, id, 0));
        }
    }
    update_type(class, 2, linker, code)?;
    code.extend(set(class, if write { WRITE } else { READ }, W::LocalGet(1)));
    set_transient(0, 1, 2, linker, code)?;
    Ok(vec![PAYLOAD])
}

pub(super) fn property_type<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let params = virtual_call(
        Builtin::Method,
        "getParameterTypes",
        "()[Ljava/lang/Class;",
        linker,
    )?;
    let returns = virtual_call(Builtin::Method, "getReturnType", GET_CLASS, linker)?;
    let assignable = virtual_call(
        Builtin::Class,
        "isAssignableFrom",
        "(Ljava/lang/Class;)Z",
        linker,
    )?;
    let component = virtual_call(Builtin::Class, "getComponentType", GET_CLASS, linker)?;
    let name = virtual_call(FEATURE, "getName", GET_STRING, linker)?;
    let array = linker.classes.load("[Ljava/lang/Class;")?;
    let int = linker.primitive_mirror(Primitive::Int).1;
    let void = linker.primitive_mirror(Primitive::Void).1;
    let (ty, argument, tmp) = (3, 4, 5);
    for (arg, kind) in [(1, "read"), (2, "write")] {
        code.extend([
            W::LocalGet(arg),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(arg),
            W::Call(params),
            W::LocalTee(argument),
            cast(array),
            W::ArrayLen,
            W::I32Const(arg as i32),
            W::I32Ne,
            W::If(BlockType::Empty),
        ]);
        throw(
            W::Call(word(
                &format!("bad indexed {kind} method arg count"),
                linker,
            )),
            linker,
            code,
        );
        code.extend([
            W::End,
            W::LocalGet(argument),
            cast(array),
            W::I32Const(0),
            W::ArrayGet(array),
            W::Call(int),
            W::RefEq,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        throw(
            W::Call(word(
                &format!("non int index to indexed {kind} method"),
                linker,
            )),
            linker,
            code,
        );
        code.push(W::End);
        if arg == 1 {
            code.extend([
                W::LocalGet(1),
                W::Call(returns),
                W::LocalTee(ty),
                W::Call(void),
                W::RefEq,
                W::If(BlockType::Empty),
            ]);
            throw(
                W::Call(word("indexed read method returns void", linker)),
                linker,
                code,
            );
            code.push(W::End);
        } else {
            code.extend([
                W::LocalGet(argument),
                cast(array),
                W::I32Const(1),
                W::ArrayGet(array),
                W::LocalSet(argument),
                W::LocalGet(ty),
                W::RefIsNull,
                W::If(BlockType::Result(ValType::I32)),
                W::I32Const(1),
                W::Else,
                W::LocalGet(argument),
                W::LocalGet(ty),
                W::Call(assignable),
                W::End,
                W::If(BlockType::Empty),
                W::LocalGet(argument),
                W::LocalSet(ty),
                W::Else,
                W::LocalGet(ty),
                W::LocalGet(argument),
                W::Call(assignable),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::Call(name),
                W::LocalSet(tmp),
            ]);
            message(
                "type mismatch between indexed read and indexed write methods: ",
                tmp,
                tmp,
                linker,
                code,
            )?;
            code.extend([W::End, W::End]);
        }
        code.push(W::End);
    }
    code.extend(get(class, super::TYPE, 0));
    code.extend([
        W::LocalTee(argument),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(argument),
        W::Call(component),
        W::LocalTee(argument),
        W::RefIsNull,
        W::LocalGet(argument),
        W::LocalGet(ty),
        W::RefEq,
        W::I32Eqz,
        W::I32Or,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(name),
        W::LocalSet(tmp),
    ]);
    message(
        "type mismatch between indexed and non-indexed methods: ",
        tmp,
        tmp,
        linker,
        code,
    )?;
    code.extend([W::End, W::End, W::LocalGet(ty)]);
    Ok(vec![PAYLOAD; 3])
}

pub(super) fn equals<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let same = call(
        OBJECT,
        Builtin::Objects,
        "equals",
        "(Ljava/lang/Object;Ljava/lang/Object;)Z",
        linker,
    )?;
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::I32Eqz,
    ]);
    return_false(code);
    for id in [READ, WRITE, TYPE] {
        code.extend(get(class, id, 0));
        code.extend(get(class, id, 1));
        code.extend([W::Call(same), W::I32Eqz]);
        return_false(code);
    }
    let (parent, _) = linker.special_call(class, &reference(PROPERTY, "equals", EQUALS), false)?;
    code.extend([W::LocalGet(0), W::LocalGet(1), W::Call(parent)]);
    Ok(vec![])
}

pub(super) fn hash<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (parent, _) = linker.special_call(class, &reference(PROPERTY, "hashCode", "()I"), false)?;
    let hash = call(
        OBJECT,
        Builtin::Objects,
        "hashCode",
        "(Ljava/lang/Object;)I",
        linker,
    )?;
    let name = virtual_call(Builtin::Method, "getName", GET_STRING, linker)?;
    code.extend([W::LocalGet(0), W::Call(parent)]);
    for id in [WRITE, READ, TYPE] {
        code.extend([W::I32Const(37), W::I32Mul]);
        code.extend(get(class, id, 0));
        if id != TYPE {
            code.extend([
                W::LocalTee(1),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::RefNull(NULL_REF),
                W::Else,
                W::LocalGet(1),
                W::Call(name),
                W::End,
            ]);
        }
        code.extend([W::Call(hash), W::I32Add]);
    }
    Ok(vec![PAYLOAD])
}
