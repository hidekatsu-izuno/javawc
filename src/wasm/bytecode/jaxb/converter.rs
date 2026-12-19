//! XML Schema lexical conversions and per-runtime converter installation.
use super::{Class, Class::*, Op, adapters};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{
        boxing::Primitive,
        calendar, collections,
        concat::word,
        crypto, datatype,
        documents::{Class as D, nonnull, virtual_call},
        exceptions::{self, Builtin, PAYLOAD},
        instant::static_call,
        link::{Linker, NULL_REF},
    },
};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const I: ValType = ValType::I32;
const STR: Builtin = Builtin::String;
const ILLEGAL: Builtin = Builtin::IllegalArgumentException;
const STRING: &str = "()Ljava/lang/String;";
runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Op;
    (DatatypeConverter,"setDatatypeConverter","(Ljakarta/xml/bind/DatatypeConverterInterface;)V")=>Op::Converter,
    (DatatypeConverter | DatatypeConverterInterface,"parseString" | "parseAnySimpleType" | "printString" | "printAnySimpleType","(Ljava/lang/String;)Ljava/lang/String;")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"parseInteger","(Ljava/lang/String;)Ljava/math/BigInteger;")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"parseInt" | "parseUnsignedShort","(Ljava/lang/String;)I")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"parseLong" | "parseUnsignedInt","(Ljava/lang/String;)J")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"parseShort","(Ljava/lang/String;)S")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"parseDecimal","(Ljava/lang/String;)Ljava/math/BigDecimal;")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"parseFloat","(Ljava/lang/String;)F")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"parseDouble","(Ljava/lang/String;)D")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"parseBoolean","(Ljava/lang/String;)Z")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"parseByte","(Ljava/lang/String;)B")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"parseQName","(Ljava/lang/String;Ljavax/xml/namespace/NamespaceContext;)Ljavax/xml/namespace/QName;")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"parseDateTime" | "parseTime" | "parseDate","(Ljava/lang/String;)Ljava/util/Calendar;")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"parseBase64Binary" | "parseHexBinary","(Ljava/lang/String;)[B")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"printInteger","(Ljava/math/BigInteger;)Ljava/lang/String;")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"printInt" | "printUnsignedShort","(I)Ljava/lang/String;")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"printLong" | "printUnsignedInt","(J)Ljava/lang/String;")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"printShort","(S)Ljava/lang/String;")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"printDecimal","(Ljava/math/BigDecimal;)Ljava/lang/String;")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"printFloat","(F)Ljava/lang/String;")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"printDouble","(D)Ljava/lang/String;")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"printBoolean","(Z)Ljava/lang/String;")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"printByte","(B)Ljava/lang/String;")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"printQName","(Ljavax/xml/namespace/QName;Ljavax/xml/namespace/NamespaceContext;)Ljava/lang/String;")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"printDateTime" | "printTime" | "printDate","(Ljava/util/Calendar;)Ljava/lang/String;")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
    (DatatypeConverter | DatatypeConverterInterface,"printBase64Binary" | "printHexBinary","([B)Ljava/lang/String;")=>if class==DatatypeConverter {Op::Converter} else {Op::Abstract},
}
pub(super) fn require<R: Read + Seek>(
    slot: u32,
    message: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([W::LocalGet(slot), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(l.exception(ILLEGAL), W::Call(word(message, l)), c);
    c.push(W::End);
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    m: &MethodRef,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let name = m.name.as_str();
    let (provider, initialized) = l.jaxb_converter();
    if name == "setDatatypeConverter" {
        require(
            0,
            "The DatatypeConverterInterface parameter must not be null",
            l,
            c,
        );
        c.extend([
            W::GlobalGet(initialized),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::GlobalSet(provider),
            W::I32Const(1),
            W::GlobalSet(initialized),
            W::End,
        ]);
        return Ok(vec![]);
    }
    // The first call locks in the default converter even if conversion fails.
    c.extend([
        W::I32Const(1),
        W::GlobalSet(initialized),
        W::GlobalGet(provider),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::GlobalGet(provider),
        W::LocalGet(0),
    ]);
    if name.ends_with("QName") {
        c.push(W::LocalGet(1));
    }
    c.extend([
        W::Call(virtual_call(
            Builtin::Jaxb(DatatypeConverterInterface),
            name,
            &m.descriptor,
            l,
        )?),
        W::Return,
        W::End,
    ]);
    let kind = &name[5..];
    let parse = name.starts_with("parse");
    match kind {
        "String" | "AnySimpleType" => c.push(W::LocalGet(0)),
        "Base64Binary" | "HexBinary" => return adapters::emit(class, m, l, c),
        "QName" => return qname(class, parse, l, c),
        "Date" | "Time" | "DateTime" => return date(class, kind, parse, l, c),
        "Int" | "Byte" | "Short" | "UnsignedShort" if parse => return integer(kind, l, c),
        "Boolean" if parse => return boolean(l, c),
        "Double" | "Float" => return floating(class, kind, parse, l, c),
        "Decimal" | "Integer" => {
            let decimal = kind == "Decimal";
            let ty = Builtin::Crypto(if decimal {
                crypto::Class::BigDecimal
            } else {
                crypto::Class::BigInteger
            });
            if parse {
                trim(0, l, c)?;
                if decimal {
                    c.extend([
                        W::LocalGet(0),
                        W::Call(virtual_call(STR, "isEmpty", "()Z", l)?),
                        W::If(BlockType::Empty),
                        W::RefNull(NULL_REF),
                        W::Return,
                        W::End,
                    ]);
                }
                let (id, init) = collections::constructor(class, ty, "(Ljava/lang/String;)V", l)?;
                c.extend([
                    W::StructNewDefault(id),
                    W::LocalTee(4),
                    W::LocalGet(0),
                    W::Call(init),
                    W::LocalGet(4),
                ]);
                return Ok(vec![I, I, I, PAYLOAD]);
            }
            require(0, "val is null", l, c);
            c.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    ty,
                    if decimal { "toPlainString" } else { "toString" },
                    STRING,
                    l,
                )?),
            ]);
        }
        "Long" | "UnsignedInt" if parse => {
            trim(0, l, c)?;
            c.extend([
                W::LocalGet(0),
                W::Call(static_call(
                    class,
                    Builtin::Wrapper(Primitive::Long),
                    "parseLong",
                    "(Ljava/lang/String;)J",
                    l,
                )?),
            ]);
            return Ok(vec![I; 3]);
        }
        _ => {
            let desc = match kind {
                "Long" | "UnsignedInt" => "(J)Ljava/lang/String;",
                "Boolean" => "(Z)Ljava/lang/String;",
                _ => "(I)Ljava/lang/String;",
            };
            c.extend([
                W::LocalGet(0),
                W::Call(static_call(class, STR, "valueOf", desc, l)?),
            ]);
        }
    }
    Ok(vec![])
}

