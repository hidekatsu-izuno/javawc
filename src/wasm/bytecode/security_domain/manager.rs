//! The legacy uninstalled-manager state and the disabled modern security API.

use super::{permission::error, *};
use crate::{
    java::classfile::MethodRef,
    wasm::bytecode::{boxing::Primitive, concat, exceptions},
};

const MANAGER: Builtin = Builtin::SecurityDomain(Class::SecurityManager);
const DOMAIN: Builtin = Builtin::SecurityDomain(Class::AccessContext);
const RUNTIME_PERMISSION: Builtin = Builtin::SecurityDomain(Class::RuntimePermission);
const CONTROLLER: &str = "java/security/AccessController";
const CONTEXT: &str = "()Ljava/security/AccessControlContext;";
const CHECK: &str = "(Ljava/security/Permission;)V";
const PERMISSION_OBJECT: &str = "(Ljava/security/Permission;Ljava/lang/Object;)V";
const THREAD: &str = "(Ljava/lang/Thread;)V";
const GROUP: &str = "(Ljava/lang/ThreadGroup;)V";
const GET_GROUP: &str = "()Ljava/lang/ThreadGroup;";
const TEXT: &str = "(Ljava/lang/String;)V";
const TEXT_OBJECT: &str = "(Ljava/lang/String;Ljava/lang/Object;)V";
const FILE: &str = "(Ljava/io/FileDescriptor;)V";
const HOST_PORT: &str = "(Ljava/lang/String;I)V";
const HOST_CONTEXT: &str = "(Ljava/lang/String;ILjava/lang/Object;)V";
const ADDRESS: &str = "(Ljava/net/InetAddress;)V";
const ADDRESS_TTL: &str = "(Ljava/net/InetAddress;B)V";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Init,
    ClassContext,
    GetContext,
    GetThreadGroup,
    CheckPermission(bool),
    CheckThread(bool),
    CheckRuntime(&'static str),
    CheckExit,
    Disabled,
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Class::SecurityManager, "<init>", "()V") => Self::Init,
        (Class::SecurityManager, "getClassContext", "()[Ljava/lang/Class;") => Self::ClassContext,
        (Class::SecurityManager, "getSecurityContext", "()Ljava/lang/Object;") => Self::GetContext,
        (Class::SecurityManager, "getThreadGroup", GET_GROUP) => Self::GetThreadGroup,
        (Class::SecurityManager, "checkPermission", CHECK | PERMISSION_OBJECT) => Self::CheckPermission(descriptor == PERMISSION_OBJECT),
        (Class::SecurityManager, "checkAccess", THREAD | GROUP) => Self::CheckThread(descriptor == THREAD),
        (Class::SecurityManager, "checkCreateClassLoader", "()V") => Self::CheckRuntime("createClassLoader"),
        (Class::SecurityManager, "checkSetFactory", "()V") => Self::CheckRuntime("setFactory"),
        (Class::SecurityManager, "checkPrintJobAccess", "()V") => Self::CheckRuntime("queuePrintJob"),
        (Class::SecurityManager, "checkExit", "(I)V") => Self::CheckExit,
        (Class::SecurityManager, "checkExec" | "checkLink" | "checkDelete" | "checkPropertyAccess" | "checkPackageAccess" | "checkPackageDefinition" | "checkSecurityAccess", TEXT) => Self::Disabled,
        (Class::SecurityManager, "checkRead", TEXT | FILE | TEXT_OBJECT) => Self::Disabled,
        (Class::SecurityManager, "checkWrite", TEXT | FILE) => Self::Disabled,
        (Class::SecurityManager, "checkConnect", HOST_PORT | HOST_CONTEXT) => Self::Disabled,
        (Class::SecurityManager, "checkAccept", HOST_PORT) => Self::Disabled,
        (Class::SecurityManager, "checkListen", "(I)V") => Self::Disabled,
        (Class::SecurityManager, "checkMulticast", ADDRESS | ADDRESS_TTL) => Self::Disabled,
        (Class::SecurityManager, "checkPropertiesAccess", "()V") => Self::Disabled,
    }

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::Disabled) {
            24
        } else {
            8
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let modern = linker.classes.target_release() >= 24;
        match self {
            Self::Init => {}
            Self::ClassContext => {
                use crate::wasm::bytecode::{documents::cast, instant::static_call};
                let trace = linker.enable_stack_traces()?;
                let classes = linker.classes.load("[Ljava/lang/Class;")?;
                let name = virtual_call(
                    Builtin::StackTraceElement,
                    "getClassName",
                    "()Ljava/lang/String;",
                    linker,
                )?;
                let loader = static_call(
                    class,
                    Builtin::ClassLoader,
                    "getSystemClassLoader",
                    "()Ljava/lang/ClassLoader;",
                    linker,
                )?;
                let lookup = static_call(
                    class,
                    Builtin::Class,
                    "forName",
                    "(Ljava/lang/String;ZLjava/lang/ClassLoader;)Ljava/lang/Class;",
                    linker,
                )?;
                // Host calls are absent from the guest stack. The first frame
                // is already the caller of getClassContext.
                trace.capture(code);
                code.extend([
                    W::LocalTee(1),
                    cast(trace.array),
                    W::ArrayLen,
                    W::ArrayNewDefault(classes),
                    W::LocalSet(2),
                    W::Block(BlockType::Empty),
                    W::Loop(BlockType::Empty),
                    W::LocalGet(3),
                    W::LocalGet(1),
                    cast(trace.array),
                    W::ArrayLen,
                    W::I32GeU,
                    W::BrIf(1),
                    W::LocalGet(2),
                    cast(classes),
                    W::LocalGet(3),
                    W::LocalGet(1),
                    cast(trace.array),
                    W::LocalGet(3),
                    W::ArrayGet(trace.array),
                    W::Call(name),
                    W::I32Const(0),
                    W::Call(loader),
                    W::Call(lookup),
                    W::ArraySet(classes),
                    W::LocalGet(3),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(3),
                    W::Br(0),
                    W::End,
                    W::End,
                    W::LocalGet(2),
                ]);
                return Ok(vec![PAYLOAD, PAYLOAD, ValType::I32]);
            }
            Self::GetContext => {
                let get = controller_call(class, "getContext", CONTEXT, linker)?;
                code.push(W::Call(get));
            }
            Self::GetThreadGroup => {
                let group = virtual_call(Builtin::Thread, "getThreadGroup", GET_GROUP, linker)?;
                code.extend([W::Call(linker.current_thread()), W::Call(group)]);
            }
            _ if modern => code.extend(exceptions::throw_new(
                linker.exception(Builtin::SecurityException),
            )),
            Self::CheckPermission(false) => {
                let check = controller_call(class, "checkPermission", CHECK, linker)?;
                code.extend([W::LocalGet(1), W::Call(check)]);
            }
            Self::CheckPermission(true) => {
                let context = linker.classes.load_builtin(DOMAIN);
                code.push(W::LocalGet(2));
                linker.type_test(context, code);
                code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                code.extend(exceptions::throw_new(
                    linker.exception(Builtin::SecurityException),
                ));
                code.extend([
                    W::End,
                    W::LocalGet(2),
                    W::LocalGet(1),
                    W::Call(virtual_call(DOMAIN, "checkPermission", CHECK, linker)?),
                ]);
            }
            Self::CheckThread(thread) => {
                let label = if thread {
                    "thread can't be null"
                } else {
                    "thread group can't be null"
                };
                code.extend([W::LocalGet(1), W::RefIsNull, W::If(BlockType::Empty)]);
                error(Builtin::NullPointerException, label, linker, code);
                code.extend([W::End, W::LocalGet(1)]);
                if thread {
                    code.push(W::Call(virtual_call(
                        Builtin::Thread,
                        "getThreadGroup",
                        GET_GROUP,
                        linker,
                    )?));
                }
                code.extend([
                    W::Call(linker.system_thread_group()),
                    W::RefEq,
                    W::If(BlockType::Empty),
                ]);
                let name = if thread {
                    "modifyThread"
                } else {
                    "modifyThreadGroup"
                };
                code.push(W::Call(concat::word(name, linker)));
                runtime_check(class, 2, linker, code)?;
                code.push(W::End);
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::CheckRuntime(name) => {
                code.push(W::Call(concat::word(name, linker)));
                runtime_check(class, 1, linker, code)?;
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::CheckExit => {
                let integer = linker.call(
                    class,
                    &MethodRef {
                        class: Builtin::Wrapper(Primitive::Int).name().into(),
                        name: "toString".into(),
                        descriptor: "(I)Ljava/lang/String;".into(),
                    },
                    false,
                )?;
                code.extend([
                    W::Call(concat::word("exitVM.", linker)),
                    W::LocalGet(1),
                    W::Call(integer),
                    W::Call(linker.concatenate_strings(2)),
                ]);
                runtime_check(class, 2, linker, code)?;
                return Ok(vec![PAYLOAD; 2]);
            }
            Self::Disabled => unreachable!("disabled checks are linked only on Java 24 or newer"),
        }
        Ok(Vec::new())
    }
}

fn controller_call<R: Read + Seek>(
    caller: u32,
    name: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
) -> Result<u32> {
    linker.call(
        caller,
        &MethodRef {
            class: CONTROLLER.into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        false,
    )
}

fn runtime_check<R: Read + Seek>(
    caller: u32,
    name: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let class = linker.builtin_instance(RUNTIME_PERMISSION);
    let init = linker
        .construct(
            caller,
            &MethodRef {
                class: RUNTIME_PERMISSION.name().into(),
                name: "<init>".into(),
                descriptor: TEXT.into(),
            },
            class,
            class,
        )?
        .expect("RuntimePermission constructor");
    let check = virtual_call(MANAGER, "checkPermission", CHECK, linker)?;
    code.extend([
        W::LocalSet(name),
        W::StructNewDefault(class),
        W::LocalTee(name + 1),
        W::LocalGet(name),
        W::Call(init),
        W::LocalGet(0),
        W::LocalGet(name + 1),
        W::Call(check),
    ]);
    Ok(())
}

pub(in crate::wasm::bytecode) fn system_manager<R: Read + Seek>(
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    if !set {
        code.push(W::RefNull(NULL_REF));
        return;
    }
    let release = linker.classes.target_release();
    if release < 24 {
        code.extend([
            W::LocalGet(0),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
    }
    let message = if release >= 24 {
        "Setting a Security Manager is not supported"
    } else if release >= 18 {
        "The Security Manager is deprecated and will be removed in a future release"
    } else {
        "Installing a Java SecurityManager is not supported by this runtime"
    };
    error(
        Builtin::UnsupportedOperationException,
        message,
        linker,
        code,
    );
}
