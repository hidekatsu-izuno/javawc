//! Java numeric formatter objects over the shared decimal pattern engine.

use super::*;
use crate::wasm::bytecode::instant::static_call;

pub(super) const FIELDS: &[ValType] = &[EXTERN, EXTERN];
const PATTERN: u32 = 0;
const SYMBOLS: u32 = 1;
const SYMBOLS_GET: &str = "()Ljava/text/DecimalFormatSymbols;";
const SYMBOLS_SET: &str = "(Ljava/text/DecimalFormatSymbols;)V";
const LONG_BUFFER: &str =
    "(JLjava/lang/StringBuffer;Ljava/text/FieldPosition;)Ljava/lang/StringBuffer;";
const DOUBLE_BUFFER: &str =
    "(DLjava/lang/StringBuffer;Ljava/text/FieldPosition;)Ljava/lang/StringBuffer;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Base,
    Abstract,
    Init(u32),
    Apply,
    Symbols(bool),
    One(bool),
    Render(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (NumberFormat, "<init>", "()V") => Self::Base,
        (NumberFormat, "format", "(J)Ljava/lang/String;" | "(D)Ljava/lang/String;") =>
            Self::One(descriptor.starts_with("(D")),
        (NumberFormat, "format", LONG_BUFFER | DOUBLE_BUFFER) => Self::Abstract,
        (DecimalFormat, "<init>", "()V") => Self::Init(0),
        (DecimalFormat, "<init>", "(Ljava/lang/String;)V") => Self::Init(1),
        (DecimalFormat, "<init>", "(Ljava/lang/String;Ljava/text/DecimalFormatSymbols;)V") => Self::Init(2),
        (DecimalFormat, "applyPattern", "(Ljava/lang/String;)V") => Self::Apply,
        (DecimalFormat, "getDecimalFormatSymbols", SYMBOLS_GET) => Self::Symbols(false),
        (DecimalFormat, "setDecimalFormatSymbols", SYMBOLS_SET) => Self::Symbols(true),
        (DecimalFormat, "format", LONG_BUFFER | DOUBLE_BUFFER) => Self::Render(descriptor == DOUBLE_BUFFER),
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Base => PROTECTED,
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::One(_) => PUBLIC | FINAL,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Base => {}
            Self::Abstract => code.push(W::Unreachable),
            Self::Init(args) => return compile(class, args, false, linker, code),
            Self::Apply => return compile(class, 1, true, linker, code),
            Self::Symbols(set) => {
                let symbols = linker.builtin_instance(DecimalSymbols.builtin());
                if set {
                    nonnull(1, linker, code);
                    code.extend([W::LocalGet(0), cast(class)]);
                    read(symbols, 1, 0, code);
                } else {
                    read(class, 0, SYMBOLS, code);
                }
                code.extend([
                    W::RefAsNonNull,
                    W::Call(linker.import(Import::DecimalSymbolsClone)),
                ]);
                code.push(if set {
                    write(class, SYMBOLS)
                } else {
                    W::StructNew(symbols)
                });
            }
            Self::One(double) => {
                let buffer = linker.builtin_instance(Builtin::StringBuffer);
                let position = linker.builtin_instance(FieldPosition.builtin());
                let init = constructor(class, Builtin::StringBuffer, buffer, "()V", linker)?;
                let format = virtual_call(
                    NumberFormat.builtin(),
                    "format",
                    if double { DOUBLE_BUFFER } else { LONG_BUFFER },
                    linker,
                )?;
                let finish = virtual_call(Builtin::StringBuffer, "toString", STRING, linker)?;
                code.extend([
                    W::StructNewDefault(buffer),
                    W::LocalTee(2),
                    W::Call(init),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::StructNewDefault(position),
                    W::Call(format),
                    W::Call(finish),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Render(double) => {
                nonnull(2, linker, code);
                nonnull(3, linker, code);
                let chars = linker.classes.load("[C")?;
                code.push(W::LocalGet(2));
                read(class, 0, PATTERN, code);
                code.push(W::RefAsNonNull);
                read(class, 0, SYMBOLS, code);
                code.push(W::RefAsNonNull);
                code.extend([W::I32Const(0), W::ArrayNewDefault(chars), W::LocalGet(1)]);
                if double {
                    code.push(W::I64ReinterpretF64);
                }
                let append = virtual_call(
                    Builtin::StringBuffer,
                    "append",
                    "(Ljava/lang/String;)Ljava/lang/StringBuffer;",
                    linker,
                )?;
                code.extend([
                    W::I32Const(i32::from(double)),
                    W::Call(linker.import(Import::DecimalFormatRender)),
                    W::StructNew(linker.runtime_string()),
                    W::Call(append),
                ]);
            }
        }
        Ok(vec![])
    }
}

fn compile<R: Read + Seek>(
    class: u32,
    parameters: u32,
    replace: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (symbols, pattern, error) = (parameters + 1, parameters + 2, parameters + 3);
    let symbol_type = linker.classes.load_builtin(DecimalSymbols.builtin());
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    if parameters != 0 {
        nonnull(1, linker, code);
    }
    if replace {
        read(class, 0, SYMBOLS, code);
    } else if parameters == 2 {
        nonnull(2, linker, code);
        read(symbol_type, 2, 0, code);
        code.extend([
            W::RefAsNonNull,
            W::Call(linker.import(Import::DecimalSymbolsClone)),
        ]);
    } else {
        let create = static_call(
            class,
            DecimalSymbols.builtin(),
            "getInstance",
            SYMBOLS_GET,
            linker,
        )?;
        code.extend([
            W::Call(create),
            cast(symbol_type),
            W::StructGet {
                struct_type_index: symbol_type,
                field_index: 0,
            },
        ]);
    }
    code.push(W::LocalSet(symbols));
    if parameters == 0 {
        code.extend([W::I32Const(0), W::ArrayNewDefault(chars)]);
    } else {
        code.extend(standard::text(1, string, chars));
    }
    code.extend([
        W::LocalGet(symbols),
        W::RefAsNonNull,
        W::I32Const(i32::from(parameters == 0)),
        W::Call(linker.import(Import::DecimalFormatCompile)),
        W::LocalSet(error),
        W::LocalTee(pattern),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(error),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(error),
    ]);
    throw_message(
        Builtin::IllegalArgumentException,
        W::LocalGet(error),
        linker,
        code,
    );
    code.push(W::End);
    put(class, 0, PATTERN, W::LocalGet(pattern), code);
    if !replace {
        put(class, 0, SYMBOLS, W::LocalGet(symbols), code);
    }
    Ok(vec![EXTERN, EXTERN, PAYLOAD])
}