// XML whitespace is exactly TAB, LF, CR and SPACE. Local 0 is replaced
// with the trimmed substring. Locals 1..3 hold start, end and character.
fn trim<R: Read + Seek>(base: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    nonnull(0, l, c);
    let at = virtual_call(STR, "charAt", "(I)C", l)?;
    c.extend([
        W::I32Const(0),
        W::LocalSet(base + 1),
        W::LocalGet(0),
        W::Call(virtual_call(STR, "length", "()I", l)?),
        W::LocalSet(base + 2),
    ]);
    for (index, delta) in [(base + 1, 1), (base + 2, -1)] {
        c.extend([
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(base + 1),
            W::LocalGet(base + 2),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(0),
            W::LocalGet(index),
        ]);
        if index == base + 2 {
            c.extend([W::I32Const(1), W::I32Sub]);
        }
        c.extend([W::Call(at), W::LocalSet(base + 3)]);
        adapters::whitespace(base + 3, true, c);
        c.extend([
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(index),
            W::I32Const(delta),
            W::I32Add,
            W::LocalSet(index),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(0),
        W::LocalGet(base + 1),
        W::LocalGet(base + 2),
        W::Call(virtual_call(STR, "substring", "(II)Ljava/lang/String;", l)?),
        W::LocalSet(0),
    ]);
    Ok(())
}

fn integer<R: Read + Seek>(
    kind: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    nonnull(0, l, c);
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(STR, "length", "()I", l)?),
        W::LocalSet(1),
        W::I32Const(1),
        W::LocalSet(2),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(3),
        W::LocalGet(1),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(0),
        W::LocalGet(3),
        W::Call(virtual_call(STR, "charAt", "(I)C", l)?),
        W::LocalSet(4),
        W::LocalGet(3),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(3),
    ]);
    adapters::whitespace(4, true, c);
    c.extend([
        W::BrIf(0),
        W::LocalGet(4),
        W::I32Const(43),
        W::I32Eq,
        W::BrIf(0),
        W::LocalGet(4),
        W::I32Const(45),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::I32Const(-1),
        W::LocalSet(2),
        W::Br(1),
        W::End,
        W::LocalGet(4),
        W::I32Const(48),
        W::I32Sub,
        W::LocalTee(4),
        W::I32Const(9),
        W::I32GtU,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_detail(
        l.exception(Builtin::NumberFormatException),
        [
            W::Call(word("Not a number: ", l)),
            W::LocalGet(0),
            W::Call(l.concatenate_strings(2)),
        ],
        c,
    );
    c.extend([
        W::End,
        W::LocalGet(5),
        W::I32Const(10),
        W::I32Mul,
        W::LocalGet(4),
        W::I32Add,
        W::LocalSet(5),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(2),
        W::LocalGet(5),
        W::I32Mul,
    ]);
    match kind {
        "Short" => c.push(W::I32Extend16S),
        "Byte" => c.push(W::I32Extend8S),
        _ => (),
    }
    Ok(vec![I; 5])
}

fn boolean<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<Vec<ValType>> {
    require(0, "String \"null\" is not valid boolean value.", l, c);
    c.extend([W::LocalGet(0), W::LocalSet(4)]);
    trim(0, l, c)?;
    let eq = virtual_call(STR, "equals", "(Ljava/lang/Object;)Z", l)?;
    for (text, val) in [("true", 1), ("1", 1), ("false", 0), ("0", 0)] {
        c.extend([
            W::LocalGet(0),
            W::Call(word(text, l)),
            W::Call(eq),
            W::If(BlockType::Empty),
            W::I32Const(val),
            W::Return,
            W::End,
        ]);
    }
    // The API consumes a single unrecognized initial character as false.
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(STR, "length", "()I", l)?),
        W::I32Const(1),
        W::I32LeU,
        W::LocalGet(4),
        W::Call(virtual_call(STR, "isEmpty", "()Z", l)?),
        W::I32Eqz,
        W::I32And,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
    ]);
    exceptions::throw_new_with_detail(
        l.exception(ILLEGAL),
        [
            W::Call(word("String \"", l)),
            W::LocalGet(4),
            W::Call(word("\" is not valid boolean value.", l)),
            W::Call(l.concatenate_strings(3)),
        ],
        c,
    );
    Ok(vec![I, I, I, PAYLOAD])
}

