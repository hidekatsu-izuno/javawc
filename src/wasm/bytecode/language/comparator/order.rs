//! Canonical natural comparators and the reverse of a supplied comparator.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::{
    java::classfile::{BRIDGE, STATIC, SYNTHETIC},
    wasm::bytecode::{
        documents::{field, virtual_call},
        enums,
        exceptions::{Builtin, PAYLOAD},
        language::Class as Language,
        link::Linker,
        sam::{COMPARABLE, COMPARATOR},
    },
};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Kind {
    Natural,
    ReverseNatural,
    Wrapper,
    CaseInsensitive,
    AsciiInsensitive,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Natural => "java/util/Comparators$NaturalOrderComparator",
            Self::ReverseNatural => "java/util/Collections$ReverseComparator",
            Self::Wrapper => "java/util/Collections$ReverseComparator2",
            Self::AsciiInsensitive => "sun/misc/ASCIICaseInsensitiveComparator",
            Self::CaseInsensitive => "java/lang/String$CaseInsensitiveComparator",
        }
    }

    pub const fn builtin(self) -> Builtin {
        Builtin::Language(Language::OrderComparator(self))
    }
}

pub(in crate::wasm::bytecode) const NATURAL: Builtin = Kind::Natural.builtin();
pub(in crate::wasm::bytecode) const REVERSE_NATURAL: Builtin = Kind::ReverseNatural.builtin();
pub(in crate::wasm::bytecode) const ASCII_INSENSITIVE: Builtin = Kind::AsciiInsensitive.builtin();
pub(in crate::wasm::bytecode) const CASE_INSENSITIVE: Builtin = Kind::CaseInsensitive.builtin();
pub(in crate::wasm::bytecode) const WRAPPER: Builtin = Kind::Wrapper.builtin();
const COMPARATOR_TYPE: Builtin = Builtin::Sam(COMPARATOR);
const COMPARATOR_RETURN: &str = "()Ljava/util/Comparator;";
const ERASED_COMPARE: &str = "(Ljava/lang/Object;Ljava/lang/Object;)I";
const NATURAL_COMPARE: &str = "(Ljava/lang/Comparable;Ljava/lang/Comparable;)I";
const STRING_COMPARE: &str = "(Ljava/lang/String;Ljava/lang/String;)I";

