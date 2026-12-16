//! Java MessageFormat calls over a host-compiled pattern and guest objects.

pub(super) mod slots;
use super::*;
use crate::wasm::archive_runtime::message_format as abi;
use crate::wasm::bytecode::{boxing::Primitive, collections::Class as Collection};

pub(in crate::wasm::bytecode) const PROGRAM: u32 = 0;
const CURRENT_LOCALE: u32 = 1;
pub(super) const PATTERN_LOCALE: u32 = 2;
pub(super) const FIELDS: &[ValType] = &[EXTERN, PAYLOAD, PAYLOAD, PAYLOAD];
pub(super) const TABLE: u32 = 3;

const WITH_LOCALE: &str = "(Ljava/lang/String;Ljava/util/Locale;)V";
const NICE_FORMAT: &str = "([Ljava/lang/Object;Ljava/lang/StringBuffer;Ljava/text/FieldPosition;)Ljava/lang/StringBuffer;";

pub(super) fn init<R: Read + Seek>(
    class: u32,
    locale: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if locale {
        put(class, 0, CURRENT_LOCALE, W::LocalGet(2), code);
        compile(class, 3, linker, code)
    } else {
        let default = linker.format_locale();
        put(class, 0, CURRENT_LOCALE, W::Call(default), code);
        compile(class, 2, linker, code)
    }
}

pub(super) fn apply<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    compile(class, 2, linker, code)
}

fn compile<R: Read + Seek>(
    class: u32,
    program: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let message = program + 1;
    let status = program + 2;
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    nonnull(1, linker, code);
    code.extend(standard::text(1, string, chars));
    let legacy = linker.classes.target_release() == 8;
    if !legacy {
        code.push(W::I32Const(i32::from(linker.classes.target_release())));
    }
    read(class, 0, CURRENT_LOCALE, code);
    code.extend([W::RefCastNullable(HeapType::Concrete(
        linker
            .classes
            .load_builtin(Builtin::Collections(Collection::Locale)),
    ))]);
    if legacy {
        read(class, 0, PROGRAM, code);
    }
    code.extend([
        W::Call(linker.import(if legacy {
            Import::MessageCompile8
        } else {
            Import::MessageCompile
        })),
        W::LocalSet(status),
        W::LocalSet(message),
        W::LocalTee(program),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(status),
        W::I32Const(abi::NULL_LOCALE),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NullPointerException),
    ));
    code.extend([
        W::End,
        W::LocalGet(message),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(message),
    ]);
    code.extend([W::LocalGet(status), W::If(BlockType::Empty)]);
    throw_message(
        Builtin::UnsupportedOperationException,
        W::LocalGet(message),
        linker,
        code,
    );
    code.push(W::End);
    throw_message(
        Builtin::IllegalArgumentException,
        W::LocalGet(message),
        linker,
        code,
    );
    code.push(W::End);
    put(class, 0, TABLE, W::RefNull(NULL_REF), code);
    put(class, 0, PROGRAM, W::LocalGet(program), code);
    code.extend([W::LocalGet(0), cast(class)]);
    read(class, 0, CURRENT_LOCALE, code);
    code.push(write(class, PATTERN_LOCALE));
    Ok(vec![EXTERN, PAYLOAD, ValType::I32])
}

pub(super) fn locale(class: u32, set: bool, code: &mut Vec<W<'static>>) -> Vec<ValType> {
    if set {
        put(class, 0, CURRENT_LOCALE, W::LocalGet(1), code);
    } else {
        read(class, 0, CURRENT_LOCALE, code);
    }
    Vec::new()
}

pub(super) fn pattern<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    read(class, 0, PROGRAM, code);
    code.extend([W::RefAsNonNull, W::I32Const(0), W::ArrayNewDefault(chars)]);
    let array = linker.classes.load("[Ljava/lang/Object;")?;
    read(class, 0, TABLE, code);
    code.push(W::RefCastNullable(HeapType::Concrete(array)));
    read(class, 0, CURRENT_LOCALE, code);
    let locale = linker
        .classes
        .load_builtin(Builtin::Collections(Collection::Locale));
    code.extend([
        W::RefCastNullable(HeapType::Concrete(locale)),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::MessagePatternSlots)),
        cast(chars),
        W::StructNew(string),
    ]);
    Ok(Vec::new())
}

