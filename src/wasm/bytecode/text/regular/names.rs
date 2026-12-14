//! Named capture metadata shared by Pattern, Matcher and immutable results.
use super::*;
use crate::wasm::bytecode::{boxing::Primitive, collections::Class, joiner};

const MAP: Builtin = Builtin::Collections(Class::Map);
const INT_BOX: Builtin = Builtin::Wrapper(Primitive::Int);

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    pattern: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if !pattern {
        read(class, 0, PATTERN, code);
        code.push(W::Call(call_virtual(
            RegexPattern.builtin(),
            "namedGroups",
            GROUP_MAP,
            linker,
        )?));
        return Ok(vec![]);
    }
    const RESULT: u32 = 1;
    const NAMES: u32 = 2;
    const INDEX: u32 = 3;
    const KEY: u32 = 4;
    let chars = linker.classes.load("[C")?;
    let strings = linker.classes.load("[Ljava/lang/String;")?;
    let storage = linker.classes.reference_array().expect("reference array");
    let string = linker.runtime_string();
    let put = call_virtual(
        MAP,
        "put",
        "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    let boxed = linker.call(
        class,
        &MethodRef {
            class: INT_BOX.name().into(),
            name: "valueOf".into(),
            descriptor: "(I)Ljava/lang/Integer;".into(),
        },
        false,
    )?;
    let wrap = linker.call(
        class,
        &MethodRef {
            class: Builtin::Collections(Class::Collections).name().into(),
            name: "unmodifiableMap".into(),
            descriptor: "(Ljava/util/Map;)Ljava/util/Map;".into(),
        },
        false,
    )?;
    joiner::create(
        Builtin::Collections(Class::HashMap),
        "()V",
        [],
        RESULT,
        linker,
        code,
    )?;
    compiled(class, 0, code);
    code.extend([
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::ArrayNewFixed {
            array_type_index: strings,
            array_size: 0,
        },
        W::StructNewDefault(string),
        W::Call(linker.import(Import::RegexNames)),
        W::LocalSet(NAMES),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(NAMES),
        cast(storage),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(NAMES),
        cast(storage),
        W::LocalGet(INDEX),
        W::ArrayGet(storage),
        W::LocalTee(KEY),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(RESULT),
        W::LocalGet(KEY),
        W::LocalGet(INDEX),
        W::Call(boxed),
        W::Call(put),
        W::Drop,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(RESULT),
        W::Call(wrap),
    ]);
    Ok(vec![PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD])
}

pub(super) fn lookup<R: Read + Seek>(
    method: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let result = MatchResult.builtin();
    let ty = linker.classes.load_builtin(INT_BOX);
    code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
    raise(Builtin::NullPointerException, "Group name", linker, code);
    code.push(W::End);
    code.extend([
        W::LocalGet(0),
        W::Call(call_virtual(result, "namedGroups", GROUP_MAP, linker)?),
        W::LocalGet(1),
        W::Call(call_virtual(
            MAP,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            linker,
        )?),
    ]);
    linker.checked_cast(ty, 2, code);
    code.extend([W::LocalTee(2), W::RefIsNull, W::If(BlockType::Empty)]);
    code.extend([
        W::Call(concat::word("No group with name <", linker)),
        W::LocalGet(1),
        W::Call(concat::word(">", linker)),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(2),
    ]);
    throw_message(
        Builtin::IllegalArgumentException,
        W::LocalGet(2),
        linker,
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(0),
        W::LocalGet(2),
        W::Call(call_virtual(INT_BOX, "intValue", INT, linker)?),
        W::Call(call_virtual(
            result,
            method,
            if method == "group" {
                INT_STRING
            } else {
                INT_INT
            },
            linker,
        )?),
    ]);
    Ok(vec![PAYLOAD])
}
