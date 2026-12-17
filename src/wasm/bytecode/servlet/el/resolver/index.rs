//! Indexed EL access. The compiler also calls position for JSP subscripts.
use super::*;
use crate::wasm::bytecode::boxing::Primitive;

const INTEGER: Builtin = Builtin::Wrapper(Primitive::Int);
const ARRAY: Builtin = Builtin::ReflectArray;

// Use Java's narrowing semantics and decimal parser. In particular a numeric
// object and a decimal-looking string do not follow the same conversion.
pub(super) fn position<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    for (ty, name, desc) in [
        (Builtin::Number, "intValue", "()I"),
        (Builtin::Wrapper(Primitive::Char), "charValue", "()C"),
        (Builtin::Wrapper(Primitive::Boolean), "booleanValue", "()Z"),
    ] {
        c.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(ty))),
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Call(virtual_call(ty, name, desc, l)?),
            W::Return,
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(Builtin::String))),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(static_call(
            class,
            INTEGER,
            "parseInt",
            "(Ljava/lang/String;)I",
            l,
        )?),
        W::Return,
        W::End,
    ]);
    exceptions::throw_new_with_detail(
        l.exception(Builtin::IllegalArgumentException),
        [
            W::LocalGet(0),
            W::Call(static_call(
                class,
                Builtin::String,
                "valueOf",
                "(Ljava/lang/Object;)Ljava/lang/String;",
                l,
            )?),
        ],
        c,
    );
    Ok(())
}

