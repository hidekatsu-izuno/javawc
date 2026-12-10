//! A reusable character writer with Java-visible backing storage.

use super::*;
use crate::{
    java::classfile::{BRIDGE, SYNTHETIC},
    wasm::bytecode::{arrays, instant::static_call, language, streams},
};

const OWNER: Builtin = Builtin::Writer(CharArrayWriter);
const SEQUENCE: Builtin = Builtin::Language(language::Class::CharSequence);
const ARRAYS_CLASS: Builtin = Builtin::Streams(streams::Class::Arrays);
const APPEND_UNIT: &str = "(C)Ljava/io/CharArrayWriter;";
const APPEND_SEQUENCE: &str = "(Ljava/lang/CharSequence;)Ljava/io/CharArrayWriter;";
const APPEND_RANGE: &str = "(Ljava/lang/CharSequence;II)Ljava/io/CharArrayWriter;";

pub(in crate::wasm::bytecode) const BUFFER: u32 = 0;
pub(in crate::wasm::bytecode) const COUNT: u32 = 1;
pub(super) const FIELDS: &[ValType] = &[PAYLOAD, ValType::I32];

#[derive(Clone, Copy)]
pub(super) enum Append {
    Unit,
    Sequence,
    Range,
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init(bool),
    Write(Input),
    WriteTo,
    Copy,
    Text,
    Size,
    Reset,
    Append(Append, bool),
    Noop,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (CharArrayWriter, "<init>", "()V" | "(I)V") => Self::Init(descriptor == "(I)V"),
        (CharArrayWriter, "write", CHAR) => Self::Write(Input::Unit),
        (CharArrayWriter, "write", CHAR_RANGE) => Self::Write(Input::CharRange),
        (CharArrayWriter, "write", TEXT_RANGE) => Self::Write(Input::TextRange),
        (CharArrayWriter, "writeTo", STD_WRITER) => Self::WriteTo,
        (CharArrayWriter, "toCharArray", "()[C") => Self::Copy,
        (CharArrayWriter, "toString", "()Ljava/lang/String;") => Self::Text,
        (CharArrayWriter, "size", "()I") => Self::Size,
        (CharArrayWriter, "reset", "()V") => Self::Reset,
        (CharArrayWriter, "append", APPEND_UNIT | "(C)Ljava/io/Writer;" | "(C)Ljava/lang/Appendable;") =>
            Self::Append(Append::Unit, descriptor != APPEND_UNIT),
        (CharArrayWriter, "append", APPEND_SEQUENCE | "(Ljava/lang/CharSequence;)Ljava/io/Writer;" | "(Ljava/lang/CharSequence;)Ljava/lang/Appendable;") =>
            Self::Append(Append::Sequence, descriptor != APPEND_SEQUENCE),
        (CharArrayWriter, "append", APPEND_RANGE | "(Ljava/lang/CharSequence;II)Ljava/io/Writer;" | "(Ljava/lang/CharSequence;II)Ljava/lang/Appendable;") =>
            Self::Append(Append::Range, descriptor != APPEND_RANGE),
        (CharArrayWriter, "flush" | "close", "()V") => Self::Noop,
    }

    pub(super) fn flags(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Append(_, true)) {
                BRIDGE | SYNTHETIC
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let body = code.len();
        let (params, result, locals) = match self {
            Self::Init(explicit) => return init(class, explicit, linker, code),
            Self::Write(input) => return write(class, input, linker, code),
            Self::WriteTo => {
                nonnull(
                    1,
                    "out",
                    "java.io.Writer.write(char[], int, int)",
                    linker,
                    code,
                );
                code.push(W::LocalGet(1));
                code.extend(get(class, BUFFER, 0));
                code.push(W::I32Const(0));
                code.extend(get(class, COUNT, 0));
                code.push(W::Call(writer(class, "write", CHAR_RANGE, linker)?));
                (2, None, Vec::new())
            }
            Self::Copy => {
                code.extend(get(class, BUFFER, 0));
                code.extend(get(class, COUNT, 0));
                code.push(W::Call(copy_of(class, linker)?));
                (1, Some(PAYLOAD), Vec::new())
            }
            Self::Text => {
                let string = linker.builtin_instance(Builtin::String);
                let constructor = linker
                    .construct(
                        class,
                        &MethodRef {
                            class: Builtin::String.name().into(),
                            name: "<init>".into(),
                            descriptor: "([CII)V".into(),
                        },
                        string,
                        string,
                    )?
                    .expect("String character array constructor");
                code.extend([W::StructNewDefault(string), W::LocalTee(1)]);
                code.extend(get(class, BUFFER, 0));
                code.push(W::I32Const(0));
                code.extend(get(class, COUNT, 0));
                code.extend([W::Call(constructor), W::LocalGet(1)]);
                (1, Some(PAYLOAD), vec![PAYLOAD])
            }
            Self::Size => {
                code.extend(get(class, COUNT, 0));
                return Ok(Vec::new());
            }
            Self::Reset => {
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::I32Const(0),
                    set(class, COUNT),
                ]);
                return Ok(Vec::new());
            }
            Self::Append(kind, bridge) => return append(class, kind, bridge, linker, code),
            Self::Noop => return Ok(Vec::new()),
        };
        Ok(documents::synchronize(
            body,
            params,
            result,
            locals,
            [W::LocalGet(0)],
            linker,
            code,
        ))
    }
}

