//! String storage shared by scalar, boolean and byte array accessors.
use super::*;
pub(super) fn emit<R: Read + Seek>(
    method: Method,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if let Method::Typed(put, kind) = method {
        return typed(put, kind, class, linker, code);
    }
    let custom = class == linker.classes.load_builtin(BASE);
    if custom && matches!(method, Method::Clear) {
        check_live(class, linker, code);
        let array = linker.classes.load("[Ljava/lang/String;")?;
        code.extend([
            W::LocalGet(0),
            W::Call(virtual_call(PREFS, "keys", KEYS, linker)?),
            W::LocalSet(1),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(2),
            W::LocalGet(1),
            cast(array),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(0),
            W::LocalGet(1),
            cast(array),
            W::LocalGet(2),
            W::ArrayGet(array),
            W::Call(virtual_call(PREFS, "remove", REMOVE, linker)?),
            W::LocalGet(2),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(2),
            W::Br(0),
            W::End,
            W::End,
        ]);
        return Ok(vec![PAYLOAD, ValType::I32]);
    }
    if matches!(method, Method::Clear) {
        check_live(class, linker, code);
        storage::poll(class, linker, code)?;
        field(class, VALUES, 0, code);
        code.extend([
            W::LocalSet(1),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(1),
            W::Call(virtual_call(MAP, "size", "()I", linker)?),
            W::I32Eqz,
            W::BrIf(1),
            W::LocalGet(0),
            W::LocalGet(1),
            W::Call(virtual_call(
                MAP,
                "firstKey",
                "()Ljava/lang/Object;",
                linker,
            )?),
            W::Call(virtual_call(PREFS, "remove", REMOVE, linker)?),
            W::Br(0),
            W::End,
            W::End,
        ]);
        return Ok(vec![PAYLOAD]);
    }
    nonnull(1, linker, code);
    if matches!(method, Method::Put) {
        nonnull(2, linker, code);
        for (local, max) in [(1, 80), (2, 8192)] {
            code.extend([
                W::LocalGet(local),
                W::Call(virtual_call(Builtin::String, "length", "()I", linker)?),
                W::I32Const(max),
                W::I32GtU,
            ]);
            reject_if(Builtin::IllegalArgumentException, linker, code);
        }
    }
    if linker.classes.target_release() >= 11 {
        for local in 1..=if matches!(method, Method::Put) { 2 } else { 1 } {
            code.extend([
                W::LocalGet(local),
                W::I32Const(0),
                W::Call(virtual_call(Builtin::String, "indexOf", "(I)I", linker)?),
                W::I32Const(0),
                W::I32GeS,
            ]);
            code.push(W::If(BlockType::Empty));
            let message = if local == 1 {
                "Key contains code point U+0000"
            } else {
                "Value contains code point U+0000"
            };
            exceptions::throw_new_with_message(
                linker.exception(Builtin::IllegalArgumentException),
                W::Call(word(message, linker)),
                code,
            );
            code.push(W::End);
        }
    }
    check_live(class, linker, code);
    if custom {
        match method {
            Method::Get => {
                exceptions::open_catch(code);
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(spi::call(
                        linker,
                        "getSpi",
                        "(Ljava/lang/String;)Ljava/lang/String;",
                    )?),
                    W::LocalTee(1),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(2),
                    W::Return,
                    W::End,
                    W::LocalGet(1),
                    W::Return,
                ]);
                exceptions::close_catch(code);
                let exception = linker.exception(Builtin::Exception);
                code.extend([
                    W::LocalTee(1),
                    W::RefTestNonNull(wasm_encoder::HeapType::Concrete(exception)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(1),
                    W::Throw(exceptions::TAG),
                    W::End,
                    W::LocalGet(2),
                ]);
            }
            Method::Put | Method::Remove => {
                let put = matches!(method, Method::Put);
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                if put {
                    code.push(W::LocalGet(2));
                }
                let (name, desc) = if put {
                    ("putSpi", PUT)
                } else {
                    ("removeSpi", REMOVE)
                };
                code.push(W::Call(spi::call(linker, name, desc)?));
                events::notify(false, 0, 1, put.then_some(2), linker, code)?;
            }
            _ => unreachable!(),
        }
        return Ok(vec![]);
    }
    if matches!(method, Method::Get) {
        storage::poll(class, linker, code)?;
    }
    field(class, VALUES, 0, code);
    code.push(W::LocalGet(1));
    match method {
        Method::Put => {
            code.extend([
                W::LocalGet(2),
                W::Call(virtual_call(MAP, "put", INSERT, linker)?),
                W::Drop,
            ]);
            storage::change(class, linker, code, method);
            events::notify(false, 0, 1, Some(2), linker, code)?;
        }
        Method::Remove => {
            code.extend([
                W::Call(virtual_call(MAP, "remove", QUERY, linker)?),
                W::Drop,
            ]);
            storage::change(class, linker, code, method);
            events::notify(false, 0, 1, None, linker, code)?;
        }
        Method::Get => code.extend([
            W::Call(virtual_call(MAP, "get", QUERY, linker)?),
            W::LocalTee(1),
            W::RefIsNull,
            W::If(BlockType::Result(PAYLOAD)),
            W::LocalGet(2),
            W::Else,
            W::LocalGet(1),
            W::End,
        ]),
        _ => unreachable!(),
    }
    Ok(vec![])
}

