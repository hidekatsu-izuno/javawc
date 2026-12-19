//! Dynamic ValueExpression and MethodExpression implementations created by
//! ExpressionFactory from EL text, plus structural equality for ElNode.
use super::*;
use crate::wasm::bytecode::{boxing::Primitive, concat::word, documents::throw};

pub(super) const NODE_LITERAL: i32 = 0;
pub(super) const NODE_COMPOSITE: i32 = 1;
pub(super) const NODE_IDENT: i32 = 2;
pub(super) const NODE_PROPERTY: i32 = 3;
pub(super) const NODE_METHOD_CALL: i32 = 4;
pub(super) const NODE_CALL: i32 = 5;
pub(super) const NODE_FUNC: i32 = 6;
pub(super) const NODE_NEG: i32 = 7;
pub(super) const NODE_NOT: i32 = 8;
pub(super) const NODE_EMPTY: i32 = 9;
pub(super) const NODE_ADD: i32 = 10;
pub(super) const NODE_SUB: i32 = 11;
pub(super) const NODE_MUL: i32 = 12;
pub(super) const NODE_DIV: i32 = 13;
pub(super) const NODE_MOD: i32 = 14;
pub(super) const NODE_CONCAT: i32 = 15;
pub(super) const NODE_EQ: i32 = 16;
pub(super) const NODE_NE: i32 = 17;
pub(super) const NODE_LT: i32 = 18;
pub(super) const NODE_GT: i32 = 19;
pub(super) const NODE_LE: i32 = 20;
pub(super) const NODE_GE: i32 = 21;
pub(super) const NODE_AND: i32 = 22;
pub(super) const NODE_OR: i32 = 23;
pub(super) const NODE_TERNARY: i32 = 24;
pub(super) const NODE_ASSIGN: i32 = 25;
pub(super) const NODE_SEMI: i32 = 26;
pub(super) const NODE_LAMBDA: i32 = 27;
pub(super) const NODE_LIST: i32 = 28;
pub(super) const NODE_SET: i32 = 29;
pub(super) const NODE_MAP: i32 = 30;

const EVAL_CLS: Builtin = Builtin::Servlet(ElEval);
const PARSER_CLS: Builtin = Builtin::Servlet(ElParser);
const CONVERT: &str = "(Ljava/lang/Object;Ljava/lang/Class;)Ljava/lang/Object;";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Action {
    CreateValue,
    CreateMethod,
    ValueGet,
    ValueSet,
    ValueIsReadOnly,
    ValueGetType,
    ValueGetRef,
    ValueEquals,
    ValueHash,
    MethodInvoke,
    MethodGetInfo,
    MethodGetRef,
    MethodEquals,
    MethodHash,
    NodeEquals,
    NodeHash,
}

fn notify<R: Read + Seek>(
    class: u32,
    method: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.push(W::LocalGet(1));
    c.extend(get(class, 0, 0));
    c.push(W::Call(virtual_call(
        CONTEXT,
        method,
        "(Ljava/lang/String;)V",
        l,
    )?));
    Ok(())
}

