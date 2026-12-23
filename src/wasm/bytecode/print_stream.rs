//! Print streams over the command console or a Java OutputStream.

mod bytes;
mod charset;
mod format;
mod text;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::{BRIDGE, MethodRef, PROTECTED, PUBLIC, SYNTHETIC, VARARGS},
    wasm::archive_runtime::Import,
};

use super::{
    Body,
    boxing::Primitive,
    concat,
    documents::{
        self,
        streams::{self, CharsetArg},
    },
    exceptions::{self, Builtin, PAYLOAD},
    link::{CONSTRUCTOR, Linker, NULL_REF},
};

pub(super) const OUT: u32 = 0;
const CONSOLE: u32 = super::resource::output::FILTER_FIELDS.len() as u32;
const ENCODER: u32 = CONSOLE + 1;
const AUTO: u32 = ENCODER + 1;
const ERROR: u32 = AUTO + 1;
const CLOSING: u32 = ERROR + 1;
const CHARSET: u32 = CLOSING + 1;
const FORMATTER: u32 = CHARSET + 1;
const LEGACY_SEPARATOR: u32 = FORMATTER + 1;
pub(super) const PRINT_LOCK: u32 = LEGACY_SEPARATOR + 1;

const I32: ValType = ValType::I32;
const EXTERN: ValType = ValType::Ref(RefType::EXTERNREF);
pub(super) const FIELDS: &[ValType] = &[I32, EXTERN, I32, I32, I32, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD];

pub(super) const RANGE: &str = "([BII)V";

#[derive(Clone, Copy)]
pub(super) enum Value {
    Empty,
    Chars,
    Text(concat::Argument),
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init {
        destination: Destination,
        charset: CharsetArg,
    },
    Charset,
    Text(Value, bool),
    WriteByte,
    WriteRange,
    WriteBytes(bool),
    Flush,
    Close,
    CheckError,
    SetError(bool),
    Append(format::Append, bool),
    Format {
        locale: bool,
        alias: bool,
    },
}

#[derive(Clone, Copy)]
pub(super) enum Destination {
    Stream { auto: bool },
    Name,
    File,
}

const CONSTRUCTORS: &[(&str, Destination, CharsetArg)] = &[
    (
        "(Ljava/io/OutputStream;)V",
        Destination::Stream { auto: false },
        CharsetArg::Default,
    ),
    (
        "(Ljava/io/OutputStream;Z)V",
        Destination::Stream { auto: true },
        CharsetArg::Default,
    ),
    (
        "(Ljava/io/OutputStream;ZLjava/lang/String;)V",
        Destination::Stream { auto: true },
        CharsetArg::Name,
    ),
    (
        "(Ljava/io/OutputStream;ZLjava/nio/charset/Charset;)V",
        Destination::Stream { auto: true },
        CharsetArg::Object,
    ),
    (
        "(Ljava/lang/String;)V",
        Destination::Name,
        CharsetArg::Default,
    ),
    (
        "(Ljava/lang/String;Ljava/lang/String;)V",
        Destination::Name,
        CharsetArg::Name,
    ),
    (
        "(Ljava/lang/String;Ljava/nio/charset/Charset;)V",
        Destination::Name,
        CharsetArg::Object,
    ),
    ("(Ljava/io/File;)V", Destination::File, CharsetArg::Default),
    (
        "(Ljava/io/File;Ljava/lang/String;)V",
        Destination::File,
        CharsetArg::Name,
    ),
    (
        "(Ljava/io/File;Ljava/nio/charset/Charset;)V",
        Destination::File,
        CharsetArg::Object,
    ),
];

const VALUES: &[(&str, Value)] = &[
    (
        "(Ljava/lang/String;)V",
        Value::Text(concat::Argument::String),
    ),
    (
        "(Ljava/lang/Object;)V",
        Value::Text(concat::Argument::Object),
    ),
    ("([C)V", Value::Chars),
    (
        "(Z)V",
        Value::Text(concat::Argument::Primitive(Primitive::Boolean)),
    ),
    (
        "(C)V",
        Value::Text(concat::Argument::Primitive(Primitive::Char)),
    ),
    (
        "(I)V",
        Value::Text(concat::Argument::Primitive(Primitive::Int)),
    ),
    (
        "(J)V",
        Value::Text(concat::Argument::Primitive(Primitive::Long)),
    ),
    (
        "(F)V",
        Value::Text(concat::Argument::Primitive(Primitive::Float)),
    ),
    (
        "(D)V",
        Value::Text(concat::Argument::Primitive(Primitive::Double)),
    ),
];

