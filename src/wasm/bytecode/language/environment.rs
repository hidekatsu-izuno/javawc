//! The typed backing map for System.getenv().

use super::*;
use crate::wasm::bytecode::{collections, documents::nonnull};
use Class::EnvironmentMap;

pub(in crate::wasm::bytecode) const MAP: Builtin = Builtin::Language(Class::EnvironmentMap);
pub(in crate::wasm::bytecode) const PARENT: Builtin =
    Builtin::Collections(collections::Class::HashMap);
const OBJECT: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const TEST: &str = "(Ljava/lang/Object;)Z";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Get,
    ContainsKey,
    ContainsValue,
    GetOrDefault,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (EnvironmentMap, "get", OBJECT) => Self::Get,
        (EnvironmentMap, "containsKey", TEST) => Self::ContainsKey,
        (EnvironmentMap, "containsValue", TEST) => Self::ContainsValue,
        (EnvironmentMap, "getOrDefault", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;") => Self::GetOrDefault,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let (name, descriptor) = match self {
            Self::Get | Self::GetOrDefault => ("get", OBJECT),
            Self::ContainsKey => ("containsKey", TEST),
            Self::ContainsValue => ("containsValue", TEST),
        };
        let get = linker
            .special_call(
                class,
                &MethodRef {
                    class: PARENT.name().into(),
                    name: name.into(),
                    descriptor: descriptor.into(),
                },
                false,
            )?
            .0;
        nonnull(1, linker, code);
        code.extend([W::LocalGet(0), W::LocalGet(1)]);
        let string = linker.runtime_string();
        linker.checked_cast(string, 1, code);
        code.push(W::Call(get));
        if matches!(self, Self::GetOrDefault) {
            code.extend([
                W::LocalTee(1),
                W::RefIsNull,
                W::If(BlockType::Result(PAYLOAD)),
                W::LocalGet(2),
                W::Else,
                W::LocalGet(1),
                W::End,
            ]);
        }
        Ok(Vec::new())
    }
}
