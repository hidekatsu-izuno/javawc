//! Locale symbols for the legacy Java date formatting API.

use super::*;
use crate::wasm::bytecode::{arrays::Helper as ArrayHelper, collections::Class as Collections};

const SYMBOLS: &str = "()Ljava/text/DateFormatSymbols;";
const LOCAL_SYMBOLS: &str = "(Ljava/util/Locale;)Ljava/text/DateFormatSymbols;";
const LOCAL_INIT: &str = "(Ljava/util/Locale;)V";
const NAMES: &str = "()[Ljava/lang/String;";
const SET_NAMES: &str = "([Ljava/lang/String;)V";

pub(super) const FIELDS: &[ValType] = &[PAYLOAD; 6];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Factory(bool),
    Names(u32, bool),
    Clone,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (DateSymbols, "<init>", "()V" | LOCAL_INIT) => Self::Init(descriptor == LOCAL_INIT),
        (DateSymbols, "getInstance", SYMBOLS | LOCAL_SYMBOLS) => Self::Factory(descriptor == LOCAL_SYMBOLS),
        (DateSymbols, "getMonths", NAMES) => Self::Names(0, false),
        (DateSymbols, "setMonths", SET_NAMES) => Self::Names(0, true),
        (DateSymbols, "getShortMonths", NAMES) => Self::Names(1, false),
        (DateSymbols, "setShortMonths", SET_NAMES) => Self::Names(1, true),
        (DateSymbols, "getWeekdays", NAMES) => Self::Names(2, false),
        (DateSymbols, "setWeekdays", SET_NAMES) => Self::Names(2, true),
        (DateSymbols, "getShortWeekdays", NAMES) => Self::Names(3, false),
        (DateSymbols, "setShortWeekdays", SET_NAMES) => Self::Names(3, true),
        (DateSymbols, "getAmPmStrings", NAMES) => Self::Names(4, false),
        (DateSymbols, "setAmPmStrings", SET_NAMES) => Self::Names(4, true),
        (DateSymbols, "getEras", NAMES) => Self::Names(5, false),
        (DateSymbols, "setEras", SET_NAMES) => Self::Names(5, true),
        (DateSymbols, "clone", "()Ljava/lang/Object;") => Self::Clone,
    }

    pub(super) fn access(self) -> u16 {
        if matches!(self, Self::Factory(_)) {
            PUBLIC | STATIC
        } else {
            PUBLIC
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init(explicit) => {
                let locale = linker
                    .classes
                    .load_builtin(Builtin::Collections(Collections::Locale));
                let array = linker.classes.load("[Ljava/lang/String;")?;
                let chars = linker.classes.load("[C")?;
                let string = concat::word("", linker);
                code.extend([W::LocalGet(0), cast(class)]);
                if explicit {
                    nonnull(1, linker, code);
                    code.push(W::LocalGet(1));
                } else {
                    code.push(W::Call(linker.format_locale()));
                }
                code.extend([
                    cast(locale),
                    W::Call(string),
                    cast(linker.runtime_string()),
                    W::I32Const(0),
                    W::ArrayNewDefault(chars),
                    W::I32Const(0),
                    W::ArrayNewDefault(array),
                    W::I32Const(i32::from(linker.classes.target_release())),
                    W::Call(linker.import(Import::DateSymbolsLoad)),
                ]);
            }
            Self::Factory(explicit) => {
                let instance = linker.builtin_instance(DateSymbols.builtin());
                let descriptor = if explicit { LOCAL_INIT } else { "()V" };
                let init = constructor(class, DateSymbols.builtin(), instance, descriptor, linker)?;
                let local = u32::from(explicit);
                code.extend([W::StructNewDefault(instance), W::LocalTee(local)]);
                if explicit {
                    code.push(W::LocalGet(0));
                }
                code.extend([W::Call(init), W::LocalGet(local)]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Names(field, set) => {
                if set {
                    nonnull(1, linker, code);
                    code.extend([W::LocalGet(0), cast(class), W::LocalGet(1)]);
                } else {
                    read(class, 0, field, code);
                }
                code.push(W::Call(linker.array_helper(ArrayHelper::Clone)));
                if set {
                    code.push(write(class, field));
                }
            }
            Self::Clone => code.extend([W::LocalGet(0), W::Call(linker.object_clone())]),
        }
        Ok(Vec::new())
    }
}
