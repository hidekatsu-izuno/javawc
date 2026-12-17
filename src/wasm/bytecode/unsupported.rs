//! Compatibility classes exported by jdk.unsupported.
pub(super) mod allocate;
mod bulk;
mod factory;
mod fields;
mod memory;
mod native;
mod runtime;
mod scalar;
use super::{
    Body, Value,
    concat::word,
    documents::{cast, field, nonnull, throw},
    exceptions::{Builtin, PAYLOAD},
    link::Linker,
};
use crate::java::classfile::{ABSTRACT, FINAL, INTERFACE, PUBLIC, STATIC};
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    Signal,
    Handler,
    NativeHandler,
    SignalTask,
    Unsafe,
    Allocation,
    Factory,
}
use Class::*;
type Entry = (&'static str, &'static str, u16);

impl Class {
    pub const ALL: &[Self] = &[
        Signal,
        Handler,
        NativeHandler,
        SignalTask,
        Unsafe,
        Allocation,
        Factory,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Signal => "sun/misc/Signal",
            Handler => "sun/misc/SignalHandler",
            SignalTask => "javawc/internal/SignalTask",
            NativeHandler => "javawc/internal/NativeSignalHandler",
            Unsafe => "sun/misc/Unsafe",
            Allocation => "javawc/internal/UnsafeAllocation",
            Factory => "sun/reflect/ReflectionFactory",
        }
    }
    pub fn access(self) -> u16 {
        match self {
            Handler => PUBLIC | INTERFACE | ABSTRACT,
            Factory => PUBLIC,
            _ => PUBLIC | FINAL,
        }
    }
    pub fn fields(self) -> &'static [ValType] {
        match self {
            Unsafe => &[PAYLOAD],
            Allocation => &[PAYLOAD, ValType::I64, PAYLOAD, PAYLOAD],
            SignalTask => &[PAYLOAD, PAYLOAD],
            Signal => &[PAYLOAD, ValType::I32],
            _ => &[],
        }
    }
    fn api(self) -> &'static [Entry] {
        match self {
            Signal => &[
                ("<init>", "(Ljava/lang/String;)V", PUBLIC),
                (
                    "handle",
                    "(Lsun/misc/Signal;Lsun/misc/SignalHandler;)Lsun/misc/SignalHandler;",
                    PUBLIC | STATIC | 0x20,
                ),
                ("raise", "(Lsun/misc/Signal;)V", PUBLIC | STATIC),
                ("getName", "()Ljava/lang/String;", PUBLIC),
                ("getNumber", "()I", PUBLIC),
                ("equals", "(Ljava/lang/Object;)Z", PUBLIC),
                ("hashCode", "()I", PUBLIC),
                ("toString", "()Ljava/lang/String;", PUBLIC),
            ],
            SignalTask => &[("run", "()V", PUBLIC)],
            NativeHandler => &[("handle", "(Lsun/misc/Signal;)V", PUBLIC)],
            Handler => &[("handle", "(Lsun/misc/Signal;)V", PUBLIC | ABSTRACT)],
            Unsafe => memory::API,
            Allocation => native::HELPERS,
            Factory => factory::API,
        }
    }
}