pub(super) fn static_format<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    linker.builtin_instance(MessageFormat.builtin());
    let init = constructor(
        class,
        MessageFormat.builtin(),
        class,
        "(Ljava/lang/String;)V",
        linker,
    )?;
    let format = virtual_call(Format.builtin(), "format", OBJECT_STRING, linker)?;
    code.extend([
        W::StructNewDefault(class),
        W::LocalTee(2),
        W::LocalGet(0),
        W::Call(init),
        W::LocalGet(2),
        W::LocalGet(1),
        W::Call(format),
    ]);
    Ok(vec![PAYLOAD])
}

const HANDLE: u32 = 4;
const CHARS: u32 = 5;
const STEP: u32 = 6;
const INDEX: u32 = 7;
const KIND: u32 = 8;
const TEXT: u32 = 9;
const ARGUMENT: u32 = 10;
const INTEGRAL: u32 = 11;
const BITS: u32 = 12;
const NESTED: u32 = 13;
const LOCAL_LOCALE: u32 = 14;
const SEEN_ARGUMENT: u32 = 15;
const BEGIN: u32 = 16;
const FIELD: u32 = 17;

struct BufferCalls {
    chars: u32,
    character: u32,
    integer: u32,
    string: u32,
    length: u32,
}

impl BufferCalls {
    fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        let buffer = Builtin::StringBuffer;
        Ok(Self {
            chars: virtual_call(buffer, "append", "([C)Ljava/lang/StringBuffer;", linker)?,
            character: virtual_call(buffer, "append", "(C)Ljava/lang/StringBuffer;", linker)?,
            integer: virtual_call(buffer, "append", "(I)Ljava/lang/StringBuffer;", linker)?,
            string: virtual_call(
                buffer,
                "append",
                "(Ljava/lang/String;)Ljava/lang/StringBuffer;",
                linker,
            )?,
            length: virtual_call(buffer, "length", "()I", linker)?,
        })
    }

    fn placeholder(&self, code: &mut Vec<W<'static>>) {
        for (value, append) in [
            (W::I32Const(i32::from(b'{')), self.character),
            (W::LocalGet(INDEX), self.integer),
            (W::I32Const(i32::from(b'}')), self.character),
        ] {
            code.extend([W::LocalGet(2), value, W::Call(append), W::Drop]);
        }
    }
}

