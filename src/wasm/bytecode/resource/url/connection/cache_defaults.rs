//! VM-wide URLConnection defaults, sampled when a connection is constructed.

use super::*;
use crate::wasm::bytecode::boxing::{self, Primitive};

const OWNER: Builtin = Builtin::UrlConnection;
const MAP: Builtin = Builtin::Collections(collections::Class::HashMap);
const LOCALE: Builtin = Builtin::Collections(collections::Class::Locale);
const BOOLEAN: Builtin = Builtin::Wrapper(Primitive::Boolean);
pub(super) const GET_PROTOCOL: &str = "(Ljava/lang/String;)Z";
pub(super) const SET_PROTOCOL: &str = "(Ljava/lang/String;Z)V";

pub(super) fn emit<R: Read + Seek>(
    set: bool,
    protocol: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let global = linker.url_connection_default_caching();
    if !protocol {
        if set {
            code.extend([W::LocalGet(1), W::I32Eqz, W::GlobalSet(global)]);
        } else {
            code.extend([W::GlobalGet(global), W::I32Eqz]);
        }
        return Ok(Vec::new());
    }

    let overrides = linker.url_connection_protocol_caching();
    check_protocol(linker, code);
    let root = linker.object_constant(LOCALE, "ROOT");
    let initialize_locale = linker.initialize(root.owner);
    let lowercase = virtual_call(
        Builtin::String,
        "toLowerCase",
        "(Ljava/util/Locale;)Ljava/lang/String;",
        linker,
    )?;
    if set {
        let owner = linker.classes.load_builtin(OWNER);
        let (map, init) = collections::constructor(owner, MAP, "()V", linker)?;
        let value_of = linker.call(
            owner,
            &MethodRef {
                class: BOOLEAN.name().into(),
                name: "valueOf".into(),
                descriptor: "(Z)Ljava/lang/Boolean;".into(),
            },
            false,
        )?;
        code.extend([
            W::GlobalGet(overrides),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::StructNewDefault(map),
            W::LocalTee(2),
            W::Call(init),
            W::LocalGet(2),
            cast(map),
            W::GlobalSet(overrides),
            W::End,
            W::GlobalGet(overrides),
            W::LocalGet(0),
            W::Call(initialize_locale),
            W::GlobalGet(root.index),
            W::Call(lowercase),
            W::LocalGet(1),
            W::Call(value_of),
            W::Call(virtual_call(
                MAP,
                "put",
                "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                linker,
            )?),
            W::Drop,
        ]);
    } else {
        let boolean = linker.classes.load_builtin(BOOLEAN);
        code.extend([
            W::Block(BlockType::Empty),
            W::GlobalGet(overrides),
            W::RefIsNull,
            W::BrIf(0),
            W::GlobalGet(overrides),
            W::LocalGet(0),
            W::Call(initialize_locale),
            W::GlobalGet(root.index),
            W::Call(lowercase),
            W::Call(virtual_call(
                MAP,
                "get",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                linker,
            )?),
            W::LocalTee(1),
            W::RefIsNull,
            W::BrIf(0),
        ]);
        code.extend(boxing::load_value(boolean, 1));
        code.extend([W::Return, W::End, W::GlobalGet(global), W::I32Eqz]);
    }
    Ok(vec![PAYLOAD])
}

fn check_protocol<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([W::LocalGet(0), W::RefIsNull, W::If(BlockType::Empty)]);
    let message = match linker.classes.target_release() {
        17 => Some(
            "Cannot invoke \"String.toLowerCase(java.util.Locale)\" because \"<parameter1>\" is null",
        ),
        21.. => Some("Cannot invoke \"String.equals(Object)\" because \"protocol\" is null"),
        _ => None,
    };
    if let Some(message) = message {
        exceptions::throw_new_with_message(
            linker.exception(Builtin::NullPointerException),
            W::Call(concat::word(message, linker)),
            code,
        );
    } else {
        throw(Builtin::NullPointerException, linker, code);
    }
    code.push(W::End);
}

pub(super) fn initial<R: Read + Seek>(
    url: u32,
    nullable: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let global = linker.url_connection_default_caching();
    if linker.classes.target_release() == 8 {
        code.extend([W::GlobalGet(global), W::I32Eqz]);
        return Ok(());
    }
    if nullable {
        code.extend([
            W::LocalGet(url),
            W::RefIsNull,
            W::If(BlockType::Result(ValType::I32)),
            W::GlobalGet(global),
            W::I32Eqz,
            W::Else,
        ]);
    }
    let owner = linker.classes.load_builtin(OWNER);
    let protocol_default = linker.call(
        owner,
        &MethodRef {
            class: OWNER.name().into(),
            name: "getDefaultUseCaches".into(),
            descriptor: GET_PROTOCOL.into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(url),
        W::Call(virtual_call(Builtin::Url, "getProtocol", STRING, linker)?),
        W::Call(protocol_default),
    ]);
    if nullable {
        code.push(W::End);
    }
    Ok(())
}
