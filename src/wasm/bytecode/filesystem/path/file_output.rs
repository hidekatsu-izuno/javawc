//! FileOutputStream using the shared Java file descriptor and channel state.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{FINAL, PUBLIC},
    wasm::{
        archive_runtime::{
            Import,
            filesystem::{output as options, text},
        },
        bytecode::{
            Body,
            documents::{field, nonnull, virtual_call},
            exceptions::{Builtin, PAYLOAD},
            link::Linker,
            standard,
        },
    },
};

use super::{Class, cast, channel, descriptor, file_stream, output, system::EXTERN};

const OUTPUT: Builtin = Builtin::NioPath(Class::FileOutput);
const NATIVE: Builtin = Builtin::NioPath(Class::Channel(channel::Kind::WasiFile));
const NAME: &str = "(Ljava/lang/String;)V";
const NAME_APPEND: &str = "(Ljava/lang/String;Z)V";
const FILE: &str = "(Ljava/io/File;)V";
const FILE_APPEND: &str = "(Ljava/io/File;Z)V";
const DESCRIPTOR: &str = "(Ljava/io/FileDescriptor;)V";
const GET_DESCRIPTOR: &str = "()Ljava/io/FileDescriptor;";
const GET_CHANNEL: &str = "()Ljava/nio/channels/FileChannel;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Open { file: bool, append: bool },
    FromDescriptor,
    Write,
    WriteArray(bool),
    Close,
    Descriptor,
    Channel,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::FileOutput, "<init>", NAME | FILE | NAME_APPEND | FILE_APPEND) => Self::Open {
            file: matches!(descriptor, FILE | FILE_APPEND),
            append: matches!(descriptor, NAME_APPEND | FILE_APPEND),
        },
        (Class::FileOutput, "<init>", DESCRIPTOR) => Self::FromDescriptor,
        (Class::FileOutput, "write", "(I)V") => Self::Write,
        (Class::FileOutput, "write", "([B)V" | "([BII)V") => Self::WriteArray(descriptor == "([BII)V"),
        (Class::FileOutput, "close", "()V") => Self::Close,
        (Class::FileOutput, "getFD", GET_DESCRIPTOR) => Self::Descriptor,
        (Class::FileOutput, "getChannel", GET_CHANNEL) => Self::Channel,
    }

    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, Self::Descriptor) {
                FINAL
            } else {
                0
            }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let class = linker.classes.load_builtin(OUTPUT);
        let locals = match self {
            Self::Open { file, append } => open(class, file, append, linker, &mut code)?,
            Self::FromDescriptor => {
                file_stream::from_descriptor(class, options::WRITE, linker, &mut code)?
            }
            Self::Write => file_stream::write_single(class, linker, &mut code)?,
            Self::WriteArray(range) => {
                file_stream::array_transfer(class, false, range, linker, &mut code)?
            }
            Self::Close => file_stream::close(class, linker, &mut code)?,
            Self::Descriptor => {
                field(class, file_stream::DESCRIPTOR, 0, &mut code);
                Vec::new()
            }
            Self::Channel => file_stream::get_channel(class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn open<R: Read + Seek>(
    class: u32,
    file: bool,
    append: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let filename = 2 + u32::from(append);
    let (handle, status, reason) = (filename + 1, filename + 2, filename + 3);
    if linker.classes.target_release() >= 25 {
        code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
        output::throw_message(
            Builtin::NullPointerException,
            r#"Cannot invoke "java.io.File.isInvalid()" because "file" is null"#,
            linker,
            code,
        );
        code.push(W::End);
    } else {
        nonnull(1, linker, code);
    }
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    if file {
        let path = virtual_call(Builtin::File, "getPath", "()Ljava/lang/String;", linker)?;
        code.extend([W::LocalGet(1), W::Call(path)]);
    } else {
        code.extend(standard::text(1, string, chars));
        code.extend([
            W::RefNull(HeapType::Concrete(chars)),
            W::I32Const(text::NORMALIZE),
            W::Call(linker.import(Import::FilePathText)),
            cast(chars),
            W::StructNew(string),
        ]);
    }
    code.push(W::LocalSet(filename));
    code.extend(standard::text(filename, string, chars));
    let mode =
        options::WRITE | options::CREATE | options::NATIVE_CHANNEL | options::FILE_OUTPUT_STREAM;
    if append {
        code.extend([
            W::I32Const(mode | options::APPEND),
            W::I32Const(mode | options::TRUNCATE),
            W::LocalGet(2),
            W::Select,
        ]);
    } else {
        code.push(W::I32Const(mode | options::TRUNCATE));
    }
    output::open_legacy_name(filename, handle, status, reason, linker, code);
    let channel = linker.builtin_instance(NATIVE);
    file_stream::set(
        class,
        file_stream::CHANNEL,
        [
            W::I32Const(0),
            W::I32Const(options::WRITE),
            W::LocalGet(handle),
            W::RefAsNonNull,
            W::LocalGet(0),
            W::StructNew(channel),
        ],
        code,
    );
    code.extend([W::LocalGet(0), cast(class)]);
    field(class, file_stream::CHANNEL, 0, code);
    descriptor::make(linker, code);
    code.push(W::StructSet {
        struct_type_index: class,
        field_index: file_stream::DESCRIPTOR,
    });
    file_stream::scratch_byte(class, linker, code)?;
    Ok(vec![PAYLOAD, EXTERN, ValType::I32, PAYLOAD])
}

pub(super) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    if owner != Class::FileOutput.name() {
        return None;
    }
    match Method::operation(Class::FileOutput, name, descriptor)? {
        Method::Open { .. } => Some(&["java/io/FileNotFoundException"]),
        Method::FromDescriptor | Method::Channel => None,
        _ => Some(&["java/io/IOException"]),
    }
}