const OPERATIONS: &[(&str, &str, Method)] = &[
    ("charset", charset::SIGNATURE, Method::Charset),
    ("println", "()V", Method::Text(Value::Empty, true)),
    ("write", "(I)V", Method::WriteByte),
    ("write", RANGE, Method::WriteRange),
    ("write", "([B)V", Method::WriteBytes(false)),
    ("writeBytes", "([B)V", Method::WriteBytes(true)),
    ("flush", "()V", Method::Flush),
    ("close", "()V", Method::Close),
    ("checkError", "()Z", Method::CheckError),
    ("setError", "()V", Method::SetError(true)),
    ("clearError", "()V", Method::SetError(false)),
    (
        "append",
        "(C)Ljava/io/PrintStream;",
        Method::Append(format::Append::Char, false),
    ),
    (
        "append",
        "(Ljava/lang/CharSequence;)Ljava/io/PrintStream;",
        Method::Append(format::Append::Sequence, false),
    ),
    (
        "append",
        "(Ljava/lang/CharSequence;II)Ljava/io/PrintStream;",
        Method::Append(format::Append::Range, false),
    ),
    (
        "append",
        "(C)Ljava/lang/Appendable;",
        Method::Append(format::Append::Char, true),
    ),
    (
        "append",
        "(Ljava/lang/CharSequence;)Ljava/lang/Appendable;",
        Method::Append(format::Append::Sequence, true),
    ),
    (
        "append",
        "(Ljava/lang/CharSequence;II)Ljava/lang/Appendable;",
        Method::Append(format::Append::Range, true),
    ),
    (
        "format",
        format::FORMAT,
        Method::Format {
            locale: false,
            alias: false,
        },
    ),
    (
        "format",
        format::LOCAL_FORMAT,
        Method::Format {
            locale: true,
            alias: false,
        },
    ),
    (
        "printf",
        format::FORMAT,
        Method::Format {
            locale: false,
            alias: true,
        },
    ),
    (
        "printf",
        format::LOCAL_FORMAT,
        Method::Format {
            locale: true,
            alias: true,
        },
    ),
];

