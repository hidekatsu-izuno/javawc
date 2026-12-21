//! Type tokens and explicitly typed REST entities. The captured Type is kept
//! separately from the erased class used to select readers and writers.
use super::*;
use crate::wasm::bytecode::{
    collections::constructor,
    concat::word,
    documents::{cast, field, virtual_call},
    exceptions as errors,
    link::NULL_REF,
};
use W::*;
const TOKEN: &str = "jakarta/ws/rs/core/GenericType";
const ENTITY: &str = "jakarta/ws/rs/core/GenericEntity";
const TYPE: u32 = 0;
const RAW: u32 = 1;
const VALUE: u32 = 2;
const CLASS: &str = "()Ljava/lang/Class;";
const REFLECT: &str = "()Ljava/lang/reflect/Type;";
const PARAM: &str = "java/lang/reflect/ParameterizedType";
const E: BlockType = BlockType::Empty;
type Code = Vec<W<'static>>;

pub(super) fn fields(owner: &str) -> Option<&'static [ValType]> {
    match owner {
        TOKEN => Some(&[PAYLOAD; 2]),
        ENTITY => Some(&[PAYLOAD; 3]),
        _ => None,
    }
}

fn reject<R: Read + Seek>(msg: &str, l: &mut Linker<R>, c: &mut Code) {
    c.push(If(E));
    errors::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        Call(word(msg, l)),
        c,
    );
    c.push(End);
}

fn save(class: u32, slot: u32, local: u32, c: &mut Code) {
    c.extend([
        LocalGet(0),
        cast(class),
        LocalGet(local),
        StructSet {
            struct_type_index: class,
            field_index: slot,
        },
    ]);
}

