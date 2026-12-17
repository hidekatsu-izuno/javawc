//! Encoder identity bindings and replay through public JavaBeans operations.
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive, collections, concat::word, documents::nonnull, exceptions, link::NULL_REF,
};
use wasm_encoder::BlockType;

const ENCODER: Builtin = Builtin::Beans(Encoder);
const DELEGATE: Builtin = Builtin::Beans(PersistenceDelegate);
const DEFAULT: Builtin = Builtin::Beans(DefaultPersistenceDelegate);
const LISTENER: Builtin = Builtin::Beans(ExceptionListener);
const MAP: Builtin = Builtin::Collections(collections::Class::IdentityHashMap);
const STMT: Builtin = Builtin::Beans(Statement);
const EXPR: Builtin = Builtin::Beans(Expression);
const PD: Builtin = Builtin::Beans(PropertyDescriptor);
const MAP_GET: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
const MAP_PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const FIND: &str = "(Ljava/lang/Class;)Ljava/beans/PersistenceDelegate;";
const LISTENER_GET: &str = "()Ljava/beans/ExceptionListener;";
const WRITE: &str = "(Ljava/lang/Object;Ljava/beans/Encoder;)V";
const WRITE_EXPRESSION: &str = "(Ljava/beans/Expression;)V";
const WRITE_STATEMENT: &str = "(Ljava/beans/Statement;)V";
const MUTATES: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Z";
const INSTANTIATE: &str = "(Ljava/lang/Object;Ljava/beans/Encoder;)Ljava/beans/Expression;";
const INITIALIZE: &str =
    "(Ljava/lang/Class;Ljava/lang/Object;Ljava/lang/Object;Ljava/beans/Encoder;)V";
