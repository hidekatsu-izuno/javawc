//! Names, locations, and namespace context exposed by an XMLStreamReader.

use super::*;
use crate::wasm::bytecode::{collections, streams};

pub(super) fn name<R: Read + Seek>(
    class: u32,
    attribute: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (args, selectors, status) = if attribute {
        (
            Arguments::Index,
            [abi::ATTR_URI, abi::ATTR_LOCAL_NAME, abi::ATTR_PREFIX],
            2,
        )
    } else {
        (Arguments::None, [abi::URI, abi::LOCAL_NAME, abi::PREFIX], 1)
    };
    let value = status + 1;
    for selector in selectors {
        query_text(class, selector, args, linker, code)?;
        code.extend([W::LocalSet(value), W::LocalSet(status)]);
        check_status(status, linker, code);
        string_value(value, linker, code);
        if matches!(selector, abi::URI | abi::ATTR_URI) {
            code.push(W::LocalTee(value));
            qname::empty_if_null(value, linker, code);
        }
    }
    code.push(W::StructNew(instance(XmlQualifiedName, linker)));
    Ok(vec![ValType::I32, PAYLOAD])
}

pub(super) fn location<R: Read + Seek>(
    class: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    native_handle(class, code);
    code.extend([
        W::Call(linker.import(Import::StaxLocation)),
        W::LocalSet(local + 2),
        W::LocalSet(local + 1),
        W::LocalTee(local),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Result(PAYLOAD)),
        NO_REF,
        W::Else,
    ]);
    field(class, SYSTEM_ID, 0, code);
    code.extend([
        W::End,
        W::LocalGet(local),
        W::LocalGet(local + 1),
        W::LocalGet(local + 2),
        W::StructNew(instance(XmlLocationImpl, linker)),
    ]);
}

pub(super) fn prefixes<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull_with(1, Builtin::IllegalArgumentException, linker, code);
    let chars = linker.classes.load("[C")?;
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let string = linker.runtime_string();
    native_handle(class, code);
    code.extend(standard::text(1, string, chars));
    code.extend([
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::StructNewDefault(string),
        W::ArrayNewFixed {
            array_type_index: objects,
            array_size: 0,
        },
        W::Call(linker.import(Import::StaxPrefixes)),
        W::Call(linker.call(
            class,
            &MethodRef {
                class: Builtin::Streams(streams::Class::Arrays).name().into(),
                name: "asList".into(),
                descriptor: "([Ljava/lang/Object;)Ljava/util/List;".into(),
            },
            false,
        )?),
        W::Call(virtual_call(
            Builtin::Collections(collections::Class::List),
            "iterator",
            "()Ljava/util/Iterator;",
            linker,
        )?),
    ]);
    Ok(())
}
