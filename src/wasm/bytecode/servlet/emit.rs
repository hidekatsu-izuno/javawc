use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, RefType, ValType};

use crate::{
    java::classfile::MethodRef,
    wasm::archive_runtime::{self as abi, Import},
};

use super::{Class, GET_STRING, HTTP_SERVICE, Method, Op};
use crate::wasm::bytecode::{
    Body, Signature,
    arrays::ARRAY_HEAP,
    collections,
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
    standard, writers,
};

impl Method {
    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        declaration: &MethodRef,
        signature: &Signature,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        match self.operation {
            Op::Abstract => code.push(W::Unreachable),
            Op::Noop => {}
            Op::Null => code.push(W::RefNull(NULL_REF)),
            Op::EmptyString => code.push(W::Call(linker.string_literal(&[]).1)),
            Op::Init => {
                code.extend([W::LocalGet(0), cast(class), W::LocalGet(1), set(class, 0)]);
                invoke(class, Class::Generic, "init", "()V", 1, linker, &mut code)?;
            }
            Op::GetConfig | Op::ConfigName => code.extend(get(class, 0, 0)),
            Op::Field(index) => code.extend(get(class, index, 0)),
            Op::Number(value) => code.push(W::I32Const(value)),
            Op::ContextLoader => code.push(W::Call(linker.loader(linker.application_loader()))),
            Op::ContextResource(operation) => {
                locals.extend(operation.emit(linker, &mut code)?);
            }
            Op::EventConstructor => {
                code.push(W::LocalGet(1));
                exceptions::check_nonnull(
                    &mut code,
                    1,
                    linker.exception(Builtin::IllegalArgumentException),
                );
                code.push(W::Drop);
                for argument in 1..signature.params.len() as u32 {
                    code.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(argument),
                        set(class, argument - 1),
                    ]);
                }
            }
            Op::ConfigDelegate => {
                code.extend(get(class, 0, 0));
                code.extend((1..signature.params.len() as u32).map(W::LocalGet));
                let method = virtual_method(
                    class,
                    Class::Config,
                    &declaration.name,
                    &declaration.descriptor,
                    linker,
                )?;
                code.push(W::Call(method));
            }
            Op::ConfigParameterNames => {
                code.extend(get(class, 1, 0));
                collections::enumerate(2, linker, &mut code);
            }
            Op::ConfigParameter => {
                parameter(class, linker, &mut code)?;
                locals.extend([PAYLOAD, ValType::I32]);
            }
            Op::Attribute(operation) => {
                return operation.emit(class, linker, code);
            }
            Op::Session(operation) => return operation.emit(class, signature, linker, code),
            Op::Dispatch(operation) => return operation.emit(class, linker, code),
            Op::Async(operation) => return operation.emit(class, linker, code),
            Op::Upgrade(operation) => return operation.emit(class, linker, code),
            Op::Multipart(operation) => return operation.emit(class, signature, linker, code),
            Op::ContinueFilter => {
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(linker.continue_filters()?),
                ]);
            }
            Op::SetWrapped => {
                code.push(W::LocalGet(1));
                exceptions::check_nonnull(
                    &mut code,
                    1,
                    linker.exception(Builtin::IllegalArgumentException),
                );
                code.extend([
                    W::Drop,
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    set(class, 0),
                ]);
            }
            Op::GetWrapped => code.extend(get(class, 0, 0)),
            Op::Delegate(api) => {
                code.extend(get(class, 0, 0));
                let target = linker.classes.load_builtin(Builtin::Servlet(api));
                let scratch = signature.params.len() as u32;
                linker.checked_cast(target, scratch, &mut code);
                locals.push(PAYLOAD);
                code.extend((1..scratch).map(W::LocalGet));
                let call = virtual_method(
                    class,
                    api,
                    &declaration.name,
                    &declaration.descriptor,
                    linker,
                )?;
                code.push(W::Call(call));
            }
            Op::Service => {
                for (argument, interface) in [(1, Class::HttpRequest), (2, Class::HttpResponse)] {
                    code.push(W::LocalGet(argument));
                    let reference = linker.classes.load_builtin(Builtin::Servlet(interface));
                    linker.checked_cast(reference, argument, &mut code);
                    code.push(W::Drop);
                }
                invoke(
                    class,
                    Class::Http,
                    "service",
                    HTTP_SERVICE,
                    3,
                    linker,
                    &mut code,
                )?;
            }
            Op::StaticService => {
                return super::static_output::service(class, linker, code);
            }
            Op::HttpService => {
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_method(
                        class,
                        Class::HttpRequest,
                        "getMethod",
                        GET_STRING,
                        linker,
                    )?),
                    W::LocalSet(3),
                ]);
                let equals = linker.string_equals();
                for (verb, method) in [
                    ("GET", "doGet"),
                    ("HEAD", "doHead"),
                    ("POST", "doPost"),
                    ("PUT", "doPut"),
                    ("DELETE", "doDelete"),
                ] {
                    let literal = linker
                        .string_literal(&verb.encode_utf16().collect::<Vec<_>>())
                        .1;
                    code.extend([
                        W::Call(literal),
                        W::LocalGet(3),
                        W::Call(equals),
                        W::If(BlockType::Empty),
                    ]);
                    invoke(
                        class,
                        Class::Http,
                        method,
                        HTTP_SERVICE,
                        3,
                        linker,
                        &mut code,
                    )?;
                    code.extend([W::Return, W::End]);
                }
                unsupported_method(class, linker, &mut code)?;
                locals.push(PAYLOAD);
            }
            Op::Head => invoke(
                class,
                Class::Http,
                "doGet",
                HTTP_SERVICE,
                3,
                linker,
                &mut code,
            )?,
            Op::MethodNotAllowed => unsupported_method(class, linker, &mut code)?,
            Op::Text(kind, name) => {
                let chars = linker.classes.load("[C")?;
                let string = linker.runtime_string();
                code.extend(get(class, 0, 0));
                code.push(W::I32Const(kind));
                if name {
                    code.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::If(BlockType::Result(array_ref())),
                        W::RefNull(ARRAY_HEAP),
                        W::Else,
                    ]);
                    code.extend(standard::text(1, string, chars));
                    code.push(W::End);
                } else {
                    code.push(W::RefNull(ARRAY_HEAP));
                }
                let local = signature.params.len() as u32;
                code.extend([
                    empty(chars),
                    W::Call(linker.import(Import::ServletText)),
                    W::LocalTee(local),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::RefNull(NULL_REF),
                    W::Else,
                    W::LocalGet(local),
                    W::StructNew(string),
                    W::End,
                ]);
                locals.push(PAYLOAD);
            }
            Op::Parameters(method) => return method.emit(class, linker, code),
            Op::GetWriter | Op::GetInput | Op::GetOutputStream => {
                if matches!(self.operation, Op::GetInput) {
                    code.extend(get(class, 0, 0));
                    code.extend([
                        W::I32Const(abi::SERVLET_BODY_SELECT),
                        W::Call(linker.import(Import::ServletBodyState)),
                        W::If(BlockType::Empty),
                    ]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::IllegalStateException),
                    ));
                    code.push(W::End);
                } else {
                    code.extend(get(class, 0, 0));
                    if matches!(self.operation, Op::GetWriter) {
                        code.extend([
                            W::RefNull(ARRAY_HEAP),
                            W::I32Const(-3),
                            W::Call(linker.import(Import::ServletWrite)),
                        ]);
                    } else {
                        code.extend([
                            W::I32Const(abi::SERVLET_OUTPUT_STREAM),
                            W::I64Const(0),
                            W::Call(linker.import(Import::ServletResponseOutput)),
                        ]);
                    }
                    success(linker, &mut code);
                }
                code.extend(get(class, 1, 0));
                code.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                code.extend([W::LocalGet(0), cast(class)]);
                code.extend(get(class, 0, 0));
                if matches!(self.operation, Op::GetWriter) {
                    writers::response(linker, &mut code);
                } else {
                    let stream_type = if matches!(self.operation, Op::GetInput) {
                        Class::InputImpl
                    } else {
                        Class::OutputImpl
                    };
                    code.push(W::StructNew(
                        linker.builtin_instance(Builtin::Servlet(stream_type)),
                    ));
                }
                code.extend([set(class, 1), W::End]);
                code.extend(get(class, 1, 0));
            }
            Op::ResponseOutput(action) => {
                code.extend(get(class, 0, 0));
                code.push(W::I32Const(action));
                match signature.params.get(1) {
                    None => code.push(W::I64Const(0)),
                    Some(super::super::Value::Long) => code.push(W::LocalGet(1)),
                    _ => code.extend([W::LocalGet(1), W::I64ExtendI32S]),
                }
                code.push(W::Call(linker.import(Import::ServletResponseOutput)));
                if action == abi::SERVLET_OUTPUT_RESET {
                    code.extend([
                        W::LocalTee(1),
                        W::I32Const(1),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                    ]);
                    code.extend([
                        W::LocalGet(0),
                        cast(class),
                        W::RefNull(NULL_REF),
                        set(class, 1),
                        W::End,
                        W::LocalGet(1),
                    ]);
                    locals.push(ValType::I32);
                }
                if action != abi::SERVLET_OUTPUT_GET_BUFFER_SIZE {
                    success(linker, &mut code);
                }
            }
            Op::OutputStream(operation) => return operation.emit(class, linker, code),
            Op::ReadByteBuffer => {
                locals = super::input::read_buffer(class, linker, &mut code)?;
            }
            Op::ReadListener => {
                super::asynchronous::read_listener(class, linker, &mut code);
            }
            Op::RequestTrailers(operation) => {
                locals = operation.emit(class, linker, &mut code)?;
            }
            Op::ReadBody { array, range, fill } => {
                code.extend(get(class, 0, 0));
                read_arguments(array, range, linker, &mut code)?;
                let local = signature.params.len() as u32;
                code.extend([
                    W::I32Const(i32::from(fill)),
                    W::Call(linker.import(Import::ServletReadBody)),
                    W::LocalTee(local),
                    W::I32Const(abi::SERVLET_BODY_ERROR),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::IOException),
                ));
                code.push(W::End);
                super::asynchronous::require_ready(local, linker, &mut code);
                code.push(W::LocalGet(local));
                locals.push(ValType::I32);
            }
            Op::ReadAll(limited) => {
                if limited {
                    code.extend([
                        W::LocalGet(1),
                        W::I32Const(0),
                        W::I32LtS,
                        W::If(BlockType::Empty),
                    ]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::IllegalArgumentException),
                    ));
                    code.push(W::End);
                }
                let bytes = linker.classes.load("[B")?;
                code.extend(get(class, 0, 0));
                code.extend([
                    W::I32Const(abi::SERVLET_BODY_BLOCKING),
                    W::Call(linker.import(Import::ServletBodyState)),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::IllegalStateException),
                ));
                code.push(W::End);
                code.extend(get(class, 0, 0));
                code.extend([
                    if limited {
                        W::LocalGet(1)
                    } else {
                        W::I32Const(-1)
                    },
                    empty(bytes),
                    W::Call(linker.import(Import::ServletReadAll)),
                ]);
                exceptions::check_nonnull(
                    &mut code,
                    signature.params.len() as u32,
                    linker.exception(Builtin::IOException),
                );
                locals.push(PAYLOAD);
            }
            Op::BodyState(state) => {
                code.extend(get(class, 0, 0));
                code.extend([
                    W::I32Const(state),
                    W::Call(linker.import(Import::ServletBodyState)),
                ]);
                if state == abi::SERVLET_BODY_CLOSE {
                    code.push(W::Drop);
                }
            }
            Op::BodyReady => {
                if linker.classes.builtin(class) == Some(Builtin::Servlet(Class::InputImpl)) {
                    code.extend(get(class, 0, 0));
                    code.extend([
                        W::I32Const(abi::SERVLET_BODY_READY),
                        W::Call(linker.import(Import::ServletBodyState)),
                    ]);
                } else {
                    code.push(W::I32Const(1));
                }
            }
            Op::Status(read) => {
                code.extend(get(class, 0, 0));
                code.extend([
                    if read { W::I32Const(0) } else { W::LocalGet(1) },
                    W::Call(linker.import(Import::ServletStatus)),
                ]);
                if !read {
                    success(linker, &mut code);
                }
            }
            Op::SendError(message) => {
                return super::error::send_error(class, message, linker, code);
            }
            Op::IsCommitted => {
                code.extend(get(class, 0, 0));
                code.push(W::Call(linker.import(Import::ServletIsCommitted)));
            }
            Op::Header(mode) => {
                let chars = linker.classes.load("[C")?;
                let string = linker.runtime_string();
                code.extend(get(class, 0, 0));
                if mode < 2 {
                    for argument in [1, 2] {
                        code.push(W::LocalGet(argument));
                        exceptions::check_nonnull(
                            &mut code,
                            argument,
                            linker.exception(Builtin::NullPointerException),
                        );
                        code.extend(standard::backing(string, chars));
                    }
                } else {
                    code.extend(standard::text(1, string, chars));
                    code.push(empty(chars));
                }
                code.extend([
                    W::I32Const(mode),
                    W::Call(linker.import(Import::ServletHeader)),
                ]);
                success(linker, &mut code);
            }
            Op::Redirect => {
                let chars = linker.classes.load("[C")?;
                let string = linker.runtime_string();
                let result = signature.params.len() as u32;
                code.extend(get(class, 0, 0));
                code.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::If(BlockType::Result(array_ref())),
                    W::RefNull(ARRAY_HEAP),
                    W::Else,
                ]);
                code.extend(standard::text(1, string, chars));
                code.extend([
                    W::End,
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(linker.import(Import::ServletRedirect)),
                    W::LocalTee(result),
                    W::I32Const(abi::SERVLET_REDIRECT_BAD_INPUT),
                    W::I32Eq,
                    W::If(BlockType::Empty),
                ]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::IllegalArgumentException),
                ));
                code.extend([W::End, W::LocalGet(result)]);
                success(linker, &mut code);
                locals.push(ValType::I32);
            }
            Op::RedirectDefault { status, clear } => code.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                if status {
                    W::LocalGet(2)
                } else {
                    W::I32Const(302)
                },
                if clear {
                    W::LocalGet(2)
                } else {
                    W::I32Const(1)
                },
                W::Call(virtual_method(
                    class,
                    Class::HttpResponse,
                    "sendRedirect",
                    "(Ljava/lang/String;IZ)V",
                    linker,
                )?),
            ]),
            Op::Flush => {
                code.extend(get(class, 0, 0));
                code.extend([
                    W::RefNull(ARRAY_HEAP),
                    W::I32Const(-1),
                    W::Call(linker.import(Import::ServletWrite)),
                ]);
                super::output::check_host_write(1, linker, &mut code);
                locals.push(ValType::I32);
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn parameter<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let array = linker.classes.load("[Ljava/lang/String;")?;
    let equals = linker.string_equals();
    let (params, index) = (2, 3);
    code.extend(get(class, 1, 0));
    code.extend([
        W::LocalSet(params),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(index),
        W::LocalGet(params),
        cast(array),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(params),
        cast(array),
        W::LocalGet(index),
        W::ArrayGet(array),
        W::LocalGet(1),
        W::Call(equals),
        W::If(BlockType::Empty),
        W::LocalGet(params),
        cast(array),
        W::LocalGet(index),
        W::I32Const(1),
        W::I32Add,
        W::ArrayGet(array),
        W::Return,
        W::End,
        W::LocalGet(index),
        W::I32Const(2),
        W::I32Add,
        W::LocalSet(index),
        W::Br(0),
        W::End,
        W::End,
        W::RefNull(NULL_REF),
    ]);
    Ok(())
}

