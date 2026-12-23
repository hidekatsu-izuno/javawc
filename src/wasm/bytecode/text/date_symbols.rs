//! Locale symbols for the legacy Java date formatting API.

use super::*;
use crate::wasm::bytecode::{arrays::Helper as ArrayHelper, collections::Class as Collections};

const SYMBOLS: &str = "()Ljava/text/DateFormatSymbols;";
const LOCAL_SYMBOLS: &str = "(Ljava/util/Locale;)Ljava/text/DateFormatSymbols;";
const LOCAL_INIT: &str = "(Ljava/util/Locale;)V";
const NAMES: &str = "()[Ljava/lang/String;";
const SET_NAMES: &str = "([Ljava/lang/String;)V";

pub(super) const FIELDS: &[ValType] = &[PAYLOAD; 9];

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init(bool),
    Factory(bool),
    Names(u32, bool),
    Clone,
    Local(bool),
    Zones(bool),
    Compare(bool),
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
        (DateSymbols, "getLocalPatternChars", STRING) => Self::Local(false),
        (DateSymbols, "setLocalPatternChars", "(Ljava/lang/String;)V") => Self::Local(true),
        (DateSymbols, "getZoneStrings", "()[[Ljava/lang/String;") => Self::Zones(false),
        (DateSymbols, "setZoneStrings", "([[Ljava/lang/String;)V") => Self::Zones(true),
        (DateSymbols, "equals", "(Ljava/lang/Object;)Z") => Self::Compare(false),
        (DateSymbols, "hashCode", "()I") => Self::Compare(true),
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
                put(
                    class,
                    0,
                    6,
                    W::Call(concat::word("GyMdkHmsSEDFwWahKzZ", linker)),
                    code,
                );
                put(
                    class,
                    0,
                    8,
                    if explicit {
                        W::LocalGet(1)
                    } else {
                        W::Call(linker.format_locale())
                    },
                    code,
                );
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
            Self::Local(set) => {
                if set {
                    nonnull(1, linker, code);
                    put(class, 0, 6, W::LocalGet(1), code);
                } else {
                    read(class, 0, 6, code);
                }
            }
            Self::Zones(set) => return zones(class, set, linker, code),
            Self::Compare(hash) => compare(class, hash, linker, code)?,
            Self::Clone => code.extend([W::LocalGet(0), W::Call(linker.object_clone())]),
        }
        Ok(Vec::new())
    }
}

// The locale's large zone table is materialized only on demand. Stored arrays
// are immutable because both the getter and setter copy the outer and inner arrays.
fn table<R: Read + Seek>(
    c: u32,
    local: u32,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<()> {
    read(c, local, 7, b);
    b.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(local),
        cast(c),
    ]);
    read(c, local, 8, b);
    b.extend([
        cast(l.builtin_instance(Builtin::Collections(Collections::Locale))),
        W::Call(concat::word("", l)),
        cast(l.runtime_string()),
    ]);
    for desc in ["[C", "[Ljava/lang/String;", "[[Ljava/lang/String;"] {
        b.extend([W::I32Const(0), W::ArrayNewDefault(l.classes.load(desc)?)]);
    }
    b.extend([
        W::I32Const(l.classes.target_release() as i32),
        W::Call(l.import(Import::DateZones)),
        write(c, 7),
        W::End,
    ]);
    read(c, local, 7, b);
    Ok(())
}

fn zones<R: Read + Seek>(
    c: u32,
    set: bool,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let a = l.classes.load("[[Ljava/lang/String;")?;
    let row = l.classes.load("[Ljava/lang/String;")?;
    if set {
        nonnull(1, l, b);
    } else {
        table(c, 0, l, b)?;
        b.push(W::LocalSet(1));
    }
    b.extend([
        W::LocalGet(1),
        cast(a),
        W::ArrayLen,
        W::ArrayNewDefault(a),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        W::LocalGet(1),
        cast(a),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(1),
        cast(a),
        W::LocalGet(3),
        W::ArrayGet(a),
        W::LocalSet(4),
    ]);
    if set {
        nonnull(4, l, b);
        b.extend([
            W::LocalGet(4),
            cast(row),
            W::ArrayLen,
            W::I32Const(5),
            W::I32LtU,
            W::If(BlockType::Empty),
        ]);
        throw_message(
            Builtin::IllegalArgumentException,
            W::RefNull(NULL_REF),
            l,
            b,
        );
        b.push(W::End);
    }
    b.extend([
        W::LocalGet(2),
        cast(a),
        W::LocalGet(3),
        W::LocalGet(4),
        W::Call(l.array_helper(ArrayHelper::Clone)),
        W::ArraySet(a),
        W::LocalGet(3),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(3),
        W::Br(0),
        W::End,
        W::End,
    ]);
    if set {
        put(c, 0, 7, W::LocalGet(2), b);
    } else {
        b.push(W::LocalGet(2));
    }
    let mut locals = vec![PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD];
    if set {
        locals.remove(0);
    }
    Ok(locals)
}

fn compare<R: Read + Seek>(
    c: u32,
    hash: bool,
    l: &mut Linker<R>,
    b: &mut Vec<W<'static>>,
) -> Result<()> {
    use crate::wasm::bytecode::{instant::static_call, streams};
    if hash {
        b.push(W::I32Const(5));
    } else {
        collator::exact_class(l, b)?;
    }
    for slot in [5, 0, 1, 2, 3, 4, 7, 6] {
        if hash {
            b.extend([W::I32Const(11), W::I32Mul]);
        }
        for local in 0..if hash { 1 } else { 2 } {
            if slot == 7 {
                table(c, local, l, b)?;
            } else {
                read(c, local, slot, b);
            }
        }
        let method = if slot == 6 {
            if hash {
                virtual_call(Builtin::String, "hashCode", "()I", l)?
            } else {
                l.string_equals()
            }
        } else {
            let name = match (hash, slot == 7) {
                (true, true) => "deepHashCode",
                (true, false) => "hashCode",
                (false, true) => "deepEquals",
                (false, false) => "equals",
            };
            static_call(
                c,
                Builtin::Streams(streams::Class::Arrays),
                name,
                if hash {
                    "([Ljava/lang/Object;)I"
                } else {
                    "([Ljava/lang/Object;[Ljava/lang/Object;)Z"
                },
                l,
            )?
        };
        b.push(W::Call(method));
        if hash {
            b.push(W::I32Add);
        } else {
            b.extend([
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::Return,
                W::End,
            ]);
        }
    }
    if !hash {
        b.push(W::I32Const(1));
    }
    Ok(())
}
