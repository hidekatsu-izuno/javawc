use super::*;
use wasm_encoder::AbstractHeapType;

const PROGRAM: u32 = 0;
const PATTERN: u32 = 1;
pub(super) const FIELDS: &[ValType] = &[EXTERN, PAYLOAD];
const BUFFER: &str =
    "(Ljava/util/Date;Ljava/lang/StringBuffer;Ljava/text/FieldPosition;)Ljava/lang/StringBuffer;";
const STRING_ARG: &str = "(Ljava/lang/String;)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Base,
    Abstract,
    Init(u32),
    Apply,
    Pattern,
    DateOne,
    FormatObject,
    Render,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (DateFormat, "<init>", "()V") => Self::Base,
        (DateFormat, "format", "(Ljava/util/Date;)Ljava/lang/String;") => Self::DateOne,
        (DateFormat, "format", FORMAT_BUFFER) => Self::FormatObject,
        (DateFormat, "format", BUFFER) => Self::Abstract,
        (SimpleDateFormat, "<init>", "()V") => Self::Init(0),
        (SimpleDateFormat, "<init>", STRING_ARG) => Self::Init(1),
        (SimpleDateFormat, "<init>", "(Ljava/lang/String;Ljava/util/Locale;)V") => Self::Init(2),
        (SimpleDateFormat, "applyPattern", STRING_ARG) => Self::Apply,
        (SimpleDateFormat, "toPattern", STRING) => Self::Pattern,
        (SimpleDateFormat, "format", BUFFER) => Self::Render,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Base => PROTECTED,
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::DateOne | Self::FormatObject => PUBLIC | FINAL,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        Ok(match self {
            Self::Base => Vec::new(),
            Self::Abstract => {
                code.push(W::Unreachable);
                Vec::new()
            }
            Self::Init(params) => compile(class, params, false, linker, code)?,
            Self::Apply => compile(class, 1, true, linker, code)?,
            Self::Pattern => {
                read(class, 0, PATTERN, code);
                Vec::new()
            }
            Self::DateOne => render_one(class, linker, code)?,
            Self::FormatObject => render_object(linker, code)?,
            Self::Render => render(class, linker, code)?,
        })
    }
}

fn compile<R: Read + Seek>(
    class: u32,
    params: u32,
    apply: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let (program, error, actual) = (params + 1, params + 2, params + 3);
    let string = linker.runtime_string();
    let chars = linker.classes.load("[C")?;
    if params == 0 {
        code.extend([W::I32Const(0), W::ArrayNewDefault(chars)]);
    } else {
        nonnull(1, linker, code);
        code.extend(standard::text(1, string, chars));
    }
    if params == 2 {
        nonnull(2, linker, code);
        code.extend([
            W::LocalGet(2),
            W::RefCastNonNull(HeapType::Abstract {
                shared: false,
                ty: AbstractHeapType::Struct,
            }),
        ]);
    } else {
        code.push(W::RefNull(HeapType::Abstract {
            shared: false,
            ty: AbstractHeapType::Struct,
        }));
    }
    if apply {
        read(class, 0, PROGRAM, code);
    } else {
        code.push(W::RefNull(HeapType::Abstract {
            shared: false,
            ty: AbstractHeapType::Extern,
        }));
    }
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::I32Const(i32::from(params == 0)),
        W::Call(linker.import(Import::DatePattern)),
        W::LocalSet(actual),
        W::LocalSet(error),
        W::LocalSet(program),
        W::LocalGet(error),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(error),
        cast(chars),
        W::StructNew(string),
        W::LocalSet(error),
    ]);
    throw_message(
        Builtin::IllegalArgumentException,
        W::LocalGet(error),
        linker,
        code,
    );
    code.push(W::End);
    put(class, 0, PROGRAM, W::LocalGet(program), code);
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(actual),
        cast(chars),
        W::StructNew(string),
        write(class, PATTERN),
    ]);
    Ok(vec![EXTERN, PAYLOAD, PAYLOAD])
}

fn render_one<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let buffer = linker.builtin_instance(Builtin::StringBuffer);
    let position = linker.builtin_instance(FieldPosition.builtin());
    let init = constructor(class, Builtin::StringBuffer, buffer, "()V", linker)?;
    let render = virtual_call(DateFormat.builtin(), "format", BUFFER, linker)?;
    let to_string = virtual_call(Builtin::StringBuffer, "toString", STRING, linker)?;
    code.extend([
        W::StructNewDefault(buffer),
        W::LocalTee(2),
        W::Call(init),
        W::LocalGet(0),
        W::LocalGet(1),
        W::LocalGet(2),
        W::StructNewDefault(position),
        W::Call(render),
        W::Call(to_string),
    ]);
    Ok(vec![PAYLOAD])
}

fn render_object<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let date = linker.builtin_instance(Builtin::Date);
    let number = linker.classes.load_builtin(Builtin::Number);
    code.extend([
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(date)),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::RefTestNonNull(HeapType::Concrete(number)),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let message = concat::word("Cannot format given Object as a Date", linker);
    throw_message(
        Builtin::IllegalArgumentException,
        W::Call(message),
        linker,
        code,
    );
    let epoch = virtual_call(Builtin::Number, "longValue", "()J", linker)?;
    code.extend([
        W::End,
        W::LocalGet(1),
        W::Call(epoch),
        W::StructNew(date),
        W::LocalSet(1),
        W::End,
    ]);
    code.extend((0..4).map(W::LocalGet));
    code.push(W::Call(virtual_call(
        DateFormat.builtin(),
        "format",
        BUFFER,
        linker,
    )?));
    Ok(Vec::new())
}

fn render<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ORIGINAL: u32 = 4;
    const BEGIN: u32 = 5;
    const END: u32 = 6;
    const TEXT: u32 = 7;
    let position = linker.builtin_instance(FieldPosition.builtin());
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let length = virtual_call(Builtin::StringBuffer, "length", "()I", linker)?;
    let append = virtual_call(
        Builtin::StringBuffer,
        "append",
        "(Ljava/lang/String;)Ljava/lang/StringBuffer;",
        linker,
    )?;
    for parameter in [1, 3, 2] {
        nonnull(parameter, linker, code);
    }
    code.extend([W::LocalGet(2), W::Call(length), W::LocalSet(ORIGINAL)]);
    read(class, 0, PROGRAM, code);
    code.extend([W::RefAsNonNull, W::I32Const(0), W::ArrayNewDefault(chars)]);
    let get_time = virtual_call(Builtin::Date, "getTime", "()J", linker)?;
    code.extend([W::LocalGet(1), W::Call(get_time)]);
    read(position, 3, 0, code);
    code.extend([
        W::Call(linker.import(Import::DateRender)),
        W::LocalSet(END),
        W::LocalSet(BEGIN),
        W::LocalSet(TEXT),
        W::LocalGet(END),
        W::If(BlockType::Empty),
    ]);
    for index in [BEGIN, END] {
        code.extend([
            W::LocalGet(index),
            W::LocalGet(ORIGINAL),
            W::I32Add,
            W::LocalSet(index),
        ]);
    }
    code.push(W::End);
    put(position, 3, 1, W::LocalGet(BEGIN), code);
    put(position, 3, 2, W::LocalGet(END), code);
    code.extend([
        W::LocalGet(2),
        W::LocalGet(TEXT),
        cast(chars),
        W::StructNew(string),
        W::Call(append),
    ]);
    Ok(vec![ValType::I32, ValType::I32, ValType::I32, PAYLOAD])
}
