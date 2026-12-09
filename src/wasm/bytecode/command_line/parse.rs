use super::*;

use crate::wasm::{
    archive_runtime::{Import, command_line as protocol},
    bytecode::{
        collections::Class as Collection,
        documents::{nonnull, virtual_call},
        exceptions::io::{Class as Io, SINGLE_FILE},
        filesystem::path::Class as Path,
        standard,
    },
};
use wasm_encoder::BlockType;

const ITERATOR: &str = "()Ljava/util/Iterator;";
const NEXT: &str = "()Ljava/lang/Object;";

struct Parser {
    string: u32,
    chars: u32,
    array: u32,
    storage: u32,
    add: u32,
}

impl Parser {
    fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        let array = linker.classes.load("[Ljava/lang/String;")?;
        Ok(Self {
            string: linker.runtime_string(),
            chars: linker.classes.load("[C")?,
            array,
            storage: linker
                .classes
                .reference_array()
                .context("argument array storage")?,
            add: call(
                Collection::Collection,
                "add",
                "(Ljava/lang/Object;)Z",
                linker,
            )?,
        })
    }

    fn templates(&self, code: &mut Vec<W<'static>>) {
        code.extend([
            W::I32Const(0),
            W::ArrayNewDefault(self.array),
            W::StructNewDefault(self.string),
        ]);
    }

    fn tokens<R: Read + Seek>(
        &self,
        text: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        code.extend(standard::text(text, self.string, self.chars));
        self.templates(code);
        code.push(W::Call(linker.import(Import::CommandLineTokens)));
    }

    fn append<R: Read + Seek>(
        &self,
        list: u32,
        array: u32,
        index: u32,
        checked_value: Option<u32>,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
        code.extend([
            W::I32Const(0),
            W::LocalSet(index),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(index),
            W::LocalGet(array),
            cast(self.storage),
            W::ArrayLen,
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(list),
            W::LocalGet(array),
            cast(self.storage),
            W::LocalGet(index),
            W::ArrayGet(self.storage),
        ]);
        if let Some(value) = checked_value {
            exceptions::check_nonnull(code, value, linker.exception(Builtin::NullPointerException));
        }
        code.push(W::Call(self.add));
        code.push(W::Drop);
        increment(index, code);
        code.extend([W::Br(0), W::End, W::End]);
    }
}

struct Locals {
    result: u32,
    input: u32,
    iterator: u32,
    argument: u32,
    tokens: u32,
    failure: u32,
    status: u32,
    index: u32,
}

impl Locals {
    fn new(params: u32) -> Self {
        let mut next = params..;
        let mut local = || next.next().unwrap();
        Self {
            result: local(),
            input: local(),
            iterator: local(),
            argument: local(),
            tokens: local(),
            failure: local(),
            status: local(),
            index: local(),
        }
    }

    fn types() -> Vec<ValType> {
        [PAYLOAD; 6].into_iter().chain([ValType::I32; 2]).collect()
    }
}

pub(super) fn parse<R: Read + Seek>(
    caller: u32,
    array_input: bool,
    environment: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let parser = Parser::new(linker)?;
    let locals = Locals::new(if environment { 2 } else { 1 });
    let (list, init) = constructor(
        caller,
        Builtin::Collections(Collection::ArrayList),
        "()V",
        linker,
    )?;
    new_list(list, init, locals.result, code);
    let input = if environment || array_input {
        new_list(list, init, locals.input, code);
        if environment {
            environment_input(caller, &parser, &locals, linker, code)?;
            let add_all = call(
                Collection::Collection,
                "addAll",
                "(Ljava/util/Collection;)Z",
                linker,
            )?;
            code.extend([
                W::LocalGet(locals.input),
                W::LocalGet(1),
                W::Call(add_all),
                W::Drop,
            ]);
        } else {
            nonnull(0, linker, code);
            parser.append(
                locals.input,
                0,
                locals.index,
                Some(locals.argument),
                linker,
                code,
            );
        }
        locals.input
    } else {
        0
    };

    let iterator = call(Collection::List, "iterator", ITERATOR, linker)?;
    let more = call(Collection::Iterator, "hasNext", "()Z", linker)?;
    let next = call(Collection::Iterator, "next", NEXT, linker)?;
    code.extend([
        W::LocalGet(input),
        W::Call(iterator),
        W::LocalSet(locals.iterator),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(locals.iterator),
        W::Call(more),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(locals.iterator),
        W::Call(next),
    ]);
    linker.checked_cast(parser.string, locals.argument, code);
    code.push(W::LocalSet(locals.argument));
    expand(caller, &parser, &locals, linker, code)?;
    code.extend([W::Br(0), W::End, W::End]);
    if array_input {
        copy_result(&parser, &locals, linker, code)?;
    } else {
        code.push(W::LocalGet(locals.result));
    }
    Ok(Locals::types())
}

