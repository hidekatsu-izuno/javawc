use super::*;
use crate::wasm::bytecode::{collections, formatter, instant::static_call};

const STREAM: u32 = OUT + 1;
const AUTO: u32 = OUT + 2;
const ERROR: u32 = OUT + 3;
const FORMATTER: u32 = OUT + 4;

pub(super) fn init<R: Read + Seek>(
    class: u32,
    charset: Option<CharsetArg>,
    auto: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let mut locals = Vec::new();
    code.extend([W::LocalGet(0), cast(class)]);
    if let Some(charset) = charset {
        let scratch = 2 + u32::from(auto) + u32::from(matches!(charset, CharsetArg::Object));
        encoder::wrap(
            class,
            1,
            matches!(charset, CharsetArg::Object).then_some(3),
            scratch,
            linker,
            code,
        )?;
        buffered::wrap(scratch, linker, code)?;
        locals.push(PAYLOAD);
    } else {
        documents::nonnull(1, linker, code);
        code.push(W::LocalGet(1));
    }
    code.push(set(class, OUT));
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(get(class, OUT, 0));
    code.push(set(class, LOCK));
    if charset.is_some() {
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(1),
            set(class, STREAM),
        ]);
    }
    if auto {
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::LocalGet(2),
            set(class, AUTO),
        ]);
    }
    Ok(locals)
}

pub(super) fn file<R: Read + Seek>(
    class: u32,
    file: bool,
    charset: CharsetArg,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let local = if matches!(charset, CharsetArg::Default) {
        2
    } else {
        3
    };
    code.extend([W::LocalGet(0), cast(class)]);
    buffered_output(
        class,
        if file {
            OutputTarget::File
        } else {
            OutputTarget::Path
        },
        charset,
        local,
        linker,
        code,
    )?;
    code.push(set(class, OUT));
    code.extend([W::LocalGet(0), cast(class)]);
    code.extend(get(class, OUT, 0));
    code.push(set(class, LOCK));
    Ok(vec![PAYLOAD, PAYLOAD])
}

pub(super) fn write<R: Read + Seek>(
    class: u32,
    input: Input,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // The convenience overloads check the length before entering the I/O exception handler.
    if matches!(input, Input::Chars | Input::Text) {
        return forward(class, Class::PrintWriter, input, linker, code);
    }
    exceptions::open_catch(code);
    open(class, linker, code);
    code.extend(get(class, OUT, 0));
    code.extend((1..input.params()).map(W::LocalGet));
    code.extend([
        W::Call(writer(class, "write", input.descriptor(), linker)?),
        W::Return,
    ]);
    record_error(class, input.params(), true, linker, code)
}

pub(super) fn change<R: Read + Seek>(
    class: u32,
    change: Change,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let close = matches!(change, Change::Close);
    exceptions::open_catch(code);
    if close {
        code.extend(get(class, OUT, 0));
        code.extend([W::RefIsNull, W::If(BlockType::Empty), W::Return, W::End]);
    } else {
        open(class, linker, code);
    }
    code.extend(get(class, OUT, 0));
    code.push(W::Call(writer(class, change.method(), "()V", linker)?));
    if close {
        code.extend([
            W::LocalGet(0),
            cast(class),
            W::RefNull(NULL_REF),
            set(class, OUT),
        ]);
    }
    code.push(W::Return);
    record_error(class, 1, false, linker, code)
}

pub(super) fn print<R: Read + Seek>(
    class: u32,
    argument: Option<Argument>,
    array: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend([W::LocalGet(0), W::LocalGet(1)]);
    let descriptor = if array {
        CHARS
    } else if matches!(argument, Some(Argument::Primitive(Primitive::Char))) {
        CHAR
    } else {
        // write(String) is virtual. Preserve the exact valueOf result,
        // including a null reference returned by an object's toString().
        let parameter = match argument.expect("print value") {
            Argument::Object | Argument::String => "Ljava/lang/Object;",
            Argument::Primitive(primitive) => primitive.descriptor(),
        };
        code.push(W::Call(static_call(
            class,
            Builtin::String,
            "valueOf",
            &format!("({parameter})Ljava/lang/String;"),
            linker,
        )?));
        TEXT
    };
    code.push(W::Call(writer(class, "write", descriptor, linker)?));
    Ok(Vec::new())
}

pub(super) fn println<R: Read + Seek>(
    class: u32,
    descriptor: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    // Convert objects before locking. Their toString() may itself acquire locks.
    let descriptor = if descriptor == "(Ljava/lang/Object;)V" {
        code.extend([
            W::LocalGet(1),
            W::Call(static_call(
                class,
                Builtin::String,
                "valueOf",
                "(Ljava/lang/Object;)Ljava/lang/String;",
                linker,
            )?),
            W::LocalSet(1),
        ]);
        TEXT
    } else {
        descriptor
    };
    let start = code.len();
    let owner = Builtin::Writer(PrintWriter);
    code.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(call(class, owner, "print", descriptor, linker)?),
        W::LocalGet(0),
        W::Call(call(class, owner, "println", "()V", linker)?),
    ]);
    Ok(documents::synchronize(
        start,
        2,
        None,
        Vec::new(),
        get(class, LOCK, 0),
        linker,
        code,
    ))
}