impl Method {
    pub fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        CONSTRUCTORS
            .iter()
            .map(|&(descriptor, _, _)| (CONSTRUCTOR, descriptor))
            .chain(
                OPERATIONS
                    .iter()
                    .map(|&(name, descriptor, _)| (name, descriptor)),
            )
            .chain(
                VALUES
                    .iter()
                    .flat_map(|&(descriptor, _)| [("print", descriptor), ("println", descriptor)]),
            )
    }

    pub fn find(name: &str, descriptor: &str) -> Option<Self> {
        match name {
            CONSTRUCTOR => CONSTRUCTORS
                .iter()
                .find_map(|&(signature, destination, charset)| {
                    (signature == descriptor).then_some(Self::Init {
                        destination,
                        charset,
                    })
                }),
            "print" | "println" if descriptor != "()V" => {
                VALUES.iter().find_map(|&(signature, value)| {
                    (signature == descriptor).then_some(Self::Text(value, name == "println"))
                })
            }
            _ => OPERATIONS.iter().find_map(|&(method, signature, op)| {
                (method == name && signature == descriptor).then_some(op)
            }),
        }
    }

    pub fn since(self) -> u16 {
        match self {
            Self::Init {
                charset: CharsetArg::Object,
                ..
            } => 10,
            Self::WriteBytes(true) => 14,
            Self::Charset => 18,
            _ => 8,
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Self::SetError(_) => PROTECTED,
            Self::Append(_, true) => PUBLIC | BRIDGE | SYNTHETIC,
            Self::Format { .. } => PUBLIC | VARARGS,
            _ => PUBLIC,
        }
    }

    pub fn locking(self) -> bool {
        !matches!(
            self,
            Self::Init { .. }
                | Self::Charset
                | Self::Text(Value::Text(concat::Argument::Object), _)
                | Self::WriteBytes(_)
                | Self::SetError(_)
                | Self::CheckError
                | Self::Append(_, _)
                | Self::Format { alias: true, .. }
        )
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Init {
                destination,
                charset,
            } => init(class, destination, charset, linker, &mut code)?,
            Self::Charset => {
                charset::get_charset(class, linker, &mut code)?;
                Vec::new()
            }
            Self::Text(Value::Text(concat::Argument::Object), line) => {
                // Invoke user toString() before acquiring the stream monitor.
                // Reuse the locked base implementation, bypassing a subclass's
                // println(String) override but preserving its print(String) hook.
                let (target, _) = linker.special_call(
                    class,
                    &MethodRef {
                        class: Builtin::PrintStream.name().into(),
                        name: if line { "println" } else { "print" }.into(),
                        descriptor: "(Ljava/lang/String;)V".into(),
                    },
                    false,
                )?;
                code.push(W::LocalGet(0));
                concat::object_string(1, linker, &mut code)?;
                code.push(W::Call(target));
                Vec::new()
            }
            Self::Text(value, line) => text::print(class, value, line, linker, &mut code)?,
            Self::WriteByte => bytes::write(class, false, linker, &mut code)?,
            Self::WriteRange => bytes::write(class, true, linker, &mut code)?,
            Self::WriteBytes(_) => {
                let array = linker.classes.load("[B")?;
                documents::nonnull(1, linker, &mut code);
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::I32Const(0),
                    W::LocalGet(1),
                    cast(array),
                    W::ArrayLen,
                    W::Call(call(Builtin::PrintStream, "write", RANGE, linker)?),
                ]);
                Vec::new()
            }
            Self::Flush => bytes::flush(class, linker, &mut code)?,
            Self::Close => bytes::close(class, linker, &mut code)?,
            Self::CheckError => bytes::check_error(class, linker, &mut code)?,
            Self::Append(part, bridge) => {
                format::append(part, bridge, linker, &mut code)?;
                Vec::new()
            }
            Self::Format { locale, alias } => {
                format::format(class, locale, alias, linker, &mut code)?
            }
            Self::SetError(value) => {
                put(class, ERROR, W::I32Const(i32::from(value)), &mut code);
                Vec::new()
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

pub(super) fn console(class: u32, stream: i32, release: u16, code: &mut Vec<W<'static>>) {
    code.extend([
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::I32Const(stream),
        W::RefNull(RefType::EXTERNREF.heap_type),
        W::I32Const(1),
        W::I32Const(0),
        W::I32Const(0),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        if release == 21 {
            W::StructNewDefault(super::classes::OBJECT)
        } else {
            W::RefNull(NULL_REF)
        },
        W::StructNew(class),
    ]);
}

fn init<R: Read + Seek>(
    class: u32,
    destination: Destination,
    charset_arg: CharsetArg,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let auto = matches!(destination, Destination::Stream { auto: true });
    let charset_parameter = 2 + u32::from(auto);
    let chosen = charset_parameter + u32::from(!matches!(charset_arg, CharsetArg::Default));
    let handle = chosen + 1;

    if matches!(destination, Destination::Stream { .. })
        && !matches!(charset_arg, CharsetArg::Object)
    {
        documents::nonnull(1, linker, code);
    }
    charset::select(
        class,
        destination,
        charset_arg,
        charset_parameter,
        chosen,
        linker,
        code,
    )?;
    code.push(W::LocalSet(chosen));
    streams::charset_arg(CharsetArg::Object, chosen, linker, code)?;
    streams::require_encoder(chosen, linker, code);
    code.extend([
        W::I32Const(0),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::StreamWriterFor)),
        W::LocalTee(handle),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(linker.exception(Builtin::Document(
        documents::Class::UnsupportedEncoding,
    ))));
    code.push(W::End);
    // Charset validation must precede opening or truncating the file.
    code.extend([W::LocalGet(0), cast(class)]);
    match destination {
        Destination::Stream { .. } => code.push(W::LocalGet(1)),
        Destination::Name | Destination::File => {
            let owner = Builtin::NioPath(super::filesystem::path::Class::FileOutput);
            let stream = linker.builtin_instance(owner);
            let descriptor = if matches!(destination, Destination::File) {
                "(Ljava/io/File;)V"
            } else {
                "(Ljava/lang/String;)V"
            };
            let initialize = linker
                .construct(
                    class,
                    &MethodRef {
                        class: owner.name().into(),
                        name: CONSTRUCTOR.into(),
                        descriptor: descriptor.into(),
                    },
                    stream,
                    stream,
                )?
                .expect("FileOutputStream constructor");
            let output = handle + 1;
            code.extend([
                W::StructNewDefault(stream),
                W::LocalTee(output),
                W::LocalGet(1),
                W::Call(initialize),
                W::LocalGet(output),
            ]);
        }
    }
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: OUT,
    });
    put(class, ENCODER, W::LocalGet(handle), code);
    put(class, CHARSET, W::LocalGet(chosen), code);
    // The Java 8 BufferedWriter inside PrintStream captured the mutable
    // property on construction. Later releases use System.lineSeparator().
    if linker.classes.target_release() == 8 {
        let property = super::instant::static_call(
            class,
            Builtin::System,
            "getProperty",
            "(Ljava/lang/String;)Ljava/lang/String;",
            linker,
        )?;
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::Call(concat::word("line.separator", linker)),
            W::Call(property),
            W::StructSet {
                struct_type_index: class,
                field_index: LEGACY_SEPARATOR,
            },
        ]);
    }
    // JDK 21 uses an internal lock for exact PrintStreams. Subclasses
    // retain receiver synchronization for compatibility with overrides.
    if linker.classes.target_release() == 21 {
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(0),
            W::Call(linker.object_class_function()),
            W::Call(linker.class_mirror(class).1),
            W::RefEq,
            W::If(BlockType::Result(PAYLOAD)),
            W::StructNewDefault(linker.builtin_instance(Builtin::Object)),
            W::Else,
            W::LocalGet(0),
            W::End,
            W::StructSet {
                struct_type_index: class,
                field_index: PRINT_LOCK,
            },
        ]);
    }
    if auto {
        put(class, AUTO, W::LocalGet(2), code);
    }
    let mut locals = vec![PAYLOAD, EXTERN];
    if !matches!(destination, Destination::Stream { .. }) {
        locals.push(PAYLOAD);
    }
    Ok(locals)
}

