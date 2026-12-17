//! URL form conversion linkage, checked encoding failures, and identity preservation.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::wasm::{
    archive_runtime::{Import, form_url as abi},
    bytecode::{
        Body, Value,
        arrays::ARRAY_HEAP,
        concat::word,
        documents::{self, field},
        exceptions::{self, Builtin, PAYLOAD},
        instant::static_call,
        link::{Linker, NULL_REF},
    },
};

const ARRAY: ValType = ValType::Ref(RefType {
    nullable: true,
    heap_type: ARRAY_HEAP,
});
const DESCRIPTORS: [&str; 3] = [
    "(Ljava/lang/String;)Ljava/lang/String;",
    "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
    "(Ljava/lang/String;Ljava/nio/charset/Charset;)Ljava/lang/String;",
];

#[derive(Clone, Copy)]
pub(super) struct Method {
    mode: i32,
    encode: bool,
    jstl: Option<Jstl>,
}

#[derive(Clone, Copy)]
enum Jstl {
    Parameter,
    ImportUrl,
    Absolute,
    Charset,
    Url,
    Redirect,
}

impl Method {
    pub fn jstl(name: &str, descriptor: &str) -> Option<Self> {
        use crate::java::compiler::emit::jsp::{PARAM_DESC, URL_DESC};
        let kind = match (name, descriptor) {
            ("jstlParameter", PARAM_DESC) => Jstl::Parameter,
            ("jstlAbsolute", "(Ljava/lang/String;)Z") => Jstl::Absolute,
            ("jstlCharset", PARAM_DESC) => Jstl::Charset,
            ("jstlImportUrl", URL_DESC) => Jstl::ImportUrl,
            ("jstlUrl", URL_DESC) => Jstl::Url,
            ("jstlRedirect", URL_DESC) => Jstl::Redirect,
            _ => return None,
        };
        Some(Self {
            mode: abi::NAME,
            encode: true,
            jstl: Some(kind),
        })
    }

    pub fn find(encode: bool, name: &str, descriptor: &str) -> Option<Self> {
        if name != if encode { "encode" } else { "decode" } {
            return None;
        }
        DESCRIPTORS
            .iter()
            .position(|&entry| entry == descriptor)
            .map(|mode| Self {
                mode: mode as i32,
                encode,
                jstl: None,
            })
    }

    pub fn signatures(encode: bool) -> impl Iterator<Item = (&'static str, &'static str)> {
        DESCRIPTORS
            .into_iter()
            .map(move |descriptor| (if encode { "encode" } else { "decode" }, descriptor))
    }

    pub fn since(self) -> u16 {
        if self.mode == abi::CHARSET { 10 } else { 8 }
    }

