//! Formatting and parsing positions, and conversion of parsed Java values.

use super::*;
use crate::wasm::bytecode::{boxing::Primitive, collections::Class as Collection};

const INDEX: u32 = 0;
const ERROR: u32 = 1;

pub(super) fn equals(class: u32, parse: bool, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    for field in 0..if parse { 2 } else { 3 } {
        read(class, 0, field, code);
        read(class, 1, field, code);
        code.push(W::I32Eq);
        if field != 0 {
            code.push(W::I32And);
        }
    }
    if !parse {
        read(class, 0, ATTRIBUTE_FIELD, code);
        read(class, 1, ATTRIBUTE_FIELD, code);
        code.extend([W::RefEq, W::I32And]);
    }
    Vec::new()
}

pub(super) fn hash(class: u32, parse: bool, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    if parse {
        read(class, 0, ERROR, code);
        code.extend([W::I32Const(16), W::I32Shl]);
        read(class, 0, INDEX, code);
    } else {
        read(class, 0, 0, code);
        code.extend([W::I32Const(24), W::I32Shl]);
        read(class, 0, 1, code);
        code.extend([W::I32Const(16), W::I32Shl, W::I32Or]);
        read(class, 0, 2, code);
    }
    code.push(W::I32Or);
    Vec::new()
}

pub(super) fn as_string<R: Read + Seek>(
    class: u32,
    parse: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let get_class = virtual_call(Builtin::Object, "getClass", "()Ljava/lang/Class;", linker)?;
    let name = virtual_call(Builtin::Class, "getName", STRING, linker)?;
    code.extend([W::LocalGet(0), W::Call(get_class), W::Call(name)]);
    let labels: &[&str] = if parse {
        &["[index=", ",errorIndex="]
    } else {
        &["[field=", ",beginIndex=", ",endIndex="]
    };
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    for (index, label) in labels.iter().enumerate() {
        if index == 1 && !parse {
            code.push(W::Call(concat::word(",attribute=", linker)));
            read(class, 0, ATTRIBUTE_FIELD, code);
            code.push(W::LocalSet(2));
            concat::object_string(2, linker, code)?;
        }
        code.push(W::Call(concat::word(label, linker)));
        read(class, 0, index as u32, code);
        code.push(W::LocalSet(1));
        concat::argument_chars(
            concat::Argument::Primitive(Primitive::Int),
            1,
            string,
            chars,
            linker,
            code,
        )?;
        code.push(W::StructNew(string));
    }
    code.extend([
        W::Call(concat::word("]", linker)),
        W::Call(linker.concatenate_strings(labels.len() as u32 * 2 + if parse { 2 } else { 4 })),
    ]);
    Ok(vec![ValType::I32, PAYLOAD])
}