fn init<R: Read + Seek>(
    class: u32,
    explicit: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if explicit {
        let decimal = static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "toString",
            "(I)Ljava/lang/String;",
            linker,
        )?;
        code.extend([
            W::LocalGet(1),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
            W::Call(concat::word("Negative initial size: ", linker)),
            W::LocalGet(1),
            W::Call(decimal),
            W::Call(linker.concatenate_strings(2)),
            W::LocalSet(2),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::IllegalArgumentException),
            W::LocalGet(2),
            code,
        );
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(0),
        cast(class),
        if explicit {
            W::LocalGet(1)
        } else {
            W::I32Const(32)
        },
        W::ArrayNewDefault(linker.classes.load("[C")?),
        set(class, BUFFER),
    ]);
    Ok(if explicit { vec![PAYLOAD] } else { Vec::new() })
}

fn copy_of<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    static_call(class, ARRAYS_CLASS, "copyOf", "([CI)[C", linker)
}

fn write<R: Read + Seek>(
    class: u32,
    input: Input,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = linker.classes.load("[C")?;
    if matches!(input, Input::CharRange) {
        check_characters(class, chars, linker, code)?;
        code.extend([
            W::LocalGet(3),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
    }
    let body = code.len();
    let count = input.params();
    let next = count + 1;
    let buffer = count + 2;
    let capacity = count + 3;

    code.extend(get(class, COUNT, 0));
    code.extend([
        W::LocalTee(count),
        if matches!(input, Input::Unit) {
            W::I32Const(1)
        } else {
            W::LocalGet(3)
        },
        W::I32Add,
        W::LocalSet(next),
    ]);
    code.extend(get(class, BUFFER, 0));
    code.push(W::LocalSet(buffer));
    documents::nonnull(buffer, linker, code);
    code.extend([
        W::LocalGet(buffer),
        cast(chars),
        W::ArrayLen,
        W::LocalTee(capacity),
        W::LocalGet(next),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(buffer),
        W::LocalGet(next),
        W::LocalGet(capacity),
        W::I32Const(1),
        W::I32Shl,
        W::LocalTee(capacity),
        W::LocalGet(next),
        W::LocalGet(capacity),
        W::I32GtS,
        W::Select,
        W::Call(copy_of(class, linker)?),
        W::LocalTee(buffer),
        set(class, BUFFER),
        W::End,
    ]);
    match input {
        Input::Unit => {
            arrays::check_index(
                buffer,
                count,
                linker.exception(Builtin::ArrayIndexOutOfBoundsException),
                code,
            );
            code.extend([
                W::LocalGet(buffer),
                cast(chars),
                W::LocalGet(count),
                W::LocalGet(1),
                W::ArraySet(chars),
            ]);
        }
        Input::CharRange => {
            let copy = static_call(
                class,
                Builtin::System,
                "arraycopy",
                "(Ljava/lang/Object;ILjava/lang/Object;II)V",
                linker,
            )?;
            code.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                W::LocalGet(buffer),
                W::LocalGet(count),
                W::LocalGet(3),
                W::Call(copy),
            ]);
        }
        Input::TextRange => {
            nonnull(
                1,
                "str",
                "String.getChars(int, int, char[], int)",
                linker,
                code,
            );
            let copy = call(class, Builtin::String, "getChars", "(II[CI)V", linker)?;
            code.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                W::LocalGet(2),
                W::LocalGet(3),
                W::I32Add,
                W::LocalGet(buffer),
                W::LocalGet(count),
                W::Call(copy),
            ]);
        }
        _ => unreachable!("char array writer operation"),
    }
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(next),
        set(class, COUNT),
    ]);
    Ok(documents::synchronize(
        body,
        input.params(),
        None,
        vec![ValType::I32, ValType::I32, PAYLOAD, ValType::I32],
        [W::LocalGet(0)],
        linker,
        code,
    ))
}