pub(super) fn emit<R: Read + Seek>(
    owner: &str,
    name: &str,
    desc: &str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let entity = owner == ENTITY;
    match name {
        "<init>" => return init(entity, desc, id, l, c),
        "getType" => field(id, TYPE, 0, c),
        "getRawType" => field(id, RAW, 0, c),
        "getEntity" => field(id, VALUE, 0, c),
        "forInstance" => {
            let wrapper = l.classes.load_builtin(builtin(ENTITY));
            let (ty, init) = constructor(id, builtin(TOKEN), "(Ljava/lang/reflect/Type;)V", l)?;
            c.extend([
                LocalGet(0),
                RefIsNull,
                If(E),
                RefNull(NULL_REF),
                Return,
                End,
                StructNewDefault(ty),
                LocalTee(1),
                LocalGet(0),
            ]);
            l.type_test(wrapper, c);
            c.push(If(BlockType::Result(PAYLOAD)));
            field(wrapper, TYPE, 0, c);
            c.extend([
                Else,
                LocalGet(0),
                Call(virtual_call(Builtin::Object, "getClass", CLASS, l)?),
                End,
                Call(init),
                LocalGet(1),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        "equals" => {
            c.extend([
                LocalGet(0),
                LocalGet(1),
                RefEq,
                If(E),
                I32Const(1),
                Return,
                End,
                LocalGet(1),
            ]);
            l.type_test(id, c);
            c.extend([I32Eqz, If(E), I32Const(0), Return, End]);
            let eq = virtual_call(Builtin::Object, name, desc, l)?;
            field(id, TYPE, 0, c);
            field(id, TYPE, 1, c);
            c.push(Call(eq));
            if entity {
                c.extend([I32Eqz, If(E), I32Const(0), Return, End]);
                field(id, VALUE, 0, c);
                field(id, VALUE, 1, c);
                c.push(Call(eq));
            }
        }
        "hashCode" => {
            let hash = virtual_call(Builtin::Object, name, desc, l)?;
            if entity {
                c.push(I32Const(31));
                field(id, VALUE, 0, c);
                c.extend([Call(hash), I32Add, I32Const(31), I32Mul]);
            }
            field(id, TYPE, 0, c);
            c.push(Call(hash));
            if entity {
                c.push(I32Add);
            }
        }
        "toString" => {
            let display = l.object_to_string()?;
            c.push(Call(word(
                if entity {
                    "GenericEntity{"
                } else {
                    "GenericType{"
                },
                l,
            )));
            if entity {
                field(id, VALUE, 0, c);
                c.extend([Call(display), Call(word(", ", l))]);
            }
            field(id, TYPE, 0, c);
            c.extend([
                Call(display),
                Call(word("}", l)),
                Call(l.concatenate_strings(if entity { 5 } else { 3 })),
            ]);
        }
        _ => anyhow::bail!("unexpected REST type token method {owner}.{name}"),
    }
    Ok(vec![])
}

// Keep the same local numbers for all four overloaded constructors.
const ARG: u32 = 3;
const ERASED: u32 = 4;
const BASE: u32 = 5;
const SUBCLASS: u32 = 6;
const PARENT: u32 = 7;
const ARRAY: u32 = 8;
const INDEX: u32 = 9;
const DEPTH: u32 = 10;

fn init<R: Read + Seek>(
    entity: bool,
    desc: &str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let explicit = desc.contains("Ljava/lang/reflect/Type;");
    let count = u32::from(entity) + u32::from(explicit);
    if entity {
        c.extend([LocalGet(1), RefIsNull]);
        reject(
            if explicit {
                "Arguments must not be null."
            } else {
                "The entity must not be null"
            },
            l,
            c,
        );
        save(id, VALUE, 1, c);
    }
    if explicit {
        c.extend([LocalGet(count), LocalTee(ARG), RefIsNull]);
        reject(
            if entity {
                "Arguments must not be null."
            } else {
                "Type must not be null"
            },
            l,
            c,
        );
    } else {
        capture(id, l, c)?;
    }
    save(id, TYPE, ARG, c);
    if !entity || explicit {
        erase(l, c)?;
    }
    if entity {
        c.extend([
            LocalGet(1),
            Call(virtual_call(Builtin::Object, "getClass", CLASS, l)?),
            LocalSet(SUBCLASS),
        ]);
        if explicit {
            c.extend([
                LocalGet(ERASED),
                LocalGet(SUBCLASS),
                Call(virtual_call(
                    Builtin::Class,
                    "isAssignableFrom",
                    "(Ljava/lang/Class;)Z",
                    l,
                )?),
                I32Eqz,
            ]);
            reject(
                "The type is incompatible with the class of the entity.",
                l,
                c,
            );
        }
        save(id, RAW, SUBCLASS, c);
    } else {
        save(id, RAW, ERASED, c);
    }
    let mut locals = vec![PAYLOAD; (ARRAY - count) as usize];
    locals.extend([ValType::I32; 2]);
    Ok(locals)
}

fn erase<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let array = l.classes.load("java/lang/reflect/GenericArrayType")?;
    let param = l.classes.load_builtin(builtin(PARAM));
    let class = l.classes.load_builtin(Builtin::Class);
    c.extend([
        LocalGet(ARG),
        LocalSet(ERASED),
        Block(E),
        Loop(E),
        LocalGet(ERASED),
    ]);
    l.type_test(array, c);
    c.extend([
        I32Eqz,
        BrIf(1),
        LocalGet(ERASED),
        Call(virtual_call(
            builtin("java/lang/reflect/GenericArrayType"),
            "getGenericComponentType",
            REFLECT,
            l,
        )?),
        LocalSet(ERASED),
        LocalGet(DEPTH),
        I32Const(1),
        I32Add,
        LocalTee(DEPTH),
        I32Const(255),
        I32GtU,
    ]);
    reject("Too many array dimensions", l, c);
    c.extend([Br(0), End, End, LocalGet(ERASED)]);
    l.type_test(param, c);
    c.extend([
        If(E),
        LocalGet(ERASED),
        Call(virtual_call(builtin(PARAM), "getRawType", REFLECT, l)?),
        LocalSet(ERASED),
        End,
        LocalGet(ERASED),
    ]);
    l.type_test(class, c);
    c.push(I32Eqz);
    reject(
        "Type is not a class or parameterized type whose raw type is a class",
        l,
        c,
    );
    c.extend([
        Block(E),
        Loop(E),
        LocalGet(DEPTH),
        I32Eqz,
        BrIf(1),
        LocalGet(ERASED),
        Call(l.array_class()),
        LocalSet(ERASED),
        LocalGet(DEPTH),
        I32Const(1),
        I32Sub,
        LocalSet(DEPTH),
        Br(0),
        End,
        End,
    ]);
    Ok(())
}

// Resolve one type variable at a time. If the argument is itself a variable,
// find its declaration index in the intermediary class before walking back
// towards the concrete subtype. This also handles reordered type parameters.
fn capture<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let param = l.classes.load_builtin(builtin(PARAM));
    let variable = l.classes.load("java/lang/reflect/TypeVariable")?;
    let vars = l.classes.load("[Ljava/lang/reflect/TypeVariable;")?;
    let types = l.classes.load("[Ljava/lang/reflect/Type;")?;
    let missing = "Subclass does not specify a concrete REST type parameter";
    c.extend([
        Call(l.class_mirror(id).1),
        LocalSet(BASE),
        Block(E),
        Loop(E),
        LocalGet(0),
        Call(virtual_call(Builtin::Object, "getClass", CLASS, l)?),
        LocalSet(SUBCLASS),
        Block(E),
        Loop(E),
        LocalGet(SUBCLASS),
        Call(virtual_call(Builtin::Class, "getSuperclass", CLASS, l)?),
        LocalTee(PARENT),
        RefIsNull,
    ]);
    reject(missing, l, c);
    c.extend([
        LocalGet(PARENT),
        LocalGet(BASE),
        RefEq,
        BrIf(1),
        LocalGet(PARENT),
        LocalSet(SUBCLASS),
        Br(0),
        End,
        End,
        LocalGet(SUBCLASS),
        Call(virtual_call(
            Builtin::Class,
            "getGenericSuperclass",
            REFLECT,
            l,
        )?),
        LocalTee(PARENT),
    ]);
    l.type_test(param, c);
    c.push(I32Eqz);
    reject(missing, l, c);
    c.extend([
        LocalGet(PARENT),
        Call(virtual_call(
            builtin(PARAM),
            "getActualTypeArguments",
            "()[Ljava/lang/reflect/Type;",
            l,
        )?),
        LocalTee(ARRAY),
        cast(types),
        ArrayLen,
        LocalGet(INDEX),
        I32LeU,
    ]);
    reject(missing, l, c);
    c.extend([
        LocalGet(ARRAY),
        cast(types),
        LocalGet(INDEX),
        ArrayGet(types),
        LocalTee(ARG),
    ]);
    l.type_test(variable, c);
    c.extend([
        I32Eqz,
        BrIf(1),
        LocalGet(SUBCLASS),
        LocalTee(BASE),
        Call(virtual_call(
            Builtin::Class,
            "getTypeParameters",
            "()[Ljava/lang/reflect/TypeVariable;",
            l,
        )?),
        LocalSet(ARRAY),
        I32Const(0),
        LocalSet(INDEX),
        Block(E),
        Loop(E),
        LocalGet(INDEX),
        LocalGet(ARRAY),
        cast(vars),
        ArrayLen,
        I32GeU,
    ]);
    reject(missing, l, c);
    c.extend([
        LocalGet(ARG),
        LocalGet(ARRAY),
        cast(vars),
        LocalGet(INDEX),
        ArrayGet(vars),
        Call(virtual_call(
            Builtin::Object,
            "equals",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        BrIf(1),
        LocalGet(INDEX),
        I32Const(1),
        I32Add,
        LocalSet(INDEX),
        Br(0),
        End,
        End,
        Br(0),
        End,
        End,
    ]);
    Ok(())
}
