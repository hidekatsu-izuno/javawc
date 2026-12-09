use super::*;

const HANDLE: u32 = 1;

fn encoder<R: Read + Seek>(
    charset: CharsetArg,
    strict: bool,
    param: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    documents::streams::charset_arg(charset, param, linker, code)?;
    let import = if strict {
        Import::StreamWriterOpenStrict
    } else {
        Import::StreamWriterOpen
    };
    code.extend([
        W::Call(linker.import(import)),
        W::LocalTee(local),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(linker.exception(Builtin::Document(
        documents::Class::UnsupportedEncoding,
    ))));
    code.push(W::End);
    Ok(())
}

pub(super) fn init<R: Read + Seek>(
    class: u32,
    charset: CharsetArg,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let scratch = if matches!(charset, CharsetArg::Default) {
        2
    } else {
        3
    };
    documents::nonnull(1, linker, code);
    encoder(charset, false, 2, scratch, linker, code)?;
    code.extend([W::LocalGet(0), cast(class), W::LocalGet(1), set(class, OUT)]);
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(scratch),
        set(class, HANDLE),
    ]);
    Ok(vec![EXTERN])
}

pub(super) fn wrap<R: Read + Seek>(
    charset: CharsetArg,
    param: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.builtin_instance(Builtin::Writer(OutputStreamWriter));
    documents::nonnull(1, linker, code);
    encoder(charset, false, param, local, linker, code)?;
    code.extend([W::LocalGet(1), W::LocalGet(local), W::StructNew(class)]);
    Ok(())
}

pub(super) fn file<R: Read + Seek>(
    charset: Option<u32>,
    stream: u32,
    options: u32,
    encoder_local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let charset_arg = if charset.is_some() {
        CharsetArg::Object
    } else {
        CharsetArg::Default
    };
    encoder(
        charset_arg,
        true,
        charset.unwrap_or(0),
        encoder_local,
        linker,
        code,
    )?;
    let writer = linker.builtin_instance(Builtin::Writer(OutputStreamWriter));
    code.extend([
        W::LocalGet(0),
        W::LocalGet(options),
        W::Call(stream),
        W::LocalGet(encoder_local),
        W::StructNew(writer),
    ]);
    Ok(())
}

pub(super) fn encoding<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend(get(class, OUT, 0));
    code.extend([
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    code.extend(get(class, HANDLE, 0));
    code.push(W::RefAsNonNull);
    template("[C", linker, code)?;
    code.extend([
        W::Call(linker.import(Import::StreamWriterEncoding)),
        W::StructNew(linker.runtime_string()),
    ]);
    Ok(Vec::new())
}

pub(super) fn write<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    open(class, linker, code);
    let chars = linker.classes.load("[C")?;
    documents::nonnull(1, linker, code);
    check_range(1, 2, 3, chars, linker, code);
    code.extend(get(class, HANDLE, 0));
    code.extend([
        W::RefAsNonNull,
        W::LocalGet(1),
        cast(chars),
        W::LocalGet(2),
        W::LocalGet(3),
        W::I32Const(0),
    ]);
    encode(class, 4, linker, code)
}

pub(super) fn change<R: Read + Seek>(
    class: u32,
    change: Change,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let close = matches!(change, Change::Close);
    let mut drain = Vec::from(get(class, HANDLE, 0));
    drain.extend([
        W::RefAsNonNull,
        W::RefNull(ARRAYS),
        W::I32Const(0),
        W::I32Const(0),
        W::I32Const(if close { 2 } else { 1 }),
    ]);
    let locals = encode(class, 1, linker, &mut drain)?;
    let flush = call(class, Builtin::OutputStream, "flush", "()V", linker)?;
    if close {
        let release = [
            W::LocalGet(0),
            cast(class),
            W::RefNull(EXTERN_HEAP),
            set(class, HANDLE),
        ];
        let version = linker.classes.target_release();
        if version == 21 || version <= 11 {
            return close_older(class, version, drain, locals, flush, release, linker, code);
        }
        drain.extend(get(class, OUT, 0));
        drain.push(W::Call(flush));
        return close_target(
            class,
            Builtin::OutputStream,
            drain,
            locals,
            release,
            linker,
            code,
        );
    }
    open(class, linker, code);
    code.extend(drain);
    code.extend(get(class, OUT, 0));
    code.push(W::Call(flush));
    Ok(locals)
}

