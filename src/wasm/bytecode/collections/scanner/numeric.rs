//! Numeric token validation and conversion using Java wrapper parsers.
use super::*;
use crate::wasm::bytecode::{boxing::Primitive, crypto};

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Byte,
    Short,
    Int,
    Long,
    Float,
    Double,
    BigInteger,
    BigDecimal,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Number {
    pub(super) kind: Kind,
    pub(super) consume: bool,
    pub(super) explicit: bool,
}

pub(super) fn reset<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    set_field(class, RADIX, code, |code| code.push(W::I32Const(10)));
    set_field(class, LOCALE, code, |code| {
        code.push(W::Call(linker.format_locale()))
    });
    set_field(class, SYMBOLS, code, |code| code.push(W::RefNull(NULL_REF)));
}

pub(super) fn check_radix<R: Read + Seek>(
    class: u32,
    setting: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    // Java 8 builds a digit alphabet using substring(0, radix).
    let legacy = !setting && linker.classes.target_release() == 8;
    let (error, prefix) = if legacy {
        (
            Builtin::StringIndexOutOfBoundsException,
            "String index out of range: ",
        )
    } else {
        (Builtin::IllegalArgumentException, "radix:")
    };
    code.extend([
        W::LocalGet(1),
        W::I32Const(if legacy { 0 } else { 2 }),
        W::I32LtS,
        W::LocalGet(1),
        W::I32Const(36),
        W::I32GtS,
        W::I32Or,
        W::If(BlockType::Empty),
        W::Call(word(prefix, linker)),
        W::LocalGet(1),
        W::Call(static_call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "toString",
            "(I)Ljava/lang/String;",
            linker,
        )?),
        W::Call(linker.concatenate_strings(2)),
        W::LocalSet(0),
    ]);
    exceptions::throw_new_with_message(linker.exception(error), W::LocalGet(0), code);
    code.push(W::End);
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    number: Number,
    class: u32,
    begin: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let input = begin + 3;
    let normalized = input + 1;
    let result = normalized + 1;
    let symbols = Builtin::Text(text::Class::DecimalSymbols);
    field(class, SYMBOLS, 0, code);
    code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    let factory = static_call(
        class,
        symbols,
        "getInstance",
        "(Ljava/util/Locale;)Ljava/text/DecimalFormatSymbols;",
        linker,
    )?;
    set_field(class, SYMBOLS, code, |code| {
        field(class, LOCALE, 0, code);
        code.push(W::Call(factory));
    });
    code.push(W::End);
    field(class, SOURCE, 0, code);
    code.extend([
        W::LocalGet(begin),
        W::LocalGet(begin + 1),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(II)Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(input),
    ]);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    code.extend(standard::text(input, string, chars));
    let radix = |code: &mut Vec<W<'static>>| {
        if number.explicit {
            code.push(W::LocalGet(1));
        } else {
            field(class, RADIX, 0, code);
        }
    };
    match number.kind {
        Kind::Float | Kind::Double => code.push(W::I32Const(-1)),
        Kind::BigDecimal => code.push(W::I32Const(0)),
        _ if number.explicit && linker.classes.target_release() == 8 => {
            code.extend([W::I32Const(1)]);
            // Radix zero must not select decimal mode.
            code.extend([W::LocalGet(1), W::LocalGet(1), W::I32Eqz, W::Select]);
        }
        _ => radix(code),
    }
    let kind = match number.kind {
        Kind::Float | Kind::Double => abi::SCANNER_FLOAT,
        Kind::BigDecimal => abi::SCANNER_DECIMAL,
        _ => abi::SCANNER_INTEGER,
    };
    for name in ["getDecimalSeparator", "getGroupingSeparator"] {
        field(class, SYMBOLS, 0, code);
        code.push(W::Call(virtual_call(symbols, name, "()C", linker)?));
        if name == "getDecimalSeparator" {
            code.push(W::LocalTee(result + 1));
        }
    }
    code.extend([
        W::Call(linker.import(Import::ScannerNumber)),
        W::LocalTee(normalized),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    set_field(class, PLAIN_KIND, code, |code| code.push(W::I32Const(0)));
    if number.consume {
        set_field(class, POSITION, code, |code| code.push(W::LocalGet(begin)));
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::InputMismatchException),
        ));
    } else {
        code.extend([W::I32Const(0), W::Return]);
    }
    code.push(W::End);
    set_field(class, PLAIN_KIND, code, |code| {
        code.extend([
            W::LocalGet(result + 1),
            W::I32Const(8),
            W::I32Shl,
            W::I32Const(kind),
            W::I32Or,
        ]);
    });
    code.extend([
        W::LocalGet(normalized),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(input),
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(code);
    let primitive = match number.kind {
        Kind::Byte => Some((
            Primitive::Byte,
            "parseByte",
            "(Ljava/lang/String;I)B",
            ValType::I32,
        )),
        Kind::Short => Some((
            Primitive::Short,
            "parseShort",
            "(Ljava/lang/String;I)S",
            ValType::I32,
        )),
        Kind::Int => Some((
            Primitive::Int,
            "parseInt",
            "(Ljava/lang/String;I)I",
            ValType::I32,
        )),
        Kind::Long => Some((
            Primitive::Long,
            "parseLong",
            "(Ljava/lang/String;I)J",
            ValType::I64,
        )),
        Kind::Float => Some((
            Primitive::Float,
            "parseFloat",
            "(Ljava/lang/String;)F",
            ValType::F32,
        )),
        Kind::Double => Some((
            Primitive::Double,
            "parseDouble",
            "(Ljava/lang/String;)D",
            ValType::F64,
        )),
        _ => None,
    };
    let ty = if let Some((wrapper, name, desc, ty)) = primitive {
        code.push(W::LocalGet(input));
        if !matches!(number.kind, Kind::Float | Kind::Double) {
            radix(code);
        }
        code.extend([
            W::Call(static_call(
                class,
                Builtin::Wrapper(wrapper),
                name,
                desc,
                linker,
            )?),
            W::LocalSet(result),
        ]);
        ty
    } else {
        let integer = matches!(number.kind, Kind::BigInteger);
        let (owner, desc) = if integer {
            (
                Builtin::Crypto(crypto::Class::BigInteger),
                "(Ljava/lang/String;I)V",
            )
        } else {
            (
                Builtin::Crypto(crypto::Class::BigDecimal),
                "(Ljava/lang/String;)V",
            )
        };
        let instance = linker.builtin_instance(owner);
        let ctor = linker
            .construct(
                class,
                &MethodRef {
                    class: owner.name().into(),
                    name: "<init>".into(),
                    descriptor: desc.into(),
                },
                instance,
                instance,
            )?
            .expect("numeric constructor");
        code.extend([
            W::StructNewDefault(instance),
            W::LocalTee(result),
            W::LocalGet(input),
        ]);
        if integer {
            radix(code);
        }
        code.push(W::Call(ctor));
        PAYLOAD
    };
    code.push(W::Br(2));
    exceptions::close_catch(code);
    let nfe = linker.exception(Builtin::NumberFormatException);
    code.extend([
        W::LocalTee(input),
        W::RefTestNonNull(wasm_encoder::HeapType::Concrete(nfe)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(input),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    if number.consume {
        set_field(class, POSITION, code, |code| code.push(W::LocalGet(begin)));
        code.extend([
            W::LocalGet(input),
            W::Call(virtual_call(
                Builtin::Throwable,
                "getMessage",
                STRING,
                linker,
            )?),
            W::LocalSet(input),
        ]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::InputMismatchException),
            W::LocalGet(input),
            code,
        );
    } else {
        code.extend([W::I32Const(0), W::Return]);
    }
    code.push(W::End);
    code.push(if number.consume {
        W::LocalGet(result)
    } else {
        W::I32Const(1)
    });
    Ok(vec![
        PAYLOAD,
        ValType::Ref(RefType::ARRAYREF),
        ty,
        ValType::I32,
    ])
}
