use super::*;

const HANDLE: u32 = OUT + 1;

// StreamEncoder synchronizes independently of Writer.lock. Only the exact
// JDK 21 OutputStreamWriter uses a private lock. Subclasses lock the writer.
pub(super) fn init_monitor<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    init_lock(class, 1, code);
    if linker.classes.target_release() == 21 {
        let writer = linker
            .classes
            .load_builtin(Builtin::Writer(OutputStreamWriter));
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(0),
            W::Call(linker.object_class_function()),
            W::Call(linker.class_mirror(writer).1),
            W::RefEq,
            W::If(BlockType::Result(PAYLOAD)),
            W::StructNewDefault(linker.builtin_instance(Builtin::Object)),
            W::Else,
            W::LocalGet(0),
            W::End,
            set(class, supplied_encoder::MONITOR),
        ]);
    }
}

fn encoder<R: Read + Seek>(
    charset: CharsetArg,
    strict: bool,
    param: u32,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    documents::streams::charset_arg(charset, param, linker, code)?;
    open_encoder(strict, local, linker, code);
    Ok(())
}

fn open_encoder<R: Read + Seek>(
    strict: bool,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::I32Const(i32::from(strict)),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::StreamWriterFor)),
        W::LocalTee(local),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(linker.exception(Builtin::Document(
        documents::Class::UnsupportedEncoding,
    ))));
    code.push(W::End);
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
    if let Some(cs) = documents::streams::custom_charset(charset, 2, scratch + 1, linker, code)? {
        supplied_encoder::factory(class, cs, linker, code)?;
        code.extend([W::Return, W::End]);
    }
    init_monitor(class, linker, code);
    documents::streams::encoder_label(charset, 2, scratch + 1, linker, code)?;
    open_encoder(false, scratch, linker, code);
    code.extend([W::LocalGet(0), cast(class), W::LocalGet(1), set(class, OUT)]);
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(scratch),
        set(class, HANDLE),
    ]);
    Ok(vec![EXTERN, PAYLOAD])
}

// Use the same constructor as an explicit OutputStreamWriter, including
// calls to Charset.newEncoder for application-defined charsets.
pub(super) fn wrap<R: Read + Seek>(
    caller: u32,
    stream: u32,
    charset: Option<u32>,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let owner = Builtin::Writer(OutputStreamWriter);
    let writer = linker.builtin_instance(owner);
    let init = linker
        .construct(
            caller,
            &file_writer::constructor(
                owner,
                if charset.is_some() {
                    CHARSET
                } else {
                    STD_STREAM
                },
            ),
            writer,
            writer,
        )?
        .expect("OutputStreamWriter constructor");
    code.extend([
        W::StructNewDefault(writer),
        W::LocalTee(local),
        W::LocalGet(stream),
    ]);
    if let Some(cs) = charset {
        code.push(W::LocalGet(cs));
    }
    code.extend([W::Call(init), W::LocalGet(local)]);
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
    // Files.newBufferedWriter uses REPORT. Create the encoder before
    // opening the stream so a failing factory cannot truncate the file.
    if let Some(cs) = charset {
        documents::nonnull(cs, linker, code);
        documents::streams::require_encoder(cs, linker, code);
        let base = linker
            .classes
            .load_builtin(Builtin::Document(documents::Class::Charset));
        code.extend([
            W::LocalGet(cs),
            W::Call(linker.object_class_function()),
            W::Call(linker.class_mirror(base).1),
            W::RefEq,
            W::I32Eqz,
            W::If(BlockType::Result(PAYLOAD)),
        ]);
        let owner = Builtin::Writer(OutputStreamWriter);
        let writer = linker.builtin_instance(owner);
        let caller = linker.classes.load_builtin(Builtin::NioPath(
            crate::wasm::bytecode::filesystem::path::Class::Files,
        ));
        let init = linker
            .construct(
                caller,
                &file_writer::constructor(owner, CHARSET_ENCODER),
                writer,
                writer,
            )?
            .expect("encoder constructor");
        code.extend([
            W::LocalGet(cs),
            W::Call(call(
                caller,
                Builtin::Document(documents::Class::Charset),
                "newEncoder",
                "()Ljava/nio/charset/CharsetEncoder;",
                linker,
            )?),
            W::LocalSet(encoder_local + 1),
            W::StructNewDefault(writer),
            W::LocalTee(encoder_local + 2),
            W::LocalGet(0),
            W::LocalGet(options),
            W::Call(stream),
            W::LocalGet(encoder_local + 1),
            W::Call(init),
            W::LocalGet(encoder_local + 2),
        ]);
        code.push(W::Else);
    }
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
        W::LocalTee(encoder_local + 2),
        W::RefNull(NULL_REF),
        W::LocalGet(encoder_local + 2),
        W::LocalGet(encoder_local),
    ]);
    code.extend(supplied_encoder::empty_fields());
    if linker.classes.target_release() == 21 {
        code.push(W::StructNewDefault(
            linker.builtin_instance(Builtin::Object),
        ));
    }
    code.push(W::StructNew(writer));
    if charset.is_some() {
        code.push(W::End);
    }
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
    code.extend(get(class, supplied_encoder::ENCODER_OBJECT, 0));
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    supplied_encoder::encoding(class, 1, linker, code)?;
    code.push(W::End);
    code.extend(get(class, HANDLE, 0));
    code.push(W::RefAsNonNull);
    template("[C", linker, code)?;
    code.extend([
        W::Call(linker.import(Import::StreamWriterEncoding)),
        W::StructNew(linker.runtime_string()),
    ]);
    Ok(vec![PAYLOAD])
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
    code.extend(get(class, supplied_encoder::ENCODER_OBJECT, 0));
    code.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
    // Local slots 4 through 7 are reserved for the native batch path.
    let supplied = supplied_encoder::write(class, 8, linker, code)?;
    code.push(W::End);
    code.extend(get(class, HANDLE, 0));
    code.extend([
        W::RefAsNonNull,
        W::LocalGet(1),
        cast(chars),
        W::LocalGet(2),
        W::LocalGet(3),
        W::I32Const(0),
    ]);
    let mut locals = encode(class, 4, linker, code)?;
    locals.extend(supplied);
    Ok(locals)
}

pub(super) fn change<R: Read + Seek>(
    class: u32,
    change: Change,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let close = matches!(change, Change::Close);
    let mut drain = Vec::from(get(class, supplied_encoder::ENCODER_OBJECT, 0));
    drain.extend([W::RefIsNull, W::If(BlockType::Empty)]);
    drain.extend(get(class, HANDLE, 0));
    drain.extend([
        W::RefAsNonNull,
        W::RefNull(ARRAYS),
        W::I32Const(0),
        W::I32Const(0),
        W::I32Const(if close { 2 } else { 1 }),
    ]);
    let mut locals = encode(class, 1, linker, &mut drain)?;
    drain.push(W::Else);
    locals.extend(supplied_encoder::drain(
        class,
        close,
        1 + locals.len() as u32,
        linker,
        &mut drain,
    )?);
    drain.push(W::End);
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
    exceptions::io::coding_error(class, status, chunk, linker, code)?;
    code.push(W::End);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD, ValType::I32])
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
