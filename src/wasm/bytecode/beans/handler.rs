//! java.beans.EventHandler dispatches events through guest proxies and reflection.
use super::*;
use crate::wasm::bytecode::{
    boxing::Primitive, collections, concat::word, documents::nonnull, exceptions, link::NULL_REF,
};
use wasm_encoder::BlockType;

const OWNER: Builtin = Builtin::Beans(EventHandler);
const HANDLER_INVOKE: &str =
    "(Ljava/lang/Object;Ljava/lang/reflect/Method;[Ljava/lang/Object;)Ljava/lang/Object;";
const INIT: &str = "(Ljava/lang/Object;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V";
const GETTERS: &str = "(Ljava/lang/Object;Ljava/lang/String;)Ljava/lang/Object;";
const FIND: &str =
    "(Ljava/lang/Object;Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/reflect/Method;";
const INVOKE: &str = "(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;";
const OBJECTS: &str = "[Ljava/lang/Object;";
pub(super) const CREATE3: &str =
    "(Ljava/lang/Class;Ljava/lang/Object;Ljava/lang/String;)Ljava/lang/Object;";
pub(super) const CREATE4: &str =
    "(Ljava/lang/Class;Ljava/lang/Object;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Object;";
pub(super) const CREATE5: &str = "(Ljava/lang/Class;Ljava/lang/Object;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Object;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    Field(u32),
    Create(u32),
    Invoke,
    Getters,
    Find,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (EventHandler, "<init>", INIT) => Self::Init,
        (EventHandler, "getTarget", GET_OBJECT) => Self::Field(0),
        (EventHandler, "getAction", GET_STRING) => Self::Field(1),
        (EventHandler, "getEventPropertyName", GET_STRING) => Self::Field(2),
        (EventHandler, "getListenerMethodName", GET_STRING) => Self::Field(3),
        (EventHandler, "create", CREATE3) => Self::Create(3),
        (EventHandler, "create", CREATE4) => Self::Create(4),
        (EventHandler, "create", CREATE5) => Self::Create(5),
        (EventHandler, "invoke", HANDLER_INVOKE) => Self::Invoke,
        (EventHandler, "applyGetters", GETTERS) => Self::Getters,
        (EventHandler, "findAction", FIND) => Self::Find,
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Init => {
                required(1, "target must be non-null", l, c);
                required(2, "action must be non-null", l, c);
                for i in 0..4 {
                    c.extend(set(class, i, W::LocalGet(i + 1)));
                }
                l.prepare_event_handler_proxy();
            }
            Self::Field(i) => c.extend(get(class, i, 0)),
            Self::Create(n) => {
                let (handler, init) = collections::constructor(class, OWNER, INIT, l)?;
                c.extend([l.new_object(handler), W::LocalTee(n)]);
                for i in 1..5 {
                    c.push(if i < n {
                        W::LocalGet(i)
                    } else {
                        W::RefNull(NULL_REF)
                    });
                }
                c.push(W::Call(init));
                required(0, "listenerInterface must be non-null", l, c);
                let loader = n + 1;
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(Builtin::Class, "getClassLoader", "()Ljava/lang/ClassLoader;", l)?),
                    W::LocalTee(loader),
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                ]);
                context_or_system_loader(class, loader, l, c)?;
                c.extend([
                    W::End,
                    W::LocalGet(loader),
                    W::LocalGet(0),
                    W::ArrayNewFixed { array_type_index:l.classes.load("[Ljava/lang/Class;")?,array_size:1 },
                    W::LocalGet(n),
                    W::Call(call(class,Builtin::Proxy,"newProxyInstance","(Ljava/lang/ClassLoader;[Ljava/lang/Class;Ljava/lang/reflect/InvocationHandler;)Ljava/lang/Object;",l)?),
                ]);
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Find => return statement::find_action(false, l, c),
            Self::Getters => return getters(class, l, c),
            Self::Invoke => return invoke(class, l, c),
        }
        Ok(vec![])
    }
}

fn required<R: Read + Seek>(local: u32, message: &str, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(local), W::RefIsNull, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        l.exception(Builtin::NullPointerException),
        W::Call(word(message, l)),
        c,
    );
    c.push(W::End);
}

