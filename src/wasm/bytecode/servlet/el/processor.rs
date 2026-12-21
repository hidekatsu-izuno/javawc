//! jakarta.el.ELProcessor and function signature resolution helpers.
use super::*;
use crate::wasm::bytecode::{boxing::Primitive, concat::word};

const MANAGER: Builtin = Builtin::Servlet(ElManager);
const FACTORY: Builtin = Builtin::Servlet(ElFactory);
const VALUE_EXPR: Builtin = Builtin::Servlet(ElValueExpression);
const EVAL_CLS: Builtin = Builtin::Servlet(ElEval);
const STR: Builtin = Builtin::String;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Action {
    Init,
    Eval,
    GetValue,
    SetValue,
    SetVariable,
    DefineBean,
    DefineFunctionMethod,
    DefineFunctionName,
    FindFunction,
    ResolveType,
}

fn emit_bracket<R: Read + Seek>(
    class: u32,
    expr_local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::Call(word("${", l)),
        W::LocalGet(expr_local),
        W::Call(static_call(
            class,
            STR,
            "valueOf",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            l,
        )?),
        W::Call(word("}", l)),
        W::Call(l.concatenate_strings(3)),
    ]);
    Ok(())
}

pub(super) fn emit_context_loader<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::Call(static_call(
            class,
            Builtin::Thread,
            "currentThread",
            "()Ljava/lang/Thread;",
            l,
        )?),
        W::Call(virtual_call(
            Builtin::Thread,
            "getContextClassLoader",
            "()Ljava/lang/ClassLoader;",
            l,
        )?),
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
        let get_ctx = virtual_call(MANAGER, "getELContext", "()Ljakarta/el/StandardELContext;", l)?;
        let create_ve = virtual_call(
            FACTORY,
            "createValueExpression",
            "(Ljakarta/el/ELContext;Ljava/lang/String;Ljava/lang/Class;)Ljakarta/el/ValueExpression;",
            l,
        )?;
        match self {
            Init => {
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::StructNewDefault(l.builtin_instance(MANAGER)),
                    set(class, 0),
                    W::LocalGet(0),
                    cast(class),
                    W::Call(static_call(
                        class,
                        MANAGER,
                        "getExpressionFactory",
                        "()Ljakarta/el/ExpressionFactory;",
                        l,
                    )?),
                    set(class, 1),
                ]);
            }
            Eval => {
                let obj = l.classes.load_builtin(Builtin::Object);
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(l.class_mirror(obj).1),
                    W::Call(virtual_call(
                        Builtin::Servlet(ElProcessor),
                        "getValue",
                        "(Ljava/lang/String;Ljava/lang/Class;)Ljava/lang/Object;",
                        l,
                    )?),
                ]);
            }
            GetValue => {
                // 0: this, 1: expr, 2: expectedType; local 3: ctx
                c.extend(get(class, 0, 0));
                c.extend([W::Call(get_ctx), W::LocalSet(3)]);
                c.extend(get(class, 1, 0));
                c.push(W::LocalGet(3));
                emit_bracket(class, 1, l, c)?;
                c.extend([
                    W::LocalGet(2),
                    W::Call(create_ve),
                    W::LocalGet(3),
                    W::Call(virtual_call(
                        VALUE_EXPR,
                        "getValue",
                        "(Ljakarta/el/ELContext;)Ljava/lang/Object;",
                        l,
                    )?),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            SetValue => {
                // 0: this, 1: expr, 2: value; local 3: ctx
                let obj = l.classes.load_builtin(Builtin::Object);
                c.extend(get(class, 0, 0));
                c.extend([W::Call(get_ctx), W::LocalSet(3)]);
                c.extend(get(class, 1, 0));
                c.push(W::LocalGet(3));
                emit_bracket(class, 1, l, c)?;
                c.extend([
                    W::Call(l.class_mirror(obj).1),
                    W::Call(create_ve),
                    W::LocalGet(3),
                    W::LocalGet(2),
                    W::Call(virtual_call(
                        VALUE_EXPR,
                        "setValue",
                        "(Ljakarta/el/ELContext;Ljava/lang/Object;)V",
                        l,
                    )?),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            SetVariable => {
                // 0: this, 1: var, 2: expr; locals: 3: ctx, 4: ve
                let obj = l.classes.load_builtin(Builtin::Object);
                let set_var = virtual_call(
                    MANAGER,
                    "setVariable",
                    "(Ljava/lang/String;Ljakarta/el/ValueExpression;)V",
                    l,
                )?;
                c.extend([W::LocalGet(2), W::RefIsNull, W::If(BlockType::Empty)]);
                c.extend(get(class, 0, 0));
                c.extend([
                    W::LocalGet(1),
                    W::RefNull(NULL_REF),
                    W::Call(set_var),
                    W::Return,
                    W::End,
                ]);
                c.extend(get(class, 0, 0));
                c.extend([W::Call(get_ctx), W::LocalSet(3)]);
                c.extend(get(class, 1, 0));
                c.push(W::LocalGet(3));
                emit_bracket(class, 2, l, c)?;
                c.extend([
                    W::Call(l.class_mirror(obj).1),
                    W::Call(create_ve),
                    W::LocalSet(4),
                ]);
                c.extend(get(class, 0, 0));
                c.extend([W::LocalGet(1), W::LocalGet(4), W::Call(set_var)]);
                return Ok(vec![PAYLOAD, PAYLOAD]);
            }
            DefineBean => {
                c.extend(get(class, 0, 0));
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_call(
                        MANAGER,
                        "defineBean",
                        "(Ljava/lang/String;Ljava/lang/Object;)Ljava/lang/Object;",
                        l,
                    )?),
                    W::Drop,
                ]);
            }
            DefineFunctionMethod => {
                // 0: this, 1: prefix, 2: function, 3: method
                nonnull(1, l, c);
                nonnull(2, l, c);
                nonnull(3, l, c);
                c.extend([
                    W::LocalGet(3),
                    W::Call(virtual_call(Builtin::Method, "getModifiers", "()I", l)?),
                    W::I32Const((crate::java::classfile::PUBLIC | crate::java::classfile::STATIC) as i32),
                    W::I32And,
                    W::I32Const((crate::java::classfile::PUBLIC | crate::java::classfile::STATIC) as i32),
                    W::I32Ne,
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::NoSuchMethodException),
                    W::Call(word("Method must be public and static", l)),
                    c,
                );
                c.push(W::End);
                c.extend(get(class, 0, 0));
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(virtual_call(
                        MANAGER,
                        "mapFunction",
                        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/reflect/Method;)V",
                        l,
                    )?),
                ]);
            }
            DefineFunctionName => {
                // 0: this, 1: prefix, 2: function, 3: className, 4: methodName
                // locals: 5: clazz, 6: method
                nonnull(1, l, c);
                nonnull(2, l, c);
                nonnull(3, l, c);
                nonnull(4, l, c);
                c.extend([W::LocalGet(3), W::I32Const(0)]);
                emit_context_loader(class, l, c)?;
                c.extend([
                    W::Call(l.for_name_without_initialization()),
                    W::LocalSet(5),
                    W::LocalGet(5),
                    W::LocalGet(4),
                ]);
                c.extend(get(class, 0, 0));
                c.extend([
                    W::Call(get_ctx),
                    W::Call(static_call(
                        class,
                        EVAL_CLS,
                        "findFunction",
                        "(Ljava/lang/Class;Ljava/lang/String;Ljakarta/el/ELContext;)Ljava/lang/reflect/Method;",
                        l,
                    )?),
                    W::LocalSet(6),
                    W::LocalGet(2),
                    W::Call(virtual_call(STR, "isEmpty", "()Z", l)?),
                    W::If(BlockType::Empty),
                    W::LocalGet(6),
                    W::Call(virtual_call(Builtin::Method, "getName", "()Ljava/lang/String;", l)?),
                    W::LocalSet(2),
                    W::End,
                ]);
                c.extend(get(class, 0, 0));
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(6),
                    W::Call(virtual_call(
                        MANAGER,
                        "mapFunction",
                        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/reflect/Method;)V",
                        l,
                    )?),
                ]);
                return Ok(vec![PAYLOAD, PAYLOAD]);
            }
            FindFunction => {
                // static findFunction(Class clazz, String methodSpec, ELContext ctx) -> Method
                // locals: 3=trimmed, 4=lparen (I32), 5=rparen (I32), 6=name, 7=paramsStr,
                //         8=list, 9=idx (I32), 10=next (I32), 11=arr, 12=member
                let trim = virtual_call(STR, "trim", "()Ljava/lang/String;", l)?;
                let index_of = virtual_call(STR, "indexOf", "(I)I", l)?;
                let index_of_from = virtual_call(STR, "indexOf", "(II)I", l)?;
                let sub2 = virtual_call(STR, "substring", "(II)Ljava/lang/String;", l)?;
                let sub1 = virtual_call(STR, "substring", "(I)Ljava/lang/String;", l)?;
                let methods_arr = l.classes.load("[Ljava/lang/reflect/Method;")?;
                let classes_arr = l.classes.load("[Ljava/lang/Class;")?;
                let pub_stat = (crate::java::classfile::PUBLIC | crate::java::classfile::STATIC) as i32;
                c.extend([
                    W::LocalGet(1),
                    W::Call(trim),
                    W::LocalTee(3),
                    W::I32Const(40), // '('
                    W::Call(index_of),
                    W::LocalTee(4),
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                    // Simple method name search
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        Builtin::Class,
                        "getMethods",
                        "()[Ljava/lang/reflect/Method;",
                        l,
                    )?),
                    W::LocalSet(11),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(9),
                    W::LocalGet(11),
                    cast(methods_arr),
                    W::ArrayLen,
                    W::I32GeU,
                    W::BrIf(1),
                    W::LocalGet(11),
                    cast(methods_arr),
                    W::LocalGet(9),
                    W::ArrayGet(methods_arr),
                    W::LocalTee(12),
                    W::Call(virtual_call(Builtin::Method, "getModifiers", "()I", l)?),
                    W::I32Const(pub_stat),
                    W::I32And,
                    W::I32Const(pub_stat),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                    W::LocalGet(12),
                    W::Call(virtual_call(Builtin::Method, "getName", "()Ljava/lang/String;", l)?),
                    W::LocalGet(3),
                    W::Call(virtual_call(STR, "equals", "(Ljava/lang/Object;)Z", l)?),
                    W::If(BlockType::Empty),
                    W::LocalGet(12),
                    W::Return,
                    W::End,
                    W::End,
                    W::LocalGet(9),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(9),
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::NoSuchMethodException),
                    W::LocalGet(3),
                    c,
                );
                c.extend([
                    W::End,
                    // Signature form: [returnType] name(p1, p2, ...)
                    W::LocalGet(3),
                    W::I32Const(41), // ')'
                    W::Call(index_of),
                    W::LocalTee(5),
                    W::LocalGet(4),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::NoSuchMethodException),
                    W::LocalGet(3),
                    c,
                );
                c.extend([
                    W::End,
                    W::LocalGet(3),
                    W::I32Const(0),
                    W::LocalGet(4),
                    W::Call(sub2),
                    W::Call(trim),
                    W::LocalTee(6),
                    W::I32Const(32), // ' '
                    W::Call(virtual_call(STR, "lastIndexOf", "(I)I", l)?),
                    W::LocalTee(9),
                    W::I32Const(0),
                    W::I32GeS,
                    W::If(BlockType::Empty),
                    W::LocalGet(6),
                    W::LocalGet(9),
                    W::I32Const(1),
                    W::I32Add,
                    W::Call(sub1),
                    W::Call(trim),
                    W::LocalSet(6),
                    W::End,
                    W::LocalGet(6),
                    W::Call(virtual_call(STR, "isEmpty", "()Z", l)?),
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::NoSuchMethodException),
                    W::LocalGet(3),
                    c,
                );
                c.push(W::End);
                let (list_ty, list_init) =
                    collections::constructor(class, Builtin::Collections(C::ArrayList), "()V", l)?;
                let list_add = virtual_call(LIST, "add", "(Ljava/lang/Object;)Z", l)?;
                let resolve_ty = static_call(
                    class,
                    EVAL_CLS,
                    "resolveType",
                    "(Ljava/lang/String;Ljakarta/el/ELContext;)Ljava/lang/Class;",
                    l,
                )?;
                c.extend([
                    W::StructNewDefault(list_ty),
                    W::LocalTee(8),
                    W::Call(list_init),
                    W::LocalGet(3),
                    W::LocalGet(4),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalGet(5),
                    W::Call(sub2),
                    W::Call(trim),
                    W::LocalTee(7),
                    W::Call(virtual_call(STR, "isEmpty", "()Z", l)?),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::LocalSet(9),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(7),
                    W::I32Const(44), // ','
                    W::LocalGet(9),
                    W::Call(index_of_from),
                    W::LocalTee(10),
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                    W::LocalGet(8),
                    W::LocalGet(7),
                    W::LocalGet(9),
                    W::Call(sub1),
                    W::Call(trim),
                    W::LocalGet(2),
                    W::Call(resolve_ty),
                    W::Call(list_add),
                    W::Drop,
                    W::Br(2),
                    W::End,
                    W::LocalGet(8),
                    W::LocalGet(7),
                    W::LocalGet(9),
                    W::LocalGet(10),
                    W::Call(sub2),
                    W::Call(trim),
                    W::LocalGet(2),
                    W::Call(resolve_ty),
                    W::Call(list_add),
                    W::Drop,
                    W::LocalGet(10),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(9),
                    W::Br(0),
                    W::End,
                    W::End,
                    W::End,
                    // Convert list to Class[]
                    W::LocalGet(8),
                    W::Call(virtual_call(LIST, "size", "()I", l)?),
                    W::LocalTee(10),
                    W::ArrayNewDefault(classes_arr),
                    W::LocalSet(11),
                    W::I32Const(0),
                    W::LocalSet(9),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(9),
                    W::LocalGet(10),
                    W::I32GeS,
                    W::BrIf(1),
                    W::LocalGet(11),
                    cast(classes_arr),
                    W::LocalGet(9),
                    W::LocalGet(8),
                    W::LocalGet(9),
                    W::Call(virtual_call(LIST, "get", "(I)Ljava/lang/Object;", l)?),
                    W::ArraySet(classes_arr),
                    W::LocalGet(9),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(9),
                    W::Br(0),
                    W::End,
                    W::End,
                    // Lookup method and verify public static
                    W::LocalGet(0),
                    W::LocalGet(6),
                    W::LocalGet(11),
                    W::Call(virtual_call(
                        Builtin::Class,
                        "getMethod",
                        "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;",
                        l,
                    )?),
                    W::LocalTee(12),
                    W::Call(virtual_call(Builtin::Method, "getModifiers", "()I", l)?),
                    W::I32Const(pub_stat),
                    W::I32And,
                    W::I32Const(pub_stat),
                    W::I32Ne,
                    W::If(BlockType::Empty),
                ]);
                exceptions::throw_new_with_message(
                    l.exception(Builtin::NoSuchMethodException),
                    W::LocalGet(6),
                    c,
                );
                c.extend([W::End, W::LocalGet(12)]);
                return Ok(vec![
                    PAYLOAD,
                    ValType::I32,
                    ValType::I32,
                    PAYLOAD,
                    PAYLOAD,
                    PAYLOAD,
                    ValType::I32,
                    ValType::I32,
                    PAYLOAD,
                    PAYLOAD,
                ]);
            }
            ResolveType => {
                // static resolveType(String typeName, ELContext ctx) -> Class
                // locals: 2=dims (I32), 3=name, 4=cls, 5=loader
                let trim = virtual_call(STR, "trim", "()Ljava/lang/String;", l)?;
                let ends_with = virtual_call(STR, "endsWith", "(Ljava/lang/String;)Z", l)?;
                let str_len = virtual_call(STR, "length", "()I", l)?;
                let sub2 = virtual_call(STR, "substring", "(II)Ljava/lang/String;", l)?;
                let eq = virtual_call(STR, "equals", "(Ljava/lang/Object;)Z", l)?;
                c.extend([
                    W::LocalGet(0),
                    W::Call(trim),
                    W::LocalTee(3),
                    W::Call(word("...", l)),
                    W::Call(ends_with),
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                    W::I32Const(0),
                    W::LocalGet(3),
                    W::Call(str_len),
                    W::I32Const(3),
                    W::I32Sub,
                    W::Call(sub2),
                    W::Call(trim),
                    W::LocalSet(3),
                    W::I32Const(1),
                    W::LocalSet(2),
                    W::End,
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(3),
                    W::Call(word("[]", l)),
                    W::Call(ends_with),
                    W::I32Eqz,
                    W::BrIf(1),
                    W::LocalGet(3),
                    W::I32Const(0),
                    W::LocalGet(3),
                    W::Call(str_len),
                    W::I32Const(2),
                    W::I32Sub,
                    W::Call(sub2),
                    W::Call(trim),
                    W::LocalSet(3),
                    W::LocalGet(2),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(2),
                    W::Br(0),
                    W::End,
                    W::End,
                ]);
                // Primitive types
                for p in Primitive::VALUES {
                    c.extend([
                        W::LocalGet(4),
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                        W::LocalGet(3),
                        W::Call(word(p.name(), l)),
                        W::Call(eq),
                        W::If(BlockType::Empty),
                        W::Call(l.primitive_mirror(p).1),
                        W::LocalSet(4),
                        W::End,
                        W::End,
                    ]);
                }
                // Non-primitive lookup
                c.extend([W::LocalGet(4), W::RefIsNull, W::If(BlockType::Empty)]);
                emit_context_loader(class, l, c)?;
                c.extend([
                    W::LocalSet(5),
                    W::LocalGet(3),
                    W::I32Const(46), // '.'
                    W::Call(virtual_call(STR, "indexOf", "(I)I", l)?),
                    W::I32Const(0),
                    W::I32GeS,
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                    W::I32Const(0),
                    W::LocalGet(5),
                    W::Call(l.for_name_without_initialization()),
                    W::LocalSet(4),
                    W::Else,
                    // Try java.lang.<name>
                    W::Block(BlockType::Empty),
                ]);
                exceptions::open_catch(c);
                c.extend([
                    W::Call(word("java.lang.", l)),
                    W::LocalGet(3),
                    W::Call(virtual_call(STR, "concat", "(Ljava/lang/String;)Ljava/lang/String;", l)?),
                    W::I32Const(0),
                    W::LocalGet(5),
                    W::Call(l.for_name_without_initialization()),
                    W::LocalSet(4),
                    W::Br(2),
                ]);
                exceptions::close_catch(c);
                c.extend([
                    W::LocalTee(4),
                    W::RefTestNonNull(HeapType::Concrete(
                        l.classes.load_builtin(Builtin::ClassNotFoundException),
                    )),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(4),
                    W::Throw(exceptions::TAG),
                    W::End,
                    W::RefNull(NULL_REF),
                    W::LocalSet(4),
                    W::End,
                    // Try ImportHandler
                    W::LocalGet(4),
                    W::RefIsNull,
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::I32And,
                    W::If(BlockType::Empty),
                    W::Block(BlockType::Empty),
                ]);
                exceptions::open_catch(c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        CONTEXT,
                        "getImportHandler",
                        "()Ljakarta/el/ImportHandler;",
                        l,
                    )?),
                    W::LocalTee(4),
                    W::RefIsNull,
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(4),
                    W::LocalGet(3),
                    W::Call(virtual_call(
                        Builtin::Servlet(ElImportHandler),
                        "resolveClass",
                        "(Ljava/lang/String;)Ljava/lang/Class;",
                        l,
                    )?),
                    W::LocalSet(4),
                    W::End,
                    W::Br(2),
                ]);
                exceptions::close_catch(c);
                c.extend([
                    W::Drop,
                    W::RefNull(NULL_REF),
                    W::LocalSet(4),
                    W::End,
                    W::End,
                    // Try bare name (default package)
                    W::LocalGet(4),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(3),
                    W::I32Const(0),
                    W::LocalGet(5),
                    W::Call(l.for_name_without_initialization()),
                    W::LocalSet(4),
                    W::End,
                    W::End,
                    W::End,
                    // Apply array dimensions
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(2),
                    W::I32Const(0),
                    W::I32LeS,
                    W::BrIf(1),
                    W::LocalGet(4),
                    W::I32Const(0),
                    W::Call(static_call(
                        class,
                        Builtin::ReflectArray,
                        "newInstance",
                        "(Ljava/lang/Class;I)Ljava/lang/Object;",
                        l,
                    )?),
                    W::Call(virtual_call(
                        Builtin::Object,
                        "getClass",
                        "()Ljava/lang/Class;",
                        l,
                    )?),
                    W::LocalSet(4),
                    W::LocalGet(2),
                    W::I32Const(1),
                    W::I32Sub,
                    W::LocalSet(2),
                    W::Br(0),
                    W::End,
                    W::End,
                    W::LocalGet(4),
                ]);
                return Ok(vec![ValType::I32, PAYLOAD, PAYLOAD, PAYLOAD]);
            }
        }
        Ok(vec![])
    }
}
