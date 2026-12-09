//! Guest AsyncContext and references to its request, response, and tasks.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use super::{
    Class,
    dispatch::unwrap_token,
    emit::{cast, get, set, virtual_method},
};
use crate::java::classfile::MethodRef;
use crate::wasm::{
    archive_runtime::{self as abi, Import},
    bytecode::{
        Body, Signature, Value,
        arrays::ARRAY_HEAP,
        classes::OBJECT,
        exceptions::{self, Builtin, PAYLOAD, TAG},
        link::{Linker, NULL_REF},
    },
};

pub(super) const ORIGINAL_REQUEST: u32 = 4;
pub(super) const EVENT: &str = "(Ljakarta/servlet/AsyncEvent;)V";
const GET_REQUEST: &str = "()Ljakarta/servlet/ServletRequest;";
const GET_RESPONSE: &str = "()Ljakarta/servlet/ServletResponse;";
pub(super) const REQUEST_RESPONSE: u32 = 4;
const REQUEST_ASYNC: u32 = 5;

#[derive(Clone, Copy)]
pub(super) enum Operation {
    State(i32),
    Start(bool),
    Context,
    Value(u32),
    Queue,
    Complete,
    SetTimeout,
    Timeout,
    Dispatch(u32),
    Listen(bool),
    CreateListener,
    Event(bool, Option<u32>),
}