fn floating<R: Read + Seek>(
    class: u32,
    kind: &str,
    parse: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let float = kind == "Float";
    if parse {
        trim(0, l, c)?;
    }
    for (text, val) in [
        ("INF", f64::INFINITY),
        ("-INF", f64::NEG_INFINITY),
        ("NaN", f64::NAN),
    ] {
        let constant = if float {
            W::F32Const((val as f32).into())
        } else {
            W::F64Const(val.into())
        };
        if parse {
            c.extend([
                W::LocalGet(0),
                W::Call(word(text, l)),
                W::Call(virtual_call(STR, "equals", "(Ljava/lang/Object;)Z", l)?),
                W::If(BlockType::Empty),
                constant,
                W::Return,
                W::End,
            ]);
        } else if !val.is_nan() {
            c.extend([
                W::LocalGet(0),
                constant,
                if float { W::F32Eq } else { W::F64Eq },
                W::If(BlockType::Empty),
                W::Call(word(text, l)),
                W::Return,
                W::End,
            ]);
        }
    }
    if parse {
        c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(STR, "isEmpty", "()Z", l)?),
            W::If(BlockType::Empty),
        ]);
        c.extend(exceptions::throw_new(
            l.exception(Builtin::NumberFormatException),
        ));
        c.push(W::End);
        for last in [false, true] {
            c.push(W::LocalGet(0));
            if last {
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(STR, "length", "()I", l)?),
                    W::I32Const(1),
                    W::I32Sub,
                ]);
            } else {
                c.push(W::I32Const(0));
            }
            c.extend([
                W::Call(virtual_call(STR, "charAt", "(I)C", l)?),
                W::LocalTee(3),
                W::I32Const(48),
                W::I32Sub,
                W::I32Const(10),
                W::I32LtU,
            ]);
            for v in [43, 45, 46] {
                c.extend([W::LocalGet(3), W::I32Const(v), W::I32Eq, W::I32Or]);
            }
            c.extend([W::I32Eqz, W::If(BlockType::Empty)]);
            c.extend(exceptions::throw_new(
                l.exception(Builtin::NumberFormatException),
            ));
            c.push(W::End);
        }
        let (p, name, desc) = if float {
            (Primitive::Float, "parseFloat", "(Ljava/lang/String;)F")
        } else {
            (Primitive::Double, "parseDouble", "(Ljava/lang/String;)D")
        };
        c.extend([
            W::LocalGet(0),
            W::Call(static_call(class, Builtin::Wrapper(p), name, desc, l)?),
        ]);
        Ok(vec![I; 3])
    } else {
        c.extend([
            W::LocalGet(0),
            W::Call(static_call(
                class,
                STR,
                "valueOf",
                if float {
                    "(F)Ljava/lang/String;"
                } else {
                    "(D)Ljava/lang/String;"
                },
                l,
            )?),
        ]);
        Ok(vec![])
    }
}