    pub fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        if let Some(kind) = self.jstl {
            return kind.emit(linker, code);
        }
        let mode = self.mode;
        let status = if mode == abi::DEFAULT { 1 } else { 2 };
        let units = status + 1;
        let result = units + 1;
        let string = linker.runtime_string();
        let chars = linker.classes.load("[C")?;
        let release = linker.classes.target_release();
        // Through Java 17, even an explicit-charset call initializes the
        // encoding name shared by URLEncoder and URLDecoder.
        if release <= 17 {
            let slot = match linker.form_encoding {
                Some(slot) => slot,
                None => {
                    let slot = linker
                        .builtin_global("java/net/URLEncoder/dfltEncName", Value::Ref(string));
                    linker.form_encoding = Some(slot);
                    slot
                }
            };
            let property = static_call(
                string,
                Builtin::System,
                "getProperty",
                DESCRIPTORS[0],
                linker,
            )?;
            code.extend([
                W::GlobalGet(slot),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::Call(word("file.encoding", linker)),
                W::Call(property),
                W::GlobalSet(slot),
                W::End,
            ]);
        }
        chars_or_null(0, string, None, &mut code);
        let mut import_mode = mode;
        let charset = Builtin::Document(documents::Class::Charset);
        if mode == abi::DEFAULT && release <= 17 {
            code.extend([
                W::GlobalGet(linker.form_encoding.unwrap()),
                W::LocalSet(result),
            ]);
            chars_or_null(result, string, None, &mut code);
            import_mode = abi::NAME;
        } else if mode == abi::DEFAULT && release >= 25 {
            let default = static_call(
                string,
                charset,
                "defaultCharset",
                "()Ljava/nio/charset/Charset;",
                linker,
            )?;
            code.extend([W::Call(default), W::LocalSet(result)]);
            chars_or_null(
                result,
                string,
                Some(linker.classes.load_builtin(charset)),
                &mut code,
            );
            import_mode = abi::CHARSET;
        } else if mode == abi::DEFAULT {
            code.push(W::RefNull(ARRAY_HEAP));
        } else {
            let charset = (mode == abi::CHARSET).then(|| linker.classes.load_builtin(charset));
            chars_or_null(1, string, charset, &mut code);
        }
        let import = if self.encode {
            Import::FormUrlEncode
        } else {
            Import::FormUrlDecode
        };
        code.extend([
            W::I32Const(import_mode),
            W::I32Const(i32::from(linker.classes.target_release())),
            W::I32Const(0),
            W::ArrayNewDefault(chars),
            W::Call(linker.import(import)),
            W::LocalSet(units),
            W::LocalTee(status),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::Return,
            W::End,
            W::LocalGet(units),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::RefNull(NULL_REF),
            W::Else,
            W::LocalGet(units),
            W::StructNew(string),
            W::End,
            W::LocalSet(result),
            W::LocalGet(status),
            W::I32Const(abi::CHANGED),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(result),
            W::Return,
            W::End,
        ]);
        if mode == abi::DEFAULT && release < 25 {
            // The deprecated overload catches UnsupportedEncodingException.
            code.extend([
                W::LocalGet(status),
                W::I32Const(abi::UNSUPPORTED_ENCODING),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::RefNull(NULL_REF),
                W::Return,
                W::End,
            ]);
        }
        for (kind, exception) in [
            (abi::ILLEGAL_ESCAPE, Builtin::IllegalArgumentException),
            (
                abi::UNSUPPORTED_ENCODING,
                Builtin::Document(documents::Class::UnsupportedEncoding),
            ),
            (abi::NULL_ARGUMENT, Builtin::NullPointerException),
        ] {
            code.extend([
                W::LocalGet(status),
                W::I32Const(kind),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            exceptions::throw_new_with_message(
                linker.exception(exception),
                W::LocalGet(result),
                &mut code,
            );
            code.push(W::End);
        }
        code.extend([W::Unreachable, W::End]);
        Ok(Body::new([ValType::I32, ARRAY, PAYLOAD], code))
    }
}

fn chars_or_null(local: u32, string: u32, charset: Option<u32>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(ARRAY)),
        W::RefNull(ARRAY_HEAP),
        W::Else,
    ]);
    if let Some(charset) = charset {
        field(charset, 0, local, code);
        code.extend([
            W::RefCastNonNull(HeapType::Concrete(string)),
            W::StructGet {
                struct_type_index: string,
                field_index: 0,
            },
        ]);
    } else {
        field(string, 0, local, code);
    }
    code.extend([W::RefCastNonNull(ARRAY_HEAP), W::End]);
}

impl Jstl {
    fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let string = linker.runtime_string();
        if matches!(self, Self::Absolute) {
            chars_or_null(0, string, None, &mut code);
            code.extend([
                W::RefNull(ARRAY_HEAP),
                W::RefNull(ARRAY_HEAP),
                W::I32Const(abi::JSTL_ABSOLUTE),
                W::Call(linker.import(Import::JstlUrl)),
                W::Drop,
                W::End,
            ]);
            return Ok(Body::new([], code));
        }
        let param = matches!(self, Self::Parameter | Self::Charset);
        let status = if param { 3 } else { 5 };
        let units = status + 1;
        let result = status + 2;
        for arg in 0..3 {
            chars_or_null(arg, string, None, &mut code);
        }
        code.push(if matches!(self, Self::Charset) {
            W::I32Const(abi::JSTL_CHARSET)
        } else if param {
            W::I32Const(abi::JSTL_PARAM)
        } else {
            W::LocalGet(3)
        });
        code.extend([
            W::Call(linker.import(Import::JstlUrl)),
            W::LocalSet(units),
            W::LocalTee(status),
            W::I32Const(abi::BAD_CONTEXT),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::Servlet(super::servlet::Class::JspTagException)),
        ));
        code.extend([
            W::End,
            W::LocalGet(units),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(0),
            W::Else,
            W::LocalGet(units),
            W::StructNew(string),
            W::End,
            W::LocalSet(result),
        ]);
        if matches!(self, Self::Url | Self::Redirect) {
            let method = if matches!(self, Self::Redirect) {
                "encodeRedirectURL"
            } else {
                "encodeURL"
            };
            let encode = documents::virtual_call(
                Builtin::Servlet(super::servlet::Class::HttpResponse),
                method,
                DESCRIPTORS[0],
                linker,
            )?;
            code.extend([
                W::LocalGet(status),
                W::I32Const(abi::RELATIVE),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(4),
                W::LocalGet(result),
                W::Call(encode),
                W::Return,
                W::End,
            ]);
        }
        code.extend([W::LocalGet(result), W::End]);
        Ok(Body::new([ValType::I32, ARRAY, PAYLOAD], code))
    }
}
