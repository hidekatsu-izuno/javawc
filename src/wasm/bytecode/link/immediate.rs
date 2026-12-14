//! Elide built-in factories only when the next operation consumes the entire
//! result as a primitive. The intermediate reference has no other observer.
use super::*;
use crate::wasm::bytecode::{boxing::Method as Boxing, standard::StringMethod};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Temporary {
    Boxed(Primitive),
    CharacterString,
    CharacterStringAtZero,
}

impl<R: Read + Seek> Linker<R> {
    // Keep deferred linkage and loader checks: only a direct built-in task
    // can prove the factory's behaviour and a non-null result.
    pub(in crate::wasm::bytecode) fn temporary_result(&self, function: u32) -> Option<Temporary> {
        let Task::Method(factory) = &self.queue[function as usize] else {
            return None;
        };
        if !matches!(factory.name.as_str(), "valueOf" | "toString") {
            return None;
        }
        let owner = self.classes.loaded(&factory.class)?;
        match self
            .classes
            .builtin_method(owner, &factory.name, &factory.descriptor)?
        {
            BuiltinMethod::Boxing(Boxing::Factory(source)) => Some(Temporary::Boxed(source)),
            BuiltinMethod::String(StringMethod::ValueOf(concat::Argument::Primitive(
                Primitive::Char,
            )))
            | BuiltinMethod::Boxing(Boxing::ToString(Primitive::Char, true)) => {
                Some(Temporary::CharacterString)
            }
            _ => None,
        }
    }

    pub(in crate::wasm::bytecode) fn consume_temporary(
        &self,
        value: Temporary,
        start: usize,
        function: u32,
        code: &mut Vec<W<'static>>,
    ) {
        let Task::Virtual(call) = &self.queue[function as usize] else {
            return;
        };
        let Some(method) =
            self.classes
                .builtin_method(call.receiver, &call.method.name, &call.method.descriptor)
        else {
            return;
        };
        // Retain one slot per preceding instruction for the line table.
        let end = code.len();
        match (value, method) {
            (Temporary::Boxed(boxed), BuiltinMethod::Boxing(Boxing::Value { source, target }))
                if source == boxed
                    && self.classes.builtin(call.receiver) == Some(Builtin::Wrapper(boxed)) =>
            {
                code.truncate(end - 1);
                code[start..].fill(W::Nop);
                if source != target {
                    code.extend(narrow(source.descriptor()));
                }
                source.convert(target, code);
            }
            (
                Temporary::CharacterString,
                BuiltinMethod::String(method @ (StringMethod::Length | StringMethod::IsEmpty)),
            ) => {
                code[start..end - 2].fill(W::Nop);
                code[end - 2] = W::Drop;
                code[end - 1] = W::I32Const(i32::from(matches!(method, StringMethod::Length)));
            }
            (Temporary::CharacterString, BuiltinMethod::String(StringMethod::HashCode))
            | (
                Temporary::CharacterStringAtZero,
                BuiltinMethod::String(StringMethod::CharAt | StringMethod::CodePointAt),
            ) => {
                code[start..end - 2].fill(W::Nop);
                code[end - 2] = W::I32Const(0xffff);
                code[end - 1] = W::I32And;
            }
            _ => {}
        }
    }
}
