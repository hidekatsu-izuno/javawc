//! Public inherited accessor selection over real reflection members.

use super::*;
use crate::wasm::bytecode::{boxing::Primitive, concat::word};
use wasm_encoder::BlockType;

pub(super) const FIND: &str =
    "(Ljava/lang/Class;Ljava/lang/String;I[Ljava/lang/Class;)Ljava/lang/reflect/Method;";
const PARAMETERS: &str = "()[Ljava/lang/Class;";
const ASSIGNABLE: &str = "(Ljava/lang/Class;)Z";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Find,
    Decapitalize,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Introspector, "findMethod", FIND) => Self::Find,
        (Introspector, "decapitalize", "(Ljava/lang/String;)Ljava/lang/String;") => Self::Decapitalize,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Find => {
                code.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        Builtin::Class,
                        "getMethods",
                        "()[Ljava/lang/reflect/Method;",
                        linker,
                    )?),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(linker.find_bean_method()),
                ]);
                Ok(Vec::new())
            }
            Self::Decapitalize => decapitalize(linker, code),
        }
    }
}

// The caller supplies the method array. Event discovery can reuse its
// snapshot without requesting an unrestricted Class.getMethods lookup.
pub(in crate::wasm::bytecode) fn find_in_methods<R: Read + Seek>(
    linker: &mut Linker<R>,
) -> Result<Body> {
    let mut code = Vec::new();
    const METHODS: u32 = 0;
    const COUNT: u32 = 4;
    const INDEX: u32 = 5;
    const BEST: u32 = 6;
    const CANDIDATE: u32 = 7;
    const TYPES: u32 = 8;
    const OWNER: u32 = 9;
    const BEST_OWNER: u32 = 10;
    const ARG: u32 = 11;
    let methods = linker.classes.load("[Ljava/lang/reflect/Method;")?;
    let types = linker.classes.load("[Ljava/lang/Class;")?;
    let name = virtual_call(Builtin::Method, "getName", GET_STRING, linker)?;
    let equal = virtual_call(Builtin::String, "equals", EQUALS, linker)?;
    let parameters = virtual_call(Builtin::Method, "getParameterTypes", PARAMETERS, linker)?;
    let arity = virtual_call(Builtin::Method, "getParameterCount", "()I", linker)?;
    let owner = virtual_call(Builtin::Method, "getDeclaringClass", GET_CLASS, linker)?;
    let returns = virtual_call(Builtin::Method, "getReturnType", GET_CLASS, linker)?;
    let assign = virtual_call(Builtin::Class, "isAssignableFrom", ASSIGNABLE, linker)?;
    let class_name = virtual_call(Builtin::Class, "getName", GET_STRING, linker)?;
    let compare = virtual_call(
        Builtin::String,
        "compareTo",
        "(Ljava/lang/String;)I",
        linker,
    )?;
    code.extend([
        W::LocalGet(METHODS),
        cast(methods),
        W::ArrayLen,
        W::LocalSet(COUNT),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(COUNT),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(METHODS),
        cast(methods),
        W::LocalGet(INDEX),
        W::ArrayGet(methods),
        W::LocalSet(CANDIDATE),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::LocalGet(CANDIDATE),
        W::Call(name),
        W::LocalGet(1),
        W::Call(equal),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(CANDIDATE),
        W::Call(arity),
        W::LocalGet(2),
        W::I32Ne,
        W::BrIf(0),
        W::Block(BlockType::Empty),
        W::LocalGet(3),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(CANDIDATE),
        W::Call(parameters),
        W::LocalSet(TYPES),
        W::I32Const(0),
        W::LocalSet(ARG),
        W::Loop(BlockType::Empty),
        W::LocalGet(ARG),
        W::LocalGet(2),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(TYPES),
        cast(types),
        W::LocalGet(ARG),
        W::ArrayGet(types),
        W::LocalGet(3),
        cast(types),
        W::LocalGet(ARG),
        W::ArrayGet(types),
        W::RefEq,
        W::I32Eqz,
        W::BrIf(2),
        W::LocalGet(ARG),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(ARG),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(BEST),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(CANDIDATE),
        W::LocalSet(BEST),
        W::Br(1),
        W::End,
        W::LocalGet(CANDIDATE),
        W::Call(owner),
        W::LocalSet(OWNER),
        W::LocalGet(BEST),
        W::Call(owner),
        W::LocalSet(BEST_OWNER),
        W::LocalGet(OWNER),
        W::LocalGet(BEST_OWNER),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(BEST),
        W::Call(returns),
        W::LocalGet(CANDIDATE),
        W::Call(returns),
        W::Call(assign),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(3),
        W::RefIsNull,
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Eq,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    for method in [CANDIDATE, BEST] {
        code.extend([
            W::LocalGet(method),
            W::Call(parameters),
            cast(types),
            W::I32Const(0),
            W::ArrayGet(types),
            W::Call(class_name),
        ]);
    }
    code.extend([
        W::Call(compare),
        W::I32Const(0),
        // Java 11 selects the first matching writer in signature order.
        if linker.classes.target_release() <= 11 {
            W::I32GtS
        } else {
            W::I32LtS
        },
        W::BrIf(2),
        W::End,
        W::Else,
        W::LocalGet(BEST_OWNER),
        W::LocalGet(OWNER),
        W::Call(assign),
        W::I32Eqz,
        W::BrIf(1),
        W::End,
        W::LocalGet(CANDIDATE),
        W::LocalSet(BEST),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(BEST),
        W::End,
    ]);
    Ok(Body::new(
        [
            ValType::I32,
            ValType::I32,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            PAYLOAD,
            ValType::I32,
        ],
        code,
    ))
}

fn decapitalize<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = linker.classes.load("[C")?;
    let is_empty = virtual_call(Builtin::String, "isEmpty", "()Z", linker)?;
    let to_chars = virtual_call(Builtin::String, "toCharArray", "()[C", linker)?;
    let character = Builtin::Wrapper(Primitive::Char);
    let upper = call(OBJECT, character, "isUpperCase", "(C)Z", linker)?;
    let lower = call(OBJECT, character, "toLowerCase", "(C)C", linker)?;
    code.extend([
        W::LocalGet(0),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(is_empty),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
        W::LocalGet(0),
        W::Call(to_chars),
        W::LocalTee(1),
        cast(chars),
        W::ArrayLen,
        W::I32Const(1),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    for index in [1, 0] {
        code.extend([
            W::LocalGet(1),
            cast(chars),
            W::I32Const(index),
            W::ArrayGetU(chars),
            W::Call(upper),
        ]);
    }
    code.extend([
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Return,
        W::End,
        W::End,
        W::LocalGet(1),
        cast(chars),
        W::I32Const(0),
        W::LocalGet(1),
        cast(chars),
        W::I32Const(0),
        W::ArrayGetU(chars),
        W::Call(lower),
        W::ArraySet(chars),
    ]);
    let string = linker.builtin_instance(Builtin::String);
    let constructor = linker
        .construct(
            OBJECT,
            &reference(Builtin::String, "<init>", "([C)V"),
            string,
            string,
        )?
        .expect("String char array constructor");
    code.extend([
        W::StructNewDefault(string),
        W::LocalTee(2),
        W::LocalGet(1),
        W::Call(constructor),
        W::LocalGet(2),
    ]);
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn prefixed_name<R: Read + Seek>(
    prefix: &str,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let substring = virtual_call(
        Builtin::String,
        "substring",
        "(II)Ljava/lang/String;",
        linker,
    )?;
    let rest = virtual_call(
        Builtin::String,
        "substring",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    let upper = virtual_call(
        Builtin::String,
        "toUpperCase",
        "(Ljava/util/Locale;)Ljava/lang/String;",
        linker,
    )?;
    let concat = virtual_call(
        Builtin::String,
        "concat",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    let locale = linker.classes.load_builtin(LOCALE);
    let english = linker.object_constant(LOCALE, "ENGLISH").index;
    code.extend([
        W::Call(linker.initialize(locale)),
        W::Call(word(prefix, linker)),
        W::LocalGet(local),
        W::I32Const(0),
        W::I32Const(1),
        W::Call(substring),
        W::GlobalGet(english),
        W::Call(upper),
        W::Call(concat),
        W::LocalGet(local),
        W::I32Const(1),
        W::Call(rest),
        W::Call(concat),
    ]);
    Ok(())
}