fn qname<R: Read + Seek>(
    class: u32,
    parse: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const Q: Builtin = Builtin::Document(D::XmlQualifiedName);
    const NS: Builtin = Builtin::Document(D::XmlNamespaceContext);
    const LOOKUP: &str = "(Ljava/lang/String;)Ljava/lang/String;";
    let empty = virtual_call(STR, "isEmpty", "()Z", l)?;
    if !parse {
        nonnull(0, l, c);
        nonnull(1, l, c);
        c.extend([
            W::LocalGet(1),
            W::LocalGet(0),
            W::Call(virtual_call(Q, "getNamespaceURI", STRING, l)?),
            W::Call(virtual_call(NS, "getPrefix", LOOKUP, l)?),
            W::LocalSet(2),
            W::LocalGet(0),
            W::Call(virtual_call(Q, "getLocalPart", STRING, l)?),
            W::LocalSet(3),
            W::LocalGet(2),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(3),
            W::Return,
            W::End,
            W::LocalGet(2),
            W::Call(empty),
            W::If(BlockType::Empty),
            W::LocalGet(3),
            W::Return,
            W::End,
            W::LocalGet(2),
            W::Call(word(":", l)),
            W::LocalGet(3),
            W::Call(l.concatenate_strings(3)),
        ]);
        return Ok(vec![PAYLOAD; 2]);
    }
    trim(1, l, c)?;
    c.extend([W::LocalGet(0), W::Call(empty), W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(l.exception(ILLEGAL), W::Call(word("input is empty", l)), c);
    c.push(W::End);
    nonnull(1, l, c);
    let (id, init) = collections::constructor(
        class,
        Q,
        "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
        l,
    )?;
    c.extend([
        W::LocalGet(0),
        W::I32Const(58),
        W::I32Const(1),
        W::Call(virtual_call(STR, "indexOf", "(II)I", l)?),
        W::LocalTee(2),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::Call(word("", l)),
        W::LocalSet(5),
        W::Else,
        W::LocalGet(0),
        W::I32Const(0),
        W::LocalGet(2),
        W::Call(virtual_call(STR, "substring", "(II)Ljava/lang/String;", l)?),
        W::LocalSet(5),
        W::LocalGet(0),
        W::LocalGet(2),
        W::I32Const(1),
        W::I32Add,
        W::Call(virtual_call(STR, "substring", "(I)Ljava/lang/String;", l)?),
        W::LocalSet(0),
        W::End,
        W::LocalGet(1),
        W::LocalGet(5),
        W::Call(virtual_call(NS, "getNamespaceURI", LOOKUP, l)?),
        W::LocalSet(6),
        W::LocalGet(2),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::LocalGet(6),
        W::RefIsNull,
        W::If(BlockType::Result(I)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(6),
        W::Call(empty),
        W::End,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_detail(
        l.exception(ILLEGAL),
        [
            W::Call(word("prefix ", l)),
            W::LocalGet(5),
            W::Call(word(" is not bound to a namespace", l)),
            W::Call(l.concatenate_strings(3)),
        ],
        c,
    );
    c.extend([
        W::End,
        W::End,
        W::StructNewDefault(id),
        W::LocalTee(1),
        W::LocalGet(6),
        W::LocalGet(0),
        W::LocalGet(5),
        W::Call(init),
        W::LocalGet(1),
    ]);
    Ok(vec![I, I, I, PAYLOAD, PAYLOAD])
}

fn date<R: Read + Seek>(
    class: u32,
    kind: &str,
    parse: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const FACTORY: Builtin = Builtin::Datatype(datatype::Class::Factory);
    const XML: Builtin = Builtin::Datatype(datatype::Class::Calendar);
    if parse && kind == "DateTime" {
        trim(0, l, c)?;
    }
    if !parse {
        require(0, "val is null", l, c);
    }
    c.push(W::Call(static_call(
        class,
        FACTORY,
        "newInstance",
        "()Ljavax/xml/datatype/DatatypeFactory;",
        l,
    )?));
    if parse {
        c.extend([
            W::LocalGet(0),
            W::Call(virtual_call(
                FACTORY,
                "newXMLGregorianCalendar",
                "(Ljava/lang/String;)Ljavax/xml/datatype/XMLGregorianCalendar;",
                l,
            )?),
            W::Call(virtual_call(
                XML,
                "toGregorianCalendar",
                "()Ljava/util/GregorianCalendar;",
                l,
            )?),
        ]);
        return Ok(if kind == "DateTime" {
            vec![I; 3]
        } else {
            vec![]
        });
    }
    // Calendar uses a zero-based month and zone offsets in milliseconds.
    // An absent fraction is distinct from a printed .000 in JAXB.
    let field = virtual_call(
        Builtin::Calendar(calendar::Class::Calendar),
        "get",
        "(I)I",
        l,
    )?;
    for key in [1, 2, 5, 11, 12, 13, 14] {
        if (kind == "Time" && key < 11) || (kind == "Date" && key >= 11) {
            c.push(W::I32Const(i32::MIN));
            continue;
        }
        c.extend([W::LocalGet(0), W::I32Const(key), W::Call(field)]);
        match key {
            1 => c.extend([
                W::LocalGet(0),
                W::I32Const(0),
                W::Call(field),
                W::If(BlockType::Result(I)),
                W::I32Const(1),
                W::Else,
                W::I32Const(-1),
                W::End,
                W::I32Mul,
            ]),
            2 => c.extend([W::I32Const(1), W::I32Add]),
            14 => c.extend([
                W::LocalTee(1),
                W::I32Const(i32::MIN),
                W::LocalGet(1),
                W::Select,
            ]),
            _ => (),
        }
    }
    c.extend([
        W::LocalGet(0),
        W::I32Const(15),
        W::Call(field),
        W::LocalGet(0),
        W::I32Const(16),
        W::Call(field),
        W::I32Add,
        W::I32Const(60000),
        W::I32DivS,
        W::Call(virtual_call(
            FACTORY,
            "newXMLGregorianCalendar",
            "(IIIIIIII)Ljavax/xml/datatype/XMLGregorianCalendar;",
            l,
        )?),
        W::Call(virtual_call(XML, "toXMLFormat", STRING, l)?),
    ]);
    Ok(vec![I])
}
