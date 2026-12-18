//! Null handling and range checks for java.util.Objects.

use super::*;
use crate::wasm::bytecode::{arrays::content, concat, documents::virtual_call};

const OBJECT: &str = "Ljava/lang/Object;";
const PAIR: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const SUPPLIER: &str = "(Ljava/lang/Object;Ljava/util/function/Supplier;)Ljava/lang/Object;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Require(bool),
    Else(bool),
    Null(bool),
    Range(Range, bool),
    Hash,
    ArrayHash,
    DeepEqual,
    Text(bool),
    IdentityText,
    Compare,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Range {
    Index,
    FromTo,
    FromSize,
}

impl Method {
    const METHODS: &[(&str, &str, Self)] = &[
        (
            "requireNonNull",
            "(Ljava/lang/Object;Ljava/lang/String;)Ljava/lang/Object;",
            Self::Require(false),
        ),
        ("requireNonNull", SUPPLIER, Self::Require(true)),
        ("requireNonNullElse", PAIR, Self::Else(false)),
        ("requireNonNullElseGet", SUPPLIER, Self::Else(true)),
        ("isNull", "(Ljava/lang/Object;)Z", Self::Null(true)),
        ("nonNull", "(Ljava/lang/Object;)Z", Self::Null(false)),
        ("checkIndex", "(II)I", Self::Range(Range::Index, false)),
        ("checkIndex", "(JJ)J", Self::Range(Range::Index, true)),
        (
            "checkFromToIndex",
            "(III)I",
            Self::Range(Range::FromTo, false),
        ),
        (
            "checkFromToIndex",
            "(JJJ)J",
            Self::Range(Range::FromTo, true),
        ),
        (
            "checkFromIndexSize",
            "(III)I",
            Self::Range(Range::FromSize, false),
        ),
        (
            "checkFromIndexSize",
            "(JJJ)J",
            Self::Range(Range::FromSize, true),
        ),
        ("hashCode", "(Ljava/lang/Object;)I", Self::Hash),
        ("hash", "([Ljava/lang/Object;)I", Self::ArrayHash),
        (
            "deepEquals",
            "(Ljava/lang/Object;Ljava/lang/Object;)Z",
            Self::DeepEqual,
        ),
        (
            "toString",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            Self::Text(false),
        ),
        (
            "toString",
            "(Ljava/lang/Object;Ljava/lang/String;)Ljava/lang/String;",
            Self::Text(true),
        ),
        (
            "toIdentityString",
            "(Ljava/lang/Object;)Ljava/lang/String;",
            Self::IdentityText,
        ),
        (
            "compare",
            "(Ljava/lang/Object;Ljava/lang/Object;Ljava/util/Comparator;)I",
            Self::Compare,
        ),
    ];

    pub(super) fn find(name: &str, descriptor: &str) -> Option<Self> {
        Self::METHODS
            .iter()
            .find_map(|&(method, signature, operation)| {
                (method == name && signature == descriptor).then_some(operation)
            })
    }

    pub(super) fn signatures() -> impl Iterator<Item = (&'static str, &'static str)> {
        // The single-argument overload is lowered directly by the linker.
        std::iter::once(("requireNonNull", "(Ljava/lang/Object;)Ljava/lang/Object;"))
            .chain(Self::METHODS.iter().map(|&(name, descriptor, _)| (name, descriptor)))
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::IdentityText => 19,
            Self::Range(_, true) => 16,
            Self::Else(_) | Self::Range(_, false) => 9,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Require(lazy) => require(lazy, class, linker, code),
            Self::Else(lazy) => or_default(lazy, class, linker, code),
            Self::Range(range, wide) => check_range(range, wide, class, linker, code),
            Self::Null(want_null) => {
                code.extend([W::LocalGet(0), W::RefIsNull]);
                if !want_null {
                    code.push(W::I32Eqz);
                }
                Ok(vec![])
            }
            Self::Hash => {
                code.extend([
                    W::LocalGet(0),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    W::Call(virtual_call(Builtin::Object, "hashCode", "()I", linker)?),
                ]);
                Ok(vec![])
            }
            Self::ArrayHash => {
                let hash = content::arrays_call("hashCode", "([Ljava/lang/Object;)I", linker)?;
                code.extend([W::LocalGet(0), W::Call(hash)]);
                Ok(vec![])
            }
            Self::DeepEqual => {
                content::deep_element_equals(linker, code)?;
                Ok(vec![])
            }
            Self::IdentityText => {
                crate::wasm::bytecode::documents::nonnull(0, linker, code);
                let hash = linker.call(
                    class,
                    &MethodRef {
                        class: Builtin::System.name().into(),
                        name: "identityHashCode".into(),
                        descriptor: "(Ljava/lang/Object;)I".into(),
                    },
                    false,
                )?;
                crate::wasm::bytecode::identity::text(class, hash, linker, code)?;
                Ok(vec![])
            }
            Self::Text(fallback) => {
                if fallback {
                    code.extend([
                        W::LocalGet(0),
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                        W::LocalGet(1),
                        W::Return,
                        W::End,
                    ]);
                }
                concat::object_string(0, linker, code)?;
                Ok(vec![])
            }
            Self::Compare => {
                let compare = virtual_call(
                    Builtin::Sam(crate::wasm::bytecode::sam::COMPARATOR),
                    "compare",
                    "(Ljava/lang/Object;Ljava/lang/Object;)I",
                    linker,
                )?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::RefEq,
                    W::If(BlockType::Empty),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                    W::LocalGet(2),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(compare),
                ]);
                Ok(vec![])
            }
        }
    }
}