pub(super) fn access<R: Read + Seek>(
    array: bool,
    class: u32,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let common = name == "getCommonPropertyType";
    let write = name == "setValue";
    let read = name == "getValue";
    let index = if write { 5 } else { 4 };
    if !common {
        nonnull(1, l, c);
    }
    let get_class = virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", l)?;
    if array {
        c.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(0),
            W::Else,
            W::LocalGet(2),
            W::Call(get_class),
            W::Call(virtual_call(Builtin::Class, "isArray", "()Z", l)?),
            W::End,
        ]);
    } else {
        c.extend([
            mirror(LIST, l),
            W::LocalGet(2),
            W::Call(virtual_call(
                Builtin::Class,
                "isInstance",
                "(Ljava/lang/Object;)Z",
                l,
            )?),
        ]);
    }
    c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    if name == "isReadOnly" {
        c.extend(get(class, 0, 0));
    } else {
        fallback(name, c);
    }
    c.extend([W::Return, W::End]);
    if common {
        c.push(mirror(INTEGER, l));
        return Ok(vec![]);
    }
    c.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::LocalGet(3),
        W::Call(virtual_call(
            CONTEXT,
            "setPropertyResolved",
            "(Ljava/lang/Object;Ljava/lang/Object;)V",
            l,
        )?),
    ]);
    let size = if array {
        static_call(class, ARRAY, "getLength", "(Ljava/lang/Object;)I", l)?
    } else {
        virtual_call(LIST, "size", "()I", l)?
    };
    if array {
        c.extend([
            W::Call(word("length", l)),
            W::LocalGet(3),
            W::Call(l.string_equals()),
            W::If(BlockType::Empty),
        ]);
        match name {
            "getValue" => c.extend([
                W::LocalGet(2),
                W::Call(size),
                W::Call(static_call(
                    class,
                    INTEGER,
                    "valueOf",
                    "(I)Ljava/lang/Integer;",
                    l,
                )?),
            ]),
            "getType" => c.push(W::RefNull(NULL_REF)),
            "isReadOnly" => c.push(W::I32Const(1)),
            _ => c.extend(exceptions::throw_new(
                l.exception(Builtin::Servlet(ElPropertyNotWritableException)),
            )),
        }
        c.extend([W::Return, W::End]);
    }
    if write {
        c.extend(get(class, 0, 0));
        c.push(W::If(BlockType::Empty));
        c.extend(exceptions::throw_new(
            l.exception(Builtin::Servlet(ElPropertyNotWritableException)),
        ));
        c.push(W::End);
    }
    let probe = name == "isReadOnly" || (array && name == "getType");
    if probe {
        c.extend([W::Block(BlockType::Empty), W::Block(BlockType::Empty)]);
        exceptions::open_catch(c);
    }
    c.extend([
        W::LocalGet(3),
        W::Call(static_call(
            class,
            Builtin::Servlet(ElIndex),
            "position",
            "(Ljava/lang/Object;)I",
            l,
        )?),
        W::LocalSet(index),
    ]);
    if probe {
        c.extend([W::Br(2)]);
        exceptions::close_catch(c);
        rethrow_unless(index + 1, Builtin::IllegalArgumentException, l, c);
        c.extend([W::Br(1), W::End]);
    }
    if !write || array {
        c.extend([
            W::LocalGet(index),
            W::LocalGet(2),
            W::Call(size),
            W::I32GeU,
            W::If(BlockType::Empty),
        ]);
        if read {
            c.extend([W::RefNull(NULL_REF), W::Return]);
        } else {
            exceptions::throw_new_with_detail(
                l.exception(Builtin::Servlet(ElPropertyNotFoundException)),
                [
                    W::Call(word("Array index out of range: ", l)),
                    W::LocalGet(index),
                    W::Call(static_call(
                        class,
                        INTEGER,
                        "toString",
                        "(I)Ljava/lang/String;",
                        l,
                    )?),
                    W::Call(l.concatenate_strings(2)),
                ],
                c,
            );
        }
        c.push(W::End);
    }
    if probe {
        c.push(W::End);
    }
    if read {
        c.extend([
            W::LocalGet(2),
            W::LocalGet(index),
            W::Call(if array {
                static_call(
                    class,
                    ARRAY,
                    "get",
                    "(Ljava/lang/Object;I)Ljava/lang/Object;",
                    l,
                )?
            } else {
                virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?
            }),
        ]);
    } else if write {
        exceptions::open_catch(c);
        c.extend([W::LocalGet(2), W::LocalGet(index), W::LocalGet(4)]);
        if array {
            c.push(W::Call(static_call(
                class,
                ARRAY,
                "set",
                "(Ljava/lang/Object;ILjava/lang/Object;)V",
                l,
            )?));
        } else {
            c.extend([
                W::Call(virtual_call(
                    LIST,
                    "set",
                    "(ILjava/lang/Object;)Ljava/lang/Object;",
                    l,
                )?),
                W::Drop,
            ]);
        }
        c.push(W::Return);
        exceptions::close_catch(c);
        if array {
            rethrow_unless(index + 1, Builtin::IllegalArgumentException, l, c);
            c.extend([
                W::LocalGet(4),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::LocalGet(index + 1),
                W::Throw(exceptions::TAG),
                W::End,
            ]);
            c.extend(exceptions::throw_new(
                l.exception(Builtin::ClassCastException),
            ));
        } else {
            c.extend([
                W::LocalTee(index + 1),
                W::RefTestNonNull(HeapType::Concrete(
                    l.builtin_instance(Builtin::IndexOutOfBoundsException),
                )),
                W::If(BlockType::Empty),
            ]);
            exceptions::throw_new_with_detail(
                l.exception(Builtin::Servlet(ElPropertyNotFoundException)),
                [
                    W::LocalGet(index + 1),
                    W::Call(virtual_call(
                        Builtin::Throwable,
                        "getMessage",
                        "()Ljava/lang/String;",
                        l,
                    )?),
                ],
                c,
            );
            c.extend([W::End, W::LocalGet(index + 1)]);
            rethrow_unless(index + 1, Builtin::UnsupportedOperationException, l, c);
            c.extend([
                W::LocalGet(index + 1),
                W::Call(virtual_call(
                    Builtin::Object,
                    "toString",
                    "()Ljava/lang/String;",
                    l,
                )?),
                W::LocalSet(4),
            ]);
            c.extend(exceptions::new_throwable(
                l.exception(Builtin::Servlet(ElPropertyNotWritableException)),
                W::LocalGet(index + 1),
                W::LocalGet(4),
                true,
            ));
            c.push(W::Throw(exceptions::TAG));
        }
    } else {
        c.extend(get(class, 0, 0));
        if !array {
            c.extend([
                W::LocalGet(2),
                W::Call(get_class),
                mirror(Builtin::Collections(C::UnmodifiableRandomAccessList), l),
                W::RefEq,
                W::I32Or,
            ]);
        }
        if name == "getType" {
            c.extend([
                W::If(BlockType::Result(PAYLOAD)),
                W::RefNull(NULL_REF),
                W::Else,
            ]);
            if array {
                c.extend([
                    W::LocalGet(2),
                    W::Call(get_class),
                    W::Call(virtual_call(
                        Builtin::Class,
                        "getComponentType",
                        "()Ljava/lang/Class;",
                        l,
                    )?),
                ]);
            } else {
                c.push(mirror(Builtin::Object, l));
            }
            c.push(W::End);
        }
    }
    Ok(vec![ValType::I32, PAYLOAD])
}