fn unsupported_method<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(2),
        W::I32Const(405),
        W::Call(virtual_method(
            class,
            Class::HttpResponse,
            "setStatus",
            "(I)V",
            linker,
        )?),
    ]);
    Ok(())
}

pub(super) fn read_arguments<R: Read + Seek>(
    array: bool,
    range: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    if array {
        let bytes = linker.classes.load("[B")?;
        code.push(W::LocalGet(1));
        exceptions::check_nonnull(code, 1, linker.exception(Builtin::NullPointerException));
        code.push(cast(bytes));
        if range {
            code.extend([
                W::LocalGet(2),
                W::LocalGet(1),
                cast(bytes),
                W::ArrayLen,
                W::I32GtU,
                W::LocalGet(3),
                W::LocalGet(1),
                cast(bytes),
                W::ArrayLen,
                W::LocalGet(2),
                W::I32Sub,
                W::I32GtU,
                W::I32Or,
                W::If(BlockType::Empty),
            ]);
            code.extend(exceptions::throw_new(
                linker.exception(Builtin::IndexOutOfBoundsException),
            ));
            code.extend([W::End, W::LocalGet(2), W::LocalGet(3)]);
        } else {
            code.extend([W::I32Const(0), W::LocalGet(1), cast(bytes), W::ArrayLen]);
        }
    } else {
        code.extend([W::RefNull(ARRAY_HEAP), W::I32Const(0), W::I32Const(1)]);
    }
    Ok(())
}

