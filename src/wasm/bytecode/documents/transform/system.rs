//! Explicit JAXP system IDs use the same mounted files and URL handlers as Java.
use super::*;
use crate::wasm::{archive_runtime::url, bytecode::filesystem::path};

fn construct<R: Read + Seek>(
    caller: u32,
    owner: Builtin,
    name: u32,
    stream: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = l.builtin_instance(owner);
    let init = l
        .construct(
            caller,
            &super::super::MethodRef {
                class: owner.name().into(),
                name: "<init>".into(),
                descriptor: SET_STRING.into(),
            },
            class,
            class,
        )?
        .expect("system ID constructor");
    c.extend([
        W::StructNewDefault(class),
        W::LocalTee(stream),
        W::LocalGet(name),
        W::Call(init),
    ]);
    Ok(())
}

fn has_scheme<R: Read + Seek>(name: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::LocalGet(name),
        W::I32Const(i32::from(b':')),
        W::Call(virtual_call(Builtin::String, "indexOf", "(I)I", l)?),
        W::I32Const(0),
        W::I32GtS,
    ]);
    Ok(())
}

pub(in super::super) fn open_input<R: Read + Seek>(
    caller: u32,
    name: u32,
    stream: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    has_scheme(name, l, c)?;
    c.push(W::If(BlockType::Empty));
    construct(caller, Builtin::Url, name, stream, l, c)?;
    c.extend([
        W::LocalGet(stream),
        W::Call(virtual_call(
            Builtin::Url,
            "openStream",
            "()Ljava/io/InputStream;",
            l,
        )?),
        W::LocalSet(stream),
        W::Else,
    ]);
    construct(
        caller,
        Builtin::NioPath(path::Class::FileInput),
        name,
        stream,
        l,
        c,
    )?;
    c.push(W::End);
    Ok(())
}

// Failure paths retain the original exception when closing the owned stream.
fn finish<R: Read + Seek>(
    stream: u32,
    temp: u32,
    api: Builtin,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let close = virtual_call(api, "close", "()V", l)?;
    c.push(W::Br(2));
    exceptions::close_catch(c);
    c.extend([W::LocalSet(temp), W::Block(BlockType::Empty)]);
    exceptions::open_catch(c);
    c.extend([W::LocalGet(stream), W::Call(close), W::Br(2)]);
    exceptions::close_catch(c);
    c.extend([
        W::Drop,
        W::End,
        W::LocalGet(temp),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(stream),
        W::Call(close),
    ]);
    Ok(())
}

pub(super) fn read<R: Read + Seek>(
    class: u32,
    stream: u32,
    scratch: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    // The stream reader reuses the name slot for its byte array after open.
    open_input(class, scratch, stream, l, c)?;
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    read_stream(stream, scratch, false, l, c)?;
    c.push(W::Drop);
    finish(stream, scratch, Builtin::InputStream, l, c)?;
    c.push(W::LocalGet(scratch + 1));
    Ok(())
}

// OpenJDK opens the HTTP URLConnection without enabling output. It
// fails before sending a request. Explicit Writer/OutputStream wins.
// Transformer opens the Result before reading the Source or invoking its
// error listener. Validator surfaces its handler's missing-result error.
pub(in super::super) fn check_http_result<R: Read + Seek>(
    validation: bool,
    scratch: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let result = instance(StreamResult, l);
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(2),
        W::RefTestNonNull(HeapType::Concrete(result)),
        W::I32Eqz,
        W::BrIf(0),
    ]);
    for slot in [CHAR_STREAM, BYTE_STREAM] {
        field(result, slot, 2, c);
        c.extend([W::RefIsNull, W::I32Eqz, W::BrIf(0)]);
    }
    field(result, SYSTEM_ID, 2, c);
    c.extend([
        W::LocalTee(scratch),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(scratch),
        literal("http:", l),
        W::Call(virtual_call(
            Builtin::String,
            "startsWith",
            "(Ljava/lang/String;)Z",
            l,
        )?),
        W::I32Eqz,
        W::BrIf(0),
    ]);
    let (error, message) = if validation {
        c.push(NONE);
        (
            Builtin::Document(SaxError),
            literal("setResult() must be called prior to startDocument().", l),
        )
    } else {
        let protocol = l.exception(Builtin::ProtocolException);
        let detail = literal(
            "cannot write to a URLConnection if doOutput=false - call setDoOutput(true)",
            l,
        );
        c.extend(exceptions::new_throwable(protocol, NONE, detail, false));
        c.push(W::LocalTee(scratch));
        c.extend([NONE, W::LocalGet(scratch)]);
        (TRANSFORM, W::Call(l.object_to_string()?))
    };
    if validation {
        c.push(NONE);
    }
    c.extend([
        message,
        W::I32Const(exceptions::CAUSE_LOCKED),
        NONE,
        NONE,
        W::StructNew(l.exception(error)),
        W::Throw(exceptions::TAG),
        W::End,
    ]);
    Ok(())
}

pub(super) fn write<R: Read + Seek>(
    result: u32,
    stream: u32,
    bytes: u32,
    error: Builtin,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    // The Source argument is dead once the serialized bytes have been computed.
    const NAME: u32 = 1;
    field(result, SYSTEM_ID, 2, c);
    c.extend([W::LocalTee(NAME), W::RefIsNull]);
    reject(error, l, c);
    has_scheme(NAME, l, c)?;
    c.push(W::If(BlockType::Empty));
    chars(NAME, false, l, c)?;
    c.extend([
        W::I32Const(url::LOCAL_FILE),
        W::I32Const(i32::from(l.classes.target_release())),
        W::Call(l.import(Import::UrlText)),
        W::LocalTee(NAME),
        W::RefIsNull,
    ]);
    reject(error, l, c);
    c.extend([
        W::LocalGet(NAME),
        cast(l.classes.load("[C")?),
        W::StructNew(l.runtime_string()),
        W::LocalSet(NAME),
        W::End,
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(c);
    construct(
        result,
        Builtin::NioPath(path::Class::FileOutput),
        NAME,
        stream,
        l,
        c,
    )?;
    c.push(W::Block(BlockType::Empty));
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(stream),
        W::LocalGet(bytes),
        W::Call(virtual_call(Builtin::OutputStream, "write", "([B)V", l)?),
    ]);
    finish(stream, NAME, Builtin::OutputStream, l, c)?;
    c.push(W::Br(2));
    exceptions::close_catch(c);
    if error != TRANSFORM {
        c.push(W::LocalTee(NAME));
        let io = l.classes.load_builtin(Builtin::IOException);
        l.type_test(io, c);
        reject(error, l, c);
        c.push(W::LocalGet(NAME));
    }
    // Transformer.transform wraps IO failures and notifies its listener.
    c.extend([W::Throw(exceptions::TAG), W::End]);
    Ok(())
}