const INIT: &str = "(Ljava/lang/Object;Ljava/lang/String;[Ljava/lang/Object;)V";
const BOUND: &str = "(Ljava/lang/Object;Ljava/lang/Object;Ljava/lang/String;[Ljava/lang/Object;)V";
const INVOKE: &str = "(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;";
const BINDINGS: u32 = 0;
const DELEGATES: u32 = 1;
const ERRORS: u32 = 2;
const DEFAULT_ERRORS: u32 = 3;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    NewEncoder,
    Listener(bool),
    Report,
    Find,
    Register,
    Lookup(bool),
    Write,
    Replay(bool),
    Resolve,
    DelegateInit,
    WriteObject,
    Mutates(bool),
    Abstract,
    Init(bool),
    Instantiate,
    Initialize(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Encoder,"<init>","()V") => Self::NewEncoder,
        (Encoder,"getExceptionListener",LISTENER_GET) => Self::Listener(false),
        (Encoder,"setExceptionListener","(Ljava/beans/ExceptionListener;)V") => Self::Listener(true),
        (DefaultExceptionListener,"exceptionThrown","(Ljava/lang/Exception;)V") => Self::Report,
        (Encoder,"getPersistenceDelegate",FIND) => Self::Find,
        (Encoder,"setPersistenceDelegate","(Ljava/lang/Class;Ljava/beans/PersistenceDelegate;)V") => Self::Register,
        (Encoder,"get",MAP_GET) => Self::Lookup(false),
        (Encoder,"remove",MAP_GET) => Self::Lookup(true),
        (Encoder,"writeObject",SET_OBJECT) => Self::Write,
        (Encoder,"writeObject1",MAP_GET) => Self::Resolve,
        (Encoder,"writeStatement",WRITE_STATEMENT) => Self::Replay(false),
        (Encoder,"writeExpression",WRITE_EXPRESSION) => Self::Replay(true),
        (PersistenceDelegate,"<init>","()V") => Self::DelegateInit,
        (PersistenceDelegate,"writeObject",WRITE) => Self::WriteObject,
        (PersistenceDelegate,"mutatesTo",MUTATES) => Self::Mutates(false),
        (PersistenceDelegate,"instantiate",INSTANTIATE) => Self::Abstract,
        (PersistenceDelegate,"initialize",INITIALIZE) => Self::Initialize(false),
        (DefaultPersistenceDelegate,"<init>","()V") => Self::Init(false),
        (DefaultPersistenceDelegate,"<init>","([Ljava/lang/String;)V") => Self::Init(true),
        (DefaultPersistenceDelegate,"mutatesTo",MUTATES) => Self::Mutates(true),
        (DefaultPersistenceDelegate,"instantiate",INSTANTIATE) => Self::Instantiate,
        (DefaultPersistenceDelegate,"initialize",INITIALIZE) => Self::Initialize(true),
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Abstract => PROTECTED | ABSTRACT,
            Self::DelegateInit
            | Self::Mutates(_)
            | Self::Initialize(_)
            | Self::Instantiate
            | Self::Write => PROTECTED,
            Self::Resolve => PRIVATE,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::NewEncoder => {
                let (map, init) = ctor(MAP, "()V", l)?;
                for slot in [BINDINGS, DELEGATES] {
                    c.extend([W::StructNewDefault(map), W::LocalTee(1), W::Call(init)]);
                    c.extend(set(class, slot, W::LocalGet(1)));
                }
                let listener = l.builtin_instance(Builtin::Beans(DefaultExceptionListener));
                c.extend(set(class, DEFAULT_ERRORS, W::StructNewDefault(listener)));
                return Ok(vec![PAYLOAD]);
            }
            Self::Report => {
                let (init, err) = l.standard_error();
                c.extend([
                    W::Call(init),
                    W::GlobalGet(err),
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        Builtin::PrintStream,
                        "println",
                        SET_OBJECT,
                        l,
                    )?),
                    W::GlobalGet(err),
                    W::Call(word("Continuing ...", l)),
                    W::Call(virtual_call(
                        Builtin::PrintStream,
                        "println",
                        SET_STRING,
                        l,
                    )?),
                ]);
            }
            Self::Listener(true) => c.extend(set(class, ERRORS, W::LocalGet(1))),
            Self::Listener(false) => {
                c.extend(get(class, ERRORS, 0));
                c.extend([W::RefIsNull, W::If(BlockType::Result(PAYLOAD))]);
                c.extend(get(class, DEFAULT_ERRORS, 0));
                c.push(W::Else);
                c.extend(get(class, ERRORS, 0));
                c.push(W::End);
            }
            Self::Register => {
                c.extend(get(class, DELEGATES, 0));
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_call(MAP, "put", MAP_PUT, l)?),
                    W::Drop,
                ]);
            }
            Self::Find => {
                let (ty, init) = ctor(DEFAULT, "()V", l)?;
                c.extend(get(class, DELEGATES, 0));
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(MAP, "get", MAP_GET, l)?),
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::Block(BlockType::Empty),
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::BrIf(0),
                ]);
                // BeanInfo metadata is only consulted on a cache miss, after
                // explicit per-encoder registrations.
                exceptions::open_catch(c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(call(
                        class,
                        Builtin::Beans(Introspector),
                        "getBeanInfo",
                        info::DISCOVER,
                        l,
                    )?),
                    W::Call(virtual_call(
                        Builtin::Beans(BeanInfo),
                        "getBeanDescriptor",
                        "()Ljava/beans/BeanDescriptor;",
                        l,
                    )?),
                    W::Call(word("persistenceDelegate", l)),
                    W::Call(virtual_call(
                        Builtin::Beans(FeatureDescriptor),
                        "getValue",
                        "(Ljava/lang/String;)Ljava/lang/Object;",
                        l,
                    )?),
                    W::LocalSet(2),
                    W::Br(2),
                ]);
                exceptions::close_catch(c);
                c.extend([
                    W::LocalTee(3),
                    W::RefTestNonNull(HeapType::Concrete(
                        l.exception(Builtin::Beans(IntrospectionException)),
                    )),
                    W::BrIf(0),
                    W::LocalGet(3),
                    W::Throw(exceptions::TAG),
                    W::End,
                    W::LocalGet(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::StructNewDefault(ty),
                    W::LocalTee(2),
                    W::Call(init),
                    W::Else,
                    W::LocalGet(2),
                    W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(DELEGATE))),
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                ]);
                c.extend(exceptions::throw_new(
                    l.exception(Builtin::ClassCastException),
                ));
                c.extend([W::End, W::End]);
                c.extend(get(class, DELEGATES, 0));
                c.extend([
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(virtual_call(MAP, "put", MAP_PUT, l)?),
                    W::Drop,
                    W::End,
                    W::LocalGet(2),
                ]);
                return Ok(vec![PAYLOAD, PAYLOAD]);
            }
            Self::Lookup(remove) => {
                if !remove {
                    c.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::LocalGet(1),
                        W::LocalGet(0),
                        W::RefEq,
                        W::I32Or,
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(l.runtime_string())),
                        W::I32Or,
                        W::If(BlockType::Empty),
                        W::LocalGet(1),
                        W::Return,
                        W::End,
                    ]);
                }
                c.extend(get(class, BINDINGS, 0));
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        MAP,
                        if remove { "remove" } else { "get" },
                        MAP_GET,
                        l,
                    )?),
                ]);
            }
            Self::Write => {
                c.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::RefEq,
                    W::I32Or,
                    W::If(BlockType::Empty),
                    W::Return,
                    W::End,
                ]);
                // Immutable platform values already have the correct value in the new graph.
                for builtin in [Builtin::Class, Builtin::String, Builtin::Enum]
                    .into_iter()
                    .chain(Primitive::VALUES.into_iter().map(Builtin::Wrapper))
                {
                    c.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(l.classes.load_builtin(builtin))),
                        W::If(BlockType::Empty),
                    ]);
                    c.extend(get(class, BINDINGS, 0));
                    c.extend([
                        W::LocalGet(1),
                        W::LocalGet(1),
                        W::Call(virtual_call(MAP, "put", MAP_PUT, l)?),
                        W::Drop,
                        W::Return,
                        W::End,
                    ]);
                }
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(Builtin::Object, "getClass", GET_CLASS, l)?),
                    W::Call(virtual_call(ENCODER, "getPersistenceDelegate", FIND, l)?),
                    W::LocalGet(1),
                    W::LocalGet(0),
                    W::Call(virtual_call(DELEGATE, "writeObject", WRITE, l)?),
                ]);
            }
            Self::Resolve => {
                let find = virtual_call(ENCODER, "get", MAP_GET, l)?;
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(find),
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(protected_call(ENCODER, "writeObject", SET_OBJECT, l)?),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(find),
                    W::LocalSet(2),
                    W::End,
                    W::LocalGet(2),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Replay(expr) => return replay(class, expr, l, c),
            Self::DelegateInit => {}
            Self::Abstract => c.push(W::Unreachable),
            Self::WriteObject => {
                nonnull(2, l, c);
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::Call(virtual_call(ENCODER, "get", MAP_GET, l)?),
                    W::LocalTee(3),
                    W::Call(protected_call(DELEGATE, "mutatesTo", MUTATES, l)?),
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(virtual_call(Builtin::Object, "getClass", GET_CLASS, l)?),
                    W::LocalGet(1),
                    W::LocalGet(3),
                    W::LocalGet(2),
                    W::Call(protected_call(DELEGATE, "initialize", INITIALIZE, l)?),
                    W::Else,
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::Call(virtual_call(ENCODER, "remove", MAP_GET, l)?),
                    W::Drop,
                    W::LocalGet(2),
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(protected_call(DELEGATE, "instantiate", INSTANTIATE, l)?),
                    W::Call(virtual_call(
                        ENCODER,
                        "writeExpression",
                        WRITE_EXPRESSION,
                        l,
                    )?),
                    W::End,
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Init(named) => {
                if named {
                    c.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        cast(class),
                        W::LocalGet(1),
                        W::Call(l.object_clone()),
                        W::StructSet {
                            struct_type_index: class,
                            field_index: 0,
                        },
                        W::End,
                    ]);
                }
            }
            Self::Mutates(named) => {
                for i in [1, 2] {
                    c.extend([
                        W::LocalGet(i),
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                        W::I32Const(0),
                        W::Return,
                        W::End,
                    ]);
                }
                if named {
                    c.extend(get(class, 0, 0));
                    c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                    c.extend(get(class, 0, 0));
                    c.extend([
                        cast(l.classes.load("[Ljava/lang/String;")?),
                        W::ArrayLen,
                        W::If(BlockType::Empty),
                        W::LocalGet(1),
                        W::Call(virtual_call(Builtin::Object, "getClass", GET_CLASS, l)?),
                        W::Call(word("equals", l)),
                        W::Call(l.class_mirror(OBJECT).1),
                        W::ArrayNewFixed {
                            array_type_index: l.classes.load("[Ljava/lang/Class;")?,
                            array_size: 1,
                        },
                        W::Call(virtual_call(
                            Builtin::Class,
                            "getMethod",
                            "(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;",
                            l,
                        )?),
                        W::Call(virtual_call(
                            Builtin::Method,
                            "getDeclaringClass",
                            GET_CLASS,
                            l,
                        )?),
                        W::LocalGet(1),
                        W::Call(virtual_call(Builtin::Object, "getClass", GET_CLASS, l)?),
                        W::RefEq,
                        W::If(BlockType::Empty),
                        W::LocalGet(1),
                        W::LocalGet(2),
                        W::Call(virtual_call(Builtin::Object, "equals", EQUALS, l)?),
                        W::Return,
                        W::End,
                        W::End,
                        W::End,
                    ]);
                }
                let class_of = virtual_call(Builtin::Object, "getClass", GET_CLASS, l)?;
                c.extend([
                    W::LocalGet(1),
                    W::Call(class_of),
                    W::LocalGet(2),
                    W::Call(class_of),
                    W::RefEq,
                ]);
            }
            Self::Instantiate => return instantiate(class, l, c),
            Self::Initialize(default) => return initialize(class, default, l, c),
        }
        Ok(vec![])
    }
}

