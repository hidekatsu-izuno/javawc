//! Value expressions built from Java objects keep the original value.
//! Conversion must use the evaluation context, including custom resolvers.
use super::*;
use crate::wasm::bytecode::documents::throw;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Action {
    Create,
    Configured,
    Convert,
    Literal,
    Text,
    Type,
    ReadOnly,
    Value,
    Write,
    IsLiteral,
    Equal,
    Hash,
}

const CONVERT: &str = "(Ljava/lang/Object;Ljava/lang/Class;)Ljava/lang/Object;";

fn notify<R: Read + Seek>(method: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::LocalGet(1),
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Servlet(ElExpression),
            "getExpressionString",
            "()Ljava/lang/String;",
            l,
        )?),
        W::Call(virtual_call(CONTEXT, method, "(Ljava/lang/String;)V", l)?),
    ]);
    Ok(())
}

impl Action {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        use Action::*;
        match self {
            Create => c.extend([
                W::RefNull(NULL_REF),
                W::Call(static_call(
                    class,
                    Builtin::Servlet(ElFactory),
                    "newInstance",
                    "(Ljava/util/Properties;)Ljakarta/el/ExpressionFactory;",
                    l,
                )?),
            ]),
            Configured => return provider::create(class, l, c),
            Convert => c.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                W::Call(static_call(
                    class,
                    Builtin::Servlet(ElIndex),
                    "coerce",
                    CONVERT,
                    l,
                )?),
            ]),
            Literal => {
                nonnull(2, l, c);
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::RefNull(NULL_REF),
                    W::StructNew(l.builtin_instance(Builtin::Servlet(ElLiteral))),
                ]);
            }
            IsLiteral => c.push(W::I32Const(1)),
            Text => {
                c.extend(get(class, 2, 0));
                c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                c.extend(get(class, 0, 0));
                c.extend([
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    cast(class),
                ]);
                c.extend(get(class, 0, 0));
                c.extend([
                    W::Call(virtual_call(
                        Builtin::Object,
                        "toString",
                        "()Ljava/lang/String;",
                        l,
                    )?),
                    set(class, 2),
                    W::End,
                    W::End,
                ]);
                c.extend(get(class, 2, 0));
            }
            Hash => {
                c.extend(get(class, 0, 0));
                c.push(W::Call(static_call(
                    class,
                    Builtin::Objects,
                    "hashCode",
                    "(Ljava/lang/Object;)I",
                    l,
                )?));
            }
            Equal => {
                c.push(W::LocalGet(1));
                l.type_test(class, c);
                c.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                for local in [0, 1] {
                    c.extend(get(class, 0, local));
                    c.extend([
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                }
                c.extend(get(class, 0, 0));
                c.extend(get(class, 0, 1));
                c.push(W::Call(static_call(
                    class,
                    Builtin::Objects,
                    "equals",
                    "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                    l,
                )?));
            }
            Value | Type | ReadOnly | Write => {
                nonnull(1, l, c);
                notify("notifyBeforeEvaluation", l, c)?;
                match self {
                    Value => {
                        c.push(W::LocalGet(1));
                        c.extend(get(class, 0, 0));
                        c.extend(get(class, 1, 0));
                        c.push(W::Call(virtual_call(CONTEXT, "convertToType", CONVERT, l)?));
                    }
                    Type => {
                        c.extend(get(class, 0, 0));
                        c.extend([
                            W::RefIsNull,
                            W::If(BlockType::Result(PAYLOAD)),
                            W::RefNull(NULL_REF),
                            W::Else,
                        ]);
                        c.extend(get(class, 0, 0));
                        c.extend([
                            W::Call(virtual_call(
                                Builtin::Object,
                                "getClass",
                                "()Ljava/lang/Class;",
                                l,
                            )?),
                            W::End,
                        ]);
                    }
                    ReadOnly => c.push(W::I32Const(1)),
                    Write => {
                        throw(Builtin::Servlet(ElPropertyNotWritableException), l, c);
                        return Ok(vec![]);
                    }
                    _ => unreachable!(),
                }
                notify("notifyAfterEvaluation", l, c)?;
            }
        }
        Ok(vec![])
    }
}
