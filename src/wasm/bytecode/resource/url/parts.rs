//! Explicit URL components retain their original constructor boundaries.

use super::*;
use crate::wasm::bytecode::{boxing::Primitive, documents::cast, resource::optional_chars};

pub(super) const ENTRY: i32 = ordinary::ENTRY + 1;
const OBJECTS: &str = "[Ljava/lang/Object;";
const INTEGER: Builtin = Builtin::Wrapper(Primitive::Int);
const URL_HOST: i32 = 0;
const AUTHORITY: i32 = 1;
const PATH: i32 = 2;
const FILE: i32 = 3;
const QUERY: i32 = 4;
const REFERENCE: i32 = 5;
const PORT: i32 = 6;
const USER_INFO: i32 = 7;

pub(super) fn construct<R: Read + Seek>(
    class: u32,
    explicit_port: bool,
    explicit_handler: bool,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    let file = if explicit_port { 4 } else { 3 };
    let status = file + 1 + u32::from(explicit_handler);
    let external = status + 1;
    let protocol = external + 1;
    let first_component = protocol + 1;
    let port = first_component + 6;
    let handler = port + 1;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let parts = linker.classes.load(OBJECTS)?;

    let requested_port = if explicit_port {
        W::LocalGet(3)
    } else {
        W::I32Const(-1)
    };
    if explicit_handler {
        code.extend([W::LocalGet(5), W::LocalSet(handler)]);
    }
    code.extend([W::LocalGet(handler), W::RefIsNull]);
    if !factory::discovery(linker) {
        code.extend([
            W::GlobalGet(factory::installed(linker)),
            W::RefIsNull,
            W::I32Eqz,
            W::I32And,
        ]);
    }
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::I32And,
        W::LocalGet(file),
        W::RefIsNull,
        W::I32Eqz,
        W::I32And,
        W::LocalGet(2),
        W::RefIsNull,
        requested_port.clone(),
        W::I32Const(-1),
        W::I32GeS,
        W::I32Or,
        W::I32And,
        W::If(BlockType::Empty),
    ]);
    let root = linker.object_constant(
        Builtin::Collections(crate::wasm::bytecode::collections::Class::Locale),
        "ROOT",
    );
    code.extend([
        W::LocalGet(1),
        W::Call(linker.initialize(root.owner)),
        W::GlobalGet(root.index),
        W::Call(virtual_call(
            Builtin::String,
            "toLowerCase",
            "(Ljava/util/Locale;)Ljava/lang/String;",
            linker,
        )?),
        W::LocalTee(1),
        W::Call(linker.url_handler_lookup()),
        W::LocalSet(handler),
        W::End,
    ]);
    optional_chars(1, string, chars, &mut code);
    optional_chars(2, string, chars, &mut code);
    code.push(requested_port);
    optional_chars(file, string, chars, &mut code);
    code.extend([
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::LocalGet(handler),
        W::RefIsNull,
        W::I32Eqz,
        W::Call(linker.import(Import::UrlConstructPartsWithHandler)),
    ]);
    code.extend((status..=port).rev().map(W::LocalSet));

    code.extend([W::LocalGet(status), W::If(BlockType::Empty)]);
    ordinary::optional_text(external, chars, string, &mut code);
    code.push(W::LocalSet(external));
    code.extend([
        W::LocalGet(status),
        W::I32Const(2),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::NullPointerException),
        W::LocalGet(external),
        &mut code,
    );
    code.push(W::End);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::MalformedURLException),
        W::LocalGet(external),
        &mut code,
    );
    code.push(W::End);

    code.extend([
        W::LocalGet(0),
        cast(class),
        W::I32Const(ENTRY),
        W::StructSet {
            struct_type_index: class,
            field_index: 0,
        },
    ]);
    for (slot, argument) in [(1, external), (2, protocol)] {
        code.extend([W::LocalGet(0), cast(class)]);
        ordinary::optional_text(argument, chars, string, &mut code);
        code.push(W::StructSet {
            struct_type_index: class,
            field_index: slot,
        });
    }
    code.extend([W::LocalGet(0), cast(class)]);
    for component in first_component..port {
        ordinary::optional_text(component, chars, string, &mut code);
    }
    let boxed = linker.call(
        class,
        &MethodRef {
            class: INTEGER.name().to_owned(),
            name: "valueOf".into(),
            descriptor: "(I)Ljava/lang/Integer;".into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(port),
        W::Call(boxed),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::ArrayNewFixed {
            array_type_index: parts,
            array_size: 9,
        },
        W::StructSet {
            struct_type_index: class,
            field_index: 3,
        },
        W::LocalGet(0),
        cast(class),
        W::LocalGet(handler),
        W::StructSet {
            struct_type_index: class,
            field_index: super::handler::FIELD,
        },
        W::End,
    ]);
    let mut locals = vec![ValType::I32];
    locals.extend([PAYLOAD; 8]);
    locals.push(ValType::I32);
    locals.push(PAYLOAD);
    Ok(Body::new(locals, code))
}

pub(super) fn read<R: Read + Seek>(
    method: UrlMethod,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let slot = match method {
        UrlMethod::Host => Some(URL_HOST),
        UrlMethod::EntryPath => Some(PATH),
        UrlMethod::FilePath => Some(FILE),
        UrlMethod::AbsentString(abi::AUTHORITY) => Some(AUTHORITY),
        UrlMethod::AbsentString(abi::QUERY) => Some(QUERY),
        UrlMethod::AbsentString(abi::REF) => Some(REFERENCE),
        UrlMethod::AbsentString(abi::USER_INFO) => Some(USER_INFO),
        UrlMethod::Port => Some(PORT),
        UrlMethod::DefaultPort => None,
        _ => return Ok(()),
    };
    field(class, 0, 0, code);
    code.extend([W::I32Const(ENTRY), W::I32Eq, W::If(BlockType::Empty)]);
    if let Some(slot) = slot {
        let parts = linker.classes.load(OBJECTS)?;
        field(class, 3, 0, code);
        code.extend([cast(parts), W::I32Const(slot), W::ArrayGet(parts)]);
        if slot == PORT {
            code.push(W::Call(virtual_call(INTEGER, "intValue", "()I", linker)?));
        }
    } else if matches!(method, UrlMethod::DefaultPort) {
        for (protocol, port) in [("http", 80), ("https", 443), ("ftp", 21)] {
            ordinary::protocol(class, protocol, linker, code)?;
            code.extend([
                W::If(BlockType::Empty),
                W::I32Const(port),
                W::Return,
                W::End,
            ]);
        }
        code.push(W::I32Const(-1));
    } else {
        code.push(W::RefNull(NULL_REF));
    }
    code.extend([W::Return, W::End]);
    Ok(())
}
