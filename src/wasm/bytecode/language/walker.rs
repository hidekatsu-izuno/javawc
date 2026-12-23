//! StackWalker snapshots use the same Wasmtime source locations as Throwable.
//! Frames retain the capture options even when they escape the callback.
use super::*;
use crate::wasm::bytecode::{
    collections,
    documents::{cast, field, nonnull, virtual_call},
    enums,
    link::NULL_REF,
    sam, streams,
};
use Class::{FrameImpl, StackFrame, Walker, WalkerOption};
use layer::factory;
const OPTION: Builtin = Builtin::Language(WalkerOption);
const TEXT: &str = "()Ljava/lang/String;";
const TYPE: &str = "()Ljava/lang/Class;";
use crate::wasm::archive_runtime::stack_trace::{FRAME_CLASS, RETAIN_CLASS_REFERENCE as RETAIN};
const DROP: i32 = 2;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Instance(u32),
    Single,
    Values,
    ValueOf,
    Walk,
    Each,
    Caller,
    Frame(Class, &'static str, &'static str),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _descriptor => Self;
        (Walker, "getInstance", "()Ljava/lang/StackWalker;") => Self::Instance(0),
        (Walker, "getInstance", "(Ljava/lang/StackWalker$Option;)Ljava/lang/StackWalker;") => Self::Single,
        (Walker, "getInstance", "(Ljava/util/Set;)Ljava/lang/StackWalker;") => Self::Instance(1),
        (Walker, "getInstance", "(Ljava/util/Set;I)Ljava/lang/StackWalker;") => Self::Instance(2),
        (Walker, "walk", "(Ljava/util/function/Function;)Ljava/lang/Object;") => Self::Walk,
        (Walker, "forEach", "(Ljava/util/function/Consumer;)V") => Self::Each,
        (Walker, "getCallerClass", TYPE) => Self::Caller,
        (WalkerOption, "values", "()[Ljava/lang/StackWalker$Option;") => Self::Values,
        (WalkerOption, "valueOf", "(Ljava/lang/String;)Ljava/lang/StackWalker$Option;") => Self::ValueOf,
        (StackFrame | FrameImpl, "getClassName", TEXT) => Self::Frame(class, "getClassName", TEXT),
        (StackFrame | FrameImpl, "getDeclaringClass", TYPE) => Self::Frame(class, "getDeclaringClass", TYPE),
        (StackFrame | FrameImpl, "getMethodName", TEXT) => Self::Frame(class, "getMethodName", TEXT),
        (StackFrame | FrameImpl, "getFileName", TEXT) => Self::Frame(class, "getFileName", TEXT),
        (StackFrame | FrameImpl, "getDescriptor", TEXT) => Self::Frame(class, "getDescriptor", TEXT),
        (StackFrame | FrameImpl, "getMethodType", "()Ljava/lang/invoke/MethodType;") => Self::Frame(class, "getMethodType", "()Ljava/lang/invoke/MethodType;"),
        (StackFrame | FrameImpl, "getLineNumber", "()I") => Self::Frame(class, "getLineNumber", "()I"),
        (StackFrame | FrameImpl, "getByteCodeIndex", "()I") => Self::Frame(class, "getByteCodeIndex", "()I"),
        (StackFrame | FrameImpl, "isNativeMethod", "()Z") => Self::Frame(class, "isNativeMethod", "()Z"),
        (StackFrame | FrameImpl, "toStackTraceElement", "()Ljava/lang/StackTraceElement;") => Self::Frame(class, "toStackTraceElement", "()Ljava/lang/StackTraceElement;"),
        (FrameImpl, "toString", TEXT) => Self::Frame(class, "toString", TEXT),
    }
    pub(super) fn signatures(owner: Builtin) -> impl Iterator<Item = (&'static str, &'static str)> {
        match owner {
            Builtin::Language(c @ (Walker | WalkerOption | StackFrame | FrameImpl)) => Some(c),
            _ => None,
        }
        .into_iter()
        .flat_map(Self::operation_signatures)
    }
    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::Frame(_, "getDescriptor" | "getMethodType", _)) {
            10
        } else {
            9
        }
    }
    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Single | Self::Instance(_) | Self::Values | Self::ValueOf => STATIC,
            Self::Frame(StackFrame, "getDescriptor" | "getMethodType", _) => 0,
            Self::Frame(StackFrame, ..) => ABSTRACT,
            _ => 0,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Values => enums::values(OPTION, l, c)?,
            Self::ValueOf => enums::value_of(OPTION, l, c),
            Self::Instance(0) => c.push(W::StructNewDefault(
                l.builtin_instance(Builtin::Language(Walker)),
            )),
            Self::Single | Self::Instance(_) => {
                if matches!(self, Self::Instance(2)) {
                    c.extend([
                        W::LocalGet(1),
                        W::I32Const(0),
                        W::I32LeS,
                        W::If(BlockType::Empty),
                    ]);
                    c.extend(exceptions::throw_new(
                        l.exception(Builtin::IllegalArgumentException),
                    ));
                    c.push(W::End);
                }
                nonnull(0, l, c);
                let opt = l.classes.load_builtin(OPTION);
                c.extend([W::Call(l.initialize(opt)), W::I32Const(0)]);
                for &name in enums::constants(OPTION, l.classes.target_release()).unwrap() {
                    let mask = match name {
                        "RETAIN_CLASS_REFERENCE" => RETAIN,
                        "DROP_METHOD_INFO" => DROP,
                        "SHOW_REFLECT_FRAMES" => 4,
                        _ => 8,
                    };
                    c.extend([
                        W::LocalGet(0),
                        W::GlobalGet(l.object_constant(OPTION, name).index),
                    ]);
                    if matches!(self, Self::Single) {
                        c.push(W::RefEq);
                    } else {
                        c.push(W::Call(virtual_call(
                            Builtin::Collections(collections::Class::Set),
                            "contains",
                            "(Ljava/lang/Object;)Z",
                            l,
                        )?));
                    }
                    c.extend([W::I32Const(mask), W::I32Mul, W::I32Or]);
                }
                c.push(W::StructNew(l.builtin_instance(Builtin::Language(Walker))));
            }
            Self::Walk | Self::Each | Self::Caller => return self.capture(class, l, c),
            Self::Frame(StackFrame, ..) => c.extend(exceptions::throw_new(
                l.exception(Builtin::UnsupportedOperationException),
            )),
            Self::Frame(_, name, desc) => {
                if matches!(name, "getDeclaringClass" | "getMethodType")
                    || (name == "getDescriptor" && l.classes.target_release() >= 25)
                {
                    require_retain(class, 3, l, c);
                }
                if !matches!(name, "getClassName" | "getDeclaringClass") {
                    field(class, 3, 0, c);
                    c.extend([W::I32Const(DROP), W::I32And, W::If(BlockType::Empty)]);
                    if name == "toString" {
                        field(class, 0, 0, c);
                        c.extend([
                            W::Call(virtual_call(
                                Builtin::StackTraceElement,
                                "getClassName",
                                TEXT,
                                l,
                            )?),
                            W::Return,
                        ]);
                    } else {
                        c.extend(exceptions::throw_new(
                            l.exception(Builtin::UnsupportedOperationException),
                        ));
                    }
                    c.push(W::End);
                }
                match name {
                    "getByteCodeIndex" => field(class, 2, 0, c),
                    "getDescriptor" | "getMethodType" => {
                        field(class, 1, 0, c);
                        c.extend([W::RefIsNull, W::If(BlockType::Empty)]);
                        c.extend(exceptions::throw_new(
                            l.exception(Builtin::UnsupportedOperationException),
                        ));
                        c.push(W::End);
                        field(class, 1, 0, c);
                        if name == "getMethodType" {
                            field(class, FRAME_CLASS, 0, c);
                            c.extend([
                                W::RefIsNull,
                                W::If(BlockType::Result(PAYLOAD)),
                                W::Call(loader(l)?),
                                W::Else,
                            ]);
                            field(class, FRAME_CLASS, 0, c);
                            c.extend([
                                W::Call(virtual_call(
                                    Builtin::Class,
                                    "getClassLoader",
                                    "()Ljava/lang/ClassLoader;",
                                    l,
                                )?),
                                W::End,
                                W::Call(factory(
                                    Builtin::Language(Class::MethodType),
                                    "fromMethodDescriptorString",
                                    "(Ljava/lang/String;Ljava/lang/ClassLoader;)Ljava/lang/invoke/MethodType;",
                                    l,
                                )?),
                            ]);
                        }
                    }
                    "toStackTraceElement" => field(class, 0, 0, c),
                    "getDeclaringClass" => {
                        // A name alone cannot identify a runtime definition.
                        field(class, FRAME_CLASS, 0, c);
                        c.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty)]);
                        field(class, FRAME_CLASS, 0, c);
                        c.extend([W::Return, W::End]);
                        field(class, 0, 0, c);
                        c.extend([
                            W::Call(virtual_call(
                                Builtin::StackTraceElement,
                                "getClassName",
                                TEXT,
                                l,
                            )?),
                            W::I32Const(0),
                            W::Call(loader(l)?),
                            W::Call(factory(
                                Builtin::Class,
                                "forName",
                                "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
                                l,
                            )?),
                        ]);
                    }
                    _ => {
                        field(class, 0, 0, c);
                        c.push(W::Call(virtual_call(
                            Builtin::StackTraceElement,
                            name,
                            desc,
                            l,
                        )?));
                    }
                }
            }
        }
        Ok(vec![])
    }
    fn capture<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let caller = matches!(self, Self::Caller);
        if caller {
            require_retain(class, 0, l, c);
        } else {
            nonnull(1, l, c);
        }
        l.enable_stack_traces()?;
        let frame = l.builtin_instance(Builtin::Language(FrameImpl));
        let array = l.classes.load("[Ljava/lang/StackWalker$StackFrame;")?;
        c.extend([W::RefNull(NULL_REF), W::RefNull(NULL_REF), W::I32Const(-1)]);
        if caller {
            c.push(W::I32Const(RETAIN));
        } else {
            field(class, 0, 0, c);
        }
        c.extend([
            W::RefNull(NULL_REF),
            W::StructNew(frame),
            W::ArrayNewFixed {
                array_type_index: array,
                array_size: 1,
            },
            W::StructNewDefault(l.builtin_instance(Builtin::StackTraceElement)),
            W::StructNewDefault(l.runtime_string()),
            W::ArrayNewFixed {
                array_type_index: l.classes.load("[C")?,
                array_size: 0,
            },
            W::Call(l.import(Import::CaptureStackTrace)),
            cast(array),
        ]);
        if caller {
            c.extend([
                W::LocalTee(1),
                cast(array),
                W::ArrayLen,
                W::I32Const(2),
                W::I32LtU,
                W::If(BlockType::Empty),
            ]);
            c.extend(exceptions::throw_new(
                l.exception(Builtin::IllegalCallerException),
            ));
            c.extend([
                W::End,
                W::LocalGet(1),
                cast(array),
                W::I32Const(1),
                W::ArrayGet(array),
                W::Call(virtual_call(
                    Builtin::Language(StackFrame),
                    "getDeclaringClass",
                    TYPE,
                    l,
                )?),
            ]);
            return Ok(vec![PAYLOAD]);
        }
        c.extend([
            W::Call(factory(
                Builtin::Streams(streams::Class::Arrays),
                "stream",
                "([Ljava/lang/Object;)Ljava/util/stream/Stream;",
                l,
            )?),
            W::LocalSet(2),
        ]);
        let close = virtual_call(Builtin::Streams(streams::Class::Base), "close", "()V", l)?;
        c.push(W::Block(BlockType::Empty));
        exceptions::open_catch(c);
        if matches!(self, Self::Walk) {
            c.extend([
                W::LocalGet(1),
                W::LocalGet(2),
                W::Call(virtual_call(
                    Builtin::Sam(sam::FUNCTION),
                    "apply",
                    "(Ljava/lang/Object;)Ljava/lang/Object;",
                    l,
                )?),
                W::LocalSet(3),
            ]);
        } else {
            c.extend([
                W::LocalGet(2),
                W::LocalGet(1),
                W::Call(virtual_call(
                    Builtin::Streams(streams::Class::Stream),
                    "forEach",
                    "(Ljava/util/function/Consumer;)V",
                    l,
                )?),
            ]);
        }
        c.push(W::Br(2));
        exceptions::close_catch(c);
        c.extend([
            W::LocalSet(3),
            W::LocalGet(2),
            W::Call(close),
            W::LocalGet(3),
            W::Throw(exceptions::TAG),
            W::End,
            W::LocalGet(2),
            W::Call(close),
        ]);
        if matches!(self, Self::Walk) {
            c.push(W::LocalGet(3));
        }
        Ok(vec![PAYLOAD; 2])
    }
}
fn loader<R: Read + Seek>(l: &mut Linker<R>) -> Result<u32> {
    factory(
        Builtin::ClassLoader,
        "getSystemClassLoader",
        "()Ljava/lang/ClassLoader;",
        l,
    )
}
fn require_retain<R: Read + Seek>(
    class: u32,
    index: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    field(class, index, 0, c);
    c.extend([
        W::I32Const(RETAIN),
        W::I32And,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    c.extend(exceptions::throw_new(
        l.exception(Builtin::UnsupportedOperationException),
    ));
    c.push(W::End);
}
