//! Match service key attributes against a Java security key.

use super::*;
use crate::wasm::bytecode::{
    crypto,
    exceptions::{self, TAG},
    link::NULL_REF,
};

const FORMATS: u32 = 2;
const CLASSES: u32 = 3;
const NAMES: u32 = 4;
const INDEX: u32 = 5;
const KEY_FORMAT: u32 = 6;
const LOADER: u32 = 7;
const FAILURE: u32 = 8;
const CANDIDATE: u32 = 9;
const SERVICE: Builtin = Builtin::SecurityDomain(Class::ProviderService);
const KEY: Builtin = Builtin::Crypto(crypto::Class::Key);

pub(super) fn emit<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, PARAMETER_USE, 0, code);
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
    ]);
    field(class, PARAMETER_USE, 0, code);
    code.extend([W::I32Const(1), W::I32Eq, W::If(BlockType::Empty)]);
    parameter_error(
        class,
        "supportsParameter() not used with ",
        " engines",
        linker,
        code,
    );
    let key_class = linker.builtin_instance(KEY);
    code.extend([
        W::End,
        W::LocalGet(1),
        W::RefIsNull,
        W::I32Eqz,
        W::LocalGet(1),
    ]);
    linker.type_test(key_class, code);
    code.extend([W::I32Eqz, W::I32And, W::If(BlockType::Empty)]);
    parameter_error(
        class,
        "Parameter must be instanceof Key for engine ",
        "",
        linker,
        code,
    );
    code.push(W::End);

    let get = virtual_call(
        SERVICE,
        "getAttribute",
        "(Ljava/lang/String;)Ljava/lang/String;",
        linker,
    )?;
    let split = virtual_call(
        Builtin::String,
        "split",
        "(Ljava/lang/String;)[Ljava/lang/String;",
        linker,
    )?;
    let strings = linker.classes.load("[Ljava/lang/String;")?;
    let classes = linker.classes.load("[Ljava/lang/Class;")?;
    let pipe = word("\\|", linker);
    field(class, KEY_ATTRIBUTES_INITIALIZED, 0, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    for (name, slot) in [
        ("SupportedKeyFormats", FORMATS),
        ("SupportedKeyClasses", CLASSES),
    ] {
        code.extend([
            W::LocalGet(0),
            W::Call(word(name, linker)),
            W::Call(get),
            W::LocalTee(slot),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(slot),
            W::Call(pipe),
            W::Call(split),
            W::LocalSet(slot),
            W::End,
        ]);
    }
    code.extend([
        W::LocalGet(CLASSES),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(CLASSES),
        W::LocalTee(NAMES),
        W::RefCastNonNull(HeapType::Concrete(strings)),
        W::ArrayLen,
        W::ArrayNewDefault(classes),
        W::LocalSet(CLASSES),
    ]);
    each(NAMES, strings, code, |code| {
        code.extend([
            W::LocalSet(CANDIDATE),
            W::LocalGet(CLASSES),
            W::RefCastNonNull(HeapType::Concrete(classes)),
            W::LocalGet(INDEX),
        ]);
        resolve_key(class, linker, code)?;
        code.push(W::ArraySet(classes));
        Ok(())
    })?;
    code.push(W::End);
    permission::store(class, SUPPORTED_FORMATS, 0, W::LocalGet(FORMATS), code);
    permission::store(class, SUPPORTED_CLASSES, 0, W::LocalGet(CLASSES), code);
    permission::store(class, KEY_ATTRIBUTES_INITIALIZED, 0, W::I32Const(1), code);
    code.push(W::End);
    field(class, SUPPORTED_FORMATS, 0, code);
    code.extend([W::LocalTee(FORMATS), W::RefIsNull]);
    field(class, SUPPORTED_CLASSES, 0, code);
    code.extend([
        W::LocalTee(CLASSES),
        W::RefIsNull,
        W::I32And,
        W::If(BlockType::Empty),
        W::I32Const(1),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(FORMATS),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(virtual_call(KEY, "getFormat", STRING, linker)?),
        W::LocalTee(KEY_FORMAT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let equals = linker.string_equals();
    each(FORMATS, strings, code, |code| {
        code.extend([W::LocalGet(KEY_FORMAT), W::Call(equals)]);
        return_match(code);
        Ok(())
    })?;
    code.extend([
        W::End,
        W::End,
        W::LocalGet(CLASSES),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let is_instance = virtual_call(
        Builtin::Class,
        "isInstance",
        "(Ljava/lang/Object;)Z",
        linker,
    )?;
    each(CLASSES, classes, code, |code| {
        code.extend([
            W::LocalTee(CANDIDATE),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(CANDIDATE),
            W::LocalGet(1),
            W::Call(is_instance),
        ]);
        return_match(code);
        code.push(W::End);
        Ok(())
    })?;
    code.extend([W::End, W::I32Const(0)]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
    ])
}

fn each(
    list: u32,
    array: u32,
    code: &mut Vec<W<'static>>,
    body: impl FnOnce(&mut Vec<W<'static>>) -> Result<()>,
) -> Result<()> {
    let heap = HeapType::Concrete(array);
    code.extend([
        W::I32Const(0),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(list),
        W::RefCastNonNull(heap),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(list),
        W::RefCastNonNull(heap),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
    ]);
    body(code)?;
    code.extend([
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
    ]);
    Ok(())
}

fn return_match(code: &mut Vec<W<'static>>) {
    code.extend([W::If(BlockType::Empty), W::I32Const(1), W::Return, W::End]);
}

fn parameter_error<R: Read + Seek>(
    class: u32,
    prefix: &str,
    suffix: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::Call(word(prefix, linker)));
    field(class, TYPE, 0, code);
    code.extend([
        W::Call(word(suffix, linker)),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(FAILURE),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::Crypto(crypto::Class::InvalidParameter)),
        W::LocalGet(FAILURE),
        code,
    );
}

fn resolve_key<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let for_name = static_call(
        class,
        Builtin::Class,
        "forName",
        "(Ljava/lang/String;)Ljava/lang/Class;",
        linker,
    )?;
    let load = virtual_call(
        Builtin::ClassLoader,
        "loadClass",
        "(Ljava/lang/String;)Ljava/lang/Class;",
        linker,
    )?;
    let not_found = linker.exception(Builtin::ClassNotFoundException);
    code.push(W::Block(BlockType::Result(PAYLOAD)));
    exceptions::open_catch(code);
    code.extend([W::LocalGet(CANDIDATE), W::Call(for_name), W::Br(2)]);
    exceptions::close_catch(code);
    ignore_not_found(not_found, code);
    field(class, PROVIDER, 0, code);
    code.extend([
        W::Call(linker.object_class_function()),
        W::Call(virtual_call(
            Builtin::Class,
            "getClassLoader",
            "()Ljava/lang/ClassLoader;",
            linker,
        )?),
        W::LocalTee(LOADER),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Br(1),
        W::End,
    ]);
    exceptions::open_catch(code);
    code.extend([
        W::LocalGet(LOADER),
        W::LocalGet(CANDIDATE),
        W::Call(load),
        W::Br(2),
    ]);
    exceptions::close_catch(code);
    ignore_not_found(not_found, code);
    code.extend([W::RefNull(NULL_REF), W::End]);
    Ok(())
}

fn ignore_not_found(class: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalTee(FAILURE),
        W::RefTestNonNull(HeapType::Concrete(class)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FAILURE),
        W::Throw(TAG),
        W::End,
    ]);
}