// Shared JSP assignment path. A false result leaves application-specific
// bean setters to the compiled page. Unlike c:set, a null map value must
// remain in an ordinary Map.
pub(super) fn try_assign<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let position = static_call(
        class,
        Builtin::Servlet(ElIndex),
        "position",
        "(Ljava/lang/Object;)I",
        l,
    )?;
    let instance = virtual_call(Builtin::Class, "isInstance", "(Ljava/lang/Object;)Z", l)?;
    let get_class = virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", l)?;
    c.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::Servlet(ElPropertyNotFoundException)),
    ));
    c.extend([
        W::End,
        mirror(MAP, l),
        W::LocalGet(0),
        W::Call(instance),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(virtual_call(
            MAP,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::Drop,
        W::I32Const(1),
        W::Return,
        W::End,
        mirror(LIST, l),
        W::LocalGet(0),
        W::Call(instance),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(LIST, "size", "()I", l)?),
        W::LocalSet(3),
        W::Else,
        W::LocalGet(0),
        W::Call(get_class),
        W::Call(virtual_call(Builtin::Class, "isArray", "()Z", l)?),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::Call(word("length", l)),
        W::LocalGet(1),
        W::Call(l.string_equals()),
        W::If(BlockType::Empty),
    ]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::Servlet(ElPropertyNotWritableException)),
    ));
    c.extend([
        W::End,
        W::I32Const(1),
        W::LocalSet(4),
        W::LocalGet(0),
        W::Call(static_call(
            class,
            ARRAY,
            "getLength",
            "(Ljava/lang/Object;)I",
            l,
        )?),
        W::LocalSet(3),
        W::End,
        W::LocalGet(1),
        W::Call(position),
        W::LocalTee(5),
        W::LocalGet(3),
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::Servlet(ElPropertyNotFoundException)),
    ));
    c.extend([
        W::End,
        W::LocalGet(4),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(5),
        W::LocalGet(2),
        W::LocalGet(0),
        W::Call(get_class),
        W::Call(virtual_call(
            Builtin::Class,
            "getComponentType",
            "()Ljava/lang/Class;",
            l,
        )?),
        W::Call(static_call(
            class,
            Builtin::Servlet(ElIndex),
            "coerce",
            "(Ljava/lang/Object;Ljava/lang/Class;)Ljava/lang/Object;",
            l,
        )?),
        W::Call(static_call(
            class,
            ARRAY,
            "set",
            "(Ljava/lang/Object;ILjava/lang/Object;)V",
            l,
        )?),
        W::Else,
        W::LocalGet(0),
        W::LocalGet(5),
        W::LocalGet(2),
        W::Call(virtual_call(
            LIST,
            "set",
            "(ILjava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::Drop,
        W::End,
        W::I32Const(1),
    ]);
    Ok(vec![ValType::I32; 3])
}