fn check_characters<R: Read + Seek>(
    class: u32,
    chars: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let release = linker.classes.target_release();
    if release < 21 {
        code.extend([
            W::LocalGet(2),
            W::I32Const(0),
            W::I32LtS,
            W::If(BlockType::Empty),
        ]);
        documents::throw(Builtin::IndexOutOfBoundsException, linker, code);
        code.push(W::End);
    }
    check_nonnull(1, "Cannot read the array length", "c", linker, code);
    if release < 21 {
        check_range(1, 2, 3, chars, linker, code);
    } else {
        let check = static_call(
            class,
            Builtin::Objects,
            "checkFromIndexSize",
            "(III)I",
            linker,
        )?;
        code.extend([
            W::LocalGet(2),
            W::LocalGet(3),
            W::LocalGet(1),
            cast(chars),
            W::ArrayLen,
            W::Call(check),
            W::Drop,
        ]);
    }
    Ok(())
}

fn nonnull<R: Read + Seek>(
    local: u32,
    parameter: &str,
    method: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    check_nonnull(
        local,
        &format!("Cannot invoke \"{method}\""),
        parameter,
        linker,
        code,
    );
}

fn check_nonnull<R: Read + Seek>(
    local: u32,
    action: &str,
    parameter: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let release = linker.classes.target_release();
    if release < 17 {
        documents::nonnull(local, linker, code);
        return;
    }
    let parameter = if release < 21 {
        "<parameter1>"
    } else {
        parameter
    };
    let message = concat::word(&format!("{action} because \"{parameter}\" is null"), linker);
    code.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::Call(message),
        code,
    );
    code.push(W::End);
}

fn append<R: Read + Seek>(
    class: u32,
    kind: Append,
    bridge: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.push(W::LocalGet(0));
    if bridge {
        let (descriptor, arguments) = match kind {
            Append::Unit => (APPEND_UNIT, 1),
            Append::Sequence => (APPEND_SEQUENCE, 1),
            Append::Range => (APPEND_RANGE, 3),
        };
        code.extend((1..=arguments).map(W::LocalGet));
        code.push(W::Call(call(class, OWNER, "append", descriptor, linker)?));
        return Ok(Vec::new());
    }
    match kind {
        Append::Unit => {
            code.extend([
                W::LocalGet(1),
                W::Call(call(class, OWNER, "write", CHAR, linker)?),
                W::LocalGet(0),
            ]);
            Ok(Vec::new())
        }
        Append::Sequence => {
            let stringify = static_call(
                class,
                Builtin::String,
                "valueOf",
                "(Ljava/lang/Object;)Ljava/lang/String;",
                linker,
            )?;
            code.extend([W::LocalGet(1), W::Call(stringify)]);
            append_string(class, 2, linker, code)?;
            Ok(vec![PAYLOAD])
        }
        Append::Range => {
            let sub_sequence = call(
                class,
                SEQUENCE,
                "subSequence",
                "(II)Ljava/lang/CharSequence;",
                linker,
            )?;
            code.extend([
                W::LocalGet(1),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::Call(concat::word("null", linker)),
                W::Else,
                W::LocalGet(1),
                W::End,
                W::LocalGet(2),
                W::LocalGet(3),
                W::Call(sub_sequence),
            ]);
            if linker.classes.target_release() == 8 {
                code.push(W::Call(call(
                    class,
                    SEQUENCE,
                    "toString",
                    "()Ljava/lang/String;",
                    linker,
                )?));
                append_string(class, 4, linker, code)?;
                Ok(vec![PAYLOAD])
            } else {
                code.push(W::Call(call(
                    class,
                    OWNER,
                    "append",
                    APPEND_SEQUENCE,
                    linker,
                )?));
                Ok(Vec::new())
            }
        }
    }
}

fn append_string<R: Read + Seek>(
    class: u32,
    text: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let length = call(class, Builtin::String, "length", "()I", linker)?;
    let write = call(class, OWNER, "write", TEXT_RANGE, linker)?;
    code.extend([
        W::LocalTee(text),
        W::I32Const(0),
        W::LocalGet(text),
        W::Call(length),
        W::Call(write),
        W::LocalGet(0),
    ]);
    Ok(())
}