pub(super) fn format_into<R: Read + Seek>(
    class: u32,
    generic: bool,
    attributed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let args = linker.classes.load("[Ljava/lang/Object;")?;
    let array = linker
        .classes
        .reference_array()
        .expect("reference array storage");
    let chars = linker.classes.load("[C")?;
    let calls = BufferCalls::new(linker)?;
    let step = linker.import(Import::MessageStep);
    if attributed {
        nonnull(1, linker, code);
        let buffer = linker.builtin_instance(Builtin::StringBuffer);
        let init = constructor(class, Builtin::StringBuffer, buffer, "()V", linker)?;
        code.extend([
            W::StructNewDefault(buffer),
            W::LocalTee(2),
            W::Call(init),
            W::Call(linker.import(Import::FormatRuns)),
            W::LocalSet(3),
        ]);
    }
    if generic {
        code.push(W::LocalGet(1));
        linker.checked_cast(args, ARGUMENT, code);
        code.push(W::LocalSet(1));
    }
    nonnull(2, linker, code);
    read(class, 0, PROGRAM, code);
    code.extend([
        W::LocalSet(HANDLE),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::LocalSet(CHARS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(HANDLE),
        W::RefAsNonNull,
        W::LocalGet(CHARS),
        cast(chars),
        W::LocalGet(STEP),
        W::Call(step),
        W::LocalSet(TEXT),
        W::LocalSet(KIND),
        W::LocalTee(INDEX),
        W::I32Const(abi::END),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(INDEX),
        W::I32Const(abi::LITERAL),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::LocalGet(TEXT),
        W::Call(calls.chars),
        W::Drop,
        W::Else,
    ]);
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(INDEX),
        W::LocalGet(1),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::End,
        W::If(BlockType::Empty),
    ]);
    calls.placeholder(code);
    code.push(W::Else);
    if attributed {
        code.extend([W::LocalGet(2), W::Call(calls.length), W::LocalSet(BEGIN)]);
    } else {
        begin_argument(&calls, code);
    }
    code.extend([
        W::LocalGet(1),
        cast(array),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalTee(ARGUMENT),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Call(concat::word("null", linker)),
        W::Call(calls.string),
        W::Drop,
        W::Else,
    ]);
    read(class, 0, TABLE, code);
    code.extend([
        W::LocalTee(NESTED),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(NESTED),
        cast(array),
        W::LocalGet(STEP),
        W::ArrayGet(array),
        W::LocalTee(TEXT),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    slots::marker(array, NESTED, STEP, code);
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(abi::PLAIN),
        W::LocalSet(KIND),
        W::End,
        W::End,
        W::End,
        W::LocalGet(TEXT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    formatted_text(TEXT, ARGUMENT, attributed, linker, code)?;
    code.extend([
        W::LocalSet(NESTED),
        W::LocalGet(TEXT),
        W::RefTestNonNull(HeapType::Concrete(
            linker.classes.load_builtin(ChoiceFormat.builtin()),
        )),
        W::If(BlockType::Empty),
    ]);
    code.extend(standard::text(NESTED, linker.runtime_string(), chars));
    code.push(W::LocalSet(TEXT));
    choice(class, chars, &calls, attributed, linker, code)?;
    code.extend([
        W::Else,
        W::LocalGet(2),
        W::LocalGet(NESTED),
        W::Call(calls.string),
        W::Drop,
        W::End,
        W::Else,
    ]);
    let extended = linker.classes.target_release() >= 25;
    if extended {
        code.extend([
            W::LocalGet(KIND),
            W::I32Const(abi::TEMPORAL),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(2),
            W::LocalGet(0),
            W::LocalGet(ARGUMENT),
            W::LocalGet(STEP),
            W::Call(linker.message_temporal()),
            W::Call(calls.string),
            W::Drop,
            W::Else,
        ]);
        code.extend([
            W::LocalGet(KIND),
            W::I32Const(abi::LIST),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        list(class, args, array, chars, linker, code)?;
        code.push(W::Else);
    }
    let number = linker.classes.load_builtin(Builtin::Number);
    let date = linker.classes.load_builtin(Builtin::Date);
    code.extend([
        W::LocalGet(KIND),
        W::I32Const(abi::DATE),
        W::I32Eq,
        W::LocalGet(KIND),
        W::I32Eqz,
        W::LocalGet(ARGUMENT),
    ]);
    linker.type_test(date, code);
    code.extend([
        W::I32And,
        W::I32Or,
        W::LocalTee(INTEGRAL),
        W::LocalGet(ARGUMENT),
    ]);
    linker.type_test(number, code);
    code.extend([
        W::I32Or,
        W::If(BlockType::Empty),
        W::LocalGet(INTEGRAL),
        W::If(BlockType::Empty),
        W::LocalGet(ARGUMENT),
    ]);
    linker.type_test(date, code);
    code.extend([
        W::If(BlockType::Result(ValType::I64)),
        W::LocalGet(ARGUMENT),
        W::Call(virtual_call(Builtin::Date, "getTime", "()J", linker)?),
        W::Else,
        W::LocalGet(ARGUMENT),
    ]);
    linker.type_test(number, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    throw_message(
        Builtin::IllegalArgumentException,
        W::Call(concat::word("Cannot format given Object as a Date", linker)),
        linker,
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(ARGUMENT),
        W::Call(virtual_call(Builtin::Number, "longValue", "()J", linker)?),
        W::End,
        W::LocalSet(BITS),
        W::I32Const(abi::DATE),
        W::LocalSet(INTEGRAL),
        W::Else,
    ]);
    number_bits(linker, code)?;
    code.push(W::End);
    render_value(class, chars, &calls, attributed, linker, code)?;
    code.push(W::Else);
    code.extend([W::LocalGet(KIND), W::If(BlockType::Empty)]);
    throw_message(
        Builtin::IllegalArgumentException,
        W::Call(concat::word(
            "Cannot format given Object as a Number",
            linker,
        )),
        linker,
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(2),
        W::LocalGet(ARGUMENT),
        W::Call(linker.object_to_string()?),
        W::Call(calls.string),
        W::Drop,
    ]);
    code.extend([W::End, W::End]);
    if extended {
        code.extend([W::End, W::End]);
    }
    code.push(W::End);
    if attributed {
        code.extend([
            W::LocalGet(3),
            W::RefAsNonNull,
            W::LocalGet(INDEX),
            W::LocalGet(BEGIN),
            W::LocalGet(2),
            W::Call(calls.length),
            W::Call(linker.import(Import::FormatArgument)),
        ]);
    } else {
        end_argument(&calls, linker, code)?;
    }
    code.extend([
        W::End,
        W::I32Const(1),
        W::LocalSet(SEEN_ARGUMENT),
        W::End,
        W::LocalGet(STEP),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(STEP),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(2),
    ]);
    let mut locals = Vec::new();
    if attributed {
        locals.extend([PAYLOAD, EXTERN]);
        code.extend([
            W::Call(virtual_call(
                Builtin::StringBuffer,
                "toString",
                STRING,
                linker,
            )?),
            W::I32Const(0),
            W::LocalGet(2),
            W::Call(calls.length),
            W::I32Const(0),
            W::LocalGet(3),
            W::StructNew(linker.builtin_instance(AttributeCursor.builtin())),
        ]);
    }
    locals.extend([
        EXTERN,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I64,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ]);
    Ok(locals)
}

fn begin_argument(calls: &BufferCalls, code: &mut Vec<W<'static>>) {
    code.extend([
        W::I32Const(-1),
        W::LocalSet(BEGIN),
        W::LocalGet(SEEN_ARGUMENT),
        W::I32Eqz,
        W::LocalGet(3),
        W::RefIsNull,
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Call(calls.length),
        W::LocalSet(BEGIN),
        W::End,
    ]);
}

fn end_argument<R: Read + Seek>(
    calls: &BufferCalls,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let position = FieldPosition.builtin();
    let attribute = virtual_call(
        position,
        "getFieldAttribute",
        "()Ljava/text/Format$Field;",
        linker,
    )?;
    let begin = virtual_call(position, "setBeginIndex", "(I)V", linker)?;
    let end = virtual_call(position, "setEndIndex", "(I)V", linker)?;
    let argument = linker.object_constant(MessageField.builtin(), "ARGUMENT");
    let initialize = linker.initialize(argument.owner);
    code.extend([
        W::LocalGet(BEGIN),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::Call(attribute),
        W::LocalTee(FIELD),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Call(initialize),
        W::LocalGet(FIELD),
        W::GlobalGet(argument.index),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::LocalGet(BEGIN),
        W::Call(begin),
        W::LocalGet(3),
        W::LocalGet(2),
        W::Call(calls.length),
        W::Call(end),
        W::End,
        W::End,
        W::End,
    ]);
    Ok(())
}

fn number_bits<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    for (index, primitive) in [
        Primitive::Byte,
        Primitive::Short,
        Primitive::Int,
        Primitive::Long,
    ]
    .into_iter()
    .enumerate()
    {
        code.push(W::LocalGet(ARGUMENT));
        let wrapper = linker.classes.load_builtin(Builtin::Wrapper(primitive));
        linker.type_test(wrapper, code);
        if index != 0 {
            code.push(W::I32Or);
        }
    }
    let long = virtual_call(Builtin::Number, "longValue", "()J", linker)?;
    let double = virtual_call(Builtin::Number, "doubleValue", "()D", linker)?;
    code.extend([
        W::LocalTee(INTEGRAL),
        W::If(BlockType::Result(ValType::I64)),
        W::LocalGet(ARGUMENT),
        W::Call(long),
        W::Else,
        W::LocalGet(ARGUMENT),
        W::Call(double),
        W::I64ReinterpretF64,
        W::End,
        W::LocalSet(BITS),
    ]);
    Ok(())
}

fn render_value<R: Read + Seek>(
    class: u32,
    chars: u32,
    calls: &BufferCalls,
    attributed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let locale = linker
        .classes
        .load_builtin(Builtin::Collections(Collection::Locale));
    code.extend([W::LocalGet(KIND), W::If(BlockType::Result(PAYLOAD))]);
    read(class, 0, PATTERN_LOCALE, code);
    code.push(W::Else);
    read(class, 0, CURRENT_LOCALE, code);
    code.extend([
        W::End,
        W::LocalSet(LOCAL_LOCALE),
        W::LocalGet(HANDLE),
        W::RefAsNonNull,
        W::LocalGet(CHARS),
        cast(chars),
        W::LocalGet(STEP),
        W::I32Const(-1),
        W::LocalGet(KIND),
        W::Select,
        W::LocalGet(INTEGRAL),
        W::LocalGet(BITS),
        W::LocalGet(LOCAL_LOCALE),
        W::RefCastNullable(HeapType::Concrete(locale)),
        W::I32Const(i32::from(linker.classes.target_release())),
    ]);
    if attributed {
        code.extend([
            W::LocalGet(3),
            W::RefAsNonNull,
            W::LocalGet(BEGIN),
            W::Call(linker.import(Import::MessageRenderAttributed)),
        ]);
    } else {
        code.push(W::Call(linker.import(Import::MessageRender)));
    }
    code.extend([
        W::LocalTee(TEXT),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(KIND),
        W::I32Const(abi::CHOICE),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ArrayIndexOutOfBoundsException),
    ));
    code.push(W::End);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::NullPointerException),
    ));
    code.extend([
        W::End,
        W::LocalGet(KIND),
        W::I32Const(abi::CHOICE),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    choice(class, chars, calls, attributed, linker, code)?;
    code.extend([
        W::Else,
        W::LocalGet(2),
        W::LocalGet(TEXT),
        W::Call(calls.chars),
        W::Drop,
        W::End,
    ]);
    Ok(())
}

// Return the rendered string and merge child field ranges at the current offset.
fn formatted_text<R: Read + Seek>(
    receiver: u32,
    argument: u32,
    attributed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([W::LocalGet(receiver), W::LocalGet(argument)]);
    if !attributed {
        code.push(W::Call(virtual_call(
            Format.builtin(),
            "format",
            OBJECT_STRING,
            linker,
        )?));
        return Ok(());
    }
    let cursor = linker.classes.load_builtin(AttributeCursor.builtin());
    code.extend([
        W::Call(virtual_call(
            Format.builtin(),
            "formatToCharacterIterator",
            attributed::FORMAT,
            linker,
        )?),
        W::LocalTee(FIELD),
        W::RefTestNonNull(HeapType::Concrete(cursor)),
        W::If(BlockType::Result(PAYLOAD)),
        W::LocalGet(3),
        W::RefAsNonNull,
    ]);
    read(cursor, FIELD, 4, code);
    code.extend([
        W::RefAsNonNull,
        W::LocalGet(BEGIN),
        W::Call(linker.import(Import::FormatMerge)),
    ]);
    read(cursor, FIELD, 0, code);
    code.push(W::Else);
    // Application iterators can supply their own character sequence.
    let iterator = CharacterIterator.builtin();
    let first = virtual_call(iterator, "first", "()C", linker)?;
    let next = virtual_call(iterator, "next", "()C", linker)?;
    let append = virtual_call(
        Builtin::StringBuffer,
        "append",
        "(C)Ljava/lang/StringBuffer;",
        linker,
    )?;
    code.extend([
        W::LocalGet(FIELD),
        W::Call(first),
        W::LocalSet(INTEGRAL),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INTEGRAL),
        W::I32Const(65535),
        W::I32Eq,
        W::BrIf(1),
        W::LocalGet(2),
        W::LocalGet(INTEGRAL),
        W::Call(append),
        W::Drop,
        W::LocalGet(FIELD),
        W::Call(next),
        W::LocalSet(INTEGRAL),
        W::Br(0),
        W::End,
        W::End,
        W::Call(concat::word("", linker)),
        W::End,
    ]);
    Ok(())
}