fn protected_call<R: Read + Seek>(
    owner: Builtin,
    name: &str,
    descriptor: &str,
    l: &mut Linker<R>,
) -> Result<u32> {
    let caller = l.classes.load_builtin(owner);
    Ok(
        l.virtual_call(caller, &reference(owner, name, descriptor), false)?
            .0,
    )
}

fn ctor<R: Read + Seek>(owner: Builtin, desc: &str, l: &mut Linker<R>) -> Result<(u32, u32)> {
    let ty = l.builtin_instance(owner);
    let init = l
        .construct(OBJECT, &reference(owner, "<init>", desc), ty, ty)?
        .expect("public persistence constructor");
    Ok((ty, init))
}

// Re-evaluate the invocation with translated target and arguments. Register
// the new value before initialization so back-references resolve immediately.
fn replay<R: Read + Seek>(
    class: u32,
    expr: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const OLD: u32 = 2;
    const TARGET: u32 = 3;
    const ARGS: u32 = 4;
    const COPY: u32 = 5;
    const VALUE: u32 = 6;
    const INDEX: u32 = 7;
    let resolve = l
        .special_call(class, &reference(ENCODER, "writeObject1", MAP_GET), false)?
        .0;
    let objects = l.classes.load("[Ljava/lang/Object;")?;
    let (ty, init) = ctor(if expr { EXPR } else { STMT }, INIT, l)?;
    nonnull(1, l, c);
    exceptions::open_catch(c);
    if expr {
        c.extend([
            W::LocalGet(1),
            W::Call(virtual_call(EXPR, "getValue", GET_OBJECT, l)?),
            W::LocalSet(OLD),
            W::LocalGet(0),
            W::LocalGet(OLD),
            W::Call(virtual_call(ENCODER, "get", MAP_GET, l)?),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
    }
    c.extend([
        W::LocalGet(0),
        W::LocalGet(1),
        W::Call(virtual_call(STMT, "getTarget", GET_OBJECT, l)?),
        W::Call(resolve),
        W::LocalSet(TARGET),
        W::LocalGet(1),
        W::Call(virtual_call(
            STMT,
            "getArguments",
            "()[Ljava/lang/Object;",
            l,
        )?),
        W::LocalSet(ARGS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(ARGS),
        cast(objects),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ARGS),
        cast(objects),
        W::LocalGet(INDEX),
        W::LocalGet(0),
        W::LocalGet(ARGS),
        cast(objects),
        W::LocalGet(INDEX),
        W::ArrayGet(objects),
        W::Call(resolve),
        W::ArraySet(objects),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::StructNewDefault(ty),
        W::LocalTee(COPY),
        W::LocalGet(TARGET),
        W::LocalGet(1),
        W::Call(virtual_call(STMT, "getMethodName", GET_STRING, l)?),
        W::LocalGet(ARGS),
        W::Call(init),
    ]);
    if expr {
        c.extend([
            W::LocalGet(COPY),
            W::Call(virtual_call(EXPR, "getValue", GET_OBJECT, l)?),
            W::LocalSet(VALUE),
        ]);
        c.extend(get(class, BINDINGS, 0));
        c.extend([
            W::LocalGet(OLD),
            W::LocalGet(VALUE),
            W::Call(virtual_call(MAP, "put", MAP_PUT, l)?),
            W::Drop,
            W::LocalGet(VALUE),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
            W::LocalGet(0),
            W::LocalGet(OLD),
            W::Call(protected_call(ENCODER, "writeObject", SET_OBJECT, l)?),
        ]);
    } else {
        c.extend([
            W::LocalGet(TARGET),
            W::LocalGet(0),
            W::RefEq,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(COPY),
            W::Call(virtual_call(STMT, "execute", "()V", l)?),
            W::End,
        ]);
    }
    c.push(W::Return);
    exceptions::close_catch(c);
    report(0, VALUE, l, c)?;
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}

fn report<R: Read + Seek>(
    encoder: u32,
    error: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalTee(error),
        W::RefTestNonNull(HeapType::Concrete(l.exception(Builtin::Exception))),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(error),
        W::Throw(exceptions::TAG),
        W::End,
        W::LocalGet(encoder),
        W::Call(virtual_call(
            ENCODER,
            "getExceptionListener",
            LISTENER_GET,
            l,
        )?),
        W::LocalGet(error),
        W::Call(virtual_call(
            LISTENER,
            "exceptionThrown",
            "(Ljava/lang/Exception;)V",
            l,
        )?),
    ]);
    Ok(())
}

