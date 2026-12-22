//! Thread builders and factories backed by the guest continuation scheduler.

mod create;

use super::*;
use crate::{
    java::classfile::{ABSTRACT, BRIDGE, FINAL, INTERFACE, PUBLIC, SYNTHETIC},
    wasm::bytecode::{exceptions, sam},
};

const BASE_RESULT: &str = "Ljava/lang/Thread$Builder;";
const BASE_NAME: &str = "(Ljava/lang/String;)Ljava/lang/Thread$Builder;";
const BASE_PREFIX: &str = "(Ljava/lang/String;J)Ljava/lang/Thread$Builder;";
const BASE_INHERIT: &str = "(Z)Ljava/lang/Thread$Builder;";
const BASE_HANDLER: &str =
    "(Ljava/lang/Thread$UncaughtExceptionHandler;)Ljava/lang/Thread$Builder;";
const PLATFORM_NAME: &str = "(Ljava/lang/String;)Ljava/lang/Thread$Builder$OfPlatform;";
const PLATFORM_PREFIX: &str = "(Ljava/lang/String;J)Ljava/lang/Thread$Builder$OfPlatform;";
const PLATFORM_FLAG: &str = "(Z)Ljava/lang/Thread$Builder$OfPlatform;";
const PLATFORM_HANDLER: &str =
    "(Ljava/lang/Thread$UncaughtExceptionHandler;)Ljava/lang/Thread$Builder$OfPlatform;";
const VIRTUAL_NAME: &str = "(Ljava/lang/String;)Ljava/lang/Thread$Builder$OfVirtual;";
const VIRTUAL_PREFIX: &str = "(Ljava/lang/String;J)Ljava/lang/Thread$Builder$OfVirtual;";
const VIRTUAL_INHERIT: &str = "(Z)Ljava/lang/Thread$Builder$OfVirtual;";
const VIRTUAL_HANDLER: &str =
    "(Ljava/lang/Thread$UncaughtExceptionHandler;)Ljava/lang/Thread$Builder$OfVirtual;";
const FACTORY: &str = "()Ljava/util/concurrent/ThreadFactory;";
pub(super) const THREAD_TASK: &str = "(Ljava/lang/Runnable;)Ljava/lang/Thread;";
pub(super) const OF_PLATFORM: &str = "()Ljava/lang/Thread$Builder$OfPlatform;";
pub(super) const OF_VIRTUAL: &str = "()Ljava/lang/Thread$Builder$OfVirtual;";

const NAME: u32 = 0;
const COUNTER: u32 = 1;
const NO_INHERIT: u32 = 2;
const HANDLER: u32 = 3;
const GROUP: u32 = 4;
const DAEMON: u32 = 5;
const PRIORITY: u32 = 6;
const STACK_SIZE: u32 = 7;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(in crate::wasm::bytecode) enum Class {
    Builder,
    OfPlatform,
    OfVirtual,
    BaseBuilder,
    PlatformBuilder,
    VirtualBuilder,
    PlatformFactory,
    VirtualFactory,
    BaseVirtualThread,
    VirtualThread,
}

use Class::*;

impl Class {
    pub const ALL: [Self; 10] = [
        Builder,
        OfPlatform,
        OfVirtual,
        BaseBuilder,
        PlatformBuilder,
        VirtualBuilder,
        PlatformFactory,
        VirtualFactory,
        BaseVirtualThread,
        VirtualThread,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Builder => "java/lang/Thread$Builder",
            OfPlatform => "java/lang/Thread$Builder$OfPlatform",
            OfVirtual => "java/lang/Thread$Builder$OfVirtual",
            BaseBuilder => "java/lang/ThreadBuilders$BaseThreadBuilder",
            PlatformBuilder => "java/lang/ThreadBuilders$PlatformThreadBuilder",
            VirtualBuilder => "java/lang/ThreadBuilders$VirtualThreadBuilder",
            PlatformFactory => "java/lang/ThreadBuilders$PlatformThreadFactory",
            VirtualFactory => "java/lang/ThreadBuilders$VirtualThreadFactory",
            BaseVirtualThread => "java/lang/BaseVirtualThread",
            VirtualThread => "java/lang/VirtualThread",
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            PlatformBuilder | VirtualBuilder => builtin(BaseBuilder),
            BaseVirtualThread => Builtin::Thread,
            VirtualThread => builtin(BaseVirtualThread),
            _ => Builtin::Object,
        }
    }

    pub fn interfaces(self) -> &'static [Builtin] {
        match self {
            OfPlatform | OfVirtual => &[Builtin::ThreadBuilder(Builder)],
            PlatformBuilder => &[Builtin::ThreadBuilder(OfPlatform)],
            VirtualBuilder => &[Builtin::ThreadBuilder(OfVirtual)],
            PlatformFactory | VirtualFactory => &[Builtin::Sam(sam::THREAD_FACTORY)],
            _ => &[],
        }
    }

    pub fn flags(self) -> u16 {
        match self {
            Builder | OfPlatform | OfVirtual => PUBLIC | ABSTRACT | INTERFACE,
            BaseVirtualThread => ABSTRACT,
            BaseBuilder => 0,
            _ => FINAL,
        }
    }

    pub fn is_interface(self) -> bool {
        matches!(self, Builder | OfPlatform | OfVirtual)
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            BaseBuilder => &[PAYLOAD, ValType::I64, ValType::I32, PAYLOAD],
            PlatformBuilder => &[PAYLOAD, ValType::I32, ValType::I32, ValType::I64],
            PlatformFactory | VirtualFactory => &[PAYLOAD],
            _ => &[],
        }
    }
}