fn supplier<R: Read + Seek>(class: u32, linker: &mut Linker<R>) -> Result<u32> {
    let target = MethodRef {
        class: "java/util/function/Supplier".into(),
        name: "get".into(),
        descriptor: format!("(){OBJECT}"),
    };
    Ok(linker.virtual_call(class, &target, true)?.0)
}

fn require<R: Read + Seek>(
    lazy: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    return_if_present(0, code);
    if lazy {
        code.extend([
            W::LocalGet(1),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        code.extend([W::LocalGet(1), W::Call(supplier(class, linker)?)]);
        let string = linker.runtime_string();
        linker.checked_cast(string, 1, code);
        code.extend([W::LocalSet(1), W::End]);
    }
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::LocalGet(1),
        code,
    );
    Ok(vec![])
}

fn or_default<R: Read + Seek>(
    lazy: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    return_if_present(0, code);
    let null = linker.exception(Builtin::NullPointerException);
    if lazy {
        code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
        let name = concat::word("supplier", linker);
        exceptions::throw_new_with_message(null, W::Call(name), code);
        code.extend([
            W::End,
            W::LocalGet(1),
            W::Call(supplier(class, linker)?),
            W::LocalSet(1),
        ]);
    }
    return_if_present(1, code);
    let name = concat::word(if lazy { "supplier.get()" } else { "defaultObj" }, linker);
    exceptions::throw_new_with_message(null, W::Call(name), code);
    Ok(vec![])
}

fn return_if_present(local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(local),
        W::Return,
        W::End,
    ]);
}

fn check_range<R: Read + Seek>(
    range: Range,
    wide: bool,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let length = if matches!(range, Range::Index) { 1 } else { 2 };
    let zero = if wide { W::I64Const(0) } else { W::I32Const(0) };
    let less = if wide { W::I64LtS } else { W::I32LtS };
    let subtract = if wide { W::I64Sub } else { W::I32Sub };
    code.extend([
        W::LocalGet(0),
        zero.clone(),
        less.clone(),
        W::LocalGet(length),
        zero.clone(),
        less.clone(),
        W::I32Or,
    ]);
    match range {
        Range::Index => code.extend([
            W::LocalGet(0),
            W::LocalGet(length),
            if wide { W::I64GeS } else { W::I32GeS },
            W::I32Or,
        ]),
        Range::FromTo => code.extend([
            W::LocalGet(1),
            W::LocalGet(0),
            less.clone(),
            W::I32Or,
            W::LocalGet(length),
            W::LocalGet(1),
            less,
            W::I32Or,
        ]),
        Range::FromSize => {
            code.extend([
                W::LocalGet(1),
                zero,
                less.clone(),
                W::I32Or,
                W::LocalGet(length),
                W::LocalGet(0),
                less.clone(),
                W::I32Or,
                W::LocalGet(length),
                W::LocalGet(0),
                subtract,
                W::LocalGet(1),
                less,
                W::I32Or,
            ]);
        }
    }
    code.push(W::If(BlockType::Empty));
    let format = linker.call(
        class,
        &MethodRef {
            class: Builtin::String.name().into(),
            name: "valueOf".into(),
            descriptor: if wide {
                "(J)Ljava/lang/String;".into()
            } else {
                "(I)Ljava/lang/String;".into()
            },
        },
        false,
    )?;
    let prefix = if matches!(range, Range::Index) {
        "Index "
    } else {
        "Range ["
    };
    code.extend([
        W::Call(concat::word(prefix, linker)),
        W::LocalGet(0),
        W::Call(format),
    ]);
    let mut parts = 4;
    if !matches!(range, Range::Index) {
        code.push(W::Call(concat::word(", ", linker)));
        if matches!(range, Range::FromSize) {
            code.extend([
                W::LocalGet(0),
                W::Call(format),
                W::Call(concat::word(" + ", linker)),
            ]);
            parts += 2;
        }
        code.extend([W::LocalGet(1), W::Call(format)]);
        parts += 2;
    }
    let suffix = if matches!(range, Range::Index) {
        " out of bounds for length "
    } else {
        ") out of bounds for length "
    };
    let message = length + 1;
    code.extend([
        W::Call(concat::word(suffix, linker)),
        W::LocalGet(length),
        W::Call(format),
        W::Call(linker.concatenate_strings(parts)),
        W::LocalSet(message),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IndexOutOfBoundsException),
        W::LocalGet(message),
        code,
    );
    code.extend([W::End, W::LocalGet(0)]);
    Ok(vec![PAYLOAD])
}