pub(super) fn virtual_method<R: Read + Seek>(
    from: u32,
    class: Class,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    let reference = MethodRef {
        class: class.name().into(),
        name: name.into(),
        descriptor: descriptor.into(),
    };
    Ok(linker
        .virtual_call(from, &reference, Builtin::Servlet(class).is_interface())?
        .0)
}

fn invoke<R: Read + Seek>(
    from: u32,
    class: Class,
    name: &str,
    descriptor: &str,
    arguments: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend((0..arguments).map(W::LocalGet));
    code.push(W::Call(virtual_method(
        from, class, name, descriptor, linker,
    )?));
    Ok(())
}

fn success<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalStateException),
    ));
    code.push(W::End);
}

fn array_ref() -> ValType {
    ValType::Ref(RefType {
        nullable: true,
        heap_type: ARRAY_HEAP,
    })
}

fn empty(class: u32) -> W<'static> {
    W::ArrayNewFixed {
        array_type_index: class,
        array_size: 0,
    }
}

pub(super) fn cast(class: u32) -> W<'static> {
    W::RefCastNonNull(HeapType::Concrete(class))
}

pub(super) fn get(class: u32, field_index: u32, local: u32) -> [W<'static>; 3] {
    [
        W::LocalGet(local),
        cast(class),
        W::StructGet {
            struct_type_index: class,
            field_index,
        },
    ]
}

pub(super) fn set(class: u32, field_index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index,
    }
}