fn choice<R: Read + Seek>(
    class: u32,
    chars: u32,
    calls: &BufferCalls,
    attributed: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let string = linker.runtime_string();
    let find = virtual_call(Builtin::String, "indexOf", "(I)I", linker)?;
    let message = linker.builtin_instance(MessageFormat.builtin());
    let init = constructor(class, MessageFormat.builtin(), message, WITH_LOCALE, linker)?;
    let format = virtual_call(MessageFormat.builtin(), "format", NICE_FORMAT, linker)?;
    code.extend([
        W::LocalGet(TEXT),
        cast(chars),
        W::StructNew(string),
        W::LocalTee(TEXT),
        W::I32Const(i32::from(b'{')),
        W::Call(find),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::StructNewDefault(message),
        W::LocalTee(NESTED),
        W::LocalGet(TEXT),
    ]);
    read(class, 0, CURRENT_LOCALE, code);
    code.push(W::Call(init));
    if attributed {
        code.push(W::LocalGet(2));
        formatted_text(NESTED, 1, true, linker, code)?;
        code.extend([W::Call(calls.string), W::Drop]);
    } else {
        code.extend([
            W::LocalGet(NESTED),
            W::LocalGet(1),
            W::LocalGet(2),
            W::RefNull(NULL_REF),
            W::Call(format),
            W::Drop,
        ]);
    }
    code.extend([
        W::Else,
        W::LocalGet(2),
        W::LocalGet(TEXT),
        W::Call(calls.string),
        W::Drop,
        W::End,
    ]);
    Ok(())
}