fn properties<R: Read + Seek>(
    ty: u32,
    local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<u32> {
    c.extend([
        W::LocalGet(ty),
        W::Call(call(
            OBJECT,
            Builtin::Beans(Introspector),
            "getBeanInfo",
            info::DISCOVER,
            l,
        )?),
        W::Call(virtual_call(
            Builtin::Beans(BeanInfo),
            "getPropertyDescriptors",
            "()[Ljava/beans/PropertyDescriptor;",
            l,
        )?),
        W::LocalSet(local),
    ]);
    l.classes.load("[Ljava/beans/PropertyDescriptor;")
}

fn instantiate<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const TYPE: u32 = 3;
    const NAMES: u32 = 4;
    const ARGS: u32 = 5;
    const DESCRIPTORS: u32 = 6;
    const PROPERTY: u32 = 7;
    const RESULT: u32 = 8;
    const I: u32 = 9;
    const J: u32 = 10;
    const NAME: u32 = 11;
    let strings = l.classes.load("[Ljava/lang/String;")?;
    let objects = l.classes.load("[Ljava/lang/Object;")?;
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::Object, "getClass", GET_CLASS, l)?),
        W::LocalSet(TYPE),
    ]);
    c.extend(get(class, 0, 0));
    c.extend([
        W::LocalTee(NAMES),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(NAMES),
        cast(strings),
        W::ArrayLen,
        W::ArrayNewDefault(objects),
        W::LocalSet(ARGS),
    ]);
    let descriptors = properties(TYPE, DESCRIPTORS, l, c)?;
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(I),
        W::LocalGet(NAMES),
        cast(strings),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::I32Const(0),
        W::LocalSet(J),
        // Each constructor argument is independent. Report failures and
        // leave the corresponding array slot null before trying the next.
        W::Block(BlockType::Empty),
    ]);
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(NAMES),
        cast(strings),
        W::LocalGet(I),
        W::ArrayGet(strings),
        W::LocalTee(NAME),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::Call(word("Property name is null", l)),
        c,
    );
    let state = l.exception(Builtin::IllegalStateException);
    let concat = l.concatenate_strings(2);
    let property_error = |prefix, c: &mut Vec<W<'static>>| {
        exceptions::throw_new_with_detail(
            state,
            [W::Call(prefix), W::LocalGet(NAME), W::Call(concat)],
            c,
        );
    };
    c.extend([
        W::End,
        W::Loop(BlockType::Empty),
        W::LocalGet(J),
        W::LocalGet(DESCRIPTORS),
        cast(descriptors),
        W::ArrayLen,
        W::I32GeU,
        W::If(BlockType::Empty),
    ]);
    property_error(word("Could not find property by the name ", l), c);
    c.extend([
        W::End,
        W::LocalGet(DESCRIPTORS),
        cast(descriptors),
        W::LocalGet(J),
        W::ArrayGet(descriptors),
        W::LocalSet(PROPERTY),
        W::LocalGet(J),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(J),
        W::LocalGet(PROPERTY),
        W::Call(virtual_call(
            Builtin::Beans(FeatureDescriptor),
            "getName",
            GET_STRING,
            l,
        )?),
        W::LocalGet(NAME),
        W::Call(virtual_call(Builtin::String, "equals", EQUALS, l)?),
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(PROPERTY),
        W::Call(virtual_call(PD, "getReadMethod", GET_METHOD, l)?),
        W::LocalTee(RESULT),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    property_error(word("Could not find getter for the property ", l), c);
    c.extend([
        W::End,
        W::LocalGet(ARGS),
        cast(objects),
        W::LocalGet(I),
        W::LocalGet(RESULT),
        W::LocalGet(1),
        W::RefNull(NULL_REF),
        W::Call(virtual_call(Builtin::Method, "invoke", INVOKE, l)?),
        W::ArraySet(objects),
        W::End,
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    nonnull(2, l, c);
    report(2, RESULT, l, c)?;
    c.extend([
        W::End,
        W::LocalGet(I),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(I),
        W::Br(0),
        W::End,
        W::End,
        W::End,
    ]);
    let (ty, init) = ctor(EXPR, BOUND, l)?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(RESULT),
        W::LocalGet(1),
        W::LocalGet(TYPE),
        W::Call(word("new", l)),
        W::LocalGet(ARGS),
        W::Call(init),
        W::LocalGet(RESULT),
    ]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
        PAYLOAD,
    ])
}

