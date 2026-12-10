//! URL form conversion linkage, checked encoding failures, and identity preservation.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::wasm::{
    archive_runtime::{Import, form_url as abi},
    bytecode::{
        Body,
        arrays::ARRAY_HEAP,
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
}

impl Method {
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
        let mode = self.mode;
        let status = if mode == abi::DEFAULT { 1 } else { 2 };
        let units = status + 1;
        let result = units + 1;
        let string = linker.runtime_string();
        let chars = linker.classes.load("[C")?;
        chars_or_null(0, string, None, &mut code);
        let mut import_mode = mode;
        let charset = Builtin::Document(documents::Class::Charset);
        if mode == abi::DEFAULT && self.encode {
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