pub(super) fn open<R: Read + Seek>(
    vthread: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.builtin_instance(builtin(if vthread {
        VirtualBuilder
    } else {
        PlatformBuilder
    }));
    code.push(W::StructNewDefault(class));
}

pub(super) fn start_virtual<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    open(true, linker, code);
    code.extend([
        W::LocalGet(0),
        W::Call(virtual_call(
            builtin(VirtualBuilder),
            "start",
            THREAD_TASK,
            linker,
        )?),
    ]);
    Ok(Vec::new())
}

pub(in crate::wasm::bytecode) fn is_virtual<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if linker.classes.target_release() < 21 {
        code.push(W::I32Const(0));
    } else {
        let base = linker.classes.load_builtin(builtin(BaseVirtualThread));
        code.extend([
            W::LocalGet(local),
            W::RefTestNonNull(HeapType::Concrete(base)),
        ]);
    }
}

const fn builtin(class: Class) -> Builtin {
    Builtin::ThreadBuilder(class)
}

#[derive(Clone, Copy)]
enum Operation {
    Name(bool),
    Inherit,
    Handler,
    Group,
    Daemon,
    DefaultDaemon,
    Priority,
    StackSize,
    Unstarted,
    Start,
    Factory,
    NewThread,
    DirectVirtualRun,
    VirtualText,
}