fn new_list(class: u32, init: u32, local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::StructNewDefault(class),
        W::LocalTee(local),
        W::Call(init),
    ]);
}

fn environment_input<R: Read + Seek>(
    caller: u32,
    parser: &Parser,
    locals: &Locals,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let getenv = linker.call(
        caller,
        &MethodRef {
            class: Builtin::System.name().into(),
            name: "getenv".into(),
            descriptor: "(Ljava/lang/String;)Ljava/lang/String;".into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(0),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(getenv),
        W::LocalTee(locals.argument),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    parser.tokens(locals.argument, linker, code);
    code.extend([
        W::LocalTee(locals.tokens),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    throw(
        caller,
        Builtin::CommandLine(Class::UnmatchedQuote),
        STRING_ARG,
        W::LocalGet(0),
        locals.failure,
        linker,
        code,
    )?;
    code.push(W::End);
    parser.append(
        locals.input,
        locals.tokens,
        locals.index,
        None,
        linker,
        code,
    );
    code.extend([W::End, W::End]);
    Ok(())
}

fn expand<R: Read + Seek>(
    caller: u32,
    parser: &Parser,
    locals: &Locals,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    nonnull(locals.argument, linker, code);
    code.extend(standard::text(locals.argument, parser.string, parser.chars));
    code.extend([
        W::LocalTee(locals.tokens),
        cast(parser.chars),
        W::ArrayLen,
        W::I32Const(1),
        W::I32GtU,
        W::If(BlockType::Empty),
        W::LocalGet(locals.tokens),
        cast(parser.chars),
        W::I32Const(0),
        W::ArrayGetU(parser.chars),
        W::I32Const(i32::from(b'@')),
        W::I32Eq,
        W::If(BlockType::Empty),
        W::LocalGet(locals.tokens),
        cast(parser.chars),
        W::I32Const(1),
        W::ArrayGetU(parser.chars),
        W::I32Const(i32::from(b'@')),
        W::I32Eq,
        W::LocalSet(locals.status),
        W::LocalGet(locals.argument),
        W::I32Const(1),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(locals.argument),
        W::LocalGet(locals.status),
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    read_argument_file(caller, parser, locals, linker, code)?;
    // The arguments inserted by the file are literal, even if they start with '@'.
    parser.append(
        locals.result,
        locals.tokens,
        locals.index,
        None,
        linker,
        code,
    );
    code.extend([W::Br(3), W::End, W::End, W::End]);
    code.extend([
        W::LocalGet(locals.result),
        W::LocalGet(locals.argument),
        W::Call(parser.add),
        W::Drop,
    ]);
    Ok(())
}

fn read_argument_file<R: Read + Seek>(
    caller: u32,
    parser: &Parser,
    locals: &Locals,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let path = linker.call(
        caller,
        &MethodRef {
            class: Builtin::NioPath(Path::Paths).name().into(),
            name: "get".into(),
            descriptor: "(Ljava/lang/String;[Ljava/lang/String;)Ljava/nio/file/Path;".into(),
        },
        false,
    )?;
    code.extend([
        W::LocalGet(locals.argument),
        W::I32Const(0),
        W::ArrayNewDefault(parser.array),
        W::Call(path),
        W::Call(virtual_call(
            Builtin::NioPath(Path::Path),
            "toString",
            "()Ljava/lang/String;",
            linker,
        )?),
        W::LocalSet(locals.argument),
    ]);
    code.extend(standard::text(locals.argument, parser.string, parser.chars));
    code.push(W::I32Const(i32::from(linker.classes.target_release())));
    parser.templates(code);
    code.extend([
        W::Call(linker.import(Import::ReadCommandArguments)),
        W::LocalSet(locals.tokens),
        W::LocalTee(locals.status),
        W::If(BlockType::Empty),
    ]);
    for (status, class, signature) in [
        (
            protocol::FILE_MISSING,
            Builtin::IoException(Io::NoSuchFile),
            SINGLE_FILE,
        ),
        (
            protocol::FILE_DENIED,
            Builtin::IoException(Io::AccessDenied),
            SINGLE_FILE,
        ),
        (protocol::FILE_IO, Builtin::IOException, STRING_ARG),
    ] {
        code.extend([
            W::LocalGet(locals.status),
            W::I32Const(status),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        throw(
            caller,
            class,
            signature,
            W::LocalGet(locals.argument),
            locals.failure,
            linker,
            code,
        )?;
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(locals.status),
        W::I32Const(protocol::FILE_DIRECTORY),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    let message = super::super::concat::word("Is a directory", linker);
    throw(
        caller,
        Builtin::IOException,
        STRING_ARG,
        W::Call(message),
        locals.failure,
        linker,
        code,
    )?;
    code.push(W::End);
    code.extend([
        W::I32Const(0),
        W::LocalGet(locals.status),
        W::I32Sub,
        W::LocalSet(locals.status),
    ]);
    throw(
        caller,
        Builtin::IoException(Io::MalformedInput),
        "(I)V",
        W::LocalGet(locals.status),
        locals.failure,
        linker,
        code,
    )?;
    code.push(W::End);
    Ok(())
}

fn copy_result<R: Read + Seek>(
    parser: &Parser,
    locals: &Locals,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let size = call(Collection::List, "size", "()I", linker)?;
    let get = call(Collection::List, "get", "(I)Ljava/lang/Object;", linker)?;
    code.extend([
        W::LocalGet(locals.result),
        W::Call(size),
        W::LocalTee(locals.status),
        W::ArrayNewDefault(parser.array),
        W::LocalSet(locals.tokens),
        W::I32Const(0),
        W::LocalSet(locals.index),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(locals.index),
        W::LocalGet(locals.status),
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(locals.tokens),
        cast(parser.storage),
        W::LocalGet(locals.index),
        W::LocalGet(locals.result),
        W::LocalGet(locals.index),
        W::Call(get),
        W::ArraySet(parser.storage),
    ]);
    increment(locals.index, code);
    code.extend([W::Br(0), W::End, W::End, W::LocalGet(locals.tokens)]);
    Ok(())
}

pub(super) fn load_stream<R: Read + Seek>(
    caller: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let add = call(
        Collection::Collection,
        "add",
        "(Ljava/lang/Object;)Z",
        linker,
    )?;
    let close = virtual_call(Builtin::InputStream, "close", "()V", linker)?;
    let suppress = virtual_call(
        Builtin::Throwable,
        "addSuppressed",
        "(Ljava/lang/Throwable;)V",
        linker,
    )?;
    let kind = Builtin::CommandLine(Class::Tokenizer);
    let (tokenizer, init) = constructor(caller, kind, "(Ljava/io/Reader;)V", linker)?;
    let next = virtual_call(kind, "nextToken", "()Ljava/lang/String;", linker)?;
    const TOKENIZER: u32 = 2;
    const TOKEN: u32 = 3;
    const PRIMARY: u32 = 4;
    const SECONDARY: u32 = 5;

    nonnull(0, linker, code);
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend([W::StructNewDefault(tokenizer), W::LocalTee(TOKENIZER)]);
    code.push(W::LocalGet(0));
    let decoder = linker.import(Import::Utf8DecoderNew);
    crate::wasm::bytecode::resource::decoded_input::new([W::Call(decoder)], linker, code)?;
    code.extend([
        W::Call(init),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(TOKENIZER),
        W::Call(next),
        W::LocalTee(TOKEN),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(1),
        W::LocalGet(TOKEN),
        W::Call(add),
        W::Drop,
        W::Br(0),
        W::End,
        W::End,
    ]);
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.extend([W::LocalSet(PRIMARY), W::Block(BlockType::Empty)]);
    exceptions::open_catch(code);
    code.extend([W::LocalGet(0), W::Call(close), W::Br(2)]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(SECONDARY),
        W::LocalGet(PRIMARY),
        W::LocalGet(SECONDARY),
        W::Call(suppress),
        W::End,
        W::LocalGet(PRIMARY),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(0),
        W::Call(close),
    ]);
    Ok(vec![PAYLOAD; 4])
}

fn throw<R: Read + Seek>(
    caller: u32,
    builtin: Builtin,
    descriptor: &str,
    argument: W<'static>,
    temporary: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let (exception, init) = constructor(caller, builtin, descriptor, linker)?;
    code.extend([
        W::StructNewDefault(exception),
        W::LocalTee(temporary),
        argument,
        W::Call(init),
        W::LocalGet(temporary),
        W::Throw(exceptions::TAG),
    ]);
    Ok(())
}

fn call<R: Read + Seek>(
    owner: Collection,
    method: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    virtual_call(Builtin::Collections(owner), method, descriptor, linker)
}

fn increment(local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(local),
    ]);
}
