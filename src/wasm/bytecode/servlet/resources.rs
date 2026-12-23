use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::{
    archive_runtime::{Import, web},
    bytecode::{
        collections,
        exceptions::{self, Builtin, PAYLOAD},
        link::{Linker, NULL_REF},
        resource,
    },
};

#[derive(Clone, Copy)]
pub(super) enum Operation {
    Url,
    Stream,
    Paths,
    MimeType,
}

impl Operation {
    pub(super) fn emit<R: Read + Seek>(
        self,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let string = linker.runtime_string();
        let chars = linker.classes.load("[C")?;
        match self {
            Self::Url | Self::Stream => {
                resource::optional_chars(1, string, chars, code);
                code.extend([
                    W::Call(linker.import(Import::ServletResource)),
                    W::LocalSet(2),
                ]);
                reject_path(
                    web::REJECTED_PATH,
                    Builtin::IllegalArgumentException,
                    linker,
                    code,
                );
                if matches!(self, Self::Url) {
                    reject_path(
                        web::INVALID_PATH,
                        Builtin::MalformedURLException,
                        linker,
                        code,
                    );
                }
                code.extend([
                    W::LocalGet(2),
                    W::I32Const(web::INVALID_PATH),
                    W::I32GeS,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                ]);
                if matches!(self, Self::Stream) {
                    resource::web_stream(2, 3, 4, false, linker, code);
                    Ok(vec![ValType::I32; 3])
                } else {
                    code.push(W::LocalGet(2));
                    resource::indexed_url(linker, code);
                    Ok(vec![ValType::I32])
                }
            }
            Self::MimeType => {
                resource::web_text(
                    W::I32Const(web::NO_RESOURCE),
                    web::MIME_TYPE,
                    Some(1),
                    2,
                    linker,
                    code,
                )?;
                Ok(vec![PAYLOAD])
            }
            Self::Paths => {
                linker.classes.load("[Ljava/lang/Object;")?;
                let array = linker.classes.reference_array().unwrap();
                resource::optional_chars(1, string, chars, code);
                code.extend([
                    W::I32Const(0),
                    W::ArrayNewDefault(chars),
                    W::I32Const(0),
                    W::ArrayNewDefault(chars),
                    W::StructNew(string),
                    W::I32Const(0),
                    W::ArrayNewDefault(array),
                    W::Call(linker.import(Import::ServletResourcePaths)),
                    W::LocalSet(3),
                    W::LocalSet(2),
                ]);
                reject_path(
                    web::INVALID_PATH,
                    Builtin::IllegalArgumentException,
                    linker,
                    code,
                );
                code.extend([
                    W::LocalGet(3),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::RefNull(NULL_REF),
                    W::Return,
                    W::End,
                ]);
                collections::set_from_array(3, array, linker, code);
                Ok(vec![ValType::I32, PAYLOAD])
            }
        }
    }
}

fn reject_path<R: Read + Seek>(
    status: i32,
    exception: Builtin,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(2),
        W::I32Const(status),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(linker.exception(exception)));
    code.push(W::End);
}