fn getters<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PART: u32 = 3;
    const METHOD: u32 = 4;
    const EMPTY: u32 = 5;
    const DOT: u32 = 6;
    let find = l
        .special_call(class, &reference(OWNER, "findAction", FIND), false)?
        .0;
    let length = virtual_call(Builtin::String, "length", "()I", l)?;
    c.extend([
        W::ArrayNewFixed {
            array_type_index: l.classes.load(OBJECTS)?,
            array_size: 0,
        },
        W::LocalSet(EMPTY),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(2),
        W::RefIsNull,
        W::BrIf(1),
        W::LocalGet(2),
        W::Call(length),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(2),
        W::I32Const(46),
        W::Call(virtual_call(Builtin::String, "indexOf", "(I)I", l)?),
        W::LocalTee(DOT),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
        W::LocalGet(2),
        W::LocalSet(PART),
        W::RefNull(NULL_REF),
        W::LocalSet(2),
        W::Else,
        W::LocalGet(2),
        W::I32Const(0),
        W::LocalGet(DOT),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(II)Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(PART),
        W::LocalGet(2),
        W::LocalGet(DOT),
        W::I32Const(1),
        W::I32Add,
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(2),
        W::End,
    ]);
    exceptions::open_catch(c);
    nonnull(1, l, c);
    c.push(W::Block(BlockType::Empty));
    for prefix in ["get", "is", ""] {
        c.extend([W::LocalGet(0), W::LocalGet(1)]);
        if prefix.is_empty() {
            c.push(W::LocalGet(PART));
        } else {
            lookup::prefixed_name(prefix, PART, l, c)?;
        }
        c.extend([
            W::LocalGet(EMPTY),
            W::Call(find),
            W::LocalTee(METHOD),
            W::RefIsNull,
            W::I32Eqz,
            W::BrIf(0),
        ]);
    }
    exceptions::throw_new_with_detail(
        l.exception(Builtin::RuntimeException),
        [
            W::Call(word("No method called: ", l)),
            W::LocalGet(PART),
            W::Call(l.concatenate_strings(2)),
        ],
        c,
    );
    c.extend([
        W::End,
        W::LocalGet(METHOD),
        W::LocalGet(1),
        W::LocalGet(EMPTY),
        W::Call(virtual_call(Builtin::Method, "invoke", INVOKE, l)?),
        W::LocalSet(1),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.extend([
        W::LocalSet(METHOD),
        W::Call(word("Failed to call method: ", l)),
        W::LocalGet(PART),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(PART),
    ]);
    c.extend(exceptions::new_throwable(
        l.exception(Builtin::RuntimeException),
        W::LocalGet(METHOD),
        W::LocalGet(PART),
        true,
    ));
    c.extend([W::Throw(exceptions::TAG), W::End, W::End, W::LocalGet(1)]);
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}

fn invoke<R: Read + Seek>(
    class: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const NAME: u32 = 4;
    const TARGET: u32 = 5;
    const ACTION: u32 = 6;
    const ARGS: u32 = 7;
    const METHOD: u32 = 8;
    const DOT: u32 = 9;
    let objects = l.classes.load(OBJECTS)?;
    let equal = virtual_call(Builtin::String, "equals", EQUALS, l)?;
    let hash = call(
        class,
        Builtin::System,
        "identityHashCode",
        "(Ljava/lang/Object;)I",
        l,
    )?;
    let getters = l
        .special_call(class, &reference(OWNER, "applyGetters", GETTERS), false)?
        .0;
    let find = l
        .special_call(class, &reference(OWNER, "findAction", FIND), false)?
        .0;
    nonnull(2, l, c);
    c.extend([
        W::LocalGet(2),
        W::Call(virtual_call(Builtin::Method, "getName", GET_STRING, l)?),
        W::LocalSet(NAME),
        W::LocalGet(2),
        W::Call(virtual_call(
            Builtin::Method,
            "getDeclaringClass",
            GET_CLASS,
            l,
        )?),
        W::Call(l.class_mirror(OBJECT).1),
        W::RefEq,
        W::If(BlockType::Empty),
        W::LocalGet(NAME),
        W::Call(word("hashCode", l)),
        W::Call(equal),
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(hash),
        W::Call(l.wrapper_factory(Primitive::Int)),
        W::Return,
        W::End,
        W::LocalGet(NAME),
        W::Call(word("equals", l)),
        W::Call(equal),
        W::If(BlockType::Empty),
    ]);
    first_argument(objects, l, c);
    c.extend([
        W::LocalGet(1),
        W::RefEq,
        W::Call(l.wrapper_factory(Primitive::Boolean)),
        W::Return,
        W::End,
        W::LocalGet(NAME),
        W::Call(word("toString", l)),
        W::Call(equal),
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(l.object_class_function()),
        W::Call(virtual_call(Builtin::Class, "getName", GET_STRING, l)?),
        W::Call(word("@", l)),
        W::LocalGet(1),
        W::Call(hash),
        W::Call(call(
            class,
            Builtin::Wrapper(Primitive::Int),
            "toHexString",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::Call(l.concatenate_strings(3)),
        W::Return,
        W::End,
        W::End,
    ]);
    c.extend(get(class, 3, 0));
    c.extend([
        W::LocalTee(METHOD),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(METHOD),
        W::LocalGet(NAME),
        W::Call(equal),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
        W::End,
    ]);
    c.extend(get(class, 2, 0));
    c.extend([
        W::LocalTee(NAME),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::ArrayNewFixed {
            array_type_index: objects,
            array_size: 0,
        },
        W::Else,
        W::LocalGet(0),
    ]);
    first_argument(objects, l, c);
    c.extend([
        W::LocalGet(0),
        W::Call(virtual_call(OWNER, "getEventPropertyName", GET_STRING, l)?),
        W::Call(getters),
        W::ArrayNewFixed {
            array_type_index: objects,
            array_size: 1,
        },
        W::End,
        W::LocalSet(ARGS),
    ]);
    // The first successful path expansion permanently updates the target and action.
    c.extend(get(class, 0, 0));
    c.push(W::LocalSet(TARGET));
    c.extend(get(class, 1, 0));
    c.extend([
        W::LocalTee(ACTION),
        W::I32Const(46),
        W::Call(virtual_call(Builtin::String, "lastIndexOf", "(I)I", l)?),
        W::LocalTee(DOT),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(TARGET),
        W::LocalGet(ACTION),
        W::I32Const(0),
        W::LocalGet(DOT),
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(II)Ljava/lang/String;",
            l,
        )?),
        W::Call(getters),
        W::LocalSet(TARGET),
        W::LocalGet(ACTION),
        W::LocalGet(DOT),
        W::I32Const(1),
        W::I32Add,
        W::Call(virtual_call(
            Builtin::String,
            "substring",
            "(I)Ljava/lang/String;",
            l,
        )?),
        W::LocalSet(ACTION),
    ]);
    c.extend(set(class, 0, W::LocalGet(TARGET)));
    c.extend(set(class, 1, W::LocalGet(ACTION)));
    c.push(W::End);
    nonnull(TARGET, l, c);
    c.extend([
        W::Block(BlockType::Empty),
        W::LocalGet(0),
        W::LocalGet(TARGET),
        W::LocalGet(ACTION),
        W::LocalGet(ARGS),
        W::Call(find),
        W::LocalTee(METHOD),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
        W::LocalGet(0),
        W::LocalGet(TARGET),
        W::LocalGet(ACTION),
        W::Call(virtual_call(Builtin::String, "isEmpty", "()Z", l)?),
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(word("set", l)),
        W::Else,
    ]);
    lookup::prefixed_name("set", ACTION, l, c)?;
    c.extend([
        W::End,
        W::LocalGet(ARGS),
        W::Call(find),
        W::LocalTee(METHOD),
        W::RefIsNull,
        W::I32Eqz,
        W::BrIf(0),
    ]);
    exceptions::throw_new_with_detail(
        l.exception(Builtin::RuntimeException),
        [
            W::Call(word("No method called ", l)),
            W::LocalGet(ACTION),
            W::Call(l.concatenate_strings(2)),
        ],
        c,
    );
    c.push(W::End);
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(METHOD),
        W::LocalGet(TARGET),
        W::LocalGet(ARGS),
        W::Call(virtual_call(Builtin::Method, "invoke", INVOKE, l)?),
        W::Return,
    ]);
    exceptions::close_catch(c);
    let runtime = l.exception(Builtin::RuntimeException);
    c.extend([
        W::LocalTee(METHOD),
        W::RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::InvocationTargetException),
        )),
        W::If(BlockType::Empty),
        W::LocalGet(METHOD),
        W::Call(virtual_call(
            Builtin::InvocationTargetException,
            "getCause",
            "()Ljava/lang/Throwable;",
            l,
        )?),
        W::LocalTee(METHOD),
        W::RefTestNonNull(HeapType::Concrete(runtime)),
        W::If(BlockType::Empty),
        W::LocalGet(METHOD),
        W::Throw(exceptions::TAG),
        W::End,
        W::Else,
        // Only IllegalAccessException is wrapped at the call site.
        // Argument conversion and arity failures propagate unchanged.
        W::LocalGet(METHOD),
        W::RefTestNonNull(HeapType::Concrete(
            l.exception(Builtin::IllegalAccessException),
        )),
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(METHOD),
        W::Throw(exceptions::TAG),
        W::End,
        W::End,
        W::LocalGet(METHOD),
        W::Call(virtual_call(Builtin::Object, "toString", GET_STRING, l)?),
        W::LocalSet(NAME),
    ]);
    c.extend(exceptions::new_throwable(
        runtime,
        W::LocalGet(METHOD),
        W::LocalGet(NAME),
        true,
    ));
    c.push(W::Throw(exceptions::TAG));
    Ok([vec![PAYLOAD; 5], vec![ValType::I32]].concat())
}

fn first_argument<R: Read + Seek>(objects: u32, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    nonnull(3, l, c);
    c.extend([
        W::LocalGet(3),
        cast(objects),
        W::ArrayLen,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::ArrayIndexOutOfBoundsException),
    ));
    c.extend([
        W::End,
        W::LocalGet(3),
        cast(objects),
        W::I32Const(0),
        W::ArrayGet(objects),
    ]);
}
