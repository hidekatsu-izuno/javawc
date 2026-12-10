//! FileReader constructors over the archive's byte and character streams.

use super::*;
use crate::wasm::bytecode::filesystem::path;

const FILE_INPUT: Builtin = Builtin::NioPath(path::Class::FileInput);
const STREAM_READER: Builtin = Builtin::Document(InputStreamReader);
const NAME: &str = "(Ljava/lang/String;)V";
const FILE: &str = "(Ljava/io/File;)V";
const DESCRIPTOR: &str = "(Ljava/io/FileDescriptor;)V";
const NAME_CHARSET: &str = "(Ljava/lang/String;Ljava/nio/charset/Charset;)V";
const FILE_CHARSET: &str = "(Ljava/io/File;Ljava/nio/charset/Charset;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Method {
    file: &'static str,
    charset: bool,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (FileReader, "<init>", NAME | FILE | DESCRIPTOR) => Self {
            file: match descriptor { NAME => NAME, FILE => FILE, _ => DESCRIPTOR },
            charset: false,
        },
        (FileReader, "<init>", NAME_CHARSET | FILE_CHARSET) => Self {
            file: if descriptor == NAME_CHARSET { NAME } else { FILE },
            charset: true,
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
        let input = linker.builtin_instance(FILE_INPUT);
        let open = linker
            .construct(class, &constructor(FILE_INPUT, self.file), input, input)?
            .expect("FileInputStream constructor");
        let parent = linker.classes.load_builtin(STREAM_READER);
        let descriptor = if self.charset {
            "(Ljava/io/InputStream;Ljava/nio/charset/Charset;)V"
        } else {
            "(Ljava/io/InputStream;)V"
        };
        let reader = linker
            .construct(
                class,
                &constructor(STREAM_READER, descriptor),
                parent,
                class,
            )?
            .expect("InputStreamReader constructor");
        let stream = 2 + u32::from(self.charset);
        code.extend([
            W::LocalGet(0),
            W::StructNewDefault(input),
            W::LocalTee(stream),
            W::LocalGet(1),
            W::Call(open),
            W::LocalGet(stream),
        ]);
        if self.charset {
            code.push(W::LocalGet(2));
        }
        code.push(W::Call(reader));
        Ok(vec![PAYLOAD])
    }
}

fn constructor(class: Builtin, descriptor: &str) -> MethodRef {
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
    if owner != FileReader.name() || name != "<init>" {
        return None;
    }
    match descriptor {
        NAME | FILE => Some(&["java/io/FileNotFoundException"]),
        NAME_CHARSET | FILE_CHARSET => Some(&["java/io/IOException"]),
        _ => None,
    }
}
