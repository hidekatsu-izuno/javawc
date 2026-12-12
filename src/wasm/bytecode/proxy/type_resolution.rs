//! Deferred resolution of method metadata required by Proxy class generation.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::Instruction as W;

use super::super::{
    Signature,
    classes::OBJECT,
    concat::word,
    exceptions::{self, Builtin, LinkageFailure, TAG},
    link::{Linker, NULL_REF},
};
use crate::java::classfile::PUBLIC;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct MissingType {
    no_class: u32,
    type_name: u32,
    cause: Cause,
}

#[derive(Clone, Copy)]
enum Cause {
    Fresh { class: u32, name: u32 },
    CheckedException(u32),
}

impl MissingType {
    pub(in crate::wasm::bytecode) fn emit(self, local: u32, code: &mut Vec<W<'static>>) {
        match self.cause {
            Cause::Fresh { class, name } => code.extend(exceptions::new_throwable(
                class,
                W::RefNull(NULL_REF),
                W::Call(name),
                true,
            )),
            Cause::CheckedException(function) => code.push(W::Call(function)),
        }
        code.push(W::LocalSet(local));
        code.extend(exceptions::new_throwable(
            self.no_class,
            W::LocalGet(local),
            W::Call(self.type_name),
            true,
        ));
        code.push(W::Throw(TAG));
    }
}

pub(super) fn public_methods<R: Read + Seek>(
    owner: u32,
    linker: &mut Linker<R>,
) -> Result<Option<MissingType>> {
    let Some(file) = linker.classes.file(owner) else {
        return Ok(None);
    };
    // Class.getMethods resolves the table before Proxy filters out static methods.
    for method in file
        .methods
        .iter()
        .filter(|method| method.access & PUBLIC != 0)
    {
        let mut missing = None;
        Signature::parse(&method.descriptor, |name| {
            if missing.is_none() {
                missing = absent_class(name, linker).map(|missing| {
                    let component = name
                        .trim_start_matches('[')
                        .strip_prefix('L')
                        .and_then(|name| name.strip_suffix(';'));
                    let display = if name.starts_with('[') && component == Some(missing.as_str()) {
                        name
                    } else {
                        &missing
                    };
                    MissingType {
                        no_class: linker.exception(Builtin::NoClassDefFoundError),
                        type_name: word(display, linker),
                        cause: Cause::Fresh {
                            class: linker.exception(Builtin::ClassNotFoundException),
                            name: word(&missing.replace('/', "."), linker),
                        },
                    }
                });
            }
            Ok(OBJECT)
        })?;
        if missing.is_some() {
            return Ok(missing);
        }
        for name in &method.exceptions {
            if let Some(missing) = absent_class(name, linker) {
                return Ok(Some(MissingType {
                    no_class: linker.exception(Builtin::NoClassDefFoundError),
                    type_name: word(&missing, linker),
                    cause: Cause::CheckedException(
                        linker.missing_class_cause(owner, name, &missing),
                    ),
                }));
            }
        }
    }
    Ok(None)
}

fn absent_class<R: Read + Seek>(name: &str, linker: &mut Linker<R>) -> Option<String> {
    let error = linker.classes.load(name).err()?;
    let linkage = error.downcast_ref::<LinkageFailure>()?;
    if linkage.class == Builtin::NoClassDefFoundError {
        linkage.message.clone()
    } else {
        None
    }
}
