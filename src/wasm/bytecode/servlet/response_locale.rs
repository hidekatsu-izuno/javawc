//! ServletResponse locale methods and their binary deployment binding.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::wasm::{
    archive_runtime::Import,
    bytecode::{
        arrays::ARRAY_HEAP,
        collections,
        documents::virtual_call,
        exceptions::{Builtin, PAYLOAD},
        link::Linker,
        standard,
    },
};

use super::emit::{array_ref, get};

const LOCALE: Builtin = Builtin::Collections(collections::Class::Locale);

#[derive(Clone, Copy)]
pub(super) enum Method {
    Get,
    Set,
}

impl Method {
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        code.extend(get(class, 0, 0));
        match self {
            Self::Get => {
                let default = linker.servlet_default_locale(class)?;
                code.extend([
                    W::Call(linker.import(Import::ServletGetResponseLocale)),
                    W::LocalSet(1),
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(1),
                    W::Else,
                    W::GlobalGet(default),
                    W::End,
                ]);
                Ok(vec![PAYLOAD])
            }
            Self::Set => {
                let chars = linker.classes.load("[C")?;
                let string = linker.runtime_string();
                code.push(W::LocalGet(1));
                for method in ["toLanguageTag", "toString", "getLanguage", "getCountry"] {
                    let get = virtual_call(LOCALE, method, "()Ljava/lang/String;", linker)?;
                    code.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::If(BlockType::Result(array_ref())),
                        W::RefNull(ARRAY_HEAP),
                        W::Else,
                        W::LocalGet(1),
                        W::Call(get),
                    ]);
                    code.extend(standard::backing(string, chars));
                    code.push(W::End);
                }
                code.push(W::Call(linker.import(Import::ServletSetResponseLocale)));
                Ok(Vec::new())
            }
        }
    }
}