fn initialize<R: Read + Seek>(
    class: u32,
    default: bool,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const SUPER: u32 = 5;
    const PROPERTIES: u32 = 6;
    const PROPERTY: u32 = 7;
    const READ: u32 = 8;
    const WRITE: u32 = 9;
    const VALUE: u32 = 10;
    const STATEMENT: u32 = 11;
    const INDEX: u32 = 12;
    const CURRENT: u32 = 13;
    c.extend([
        W::LocalGet(1),
        W::Call(virtual_call(Builtin::Class, "getSuperclass", GET_CLASS, l)?),
        W::LocalTee(SUPER),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::LocalGet(SUPER),
        W::Call(virtual_call(ENCODER, "getPersistenceDelegate", FIND, l)?),
        W::LocalGet(SUPER),
        W::LocalGet(2),
        W::LocalGet(3),
        W::LocalGet(4),
        W::Call(protected_call(DELEGATE, "initialize", INITIALIZE, l)?),
        W::End,
    ]);
    if !default {
        return Ok(vec![PAYLOAD]);
    }
    c.extend([
        W::LocalGet(1),
        W::LocalGet(2),
        W::Call(virtual_call(Builtin::Object, "getClass", GET_CLASS, l)?),
        W::RefEq,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::Return,
        W::End,
    ]);
    let props = properties(1, PROPERTIES, l, c)?;
    let (ty, init) = ctor(STMT, INIT, l)?;
    let (expr, bind) = ctor(EXPR, BOUND, l)?;
    let objects = l.classes.load("[Ljava/lang/Object;")?;
    c.extend([
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(PROPERTIES),
        cast(props),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(PROPERTIES),
        cast(props),
        W::LocalGet(INDEX),
        W::ArrayGet(props),
        W::LocalSet(PROPERTY),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::LocalGet(PROPERTY),
        W::Call(word("transient", l)),
        W::Call(virtual_call(
            Builtin::Beans(FeatureDescriptor),
            "getValue",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            l,
        )?),
        W::I32Const(1),
        W::Call(l.wrapper_factory(Primitive::Boolean)),
        W::RefEq,
        W::BrIf(0),
        W::LocalGet(PROPERTY),
        W::Call(virtual_call(PD, "getReadMethod", GET_METHOD, l)?),
        W::LocalTee(READ),
        W::RefIsNull,
        W::BrIf(0),
        W::LocalGet(PROPERTY),
        W::Call(virtual_call(PD, "getWriteMethod", GET_METHOD, l)?),
        W::LocalTee(WRITE),
        W::RefIsNull,
        W::BrIf(0),
    ]);
    exceptions::open_catch(c);
    let read = virtual_call(Builtin::Method, "invoke", INVOKE, l)?;
    c.extend([
        W::LocalGet(READ),
        W::LocalGet(2),
        W::RefNull(NULL_REF),
        W::Call(read),
        W::LocalSet(VALUE),
        W::LocalGet(READ),
        W::LocalGet(3),
        W::RefNull(NULL_REF),
        W::Call(read),
        W::LocalSet(CURRENT),
        // Bind an existing child in the destination graph before considering
        // a setter. Its delegate can initialize the child in place.
        W::StructNewDefault(expr),
        W::LocalTee(STATEMENT),
        W::LocalGet(VALUE),
        W::LocalGet(2),
        W::LocalGet(READ),
        W::Call(virtual_call(Builtin::Method, "getName", GET_STRING, l)?),
        W::I32Const(0),
        W::ArrayNewDefault(objects),
        W::Call(bind),
        W::LocalGet(4),
        W::LocalGet(STATEMENT),
        W::Call(virtual_call(ENCODER, "writeExpression", WRITE_EXPRESSION, l)?),
        // A getter returning null on the destination supplied no binding.
        W::LocalGet(VALUE),
        W::RefIsNull,
        W::I32Eqz,
        W::LocalGet(4),
        W::LocalGet(VALUE),
        W::Call(virtual_call(ENCODER, "get", MAP_GET, l)?),
        W::RefIsNull,
        W::I32And,
        W::If(BlockType::Empty),
        W::LocalGet(4),
        W::LocalGet(VALUE),
        W::Call(protected_call(ENCODER, "writeObject", SET_OBJECT, l)?),
        W::End,
        W::LocalGet(CURRENT),
        W::LocalGet(4),
        W::LocalGet(VALUE),
        W::Call(virtual_call(ENCODER, "get", MAP_GET, l)?),
        W::Call(call(
            class,
            Builtin::Objects,
            "equals",
            "(Ljava/lang/Object;Ljava/lang/Object;)Z",
            l,
        )?),
        W::BrIf(2),
        W::StructNewDefault(ty),
        W::LocalTee(STATEMENT),
        W::LocalGet(2),
        W::LocalGet(WRITE),
        W::Call(virtual_call(Builtin::Method, "getName", GET_STRING, l)?),
        W::LocalGet(VALUE),
        W::ArrayNewFixed {
            array_type_index: l.classes.load("[Ljava/lang/Object;")?,
            array_size: 1,
        },
        W::Call(init),
        W::LocalGet(4),
        W::LocalGet(STATEMENT),
        W::Call(virtual_call(ENCODER, "writeStatement", WRITE_STATEMENT, l)?),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    report(4, VALUE, l, c)?;
    c.extend([W::Br(0), W::End, W::End]);
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
    ])
}