fn emit_parser_new<R: Read + Seek>(
    ctx_local: u32,
    expr_local: u32,
    parser_local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<u32> {
    let parser_ty = l.builtin_instance(PARSER_CLS);
    c.extend([
        W::LocalGet(expr_local),
        W::I32Const(0),
        W::LocalGet(expr_local),
        W::Call(virtual_call(Builtin::String, "length", "()I", l)?),
        W::LocalGet(ctx_local),
        W::Call(virtual_call(
            CONTEXT,
            "getFunctionMapper",
            "()Ljakarta/el/FunctionMapper;",
            l,
        )?),
        W::LocalGet(ctx_local),
        W::Call(virtual_call(
            CONTEXT,
            "getVariableMapper",
            "()Ljakarta/el/VariableMapper;",
            l,
        )?),
        W::I32Const(0),
        W::I32Const(0),
        W::StructNew(parser_ty),
        W::LocalTee(parser_local),
    ]);
    Ok(parser_ty)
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
            CreateValue => {
                // 0: this, 1: context, 2: expression, 3: expectedType; locals: 4: parser, 5: ast
                nonnull(3, l, c);
                nonnull(1, l, c);
                c.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::Servlet(ElException)),
                    W::Call(word("Expression cannot be null", l)),
                    c,
                );
                c.push(W::End);
                let parser_ty = emit_parser_new(1, 2, 4, l, c)?;
                c.extend([
                    W::I32Const(1),
                    W::Call(virtual_call(
                        PARSER_CLS,
                        "parseTemplate",
                        "(Z)Ljavawc/internal/ElNode;",
                        l,
                    )?),
                    W::LocalSet(5),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::LocalGet(5),
                    W::LocalGet(4),
                    cast(parser_ty),
                    W::StructGet {
                        struct_type_index: parser_ty,
                        field_index: 5,
                    },
                    W::I32Eqz,
                    W::StructNew(l.builtin_instance(Builtin::Servlet(ElValueImpl))),
                ]);
                return Ok(vec![PAYLOAD, PAYLOAD]);
            }
            CreateMethod => {
                // 0: this, 1: context, 2: expression, 3: retType, 4: paramTypes
                // locals: 5: parser, 6: ast, 7: literal, 8: paramsProvided, 9: kind
                nonnull(4, l, c);
                nonnull(1, l, c);
                c.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::Servlet(ElException)),
                    W::Call(word("Expression cannot be null", l)),
                    c,
                );
                c.push(W::End);
                let parser_ty = emit_parser_new(1, 2, 5, l, c)?;
                let node_ty = l.classes.load_builtin(Builtin::Servlet(ElNode));
                c.extend([
                    W::I32Const(0),
                    W::Call(virtual_call(
                        PARSER_CLS,
                        "parseTemplate",
                        "(Z)Ljavawc/internal/ElNode;",
                        l,
                    )?),
                    W::LocalSet(6),
                    W::LocalGet(5),
                    cast(parser_ty),
                    W::StructGet {
                        struct_type_index: parser_ty,
                        field_index: 5,
                    },
                    W::I32Eqz,
                    W::LocalTee(7),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(6),
                    cast(node_ty),
                    W::StructGet {
                        struct_type_index: node_ty,
                        field_index: 0,
                    },
                    W::LocalTee(9),
                    W::I32Const(NODE_METHOD_CALL),
                    W::I32Eq,
                    W::LocalGet(9),
                    W::I32Const(NODE_CALL),
                    W::I32Eq,
                    W::I32Or,
                    W::LocalGet(9),
                    W::I32Const(NODE_FUNC),
                    W::I32Eq,
                    W::I32Or,
                    W::If(BlockType::Empty),
                    W::I32Const(1),
                    W::LocalSet(8),
                    W::Else,
                    W::LocalGet(9),
                    W::I32Const(NODE_PROPERTY),
                    W::I32Eq,
                    W::LocalGet(9),
                    W::I32Const(NODE_IDENT),
                    W::I32Eq,
                    W::I32Or,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::Servlet(ElException)),
                    W::Call(word("Not a valid Method Expression", l)),
                    c,
                );
                c.extend([
                    W::End,
                    W::End,
                    W::End,
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::LocalGet(4),
                    W::LocalGet(6),
                    W::LocalGet(7),
                    W::LocalGet(8),
                    W::StructNew(l.builtin_instance(Builtin::Servlet(ElMethodImpl))),
                ]);
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, ValType::I32, ValType::I32]);
            }
            ValueGet => {
                // 0: this, 1: ctx; local 2: val
                nonnull(1, l, c);
                notify(class, "notifyBeforeEvaluation", l, c)?;
                c.extend(get(class, 2, 0));
                c.extend([
                    W::LocalGet(1),
                    W::Call(static_call(
                        class,
                        EVAL_CLS,
                        "eval",
                        "(Ljavawc/internal/ElNode;Ljakarta/el/ELContext;)Ljava/lang/Object;",
                        l,
                    )?),
                    W::LocalSet(2),
                ]);
                c.extend(get(class, 1, 0));
                c.extend([
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::LocalGet(2),
                ]);
                c.extend(get(class, 1, 0));
                c.extend([
                    W::Call(virtual_call(CONTEXT, "convertToType", CONVERT, l)?),
                    W::LocalSet(2),
                    W::End,
                ]);
                notify(class, "notifyAfterEvaluation", l, c)?;
                c.push(W::LocalGet(2));
                return Ok(vec![PAYLOAD]);
            }
            ValueSet => {
                // 0: this, 1: ctx, 2: value
                nonnull(1, l, c);
                notify(class, "notifyBeforeEvaluation", l, c)?;
                c.extend(get(class, 3, 0));
                c.push(W::If(BlockType::Empty));
                throw(Builtin::Servlet(ElPropertyNotWritableException), l, c);
                c.push(W::End);
                c.extend(get(class, 2, 0));
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(static_call(
                        class,
                        EVAL_CLS,
                        "setTarget",
                        "(Ljavawc/internal/ElNode;Ljakarta/el/ELContext;Ljava/lang/Object;)V",
                        l,
                    )?),
                ]);
                notify(class, "notifyAfterEvaluation", l, c)?;
            }
            ValueIsReadOnly => {
                // 0: this, 1: ctx; local 2: res (I32)
                nonnull(1, l, c);
                notify(class, "notifyBeforeEvaluation", l, c)?;
                c.extend(get(class, 3, 0));
                c.extend([
                    W::If(BlockType::Result(ValType::I32)),
                    W::I32Const(1),
                    W::Else,
                ]);
                c.extend(get(class, 2, 0));
                c.extend([
                    W::LocalGet(1),
                    W::Call(static_call(
                        class,
                        EVAL_CLS,
                        "isReadOnly",
                        "(Ljavawc/internal/ElNode;Ljakarta/el/ELContext;)Z",
                        l,
                    )?),
                    W::End,
                    W::LocalSet(2),
                ]);
                notify(class, "notifyAfterEvaluation", l, c)?;
                c.push(W::LocalGet(2));
                return Ok(vec![ValType::I32]);
            }
            ValueGetType => {
                // 0: this, 1: ctx; local 2: res (PAYLOAD)
                nonnull(1, l, c);
                notify(class, "notifyBeforeEvaluation", l, c)?;
                let str_id = l.classes.load_builtin(Builtin::String);
                c.extend(get(class, 3, 0));
                c.extend([
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(l.class_mirror(str_id).1),
                    W::Else,
                ]);
                c.extend(get(class, 2, 0));
                c.extend([
                    W::LocalGet(1),
                    W::Call(static_call(
                        class,
                        EVAL_CLS,
                        "getType",
                        "(Ljavawc/internal/ElNode;Ljakarta/el/ELContext;)Ljava/lang/Class;",
                        l,
                    )?),
                    W::End,
                    W::LocalSet(2),
                ]);
                notify(class, "notifyAfterEvaluation", l, c)?;
                c.push(W::LocalGet(2));
                return Ok(vec![PAYLOAD]);
            }
            ValueGetRef => {
                // 0: this, 1: ctx; local 2: res (PAYLOAD)
                nonnull(1, l, c);
                notify(class, "notifyBeforeEvaluation", l, c)?;
                c.extend(get(class, 3, 0));
                c.extend([
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                ]);
                c.extend(get(class, 2, 0));
                c.extend([
                    W::LocalGet(1),
                    W::Call(static_call(
                        class,
                        EVAL_CLS,
                        "getValueRef",
                        "(Ljavawc/internal/ElNode;Ljakarta/el/ELContext;)Ljakarta/el/ValueReference;",
                        l,
                    )?),
                    W::End,
                    W::LocalSet(2),
                ]);
                notify(class, "notifyAfterEvaluation", l, c)?;
                c.push(W::LocalGet(2));
                return Ok(vec![PAYLOAD]);
            }
            ValueEquals | MethodEquals => {
                let (ast_f, lit_f) = if self == ValueEquals { (2, 3) } else { (3, 4) };
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::I32Const(1),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                ]);
                l.type_test(class, c);
                c.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                c.extend(get(class, lit_f, 0));
                c.extend(get(class, lit_f, 1));
                c.extend([
                    W::I32Ne,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                c.extend(get(class, ast_f, 0));
                c.extend(get(class, ast_f, 1));
                c.push(W::Call(static_call(
                    class,
                    Builtin::Objects,
                    "equals",
                    "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                    l,
                )?));
            }
            ValueHash | MethodHash => {
                let ast_f = if self == ValueHash { 2 } else { 3 };
                c.extend(get(class, ast_f, 0));
                c.push(W::Call(static_call(
                    class,
                    Builtin::Objects,
                    "hashCode",
                    "(Ljava/lang/Object;)I",
                    l,
                )?));
            }
            MethodInvoke => {
                // 0: this, 1: ctx, 2: params; local 3: res
                nonnull(1, l, c);
                notify(class, "notifyBeforeEvaluation", l, c)?;
                c.extend(get(class, 4, 0));
                c.push(W::If(BlockType::Result(PAYLOAD)));
                // Literal method expression
                c.extend(get(class, 1, 0));
                c.extend([
                    W::Call(l.primitive_mirror(Primitive::Void).1),
                    W::RefEq,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                ]);
                c.extend(get(class, 1, 0));
                c.extend([
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Result(PAYLOAD)),
                ]);
                c.push(W::LocalGet(1));
                c.extend(get(class, 0, 0));
                c.extend(get(class, 1, 0));
                c.extend([
                    W::Call(virtual_call(CONTEXT, "convertToType", CONVERT, l)?),
                    W::Else,
                ]);
                c.extend(get(class, 0, 0));
                c.extend([W::End, W::End, W::Else]);
                // Dynamic method expression
                c.extend(get(class, 3, 0));
                c.push(W::LocalGet(1));
                c.extend(get(class, 1, 0));
                c.extend(get(class, 2, 0));
                c.push(W::LocalGet(2));
                c.extend(get(class, 5, 0));
                c.extend([
                    W::Call(static_call(
                        class,
                        EVAL_CLS,
                        "invokeMethod",
                        "(Ljavawc/internal/ElNode;Ljakarta/el/ELContext;Ljava/lang/Class;[Ljava/lang/Class;[Ljava/lang/Object;Z)Ljava/lang/Object;",
                        l,
                    )?),
                    W::End,
                    W::LocalSet(3),
                ]);
                notify(class, "notifyAfterEvaluation", l, c)?;
                c.push(W::LocalGet(3));
                return Ok(vec![PAYLOAD]);
            }
            MethodGetInfo => {
                // 0: this, 1: ctx; local 2: res
                nonnull(1, l, c);
                notify(class, "notifyBeforeEvaluation", l, c)?;
                c.extend(get(class, 4, 0));
                c.push(W::If(BlockType::Result(PAYLOAD)));
                c.extend(get(class, 0, 0));
                c.extend(get(class, 1, 0));
                c.extend(get(class, 2, 0));
                c.extend([
                    W::StructNew(l.builtin_instance(Builtin::Servlet(ElMethodInfo))),
                    W::Else,
                ]);
                c.extend(get(class, 3, 0));
                c.push(W::LocalGet(1));
                c.extend(get(class, 1, 0));
                c.extend(get(class, 2, 0));
                c.extend(get(class, 5, 0));
                c.extend([
                    W::Call(static_call(
                        class,
                        EVAL_CLS,
                        "getMethodInfo",
                        "(Ljavawc/internal/ElNode;Ljakarta/el/ELContext;Ljava/lang/Class;[Ljava/lang/Class;Z)Ljakarta/el/MethodInfo;",
                        l,
                    )?),
                    W::End,
                    W::LocalSet(2),
                ]);
                notify(class, "notifyAfterEvaluation", l, c)?;
                c.push(W::LocalGet(2));
                return Ok(vec![PAYLOAD]);
            }
            MethodGetRef => {
                // 0: this, 1: ctx; local 2: res
                nonnull(1, l, c);
                notify(class, "notifyBeforeEvaluation", l, c)?;
                c.extend(get(class, 4, 0));
                c.extend([
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                ]);
                c.extend(get(class, 3, 0));
                c.push(W::LocalGet(1));
                c.extend(get(class, 1, 0));
                c.extend(get(class, 2, 0));
                c.extend(get(class, 5, 0));
                c.extend([
                    W::Call(static_call(
                        class,
                        EVAL_CLS,
                        "getMethodRef",
                        "(Ljavawc/internal/ElNode;Ljakarta/el/ELContext;Ljava/lang/Class;[Ljava/lang/Class;Z)Ljakarta/el/MethodReference;",
                        l,
                    )?),
                    W::End,
                    W::LocalSet(2),
                ]);
                notify(class, "notifyAfterEvaluation", l, c)?;
                c.push(W::LocalGet(2));
                return Ok(vec![PAYLOAD]);
            }
            NodeEquals => {
                let eq = static_call(
                    class,
                    Builtin::Objects,
                    "equals",
                    "(Ljava/lang/Object;Ljava/lang/Object;)Z",
                    l,
                )?;
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::I32Const(1),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                ]);
                l.type_test(class, c);
                c.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                c.extend(get(class, 0, 0));
                c.extend(get(class, 0, 1));
                c.extend([
                    W::I32Ne,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                for f in 1..=4 {
                    c.extend(get(class, f, 0));
                    c.extend(get(class, f, 1));
                    c.extend([
                        W::Call(eq),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                }
                c.push(W::I32Const(1));
            }
            NodeHash => {
                let hash = static_call(
                    class,
                    Builtin::Objects,
                    "hashCode",
                    "(Ljava/lang/Object;)I",
                    l,
                )?;
                c.extend(get(class, 0, 0));
                for f in 1..=4 {
                    c.extend([W::I32Const(31), W::I32Mul]);
                    c.extend(get(class, f, 0));
                    c.extend([W::Call(hash), W::I32Add]);
                }
            }
        }
        Ok(vec![])
    }
}