fn close_older<R: Read + Seek>(
    class: u32,
    version: u16,
    drain: Vec<W<'static>>,
    mut locals: Vec<ValType>,
    flush: u32,
    release: [W<'static>; 4],
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend(get(class, OUT, 0));
    code.extend([W::RefIsNull, W::If(BlockType::Empty), W::Return, W::End]);
    let close = call(class, Builtin::OutputStream, "close", "()V", linker)?;
    if version <= 11 {
        code.extend(drain);
        code.extend(get(class, OUT, 0));
        code.push(W::Call(close));
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::RefNull(NULL_REF),
            set(class, OUT),
        ]);
        code.extend(release);
        return Ok(locals);
    }

    // OpenJDK 21 closes the target after draining, and closes it even if flush fails.
    let error = 1 + locals.len() as u32;
    let closing_error = error + 1;
    locals.extend([PAYLOAD; 2]);
    catch_operation(&drain, error, code);
    code.extend([W::LocalGet(error), W::RefIsNull, W::If(BlockType::Empty)]);
    let mut flushing = Vec::from(get(class, OUT, 0));
    flushing.push(W::Call(flush));
    catch_operation(&flushing, error, code);
    let mut closing = Vec::from(get(class, OUT, 0));
    closing.push(W::Call(close));
    catch_operation(&closing, closing_error, code);
    code.push(W::End);
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::RefNull(NULL_REF),
        set(class, OUT),
    ]);
    code.extend(release);
    for exception in [closing_error, error] {
        code.extend([
            W::LocalGet(exception),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(exception),
            W::Throw(exceptions::TAG),
            W::End,
        ]);
    }
    Ok(locals)
}

fn encode<R: Read + Seek>(
    class: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let bytes = template("[B", linker, code)?;
    let batch = template("[[B", linker, code)?;
    let (index, chunk, status) = (local + 1, local + 2, local + 3);
    let write = call(class, Builtin::OutputStream, "write", "([BII)V", linker)?;
    code.extend([
        W::Call(linker.import(Import::StreamWriterEncodeChecked)),
        W::LocalSet(status),
        W::LocalSet(local),
        W::I32Const(0),
        W::LocalSet(index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(local),
        cast(batch),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(local),
        cast(batch),
        W::LocalGet(index),
        W::ArrayGet(batch),
        W::LocalSet(chunk),
    ]);
    code.extend(get(class, OUT, 0));
    code.extend([
        W::LocalGet(chunk),
        W::I32Const(0),
        W::LocalGet(chunk),
        cast(bytes),
        W::ArrayLen,
        W::Call(write),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
    ]);
    code.extend([W::LocalGet(status), W::If(BlockType::Empty)]);
    coding_error(class, status, chunk, linker, code)?;
    code.push(W::End);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, ValType::I32])
}

fn coding_error<R: Read + Seek>(
    from: u32,
    status: u32,
    throwable: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use exceptions::io::Class;
    for (kind, negative) in [
        (Class::MalformedInput, false),
        (Class::UnmappableCharacter, true),
    ] {
        let builtin = Builtin::IoException(kind);
        let class = linker.exception(builtin);
        let initialize = linker
            .construct(
                from,
                &MethodRef {
                    class: builtin.name().into(),
                    name: "<init>".into(),
                    descriptor: "(I)V".into(),
                },
                class,
                class,
            )?
            .expect("coding exception constructor");
        if !negative {
            code.extend([
                W::LocalGet(status),
                W::I32Const(0),
                W::I32GtS,
                W::If(BlockType::Empty),
            ]);
        }
        code.extend([W::StructNewDefault(class), W::LocalTee(throwable)]);
        if negative {
            code.push(W::I32Const(0));
        }
        code.push(W::LocalGet(status));
        if negative {
            code.push(W::I32Sub);
        }
        code.extend([
            W::Call(initialize),
            W::LocalGet(throwable),
            W::Throw(exceptions::TAG),
        ]);
        if !negative {
            code.push(W::End);
        }
    }
    Ok(())
}

fn template<R: Read + Seek>(
    descriptor: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<u32> {
    let array = linker.classes.load(descriptor)?;
    code.extend([W::I32Const(0), W::ArrayNewDefault(array)]);
    Ok(array)
}
