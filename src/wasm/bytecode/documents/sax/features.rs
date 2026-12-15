//! Compile access to the factory and reader's SAX feature settings.

use super::*;

const PREFIX_EXPLICIT: i32 = 16;
const SCHEMA_VALIDATION: &str = "http://apache.org/xml/features/validation/schema";
const FEATURES: [(&str, i32); 4] = [
    ("http://xml.org/sax/features/namespaces", abi::NAMESPACES),
    (
        "http://xml.org/sax/features/namespace-prefixes",
        abi::NAMESPACE_PREFIXES,
    ),
    ("http://xml.org/sax/features/xmlns-uris", abi::XMLNS_URIS),
    ("http://xml.org/sax/features/validation", abi::VALIDATION),
];

pub(super) fn factory_flags(class: u32, code: &mut Vec<W<'static>>) {
    field(class, 0, 0, code);
    field(class, 0, 0, code);
    code.extend([
        W::I32Const(abi::NAMESPACES | PREFIX_EXPLICIT),
        W::I32And,
        W::I32Eqz,
        W::I32Const(abi::NAMESPACE_PREFIXES),
        W::I32Mul,
        W::I32Or,
    ]);
}

pub(super) fn factory_option(class: u32, mask: i32, set: bool, code: &mut Vec<W<'static>>) {
    if set {
        code.extend([W::LocalGet(0), cast(class)]);
        field(class, 0, 0, code);
        set_bit(W::I32Const(mask), 1, code);
        code.push(W::StructSet {
            struct_type_index: class,
            field_index: 0,
        });
    } else {
        field(class, 0, 0, code);
        code.push(W::I32Const(mask));
        bit_value(code);
    }
}

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    factory: bool,
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Vec<ValType> {
    nonnull_with(1, Builtin::NullPointerException, linker, code);
    for name in [
        "http://xml.org/sax/features/use-attributes2",
        "http://xml.org/sax/features/use-locator2",
    ] {
        code.extend([
            W::Call(concat::word(name, linker)),
            W::LocalGet(1),
            W::Call(linker.string_equals()),
            W::If(BlockType::Empty),
        ]);
        if set {
            code.extend([
                W::Call(concat::word("Feature '", linker)),
                W::LocalGet(1),
                W::Call(concat::word("' is not supported.", linker)),
            ]);
            parse_error::throw_message(
                linker.exception(Builtin::Document(SaxNotSupported)),
                W::Call(linker.concatenate_strings(3)),
                code,
            );
        } else {
            code.extend([W::I32Const(1), W::Return]);
        }
        code.push(W::End);
    }
    code.extend([
        W::Call(concat::word(SCHEMA_VALIDATION, linker)),
        W::LocalGet(1),
        W::Call(linker.string_equals()),
        W::If(BlockType::Empty),
    ]);
    if set {
        code.extend([W::LocalGet(2), W::If(BlockType::Empty)]);
        parse_error::throw_message(
            linker.exception(Builtin::Document(SaxNotSupported)),
            W::Call(concat::word("XML Schema validation is unavailable", linker)),
            code,
        );
        code.push(W::End);
    } else {
        code.push(W::I32Const(0));
    }
    code.extend([W::Return, W::End]);
    code.push(W::Block(BlockType::Result(ValType::I32)));
    for (name, mask) in FEATURES {
        code.extend([
            W::Call(concat::word(name, linker)),
            W::LocalGet(1),
            W::Call(linker.string_equals()),
            W::If(BlockType::Empty),
            W::I32Const(mask),
            W::Br(1),
            W::End,
        ]);
    }
    code.extend([
        W::Call(concat::word("Feature '", linker)),
        W::LocalGet(1),
        W::Call(concat::word("' is not recognized.", linker)),
    ]);
    parse_error::throw_message(
        linker.exception(Builtin::Document(SaxNotRecognized)),
        W::Call(linker.concatenate_strings(3)),
        code,
    );
    code.push(W::End);

    if set {
        const MASK: u32 = 3;
        let slot = if factory { 0 } else { OPTIONS };
        code.extend([W::LocalSet(MASK), W::LocalGet(0), cast(class)]);
        field(class, slot, 0, code);
        set_bit(W::LocalGet(MASK), 2, code);
        if factory {
            code.extend([
                W::LocalGet(MASK),
                W::I32Const(abi::NAMESPACE_PREFIXES),
                W::I32Eq,
                W::I32Const(PREFIX_EXPLICIT),
                W::I32Mul,
                W::I32Or,
            ]);
        }
        code.push(W::StructSet {
            struct_type_index: class,
            field_index: slot,
        });
        vec![ValType::I32]
    } else {
        if factory {
            factory_flags(class, code);
        } else {
            field(class, OPTIONS, 0, code);
        }
        bit_value(code);
        Vec::new()
    }
}

fn bit_value(code: &mut Vec<W<'static>>) {
    code.extend([W::I32And, W::I32Eqz, W::I32Eqz]);
}

fn set_bit(mask: W<'static>, value: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        mask.clone(),
        W::I32Const(-1),
        W::I32Xor,
        W::I32And,
        mask,
        W::I32Const(0),
        W::LocalGet(value),
        W::Select,
        W::I32Or,
    ]);
}
