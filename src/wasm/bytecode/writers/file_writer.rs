//! FileWriter builds on the same file descriptors and encoders as byte writers.

use super::*;
use crate::wasm::bytecode::filesystem::path;

pub(super) const FILE_OUTPUT: Builtin = Builtin::NioPath(path::Class::FileOutput);
const STREAM_WRITER: Builtin = Builtin::Writer(OutputStreamWriter);
const NAME: &str = "(Ljava/lang/String;)V";
const FILE: &str = "(Ljava/io/File;)V";
const DESCRIPTOR: &str = "(Ljava/io/FileDescriptor;)V";
const NAME_APPEND: &str = "(Ljava/lang/String;Z)V";
const FILE_APPEND: &str = "(Ljava/io/File;Z)V";
const NAME_CHARSET: &str = "(Ljava/lang/String;Ljava/nio/charset/Charset;)V";
const FILE_CHARSET: &str = "(Ljava/io/File;Ljava/nio/charset/Charset;)V";
const NAME_CHARSET_APPEND: &str = "(Ljava/lang/String;Ljava/nio/charset/Charset;Z)V";
const FILE_CHARSET_APPEND: &str = "(Ljava/io/File;Ljava/nio/charset/Charset;Z)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Method {
    output: &'static str,
    charset: bool,
    append: Option<u32>,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (FileWriter, "<init>", NAME | FILE | DESCRIPTOR) => Self {
            output: match descriptor { NAME => NAME, FILE => FILE, _ => DESCRIPTOR },
            charset: false, append: None,
        },
        (FileWriter, "<init>", NAME_APPEND | FILE_APPEND) => Self {
            output: if descriptor == NAME_APPEND { NAME_APPEND } else { FILE_APPEND },
            charset: false, append: Some(2),
        },
        (FileWriter, "<init>", NAME_CHARSET | FILE_CHARSET) => Self {
            output: if descriptor == NAME_CHARSET { NAME } else { FILE },
            charset: true, append: None,
        },
        (FileWriter, "<init>", NAME_CHARSET_APPEND | FILE_CHARSET_APPEND) => Self {
            output: if descriptor == NAME_CHARSET_APPEND { NAME_APPEND } else { FILE_APPEND },
            charset: true, append: Some(3),
        },
    }

    pub(super) fn since(self) -> u16 {
        if self.charset { 11 } else { 8 }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let output = linker.builtin_instance(FILE_OUTPUT);
        let open = linker
            .construct(
                class,
                &constructor(FILE_OUTPUT, self.output),
                output,
                output,
            )?
            .expect("FileOutputStream constructor");
        let parent = linker.classes.load_builtin(STREAM_WRITER);
        let descriptor = if self.charset { CHARSET } else { STD_STREAM };
        let writer = linker
            .construct(
                class,
                &constructor(STREAM_WRITER, descriptor),
                parent,
                class,
            )?
            .expect("OutputStreamWriter constructor");
        let stream = 2 + u32::from(self.charset) + u32::from(self.append.is_some());
        code.extend([
            W::LocalGet(0),
            W::StructNewDefault(output),
            W::LocalTee(stream),
            W::LocalGet(1),
        ]);
        if let Some(append) = self.append {
            code.push(W::LocalGet(append));
        }
        code.extend([W::Call(open), W::LocalGet(stream)]);
        if self.charset {
            code.push(W::LocalGet(2));
        }
        code.push(W::Call(writer));
        Ok(vec![PAYLOAD])
    }
}

pub(super) fn constructor(class: Builtin, descriptor: &str) -> MethodRef {
    MethodRef {
        class: class.name().into(),
        name: "<init>".into(),
        descriptor: descriptor.into(),
    }
}

pub(in crate::wasm::bytecode) fn checked_exceptions(
    owner: &str,
    name: &str,
    descriptor: &str,
) -> Option<&'static [&'static str]> {
    if owner == PrintWriter.name() && name == "<init>" {
        return match descriptor {
            NAME | FILE => Some(&["java/io/FileNotFoundException"]),
            PATH_ENCODING | FILE_ENCODING => Some(&[
                "java/io/FileNotFoundException",
                "java/io/UnsupportedEncodingException",
            ]),
            NAME_CHARSET | FILE_CHARSET => Some(&["java/io/IOException"]),
            _ => None,
        };
    }
    if owner != FileWriter.name() || name != "<init>" {
        return None;
    }
    match descriptor {
        NAME | FILE | NAME_APPEND | FILE_APPEND | NAME_CHARSET | FILE_CHARSET
        | NAME_CHARSET_APPEND | FILE_CHARSET_APPEND => Some(&["java/io/IOException"]),
        _ => None,
    }
}
