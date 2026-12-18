//! HttpURLConnection inherited implementations for application subclasses.
//! Live HTTP connections override these methods and own a host transport.
use super::*;
use crate::wasm::bytecode::{boxing::Primitive, instant::static_call};

pub(super) fn request<R: Read + Seek>(
    class: u32,
    set: bool,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    if !set {
        field(class, METHOD, 0, &mut code);
    } else {
        let base = linker.classes.load_builtin(Builtin::UrlConnection);
        field(base, CONNECTED, 0, &mut code);
        code.push(W::If(BlockType::Empty));
        let error = linker.exception(Builtin::ProtocolException);
        exceptions::throw_new_with_message(
            error,
            W::Call(concat::word(
                "Can't reset method: already connected",
                linker,
            )),
            &mut code,
        );
        code.push(W::End);
        let equals = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
        for name in ["GET", "POST", "HEAD", "OPTIONS", "PUT", "DELETE", "TRACE"] {
            code.extend([
                W::Call(concat::word(name, linker)),
                W::LocalGet(1),
                W::Call(equals),
                W::If(BlockType::Empty),
            ]);
            store(class, METHOD, W::LocalGet(1), &mut code);
            code.extend([W::Return, W::End]);
        }
        exceptions::throw_new_with_detail(
            error,
            [
                W::Call(concat::word("Invalid HTTP method: ", linker)),
                W::LocalGet(1),
                W::Call(linker.concatenate_strings(2)),
            ],
            &mut code,
        );
    }
    code.push(W::End);
    Ok(Body::new([], code))
}

pub(super) fn response<R: Read + Seek>(
    class: u32,
    message: bool,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    if message {
        let status = virtual_call(Builtin::HttpUrlConnection, "getResponseCode", "()I", linker)?;
        code.extend([W::LocalGet(0), W::Call(status), W::Drop]);
        field(class, MESSAGE, 0, &mut code);
        code.push(W::End);
        return Ok(Body::new([], code));
    }
    field(class, STATUS, 0, &mut code);
    code.extend([
        W::LocalTee(3),
        W::I32Const(-1),
        W::I32Ne,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::Return,
        W::End,
    ]);
    // A status line can still be available after getInputStream throws for a 4xx response.
    let input = virtual_call(Builtin::UrlConnection, "getInputStream", INPUT, linker)?;
    let header = virtual_call(
        Builtin::UrlConnection,
        "getHeaderField",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(&mut code);
    code.extend([W::LocalGet(0), W::Call(input), W::Drop, W::Br(2)]);
    exceptions::close_catch(&mut code);
    code.extend([
        W::LocalTee(1),
        W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::Exception))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Throw(TAG),
        W::End,
        W::End,
    ]);
    code.extend([
        W::LocalGet(0),
        W::I32Const(0),
        W::Call(header),
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(-1),
        W::Return,
        W::End,
        W::LocalGet(1),
        W::Throw(TAG),
        W::End,
    ]);
    let starts = virtual_call(
        Builtin::String,
        "startsWith",
        "(Ljava/lang/String;)Z",
        linker,
    )?;
    let space = virtual_call(Builtin::String, "indexOf", "(II)I", linker)?;
    let length = virtual_call(Builtin::String, "length", "()I", linker)?;
    let tail = virtual_call(
        Builtin::String,
        "substring",
        "(I)Ljava/lang/String;",
        linker,
    )?;
    let part = virtual_call(
        Builtin::String,
        "substring",
        "(II)Ljava/lang/String;",
        linker,
    )?;
    let parse = static_call(
        class,
        Builtin::Wrapper(Primitive::Int),
        "parseInt",
        "(Ljava/lang/String;)I",
        linker,
    )?;
    code.extend([
        W::LocalGet(2),
        W::Call(concat::word("HTTP/1.", linker)),
        W::Call(starts),
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::I32Const(32),
        W::I32Const(0),
        W::Call(space),
        W::I32Const(1),
        W::I32Add,
        W::LocalTee(3),
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::I32Const(32),
        W::LocalGet(3),
        W::Call(space),
        W::LocalTee(4),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::Call(length),
        W::LocalSet(4),
        W::Else,
        W::LocalGet(0),
        cast(class),
        W::LocalGet(2),
        W::LocalGet(4),
        W::I32Const(1),
        W::I32Add,
        W::Call(tail),
        W::StructSet {
            struct_type_index: class,
            field_index: MESSAGE,
        },
        W::End,
    ]);
    exceptions::open_catch(&mut code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(3),
        W::LocalGet(4),
        W::Call(part),
        W::Call(parse),
        W::LocalSet(3),
    ]);
    store(class, STATUS, W::LocalGet(3), &mut code);
    code.extend([W::LocalGet(3), W::Return]);
    exceptions::close_catch(&mut code);
    code.extend([
        W::LocalTee(1),
        W::RefTestNonNull(HeapType::Concrete(
            linker.exception(Builtin::NumberFormatException),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Throw(TAG),
        W::End,
        W::End,
        W::End,
        W::I32Const(-1),
        W::End,
    ]);
    Ok(Body::new(
        [PAYLOAD, PAYLOAD, ValType::I32, ValType::I32],
        code,
    ))
}