pub(super) struct Method(Class, Entry);
impl Method {
    pub fn operation_signatures(
        class: Class,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        class.api().iter().map(|&(name, desc, _)| (name, desc))
    }
    pub fn find(class: Class, name: &str, desc: &str) -> Option<Self> {
        class
            .api()
            .iter()
            .find(|&&(n, d, _)| n == name && d == desc)
            .map(|&entry| Self(class, entry))
    }
    pub fn access(&self) -> u16 {
        self.1.2
    }
    pub fn available(&self, release: u16) -> bool {
        release < 22
            || self.0 != Unsafe
            || !matches!(self.1.0, "ensureClassInitialized" | "shouldBeInitialized")
    }
    pub fn since(&self) -> u16 {
        if self.0 == Factory {
            factory::since(self.1.0)
        } else if self.0 == Unsafe && self.1.0 == "invokeCleaner" {
            9
        } else {
            8
        }
    }
    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut c: Vec<W<'static>>,
    ) -> Result<Body> {
        let (name, desc, _) = self.1;
        match self.0 {
            Factory => return factory::emit(name, desc, class, l, c),
            NativeHandler => throw(Builtin::UnsupportedOperationException, l, &mut c),
            SignalTask => {
                field(class, 0, 0, &mut c);
                field(class, 1, 0, &mut c);
                c.push(W::Call(super::documents::virtual_call(
                    Builtin::Unsupported(Handler),
                    "handle",
                    "(Lsun/misc/Signal;)V",
                    l,
                )?));
            }
            Handler => c.push(W::Unreachable),
            Allocation => return native::helper(name, l, c),
            Unsafe => return memory::emit(name, desc, l, c),
            Signal => match name {
                "handle" | "raise" => return dispatch(name == "handle", class, l, c),
                "<init>" => {
                    nonnull(1, l, &mut c);
                    // Linux signal numbers are guest values. Construction never
                    // registers a native handler in the Wasmtime host process.
                    for (number, label) in [
                        "HUP", "INT", "QUIT", "ILL", "TRAP", "ABRT", "BUS", "FPE", "KILL", "USR1",
                        "SEGV", "USR2", "PIPE", "ALRM", "TERM", "STKFLT", "CHLD", "CONT", "STOP",
                        "TSTP", "TTIN", "TTOU", "URG", "XCPU", "XFSZ", "VTALRM", "PROF", "WINCH",
                        "IO", "PWR", "SYS",
                    ]
                    .iter()
                    .enumerate()
                    .chain([(16, &"CLD"), (28, &"POLL")])
                    {
                        c.extend([
                            W::LocalGet(1),
                            W::Call(word(label, l)),
                            W::Call(l.string_equals()),
                            W::If(BlockType::Empty),
                            W::LocalGet(0),
                            cast(class),
                            W::LocalGet(1),
                            W::StructSet {
                                struct_type_index: class,
                                field_index: 0,
                            },
                            W::LocalGet(0),
                            cast(class),
                            W::I32Const(number as i32 + 1),
                            W::StructSet {
                                struct_type_index: class,
                                field_index: 1,
                            },
                            W::Return,
                            W::End,
                        ]);
                    }
                    signal_error("Unknown signal: ", 1, l, &mut c);
                }
                "getName" => field(class, 0, 0, &mut c),
                "getNumber" | "hashCode" => field(class, 1, 0, &mut c),
                "equals" => {
                    c.extend([
                        W::LocalGet(1),
                        W::RefTestNonNull(HeapType::Concrete(class)),
                        W::If(BlockType::Result(ValType::I32)),
                    ]);
                    field(class, 0, 0, &mut c);
                    field(class, 0, 1, &mut c);
                    c.extend([W::Call(l.string_equals()), W::Else, W::I32Const(0), W::End]);
                }
                "toString" => {
                    c.push(W::Call(word("SIG", l)));
                    field(class, 0, 0, &mut c);
                    c.push(W::Call(l.concatenate_strings(2)));
                }
                _ => unreachable!(),
            },
        }
        c.push(W::End);
        Ok(Body::new([], c))
    }
}