impl Operation {
    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let mut locals = Vec::new();
        match self {
            Self::State(_) | Self::Context => {
                let action = if let Self::State(action) = self {
                    action
                } else {
                    abi::ASYNC_STARTED
                };
                code.extend(request_state(class, 0, action, linker));
                if matches!(self, Self::Context) {
                    require(linker, &mut code);
                    code.extend(get(class, REQUEST_ASYNC, 0));
                } else {
                    code.push(W::I32WrapI64);
                }
            }
            Self::Start(supplied) => {
                let (generation, context) = if supplied { (5, 6) } else { (1, 2) };
                if supplied {
                    locals.extend([PAYLOAD, PAYLOAD]);
                    validate_supplied(class, linker, &mut code);
                }
                locals.extend([ValType::I64, PAYLOAD]);
                let implementation =
                    linker.builtin_instance(Builtin::Servlet(Class::AsyncContextImpl));
                code.extend(request_state(class, 0, abi::ASYNC_START, linker));
                code.push(W::LocalTee(generation));
                require(linker, &mut code);
                code.extend(get(class, REQUEST_ASYNC, 0));
                code.extend([
                    W::LocalTee(context),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::StructNewDefault(implementation),
                    W::LocalSet(context),
                    W::LocalGet(context),
                    cast(implementation),
                ]);
                code.extend(get(class, 0, 0));
                code.extend([
                    set(implementation, 0),
                    W::LocalGet(context),
                    cast(implementation),
                    W::LocalGet(0),
                    set(implementation, ORIGINAL_REQUEST),
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(context),
                    set(class, REQUEST_ASYNC),
                    W::End,
                    W::LocalGet(context),
                    cast(implementation),
                    W::LocalGet(generation),
                    set(implementation, 1),
                    W::LocalGet(context),
                    cast(implementation),
                    W::LocalGet(if supplied { 1 } else { 0 }),
                    set(implementation, 2),
                    W::LocalGet(context),
                    cast(implementation),
                ]);
                if supplied {
                    code.push(W::LocalGet(2));
                } else {
                    code.extend(get(class, REQUEST_RESPONSE, 0));
                }
                code.extend([
                    set(implementation, 3),
                    W::LocalGet(context),
                    cast(implementation),
                ]);
                if supplied {
                    code.extend([W::LocalGet(0), W::LocalGet(1), W::RefEq]);
                    code.extend(get(class, REQUEST_RESPONSE, 0));
                    code.extend([W::LocalGet(2), W::RefEq, W::I32And]);
                } else {
                    code.push(W::I32Const(1));
                }
                code.push(set(implementation, 5));
                code.extend(get(class, 0, 0));
                code.extend([
                    W::LocalGet(generation),
                    W::I32Const(abi::ASYNC_ATTACH),
                    W::I64Const(0),
                    W::LocalGet(context),
                    W::Call(linker.import(Import::ServletAsync)),
                ]);
                require(linker, &mut code);
                code.push(W::LocalGet(context));
            }
            Self::Value(field) => {
                context_state(class, abi::ASYNC_VALID, false, false, linker, &mut code);
                require(linker, &mut code);
                code.extend(get(class, field, 0));
            }
            Self::Queue | Self::Complete | Self::SetTimeout | Self::Timeout => {
                let action = match self {
                    Self::Queue => {
                        super::super::nio::nonnull(1, linker, &mut code);
                        abi::ASYNC_QUEUE
                    }
                    Self::Complete => abi::ASYNC_COMPLETE,
                    Self::SetTimeout => abi::ASYNC_SET_TIMEOUT,
                    Self::Timeout => {
                        context_state(class, abi::ASYNC_VALID, false, false, linker, &mut code);
                        require(linker, &mut code);
                        abi::ASYNC_GET_TIMEOUT
                    }
                    _ => unreachable!(),
                };
                context_state(
                    class,
                    action,
                    matches!(self, Self::SetTimeout),
                    matches!(self, Self::Queue),
                    linker,
                    &mut code,
                );
                if !matches!(self, Self::Timeout) {
                    require(linker, &mut code);
                }
            }
            Self::Dispatch(path) => {
                if path == 2 {
                    let request = linker
                        .classes
                        .load_builtin(Builtin::Servlet(Class::RequestImpl));
                    code.extend(get(class, ORIGINAL_REQUEST, 0));
                    code.extend([
                        cast(request),
                        W::StructGet {
                            struct_type_index: request,
                            field_index: super::REQUEST_CONTEXT_FIELD,
                        },
                        W::LocalGet(1),
                        W::RefEq,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    code.extend(exceptions::throw_new(
                        linker.exception(Builtin::IllegalArgumentException),
                    ));
                    code.push(W::End);
                }
                code.extend(get(class, 0, 0));
                code.extend(get(class, 1, 0));
                if path == 0 {
                    code.push(W::RefNull(ARRAY_HEAP));
                } else {
                    super::super::nio::nonnull(path, linker, &mut code);
                    code.extend(get(linker.runtime_string(), 0, path));
                    code.push(W::RefCastNonNull(ARRAY_HEAP));
                }
                code.push(W::Call(linker.import(Import::ServletAsyncDispatch)));
                code.push(W::I64ExtendI32U);
                require(linker, &mut code);
            }
            Self::Listen(supplied) => {
                super::super::nio::nonnull(1, linker, &mut code);
                code.extend(get(class, 0, 0));
                code.extend(get(class, 1, 0));
                code.push(W::LocalGet(1));
                for local in 2..=3 {
                    code.push(if supplied {
                        W::LocalGet(local)
                    } else {
                        W::RefNull(NULL_REF)
                    });
                }
                code.extend([
                    W::I32Const(i32::from(supplied)),
                    W::Call(linker.import(Import::ServletAsyncListen)),
                    W::I64ExtendI32U,
                ]);
                require(linker, &mut code);
            }
            Self::CreateListener => {
                context_state(class, abi::ASYNC_VALID, false, false, linker, &mut code);
                require(linker, &mut code);
                create_component(Class::AsyncListener, linker, &mut code)?;
                locals.extend([PAYLOAD, PAYLOAD]);
            }
            Self::Event(supplied, throwable) => {
                event_constructor(class, supplied, throwable, linker, &mut code)?;
            }
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn event_constructor<R: Read + Seek>(
    class: u32,
    supplied: bool,
    throwable: Option<u32>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([W::LocalGet(0), cast(class), W::LocalGet(1), set(class, 0)]);
    for (field, name, descriptor) in [
        (1, "getRequest", GET_REQUEST),
        (2, "getResponse", GET_RESPONSE),
    ] {
        code.extend([W::LocalGet(0), cast(class)]);
        if supplied {
            code.push(W::LocalGet(field + 1));
        } else {
            super::super::nio::nonnull(1, linker, code);
            code.extend([
                W::LocalGet(1),
                W::Call(virtual_method(
                    OBJECT,
                    Class::AsyncContext,
                    name,
                    descriptor,
                    linker,
                )?),
            ]);
        }
        code.push(set(class, field));
    }
    code.extend([
        W::LocalGet(0),
        cast(class),
        throwable.map_or(W::RefNull(NULL_REF), W::LocalGet),
        set(class, 3),
    ]);
    Ok(())
}

pub(super) fn create_component<R: Read + Seek>(
    component: Class,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.classes.load_builtin(Builtin::Servlet(component));
    let failure = Builtin::Servlet(Class::Exception);
    let exception = linker.exception(failure);
    let constructor = linker
        .construct(
            OBJECT,
            &MethodRef {
                class: failure.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/lang/Throwable;)V".into(),
            },
            exception,
            exception,
        )?
        .expect("ServletException constructor");
    let lookup = reflection_call(
        Builtin::Class,
        "getConstructor",
        "([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;",
        linker,
    )?;
    let instantiate = reflection_call(
        Builtin::ReflectConstructor,
        "newInstance",
        "([Ljava/lang/Object;)Ljava/lang/Object;",
        linker,
    )?;
    linker.classes.load("[Ljava/lang/Class;")?;
    linker.classes.load("[Ljava/lang/Object;")?;
    let array = linker.classes.reference_array().expect("reference array");
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    super::super::nio::nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 0,
        },
        W::Call(lookup),
        W::ArrayNewFixed {
            array_type_index: array,
            array_size: 0,
        },
        W::Call(instantiate),
    ]);
    linker.checked_cast(class, 2, code);
    code.extend([W::LocalSet(2), W::Br(2)]);
    exceptions::close_catch(code);
    code.extend([
        W::LocalSet(2),
        W::Call(linker.initialize(exception)),
        W::StructNewDefault(exception),
        W::LocalTee(3),
        W::LocalGet(2),
        W::Call(constructor),
        W::LocalGet(3),
        W::Throw(TAG),
        W::End,
        W::LocalGet(2),
    ]);
    Ok(())
}