fn typed<R: Read + Seek>(
    put: bool,
    kind: Option<Primitive>,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([W::LocalGet(0), W::LocalGet(1)]);
    let base64 = Builtin::Base64(base64::Class::Base64);
    if put {
        if let Some(p) = kind {
            let desc = format!("({})Ljava/lang/String;", p.descriptor());
            code.extend([
                W::LocalGet(2),
                W::Call(static_call(
                    class,
                    Builtin::String,
                    "valueOf",
                    &desc,
                    linker,
                )?),
            ]);
        } else {
            code.extend([
                W::Call(static_call(
                    class,
                    base64,
                    "getEncoder",
                    "()Ljava/util/Base64$Encoder;",
                    linker,
                )?),
                W::LocalGet(2),
                W::Call(virtual_call(
                    Builtin::Base64(base64::Class::Encoder),
                    "encodeToString",
                    "([B)Ljava/lang/String;",
                    linker,
                )?),
            ]);
        }
        code.push(W::Call(virtual_call(PREFS, "put", PUT, linker)?));
        return Ok(vec![]);
    }
    code.extend([
        W::RefNull(NULL_REF),
        W::Call(virtual_call(PREFS, "get", GET, linker)?),
        W::LocalTee(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Return,
        W::End,
    ]);
    if matches!(kind, Some(Primitive::Boolean)) {
        let eq = virtual_call(
            Builtin::String,
            "equalsIgnoreCase",
            "(Ljava/lang/String;)Z",
            linker,
        )?;
        for b in [true, false] {
            code.extend([
                W::LocalGet(1),
                W::Call(word(if b { "true" } else { "false" }, linker)),
                W::Call(eq),
                W::If(BlockType::Empty),
                W::I32Const(b as i32),
                W::Return,
                W::End,
            ]);
        }
    } else {
        if kind.is_none() {
            // Preferences requires full Base64 groups, even though java.util.Base64
            // accepts an unpadded final group.
            code.extend([
                W::LocalGet(1),
                W::Call(virtual_call(Builtin::String, "length", "()I", linker)?),
                W::I32Const(3),
                W::I32And,
                W::If(BlockType::Empty),
                W::LocalGet(2),
                W::Return,
                W::End,
            ]);
        }
        exceptions::open_catch(code);
        if let Some(p) = kind {
            let name = match p {
                Primitive::Int => "parseInt",
                Primitive::Long => "parseLong",
                Primitive::Float => "parseFloat",
                Primitive::Double => "parseDouble",
                _ => unreachable!(),
            };
            let desc = format!("(Ljava/lang/String;){}", p.descriptor());
            code.extend([
                W::LocalGet(1),
                W::Call(static_call(
                    class,
                    Builtin::Wrapper(p),
                    name,
                    &desc,
                    linker,
                )?),
            ]);
        } else {
            code.extend([
                W::Call(static_call(
                    class,
                    base64,
                    "getDecoder",
                    "()Ljava/util/Base64$Decoder;",
                    linker,
                )?),
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::Base64(base64::Class::Decoder),
                    "decode",
                    "(Ljava/lang/String;)[B",
                    linker,
                )?),
            ]);
        }
        code.push(W::Return);
        exceptions::close_catch(code);
        let invalid = linker.exception(Builtin::IllegalArgumentException);
        code.extend([
            W::LocalTee(1),
            W::RefTestNonNull(wasm_encoder::HeapType::Concrete(invalid)),
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
    }
    code.push(W::LocalGet(2));
    Ok(vec![])
}