pub(super) fn parse_wrapper<R: Read + Seek>(
    class: u32,
    message: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let position = linker.builtin_instance(ParsePosition.builtin());
    let init = constructor(class, ParsePosition.builtin(), position, "(I)V", linker)?;
    let parse = if message {
        virtual_call(MessageFormat.builtin(), "parse", PARSE_ARRAY, linker)?
    } else {
        virtual_call(Format.builtin(), "parseObject", PARSE_OBJECT, linker)?
    };
    code.extend([
        W::StructNewDefault(position),
        W::LocalTee(2),
        W::I32Const(0),
        W::Call(init),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(parse),
        W::LocalSet(3),
    ]);
    read(position, 2, INDEX, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    let failure = linker.builtin_instance(ParseException.builtin());
    let init_failure = constructor(
        class,
        ParseException.builtin(),
        failure,
        "(Ljava/lang/String;I)V",
        linker,
    )?;
    let text = if message {
        "MessageFormat parse error!"
    } else {
        "Format.parseObject(String) failed"
    };
    code.extend([
        W::StructNewDefault(failure),
        W::LocalTee(3),
        W::Call(concat::word(text, linker)),
    ]);
    read(position, 2, ERROR, code);
    code.extend([
        W::Call(init_failure),
        W::LocalGet(3),
        W::Throw(TAG),
        W::End,
        W::LocalGet(3),
    ]);
    Ok(vec![PAYLOAD; 2])
}

pub(super) fn parse_message<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const RESULT: u32 = 3;
    const END: u32 = 4;
    const FAILED: u32 = 5;
    const STEP: u32 = 6;
    const TABLE: u32 = 7;
    const CURSOR: u32 = 8;
    const VALUE: u32 = 9;
    let args = linker.classes.load("[Ljava/lang/Object;")?;
    let position = linker.classes.load_builtin(ParsePosition.builtin());
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    let long = linker.builtin_instance(Builtin::Wrapper(Primitive::Long));
    let double = linker.builtin_instance(Builtin::Wrapper(Primitive::Double));
    let locale = linker
        .classes
        .load_builtin(Builtin::Collections(Collection::Locale));
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::ArrayNewDefault(args),
        W::Return,
        W::End,
    ]);
    nonnull(2, linker, code);
    let array = linker.classes.reference_array().unwrap();
    let parse = virtual_call(Format.builtin(), "parseObject", PARSE_OBJECT, linker)?;
    read(position, 2, INDEX, code);
    code.push(W::LocalSet(END));
    read(class, 0, message::TABLE, code);
    code.extend([
        W::LocalSet(TABLE),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
    ]);
    read(class, 0, message::PROGRAM, code);
    code.push(W::RefAsNonNull);
    code.extend(standard::text(1, string, chars));
    code.extend([
        W::LocalGet(END),
        W::StructNewDefault(string),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::StructNewDefault(long),
        W::StructNewDefault(double),
        W::StructNewDefault(linker.builtin_instance(Builtin::Date)),
    ]);
    if linker.classes.target_release() >= 25 {
        // The array is a type witness. Supply the result layouts
        // here to keep the existing MessageParse import signature.
        use crate::wasm::bytecode::zoned_date_time::Class::{Parsed, ZoneOffset, ZoneRegion};
        for kind in [Parsed, ZoneRegion, ZoneOffset] {
            code.push(W::StructNewDefault(linker.builtin_instance(kind.builtin())));
        }
        code.push(W::StructNewDefault(
            linker.builtin_instance(Builtin::Collections(Collection::ArraysList)),
        ));
        code.push(W::ArrayNewFixed {
            array_type_index: args,
            array_size: 4,
        });
    } else {
        code.extend([W::I32Const(0), W::ArrayNewDefault(args)]);
    }
    read(class, 0, message::PATTERN_LOCALE, code);
    code.extend([
        W::RefCastNullable(HeapType::Concrete(locale)),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::LocalGet(TABLE),
        W::RefCastNullable(HeapType::Concrete(array)),
        W::LocalGet(RESULT),
        W::RefCastNullable(HeapType::Concrete(array)),
        W::LocalGet(STEP),
        W::Call(linker.import(Import::MessageParseRange)),
        W::LocalSet(STEP),
        W::LocalSet(FAILED),
        W::LocalSet(END),
        W::LocalTee(RESULT),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    put(position, 2, ERROR, W::LocalGet(FAILED), code);
    code.extend([
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(STEP),
        W::I32Const(0),
        W::I32LtS,
        W::BrIf(1),
        W::LocalGet(END),
        W::I32Const(-1),
        W::StructNew(linker.builtin_instance(ParsePosition.builtin())),
        W::LocalSet(CURSOR),
        W::LocalGet(TABLE),
        cast(array),
        W::LocalGet(STEP),
        W::ArrayGet(array),
        W::LocalGet(1),
        W::LocalGet(CURSOR),
        W::Call(parse),
        W::LocalSet(VALUE),
    ]);
    read(position, CURSOR, INDEX, code);
    code.extend([W::LocalGet(END), W::I32Eq, W::If(BlockType::Empty)]);
    put(position, 2, ERROR, W::LocalGet(END), code);
    code.extend([
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::LocalGet(RESULT),
        cast(array),
    ]);
    read(class, 0, message::PROGRAM, code);
    code.extend([
        W::RefAsNonNull,
        W::LocalGet(STEP),
        W::Call(linker.import(Import::MessageSlot)),
        W::LocalGet(VALUE),
        W::ArraySet(array),
    ]);
    read(position, CURSOR, INDEX, code);
    code.extend([
        W::LocalSet(END),
        W::LocalGet(STEP),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(STEP),
        W::Br(0),
        W::End,
        W::End,
    ]);
    put(position, 2, INDEX, W::LocalGet(END), code);
    code.push(W::LocalGet(RESULT));
    Ok(vec![
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}