impl Operation {
    runtime_methods! {
        class, name, descriptor => Self;
        (Builder | PlatformBuilder | VirtualBuilder | OfPlatform | OfVirtual, "name", BASE_NAME | BASE_PREFIX) => Self::Name(descriptor == BASE_PREFIX),
        (OfPlatform | PlatformBuilder, "name", PLATFORM_NAME | PLATFORM_PREFIX) => Self::Name(descriptor == PLATFORM_PREFIX),
        (OfVirtual | VirtualBuilder, "name", VIRTUAL_NAME | VIRTUAL_PREFIX) => Self::Name(descriptor == VIRTUAL_PREFIX),
        (Builder | PlatformBuilder | VirtualBuilder | OfPlatform | OfVirtual, "inheritInheritableThreadLocals", BASE_INHERIT) => Self::Inherit,
        (OfPlatform | PlatformBuilder, "inheritInheritableThreadLocals", PLATFORM_FLAG) => Self::Inherit,
        (OfVirtual | VirtualBuilder, "inheritInheritableThreadLocals", VIRTUAL_INHERIT) => Self::Inherit,
        (Builder | PlatformBuilder | VirtualBuilder | OfPlatform | OfVirtual, "uncaughtExceptionHandler", BASE_HANDLER) => Self::Handler,
        (OfPlatform | PlatformBuilder, "uncaughtExceptionHandler", PLATFORM_HANDLER) => Self::Handler,
        (OfVirtual | VirtualBuilder, "uncaughtExceptionHandler", VIRTUAL_HANDLER) => Self::Handler,
        (OfPlatform | PlatformBuilder, "group", "(Ljava/lang/ThreadGroup;)Ljava/lang/Thread$Builder$OfPlatform;") => Self::Group,
        (OfPlatform | PlatformBuilder, "daemon", PLATFORM_FLAG) => Self::Daemon,
        (OfPlatform, "daemon", OF_PLATFORM) => Self::DefaultDaemon,
        (OfPlatform | PlatformBuilder, "priority", "(I)Ljava/lang/Thread$Builder$OfPlatform;") => Self::Priority,
        (OfPlatform | PlatformBuilder, "stackSize", "(J)Ljava/lang/Thread$Builder$OfPlatform;") => Self::StackSize,
        (Builder | PlatformBuilder | VirtualBuilder, "unstarted", THREAD_TASK) => Self::Unstarted,
        (Builder | PlatformBuilder | VirtualBuilder, "start", THREAD_TASK) => Self::Start,
        (Builder | PlatformBuilder | VirtualBuilder, "factory", FACTORY) => Self::Factory,
        (PlatformFactory | VirtualFactory, "newThread", THREAD_TASK) => Self::NewThread,
        (VirtualThread, "run", "()V") => Self::DirectVirtualRun,
        (VirtualThread,"toString","()Ljava/lang/String;") => Self::VirtualText,
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Method {
    owner: Class,
    op: Operation,
    bridge: bool,
}

impl Method {
    pub fn find(owner: Class, name: &str, descriptor: &str) -> Option<Self> {
        Some(Self {
            owner,
            op: Operation::operation(owner, name, descriptor)?,
            bridge: owner != Builder && descriptor.ends_with(BASE_RESULT),
        })
    }

    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Operation::operation_signatures(class)
    }

    pub fn flags(self) -> u16 {
        PUBLIC
            | if self.bridge {
                BRIDGE | SYNTHETIC
            } else if self.owner.is_interface() && !matches!(self.op, Operation::DefaultDaemon) {
                ABSTRACT
            } else {
                0
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let vthread = matches!(self.owner, VirtualBuilder | VirtualFactory);
        if self.bridge && self.owner.is_interface() {
            let (name, platform, virtual_, arguments) = match self.op {
                Operation::Name(false) => ("name", PLATFORM_NAME, VIRTUAL_NAME, 1),
                Operation::Name(true) => ("name", PLATFORM_PREFIX, VIRTUAL_PREFIX, 2),
                Operation::Inherit => (
                    "inheritInheritableThreadLocals",
                    PLATFORM_FLAG,
                    VIRTUAL_INHERIT,
                    1,
                ),
                Operation::Handler => (
                    "uncaughtExceptionHandler",
                    PLATFORM_HANDLER,
                    VIRTUAL_HANDLER,
                    1,
                ),
                _ => unreachable!("Thread.Builder bridge"),
            };
            let descriptor = if self.owner == OfVirtual {
                virtual_
            } else {
                platform
            };
            code.extend((0..=arguments).map(W::LocalGet));
            code.push(W::Call(virtual_call(
                builtin(self.owner),
                name,
                descriptor,
                linker,
            )?));
            return Ok(Vec::new());
        }
        match self.op {
            Operation::Name(numbered) => {
                nonnull(1, linker, code);
                if numbered {
                    code.extend([
                        W::LocalGet(2),
                        W::I64Const(0),
                        W::I64LtS,
                        W::If(BlockType::Empty),
                    ]);
                    exceptions::throw_new_with_message(
                        linker.exception(Builtin::IllegalArgumentException),
                        W::Call(concat::word("'start' is negative", linker)),
                        code,
                    );
                    code.push(W::End);
                }
                store(class, 0, NAME, W::LocalGet(1), code);
                let count = if numbered {
                    W::LocalGet(2)
                } else {
                    W::I64Const(-1)
                };
                store(class, 0, COUNTER, count, code);
            }
            Operation::Inherit => {
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::I32Eqz,
                    set(class, NO_INHERIT),
                ]);
            }
            Operation::Handler | Operation::Group => {
                nonnull(1, linker, code);
                linker.publish_shared_object(1, code);
                let slot = if matches!(self.op, Operation::Group) {
                    GROUP
                } else {
                    HANDLER
                };
                store(class, 0, slot, W::LocalGet(1), code);
            }
            Operation::Daemon => {
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::I32Const(1),
                    W::I32Add,
                    set(class, DAEMON),
                ]);
            }
            Operation::DefaultDaemon => {
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(1),
                    W::Call(virtual_call(
                        builtin(OfPlatform),
                        "daemon",
                        PLATFORM_FLAG,
                        linker,
                    )?),
                ]);
                return Ok(Vec::new());
            }
            Operation::Priority => {
                group::valid_priority(1, code);
                code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                throw(Builtin::IllegalArgumentException, linker, code);
                code.push(W::End);
                store(class, 0, PRIORITY, W::LocalGet(1), code);
            }
            Operation::StackSize => {
                code.extend([
                    W::LocalGet(1),
                    W::I64Const(0),
                    W::I64LtS,
                    W::If(BlockType::Empty),
                ]);
                throw(Builtin::IllegalArgumentException, linker, code);
                code.push(W::End);
                store(class, 0, STACK_SIZE, W::LocalGet(1), code);
            }
            Operation::Unstarted => return create::unstarted(class, vthread, linker, code),
            Operation::Start => {
                let create = virtual_call(builtin(self.owner), "unstarted", THREAD_TASK, linker)?;
                let start = virtual_call(Builtin::Thread, "start", "()V", linker)?;
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(create),
                    W::LocalTee(2),
                    W::Call(start),
                    W::LocalGet(2),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Operation::Factory => {
                for slot in NAME..=if vthread { HANDLER } else { STACK_SIZE } {
                    field(class, slot, 0, code);
                }
                let factory = linker.builtin_instance(builtin(if vthread {
                    VirtualFactory
                } else {
                    PlatformFactory
                }));
                code.extend([W::StructNew(class), W::StructNew(factory)]);
                return Ok(Vec::new());
            }
            Operation::NewThread => {
                let builder = builtin(if vthread {
                    VirtualBuilder
                } else {
                    PlatformBuilder
                });
                field(class, 0, 0, code);
                code.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(builder, "unstarted", THREAD_TASK, linker)?),
                ]);
                return Ok(Vec::new());
            }
            Operation::DirectVirtualRun => return Ok(Vec::new()),
            Operation::VirtualText => {
                thread_text(true, linker, code)?;
                return Ok(Vec::new());
            }
        }
        code.push(W::LocalGet(0));
        Ok(Vec::new())
    }
}
