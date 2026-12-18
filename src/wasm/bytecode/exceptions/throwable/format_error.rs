use super::*;
use crate::wasm::bytecode::{
    documents::nonnull,
    instant::static_call,
    standard::formatter::{ERROR_DETAIL, ERROR_NUMBER},
};

pub(super) const CONVERSION: &str = "(CLjava/lang/Class;)V";
pub(super) const MISMATCH: &str = "(Ljava/lang/String;C)V";

pub(super) fn constructor(kind: FormatKind, descriptor: &str) -> Option<Constructor> {
    use FormatKind::*;
    let expected = match kind {
        Format => EMPTY,
        IllegalConversion => CONVERSION,
        FlagMismatch => MISMATCH,
        IllegalCodePoint | IllegalWidth | IllegalPrecision | ArgumentIndex => "(I)V",
        _ => MESSAGE,
    };
    (descriptor == expected).then_some(Constructor {
        message: if kind == Format {
            Message::Absent
        } else {
            Message::Format(kind)
        },
        cause: None,
        locks_cause: false,
        options: false,
        requires_cause: false,
        access: if matches!(kind, Format | ArgumentIndex) {
            0
        } else {
            PUBLIC
        },
    })
}

// Use the same two payload slots as failures emitted by Formatter.
pub(super) fn initialize<R: Read + Seek>(
    kind: FormatKind,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use FormatKind::*;
    let class = linker.classes.load_builtin(Builtin::FormatError(kind));
    let (number, detail) = match kind {
        Format => unreachable!(),
        IllegalConversion => (Some(1), Some(2)),
        FlagMismatch => (Some(2), Some(1)),
        IllegalCodePoint | IllegalWidth | IllegalPrecision | ArgumentIndex => (Some(1), None),
        _ => (None, Some(1)),
    };
    if let Some(local) = detail {
        nonnull(local, linker, code);
        receiver(class, code);
        code.extend([W::LocalGet(local), set_field(class, ERROR_DETAIL)]);
    }
    if let Some(local) = number {
        receiver(class, code);
        code.extend([W::LocalGet(local), set_field(class, ERROR_NUMBER)]);
    }
    match kind {
        Format => unreachable!(),
        MissingWidth => code.push(W::LocalGet(1)),
        UnknownFlags => code.extend([
            W::Call(concat::word("Flags = ", linker)),
            W::LocalGet(1),
            W::Call(linker.concatenate_strings(2)),
        ]),
        UnknownConversion | DuplicateFlags | IllegalFlags | MissingArgument => {
            let prefix = match kind {
                UnknownConversion => "Conversion = '",
                MissingArgument => "Format specifier '",
                _ => "Flags = '",
            };
            code.extend([
                W::Call(concat::word(prefix, linker)),
                W::LocalGet(1),
                W::Call(concat::word("'", linker)),
                W::Call(linker.concatenate_strings(3)),
            ]);
        }
        IllegalConversion | FlagMismatch => {
            if kind == FlagMismatch {
                code.push(W::Call(concat::word("Conversion = ", linker)));
            }
            let string = linker.runtime_string();
            let chars = linker.classes.load("[C")?;
            concat::argument_chars(
                Argument::Primitive(Primitive::Char),
                number.unwrap(),
                string,
                chars,
                linker,
                code,
            )?;
            code.push(W::StructNew(string));
            if kind == FlagMismatch {
                code.extend([
                    W::Call(concat::word(", Flags = ", linker)),
                    W::LocalGet(1),
                    W::Call(linker.concatenate_strings(4)),
                ]);
            } else {
                code.extend([
                    W::Call(concat::word(" != ", linker)),
                    W::LocalGet(2),
                    W::Call(virtual_method(
                        class,
                        Builtin::Class,
                        "getName",
                        GET_MESSAGE,
                        linker,
                    )?),
                    W::Call(linker.concatenate_strings(3)),
                ]);
            }
        }
        IllegalCodePoint | IllegalWidth | IllegalPrecision | ArgumentIndex => {
            if kind == ArgumentIndex {
                code.extend([
                    W::LocalGet(1),
                    W::I32Const(i32::MIN),
                    W::I32Eq,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::Call(concat::word(
                        "Format argument index: (not representable as int)",
                        linker,
                    )),
                    W::Else,
                    W::Call(concat::word("Illegal format argument index = ", linker)),
                ]);
            } else if kind == IllegalCodePoint {
                code.push(W::Call(concat::word("Code point = 0x", linker)));
            }
            let name = if kind == IllegalCodePoint {
                "toHexString"
            } else {
                "toString"
            };
            code.extend([
                W::LocalGet(1),
                W::Call(static_call(
                    class,
                    Builtin::Wrapper(Primitive::Int),
                    name,
                    "(I)Ljava/lang/String;",
                    linker,
                )?),
            ]);
            if matches!(kind, ArgumentIndex | IllegalCodePoint) {
                code.push(W::Call(linker.concatenate_strings(2)));
            }
            if kind == ArgumentIndex {
                code.push(W::End);
            }
        }
    }
    Ok(())
}