// Store an immutable (handler, registered signal) pair for each guest number.
// A queued invocation keeps that pair even after the registration changes.
fn dispatch<R: Read + Seek>(
    register: bool,
    class: u32,
    l: &mut Linker<R>,
    mut c: Vec<W<'static>>,
) -> Result<Body> {
    let task = l.builtin_instance(Builtin::Unsupported(SignalTask));
    let handler = Builtin::Unsupported(Handler);
    let ty = l.classes.load_builtin(handler);
    let array = l.classes.load("[Ljava/lang/Object;")?;
    let registry = match l.signal_handlers {
        Some(index) => index,
        None => {
            let index = l.builtin_global("sun/misc/Signal/handlers", Value::Ref(array));
            l.signal_handlers = Some(index);
            index
        }
    };
    nonnull(0, l, &mut c);
    if register {
        nonnull(1, l, &mut c);
    }
    c.extend([
        W::Call(l.initialize(ty)),
        W::GlobalGet(registry),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(32),
        W::ArrayNewDefault(array),
        W::GlobalSet(registry),
        W::End,
    ]);
    let previous = if register { 2 } else { 1 };
    c.push(W::GlobalGet(registry));
    c.push(cast(array));
    field(class, 1, 0, &mut c);
    let pair = previous + 1;
    c.extend([
        W::ArrayGet(array),
        W::LocalTee(pair),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(super::link::NULL_REF),
        W::Else,
    ]);
    field(task, 0, pair, &mut c);
    c.extend([W::End, W::LocalSet(previous)]);
    let default = l.object_constant(handler, "SIG_DFL").index;
    if register {
        for number in [9, 19] {
            field(class, 1, 0, &mut c);
            c.extend([W::I32Const(number), W::I32Eq, W::If(BlockType::Empty)]);
            field(class, 0, 0, &mut c);
            c.push(W::LocalSet(previous));
            signal_error("Signal already used by VM or OS: SIG", previous, l, &mut c);
            c.push(W::End);
        }
        c.push(W::GlobalGet(registry));
        c.push(cast(array));
        field(class, 1, 0, &mut c);
        c.extend([
            W::LocalGet(1),
            W::LocalGet(0),
            W::StructNew(task),
            W::ArraySet(array),
            W::GlobalGet(default),
            W::LocalGet(previous),
            W::LocalGet(previous),
            W::RefIsNull,
            W::TypedSelect(PAYLOAD),
        ]);
    } else {
        let ignored = l.object_constant(handler, "SIG_IGN").index;
        c.extend([
            W::LocalGet(previous),
            W::RefIsNull,
            W::LocalGet(previous),
            W::GlobalGet(default),
            W::RefEq,
            W::I32Or,
            W::LocalGet(previous),
            W::GlobalGet(ignored),
            W::RefEq,
            W::I32Or,
            W::If(BlockType::Empty),
        ]);
        field(class, 0, 0, &mut c);
        c.push(W::LocalSet(previous));
        signal_error("Unhandled signal: SIG", previous, l, &mut c);
        c.push(W::End);
        start_handler(task, pair, previous, l, &mut c)?;
    }
    c.push(W::End);
    Ok(Body::new(
        [PAYLOAD, PAYLOAD]
            .into_iter()
            .chain((!register).then_some(ValType::I64)),
        c,
    ))
}

fn signal_error<R: Read + Seek>(
    prefix: &str,
    name: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) {
    c.extend([
        W::Call(word(prefix, l)),
        W::LocalGet(name),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(name),
    ]);
    super::exceptions::throw_new_with_message(
        l.exception(Builtin::IllegalArgumentException),
        W::LocalGet(name),
        c,
    );
}

fn start_handler<R: Read + Seek>(
    task: u32,
    pair: u32,
    worker: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    use super::{documents::virtual_call, threads};
    // A VM-created daemon has no application parent. In particular, even on
    // Java 8, constructing it must not invoke the raiser's childValue hooks.
    let thread = l.builtin_instance(Builtin::Thread);
    let ids = l.thread_globals().identifiers;
    field(task, 1, pair, c);
    c.extend([
        W::Call(virtual_call(
            Builtin::Unsupported(Signal),
            "toString",
            "()Ljava/lang/String;",
            l,
        )?),
        W::Call(word(" handler", l)),
        W::Call(l.concatenate_strings(2)),
        W::LocalSet(worker),
        W::GlobalGet(ids),
        W::I64Const(1),
        W::I64Add,
        W::GlobalSet(ids),
        // The main thread reserves id 1, as in Thread's ordinary constructor.
        W::GlobalGet(ids),
        W::I64Const(1),
        W::I64Add,
        W::LocalSet(3),
    ]);
    let mut fields =
        threads::system_worker_fields(W::LocalGet(worker), ids, l.system_thread_group(), 9);
    fields[threads::ID as usize] = W::LocalGet(3);
    fields[threads::LOADER as usize] = W::Call(l.loader(l.application_loader()));
    fields[threads::TARGET as usize] = W::LocalGet(pair);
    fields[threads::STATE as usize] = W::I32Const(threads::NEW);
    c.extend(fields);
    c.extend([
        W::StructNew(thread),
        W::Call(virtual_call(Builtin::Thread, "start", "()V", l)?),
    ]);
    Ok(())
}