fn get(class: u32, field: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index: field,
        },
    ]);
}

fn put(class: u32, field: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: field,
        },
    ]);
}

fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

fn call<R: Read + Seek>(
    class: Builtin,
    method: &str,
    signature: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    documents::virtual_call(class, method, signature, linker)
}

fn ensure_open<R: Read + Seek>(class: u32, linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    get(class, CONSOLE, code);
    code.push(W::If(BlockType::Result(I32)));
    get(class, CLOSING, code);
    code.push(W::Else);
    get(class, OUT, code);
    code.extend([W::RefIsNull, W::End, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IOException),
    ));
    code.push(W::End);
}

fn record_error<R: Read + Seek>(
    class: u32,
    error: u32,
    interrupt: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalTee(error),
        W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::IOException))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(error),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    if interrupt {
        let interrupted = linker.exception(Builtin::Crypto(super::crypto::Class::InterruptedIo));
        let current = linker.current_thread();
        let interrupt_thread = call(Builtin::Thread, "interrupt", "()V", linker)?;
        code.extend([
            W::LocalGet(error),
            W::RefTestNonNull(HeapType::Concrete(interrupted)),
            W::If(BlockType::Empty),
            W::Call(current),
            W::Call(interrupt_thread),
            W::Else,
        ]);
    }
    put(class, ERROR, W::I32Const(1), code);
    if interrupt {
        code.push(W::End);
    }
    Ok(())
}
