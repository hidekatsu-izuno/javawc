//! Capture the single type argument of the first subclass immediately
//! extending TypeLiteral or AnnotationLiteral, even through intermediate bases.
use super::*;
pub(super) fn emit<R: Read + Seek>(
    m: Method,
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let parameterized = contract("java/lang/reflect/ParameterizedType");
    let pt = l.classes.load_builtin(parameterized);
    let cls = l.classes.load_builtin(Builtin::Class);
    match m.name {
        "getType" | "annotationType" => {
            field(class, 0, 0, c);
            c.extend([
                W::LocalTee(1),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::Return,
                W::End,
                W::LocalGet(0),
                call(Builtin::Object, "getClass", CLASS, l)?,
                W::LocalSet(1),
                W::Block(BlockType::Empty),
                W::Loop(BlockType::Empty),
                W::LocalGet(1),
                call(Builtin::Class, "getSuperclass", CLASS, l)?,
                W::LocalTee(2),
                W::Call(l.class_mirror(class).1),
                W::RefEq,
                W::BrIf(1),
                W::LocalGet(2),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            throw(ERR, l, c);
            c.extend([
                W::End,
                W::LocalGet(2),
                W::LocalSet(1),
                W::Br(0),
                W::End,
                W::End,
                W::LocalGet(1),
                call(Builtin::Class, "getGenericSuperclass", TYPE, l)?,
                W::LocalTee(1),
            ]);
            l.type_test(pt, c);
            c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
            throw(ERR, l, c);
            let types = l.classes.load("[Ljava/lang/reflect/Type;")?;
            c.extend([
                W::End,
                W::LocalGet(1),
                call(
                    parameterized,
                    "getActualTypeArguments",
                    "()[Ljava/lang/reflect/Type;",
                    l,
                )?,
                W::LocalTee(2),
                cast(types),
                W::ArrayLen,
                W::I32Const(1),
                W::I32Ne,
                W::If(BlockType::Empty),
            ]);
            throw(ERR, l, c);
            c.extend([
                W::End,
                W::LocalGet(2),
                cast(types),
                W::I32Const(0),
                W::ArrayGet(types),
                W::LocalSet(1),
            ]);
            if m.owner == AnnotationLiteral {
                c.push(W::LocalGet(1));
                l.type_test(cls, c);
                c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                throw(ERR, l, c);
                c.push(W::End)
            }
            set(class, 0, 1, c);
            c.push(W::LocalGet(1));
            return Ok(vec![PAYLOAD; 2]);
        }
        "getRawType" => {
            c.extend([W::LocalGet(0), call(T, "getType", TYPE, l)?, W::LocalTee(1)]);
            l.type_test(cls, c);
            c.extend([
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::Return,
                W::End,
                W::LocalGet(1),
            ]);
            l.type_test(pt, c);
            c.extend([
                W::If(BlockType::Empty),
                W::LocalGet(1),
                call(parameterized, "getRawType", TYPE, l)?,
                W::Return,
                W::End,
                W::LocalGet(1),
            ]);
            let ga = l.classes.load("java/lang/reflect/GenericArrayType")?;
            l.type_test(ga, c);
            c.extend([
                W::If(BlockType::Empty),
                mirror("[Ljava/lang/Object;", l)?,
                W::Return,
                W::End,
            ]);
            throw(ERR, l, c);
            return Ok(vec![PAYLOAD]);
        }
        "equals" => {
            let get = call(T, "getType", TYPE, l)?;
            c.push(W::LocalGet(1));
            l.type_test(class, c);
            c.extend([
                W::If(BlockType::Result(INT)),
                W::LocalGet(0),
                get.clone(),
                W::LocalGet(1),
                get,
                call(Builtin::Object, m.name, m.desc, l)?,
                W::Else,
                W::I32Const(0),
                W::End,
            ])
        }
        _ => c.extend([
            W::LocalGet(0),
            call(T, "getType", TYPE, l)?,
            call(Builtin::Object, m.name, m.desc, l)?,
        ]),
    }
    Ok(vec![])
}