// Use a nested MessageFormat for element conversions. This preserves object
// callbacks, number/date localization and nulls, just like choice subpatterns.
fn list<R: Read + Seek>(
    class: u32,
    args: u32,
    array: u32,
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let list = Builtin::Collections(Collection::List);
    let list_class = linker.classes.load_builtin(list);
    code.push(W::LocalGet(ARGUMENT));
    linker.type_test(list_class, code);
    code.extend([
        W::If(BlockType::Empty),
        W::LocalGet(ARGUMENT),
        W::Call(virtual_call(
            list,
            "toArray",
            "()[Ljava/lang/Object;",
            linker,
        )?),
        W::LocalSet(ARGUMENT),
        W::Else,
        W::LocalGet(ARGUMENT),
    ]);
    linker.type_test(args, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    throw_message(
        Builtin::IllegalArgumentException,
        W::Call(concat::word(
            "The object to format should be a List<Object> or an Object[]",
            linker,
        )),
        linker,
        code,
    );
    code.extend([
        W::End,
        W::End,
        W::LocalGet(ARGUMENT),
        cast(array),
        W::ArrayLen,
        W::LocalTee(INTEGRAL),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    throw_message(
        Builtin::IllegalArgumentException,
        W::Call(concat::word(
            "There should at least be one input string",
            linker,
        )),
        linker,
        code,
    );
    let message = linker.builtin_instance(MessageFormat.builtin());
    let init = constructor(class, MessageFormat.builtin(), message, WITH_LOCALE, linker)?;
    let format = virtual_call(MessageFormat.builtin(), "format", NICE_FORMAT, linker)?;
    code.extend([
        W::End,
        W::StructNewDefault(message),
        W::LocalTee(NESTED),
        W::LocalGet(HANDLE),
        W::RefAsNonNull,
        W::LocalGet(CHARS),
        cast(chars),
        W::LocalGet(STEP),
        W::LocalGet(INTEGRAL),
        W::Call(linker.import(Import::MessageList)),
        W::StructNew(linker.runtime_string()),
    ]);
    read(class, 0, PATTERN_LOCALE, code);
    code.extend([
        W::Call(init),
        W::LocalGet(NESTED),
        W::LocalGet(ARGUMENT),
        W::LocalGet(2),
        W::RefNull(NULL_REF),
        W::Call(format),
        W::Drop,
    ]);
    Ok(())
}