fn reflection_call<R: Read + Seek>(
    owner: Builtin,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    Ok(linker
        .virtual_call(
            OBJECT,
            &MethodRef {
                class: owner.name().into(),
                name: name.into(),
                descriptor: descriptor.into(),
            },
            false,
        )?
        .0)
}

pub(super) struct Notifications {
    event: u32,
    callbacks: [u32; 4],
}

impl Notifications {
    pub(super) fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Result<Self> {
        Ok(Self {
            event: linker.builtin_instance(Builtin::Servlet(Class::AsyncEvent)),
            callbacks: [
                virtual_method(OBJECT, Class::AsyncListener, "onComplete", EVENT, linker)?,
                virtual_method(OBJECT, Class::AsyncListener, "onTimeout", EVENT, linker)?,
                virtual_method(OBJECT, Class::AsyncListener, "onError", EVENT, linker)?,
                virtual_method(OBJECT, Class::AsyncListener, "onStartAsync", EVENT, linker)?,
            ],
        })
    }

    pub(super) fn emit(&self, context: u32) -> (Signature, Body) {
        let mut code = vec![W::LocalGet(1)];
        for (argument, field) in [(2, 2), (3, 3)] {
            code.extend([
                W::LocalGet(5),
                W::If(BlockType::Result(PAYLOAD)),
                W::LocalGet(argument),
                W::Else,
            ]);
            code.extend(get(context, field, 1));
            code.push(W::End);
        }
        code.extend([W::LocalGet(4), W::StructNew(self.event), W::LocalSet(7)]);
        for (kind, &callback) in self.callbacks.iter().enumerate() {
            code.extend([
                W::LocalGet(6),
                W::I32Const(kind as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::LocalGet(7),
                W::Call(callback),
                W::Return,
                W::End,
            ]);
        }
        code.push(W::End);
        let mut input = vec![Value::Ref(OBJECT); 5];
        input.extend([Value::Int, Value::Int]);
        (
            Signature {
                params: input,
                result: None,
            },
            Body::new([PAYLOAD], code),
        )
    }
}

fn validate_supplied<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    for (argument, base, wrapper) in [
        (1, Class::RequestImpl, Class::RequestWrapper),
        (2, Class::ResponseImpl, Class::ResponseWrapper),
    ] {
        let base = linker.classes.load_builtin(Builtin::Servlet(base));
        let wrapper = linker.classes.load_builtin(Builtin::Servlet(wrapper));
        unwrap_token(
            argument,
            base,
            wrapper,
            Builtin::IllegalStateException,
            linker,
            code,
        );
        code.extend(get(class, 0, 0));
        code.extend([W::I64Ne, W::If(BlockType::Empty)]);
        code.extend(exceptions::throw_new(
            linker.exception(Builtin::IllegalStateException),
        ));
        code.push(W::End);
    }
}

pub(super) fn request_state<R: Read + Seek>(
    class: u32,
    local: u32,
    action: i32,
    linker: &mut Linker<R>,
) -> Vec<W<'static>> {
    request_state_call(class, local, action, linker.import(Import::ServletAsync))
}

pub(super) fn request_state_call(
    class: u32,
    local: u32,
    action: i32,
    import: u32,
) -> Vec<W<'static>> {
    request_action(class, local, action, W::RefNull(NULL_REF), import)
}

pub(super) fn request_action(
    class: u32,
    local: u32,
    action: i32,
    argument: W<'static>,
    import: u32,
) -> Vec<W<'static>> {
    let mut code = get(class, 0, local).to_vec();
    code.extend([
        W::I64Const(0),
        W::I32Const(action),
        W::I64Const(0),
        argument,
        W::Call(import),
    ]);
    code
}

pub(super) fn read_listener<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    stream_listener(class, abi::ASYNC_READ_LISTENER, linker, code);
}

pub(super) fn stream_listener<R: Read + Seek>(
    class: u32,
    action: i32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    super::super::nio::nonnull(1, linker, code);
    code.extend(get(class, 0, 0));
    code.extend([
        W::I64Const(0),
        W::I32Const(action),
        W::I64Const(0),
        W::LocalGet(1),
        W::Call(linker.import(Import::ServletAsync)),
    ]);
    require(linker, code);
}

pub(super) fn require_ready<R: Read + Seek>(
    count: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(count),
        W::I32Const(abi::SERVLET_BODY_NOT_READY),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalStateException),
    ));
    code.push(W::End);
}

fn context_state<R: Read + Seek>(
    class: u32,
    action: i32,
    timeout: bool,
    task: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend(get(class, 0, 0));
    code.extend(get(class, 1, 0));
    code.extend([
        W::I32Const(action),
        if timeout {
            W::LocalGet(1)
        } else {
            W::I64Const(0)
        },
        if task {
            W::LocalGet(1)
        } else {
            W::RefNull(NULL_REF)
        },
        W::Call(linker.import(Import::ServletAsync)),
    ]);
}

fn require<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    code.extend([W::I64Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::IllegalStateException),
    ));
    code.push(W::End);
}