type Class = Builtin;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Natural,
    Reverse,
    ReverseDefault,
    Original,
    CompareNatural { reverse: bool, bridge: bool },
    CompareWrapped,
    CompareStrings(bool),
    Equal,
    Hash,
    EnumValues,
    EnumValueOf,
    ReadResolve,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (COMPARATOR_TYPE, "naturalOrder", COMPARATOR_RETURN) => Self::Natural,
        (COMPARATOR_TYPE, "reverseOrder", COMPARATOR_RETURN) => Self::Reverse,
        (COMPARATOR_TYPE, "reversed", COMPARATOR_RETURN) => Self::ReverseDefault,
        (NATURAL, "reversed", COMPARATOR_RETURN) => Self::Reverse,
        (REVERSE_NATURAL, "reversed", COMPARATOR_RETURN) => Self::Natural,
        (WRAPPER, "reversed", COMPARATOR_RETURN) => Self::Original,
        (NATURAL | REVERSE_NATURAL, "compare", ERASED_COMPARE | NATURAL_COMPARE) =>
            Self::CompareNatural { reverse: class == REVERSE_NATURAL, bridge: descriptor == ERASED_COMPARE },
        (WRAPPER, "compare", ERASED_COMPARE) => Self::CompareWrapped,
        (CASE_INSENSITIVE | ASCII_INSENSITIVE, "compare", ERASED_COMPARE | STRING_COMPARE) => Self::CompareStrings(descriptor == ERASED_COMPARE),
        (WRAPPER, "equals", "(Ljava/lang/Object;)Z") => Self::Equal,
        (WRAPPER, "hashCode", "()I") => Self::Hash,
        (NATURAL, "values", "()[Ljava/util/Comparators$NaturalOrderComparator;") => Self::EnumValues,
        (NATURAL, "valueOf", "(Ljava/lang/String;)Ljava/util/Comparators$NaturalOrderComparator;") => Self::EnumValueOf,
        (REVERSE_NATURAL | CASE_INSENSITIVE, "readResolve", "()Ljava/lang/Object;") => Self::ReadResolve,
    }

    pub(super) fn flags(self, builtin: Builtin) -> u16 {
        match self {
            Self::Natural | Self::Reverse if builtin == COMPARATOR_TYPE => STATIC,
            Self::EnumValues | Self::EnumValueOf => STATIC,
            Self::CompareNatural { bridge: true, .. } | Self::CompareStrings(true) => {
                BRIDGE | SYNTHETIC
            }
            _ => 0,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        builtin: Builtin,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Natural => constant(NATURAL, "INSTANCE", linker, code),
            Self::Reverse => constant(REVERSE_NATURAL, "REVERSE_ORDER", linker, code),
            Self::ReverseDefault => reverse(Some(0), linker, code),
            Self::Original => {
                let wrapper = linker.classes.load_builtin(WRAPPER);
                field(wrapper, 0, 0, code);
            }
            Self::CompareNatural { reverse, .. } => {
                let comparable = Builtin::Sam(COMPARABLE);
                let interface = linker.classes.load_builtin(comparable);
                let compare =
                    virtual_call(comparable, COMPARABLE.method, COMPARABLE.descriptor, linker)?;
                // The bridge checks both arguments in their original order.
                for parameter in [1, 2] {
                    code.push(W::LocalGet(parameter));
                    linker.checked_cast(interface, 3, code);
                    code.push(W::Drop);
                }
                let (receiver, argument) = if reverse { (2, 1) } else { (1, 2) };
                code.extend([
                    W::LocalGet(receiver),
                    W::LocalGet(argument),
                    W::Call(compare),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::CompareWrapped => {
                let wrapper = linker.classes.load_builtin(WRAPPER);
                field(wrapper, 0, 0, code);
                let compare = virtual_call(
                    COMPARATOR_TYPE,
                    COMPARATOR.method,
                    COMPARATOR.descriptor,
                    linker,
                )?;
                code.extend([W::LocalGet(2), W::LocalGet(1), W::Call(compare)]);
            }
            Self::CompareStrings(bridge) => {
                let string = linker.classes.load_builtin(Builtin::String);
                if bridge {
                    for parameter in [1, 2] {
                        code.push(W::LocalGet(parameter));
                        linker.checked_cast(string, 3, code);
                        code.push(W::Drop);
                    }
                }
                if builtin == ASCII_INSENSITIVE {
                    return ascii_compare(linker, code);
                }
                let compare = virtual_call(
                    Builtin::String,
                    "compareToIgnoreCase",
                    "(Ljava/lang/String;)I",
                    linker,
                )?;
                code.extend([W::LocalGet(1), W::LocalGet(2), W::Call(compare)]);
                return Ok(if bridge { vec![PAYLOAD] } else { vec![] });
            }
            Self::Equal => {
                let wrapper = linker.classes.load_builtin(WRAPPER);
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::I32Const(1),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::RefTestNonNull(HeapType::Concrete(wrapper)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                ]);
                field(wrapper, 0, 0, code);
                field(wrapper, 0, 1, code);
                let equal =
                    virtual_call(Builtin::Object, "equals", "(Ljava/lang/Object;)Z", linker)?;
                code.push(W::Call(equal));
            }
            Self::Hash => {
                let wrapper = linker.classes.load_builtin(WRAPPER);
                field(wrapper, 0, 0, code);
                let hash = virtual_call(Builtin::Object, "hashCode", "()I", linker)?;
                code.extend([W::Call(hash), W::I32Const(i32::MIN), W::I32Xor]);
            }
            Self::EnumValues => enums::values(builtin, linker, code)?,
            Self::EnumValueOf => enums::value_of(builtin, linker, code),
            Self::ReadResolve if builtin == REVERSE_NATURAL => {
                constant(REVERSE_NATURAL, "REVERSE_ORDER", linker, code);
            }
            Self::ReadResolve => constant(Builtin::String, "CASE_INSENSITIVE_ORDER", linker, code),
        }
        Ok(Vec::new())
    }
}

fn constant<R: Read + Seek>(
    builtin: Builtin,
    name: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.builtin_instance(builtin);
    code.extend([
        W::Call(linker.initialize(class)),
        W::GlobalGet(linker.object_constant(builtin, name).index),
    ]);
}

pub(in crate::wasm::bytecode) fn reverse<R: Read + Seek>(
    comparator: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let Some(comparator) = comparator else {
        constant(REVERSE_NATURAL, "REVERSE_ORDER", linker, code);
        return;
    };
    code.extend([
        W::LocalGet(comparator),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    constant(REVERSE_NATURAL, "REVERSE_ORDER", linker, code);
    code.extend([W::Return, W::End]);

    if linker.classes.target_release() >= 11 {
        for (source, name, result, result_name) in [
            (REVERSE_NATURAL, "REVERSE_ORDER", NATURAL, "INSTANCE"),
            (NATURAL, "INSTANCE", REVERSE_NATURAL, "REVERSE_ORDER"),
        ] {
            code.push(W::LocalGet(comparator));
            constant(source, name, linker, code);
            code.extend([W::RefEq, W::If(BlockType::Empty)]);
            constant(result, result_name, linker, code);
            code.extend([W::Return, W::End]);
        }
    }

    let wrapper = linker.builtin_instance(WRAPPER);
    code.extend([
        W::LocalGet(comparator),
        W::RefTestNonNull(HeapType::Concrete(wrapper)),
        W::If(BlockType::Empty),
    ]);
    field(wrapper, 0, comparator, code);
    code.extend([
        W::Return,
        W::End,
        W::LocalGet(comparator),
        W::StructNew(wrapper),
    ]);
}

// Java 8's charset registry folds only ASCII uppercase letters.
fn ascii_compare<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::{documents::nonnull, standard};
    const INDEX: u32 = 4;
    const UNIT: u32 = 5;
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    for local in [1, 2] {
        nonnull(local, linker, code);
        code.extend(standard::text(local, string, chars));
        code.push(W::LocalSet(local));
    }
    code.extend([W::Block(BlockType::Empty), W::Loop(BlockType::Empty)]);
    for local in [1, 2] {
        code.extend([
            W::LocalGet(INDEX),
            W::LocalGet(local),
            W::RefCastNonNull(HeapType::Concrete(chars)),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
        ]);
    }
    for local in [1, 2] {
        code.extend([
            W::LocalGet(local),
            W::RefCastNonNull(HeapType::Concrete(chars)),
            W::LocalGet(INDEX),
            W::ArrayGetU(chars),
            W::LocalTee(UNIT),
            W::I32Const(65),
            W::I32Sub,
            W::I32Const(25),
            W::I32LeU,
            W::I32Const(5),
            W::I32Shl,
            W::LocalGet(UNIT),
            W::I32Or,
        ]);
    }
    code.extend([
        W::I32Sub,
        W::LocalTee(UNIT),
        W::If(BlockType::Empty),
        W::LocalGet(UNIT),
        W::Return,
        W::End,
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    for local in [1, 2] {
        code.extend([
            W::LocalGet(local),
            W::RefCastNonNull(HeapType::Concrete(chars)),
            W::ArrayLen,
        ]);
    }
    code.push(W::I32Sub);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
}