pub(super) fn newline<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    exceptions::open_catch(code);
    open(class, linker, code);
    code.extend(get(class, OUT, 0));
    code.extend([
        W::Call(static_call(
            class,
            Builtin::System,
            "lineSeparator",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::Call(writer(class, "write", TEXT, linker)?),
    ]);
    code.extend(get(class, AUTO, 0));
    code.push(W::If(BlockType::Empty));
    code.extend(get(class, OUT, 0));
    code.extend([
        W::Call(writer(class, "flush", "()V", linker)?),
        W::End,
        W::Return,
    ]);
    record_error(class, 1, true, linker, code)
}

pub(super) fn format<R: Read + Seek>(
    class: u32,
    explicit: bool,
    alias: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let params = 3 + u32::from(explicit);
    if alias {
        let descriptor = if explicit { LOCAL_FORMAT } else { FORMAT };
        code.extend((0..params).map(W::LocalGet));
        code.push(W::Call(call(
            class,
            Builtin::Writer(PrintWriter),
            "format",
            descriptor,
            linker,
        )?));
        return Ok(Vec::new());
    }
    let start = code.len();
    let (locale, cached, error) = (params, params + 1, params + 2);
    let formatter = formatter::Class::Formatter.builtin();
    let concrete = linker.builtin_instance(formatter);
    let locale_method = call(class, formatter, "locale", "()Ljava/util/Locale;", linker)?;
    let format_method = call(class, formatter, "format", formatter::LOCAL_FORMAT, linker)?;
    exceptions::open_catch(code);
    open(class, linker, code);
    if explicit {
        code.push(W::LocalGet(1));
    } else {
        let default = static_call(
            class,
            Builtin::Collections(collections::Class::Locale),
            "getDefault",
            "()Ljava/util/Locale;",
            linker,
        )?;
        code.push(W::Call(default));
    }
    code.push(W::LocalSet(locale));
    code.extend(get(class, FORMATTER, 0));
    code.extend([
        W::LocalTee(cached),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(1),
        W::Else,
        W::LocalGet(cached),
        W::Call(locale_method),
        W::LocalGet(locale),
        W::RefEq,
        W::I32Eqz,
        W::End,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        cast(class),
        W::LocalGet(0),
        if explicit {
            W::LocalGet(locale)
        } else {
            W::Call(linker.format_locale())
        },
    ]);
    formatter::make(concrete, code);
    code.extend([
        W::LocalTee(cached),
        set(class, FORMATTER),
        W::End,
        W::LocalGet(cached),
        W::LocalGet(locale),
        W::LocalGet(params - 2),
        W::LocalGet(params - 1),
        W::Call(format_method),
        W::Drop,
    ]);
    code.extend(get(class, AUTO, 0));
    code.push(W::If(BlockType::Empty));
    code.extend(get(class, OUT, 0));
    code.extend([
        W::Call(writer(class, "flush", "()V", linker)?),
        W::End,
        W::LocalGet(0),
        W::Return,
    ]);
    record_error(class, error, true, linker, code)?;
    code.push(W::LocalGet(0));
    Ok(documents::synchronize(
        start,
        params,
        Some(PAYLOAD),
        vec![PAYLOAD; 3],
        get(class, LOCK, 0),
        linker,
        code,
    ))
}

pub(super) fn error<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    code.extend(get(class, OUT, 0));
    code.extend([
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(writer(class, "flush", "()V", linker)?),
        W::End,
    ]);
    for (owner, field) in [
        (Builtin::Writer(PrintWriter), OUT),
        (Builtin::PrintStream, STREAM),
    ] {
        let target = linker.classes.load_builtin(owner);
        code.extend(get(class, field, 0));
        code.extend([
            W::RefTestNonNull(HeapType::Concrete(target)),
            W::If(BlockType::Empty),
        ]);
        code.extend(get(class, field, 0));
        code.push(W::Call(call(class, owner, "checkError", "()Z", linker)?));
        code.extend(get(class, ERROR, 0));
        code.extend([W::I32Or, W::Return, W::End]);
    }
    code.extend(get(class, ERROR, 0));
    Ok(Vec::new())
}

pub(super) fn set_error(class: u32, error: i32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::I32Const(error),
        set(class, ERROR),
    ]);
}

fn record_error<R: Read + Seek>(
    class: u32,
    error: u32,
    interrupt: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    exceptions::close_catch(code);
    code.extend([
        W::LocalTee(error),
        W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::IOException))),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    code.extend([W::LocalGet(error), W::Throw(exceptions::TAG), W::End]);
    if interrupt {
        let interrupted = linker.exception(Builtin::Crypto(
            crate::wasm::bytecode::crypto::Class::InterruptedIo,
        ));
        let current = linker.current_thread();
        let restart = call(class, Builtin::Thread, "interrupt", "()V", linker)?;
        code.extend([
            W::LocalGet(error),
            W::RefTestNonNull(HeapType::Concrete(interrupted)),
            W::If(BlockType::Empty),
            W::Call(current),
            W::Call(restart),
            W::Else,
        ]);
    }
    set_error(class, 1, code);
    if interrupt {
        code.push(W::End);
    }
    Ok(vec![PAYLOAD])
}
