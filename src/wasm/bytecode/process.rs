//! Java subprocess configuration and piped process handles.

mod builder;
mod handle;
mod on_exit;
use handle::Action;
mod redirect;
pub(super) use redirect::constant;
mod runtime_exec;
mod streams;
mod text;

pub(super) use runtime_exec::emit as runtime_exec;

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{Instruction as W, RefType, ValType};

use crate::java::classfile::{ABSTRACT, FINAL, PUBLIC, VARARGS};
use crate::wasm::bytecode::{
    Body,
    exceptions::{Builtin, PAYLOAD},
    link::Linker,
};

// Process owns a cached wrapper and charset for each pipe. Child's
// native handle and byte streams follow these inherited fields.
const CHILD_HANDLE: u32 = 6;
const HANDLE: ValType = ValType::Ref(RefType::EXTERNREF);
const PROCESS: &str = "()Ljava/lang/Process;";
const INPUT: &str = "()Ljava/io/InputStream;";
const OUTPUT: &str = "()Ljava/io/OutputStream;";
const LIST: &str = "()Ljava/util/List;";
const MAP: &str = "()Ljava/util/Map;";
const VOID: &str = "()V";
const INT: &str = "()I";

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) enum Class {
    Builder,
    Redirect,
    Target,
    Kind,
    Process,
    Child,
    Handle,
    Info,
    Native,
    Snapshot,
    ExitWaiter,
    Input,
    Output,
}

impl Class {
    pub const ALL: [Self; 13] = [
        Self::Builder,
        Self::Redirect,
        Self::Target,
        Self::Kind,
        Self::Process,
        Self::Child,
        Self::Handle,
        Self::Info,
        Self::Native,
        Self::Snapshot,
        Self::ExitWaiter,
        Self::Input,
        Self::Output,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Builder => "java/lang/ProcessBuilder",
            Self::Redirect => "java/lang/ProcessBuilder$Redirect",
            Self::Target => "javawc/internal/ProcessRedirect",
            Self::Kind => "java/lang/ProcessBuilder$Redirect$Type",
            Self::Process => "java/lang/Process",
            Self::Handle => "java/lang/ProcessHandle",
            Self::Info => "java/lang/ProcessHandle$Info",
            Self::Native => "javawc/internal/ProcessHandle",
            Self::Snapshot => "javawc/internal/ProcessInfo",
            Self::ExitWaiter => "javawc/internal/ProcessExitWaiter",
            Self::Child => "javawc/internal/ChildProcess",
            Self::Input => "javawc/internal/ProcessInputStream",
            Self::Output => "javawc/internal/ProcessOutputStream",
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            Self::Kind => Builtin::Enum,
            Self::Target => Builtin::Process(Self::Redirect),
            Self::Child => Builtin::Process(Self::Process),
            Self::Input => Builtin::InputStream,
            Self::Output => Builtin::OutputStream,
            _ => Builtin::Object,
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Handle | Self::Info => PUBLIC | ABSTRACT | crate::java::classfile::INTERFACE,
            Self::Builder => PUBLIC | FINAL,
            Self::Process | Self::Redirect => PUBLIC | ABSTRACT,
            Self::Kind => PUBLIC | FINAL | crate::java::classfile::ENUM,
            _ => FINAL,
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Self::Builder => &[
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
            ],
            Self::Redirect => &[ValType::I32, PAYLOAD],
            Self::Target | Self::Kind | Self::Handle | Self::Info => &[],
            Self::Native | Self::Snapshot => &[HANDLE],
            Self::ExitWaiter => &[PAYLOAD, PAYLOAD, ValType::I32],
            Self::Child => &[HANDLE, PAYLOAD, PAYLOAD, PAYLOAD],
            Self::Input => &[HANDLE, ValType::I32],
            Self::Output => &[HANDLE],
            Self::Process => &[PAYLOAD; CHILD_HANDLE as usize],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Handle(Action),
    Init,
    Abstract,
    Command { list: bool, init: bool },
    CommandList,
    Environment,
    Directory(bool),
    Start,
    Pipeline,
    Redirect(redirect::Action),
    Stream(u32),
    Text(u32, bool),
    Wait,
    TimedWait,
    DurationWait,
    ExitValue,
    IsAlive,
    Destroy(bool),
    Read(bool),
    Write(bool),
    Available,
    Close(bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, _name, _descriptor => Self;
        (Class::Process | Class::Native, "onExit", "()Ljava/util/concurrent/CompletableFuture;") => Self::Handle(Action::OnExit),
        (Class::Handle, "onExit", "()Ljava/util/concurrent/CompletableFuture;") => Self::Handle(Action::Abstract),
        (Class::ExitWaiter, "run", VOID) => Self::Handle(Action::WaitForExit),
        (Class::Handle, "current", "()Ljava/lang/ProcessHandle;") => Self::Handle(Action::Current),
        (Class::Handle, "of", "(J)Ljava/util/Optional;") => Self::Handle(Action::Of),
        (Class::Handle, "allProcesses", "()Ljava/util/stream/Stream;") => Self::Handle(Action::All),
        (Class::Process | Class::Child, "toHandle", "()Ljava/lang/ProcessHandle;") => Self::Handle(Action::ToHandle),
        (Class::Handle, "pid", "()J") => Self::Handle(Action::Abstract),
        (Class::Native, "pid", "()J") => Self::Handle(Action::Pid),
        (Class::Process, "pid", "()J") => Self::Handle(Action::Pid),
        (Class::Handle, "info", "()Ljava/lang/ProcessHandle$Info;") => Self::Handle(Action::Abstract),
        (Class::Native, "info", "()Ljava/lang/ProcessHandle$Info;") => Self::Handle(Action::Info),
        (Class::Process, "info", "()Ljava/lang/ProcessHandle$Info;") => Self::Handle(Action::Info),
        (Class::Handle, "supportsNormalTermination", "()Z") => Self::Handle(Action::Abstract),
        (Class::Native, "supportsNormalTermination", "()Z") => Self::Handle(Action::Supports),
        (Class::Process, "supportsNormalTermination", "()Z") => Self::Handle(Action::Supports),
        (Class::Handle, "children", "()Ljava/util/stream/Stream;") => Self::Handle(Action::Abstract),
        (Class::Native, "children", "()Ljava/util/stream/Stream;") => Self::Handle(Action::Children),
        (Class::Process, "children", "()Ljava/util/stream/Stream;") => Self::Handle(Action::Children),
        (Class::Handle, "descendants", "()Ljava/util/stream/Stream;") => Self::Handle(Action::Abstract),
        (Class::Native, "descendants", "()Ljava/util/stream/Stream;") => Self::Handle(Action::Children),
        (Class::Process, "descendants", "()Ljava/util/stream/Stream;") => Self::Handle(Action::Descendants),
        (Class::Handle, "parent", "()Ljava/util/Optional;") => Self::Handle(Action::Abstract),
        (Class::Native, "parent", "()Ljava/util/Optional;") => Self::Handle(Action::Parent),
        (Class::Handle, "isAlive", "()Z") => Self::Handle(Action::Abstract),
        (Class::Native, "isAlive", "()Z") => Self::Handle(Action::Alive),
        (Class::Handle, "destroy", "()Z") => Self::Handle(Action::Abstract),
        (Class::Native, "destroy", "()Z") => Self::Handle(Action::Destroy(false)),
        (Class::Handle, "destroyForcibly", "()Z") => Self::Handle(Action::Abstract),
        (Class::Native, "destroyForcibly", "()Z") => Self::Handle(Action::Destroy(true)),
        (Class::Handle, "equals", "(Ljava/lang/Object;)Z") => Self::Handle(Action::Abstract),
        (Class::Native, "equals", "(Ljava/lang/Object;)Z") => Self::Handle(Action::Equals),
        (Class::Handle, "hashCode", "()I") => Self::Handle(Action::Abstract),
        (Class::Native, "hashCode", "()I") => Self::Handle(Action::Hash),
        (Class::Handle, "compareTo", "(Ljava/lang/ProcessHandle;)I") => Self::Handle(Action::Abstract),
        (Class::Native, "compareTo", "(Ljava/lang/ProcessHandle;)I") => Self::Handle(Action::Compare),
        (Class::Native, "compareTo", "(Ljava/lang/Object;)I") => Self::Handle(Action::Compare),
        (Class::Native, "toString", "()Ljava/lang/String;") => Self::Handle(Action::String),
        (Class::Info, "command", "()Ljava/util/Optional;") => Self::Handle(Action::Abstract),
        (Class::Snapshot, "command", "()Ljava/util/Optional;") => Self::Handle(Action::Text(-1)),
        (Class::Info, "commandLine", "()Ljava/util/Optional;") => Self::Handle(Action::Abstract),
        (Class::Snapshot, "commandLine", "()Ljava/util/Optional;") => Self::Handle(Action::Text(-2)),
        (Class::Info, "arguments", "()Ljava/util/Optional;") => Self::Handle(Action::Abstract),
        (Class::Snapshot, "arguments", "()Ljava/util/Optional;") => Self::Handle(Action::Args),
        (Class::Info, "startInstant", "()Ljava/util/Optional;") => Self::Handle(Action::Abstract),
        (Class::Snapshot, "startInstant", "()Ljava/util/Optional;") => Self::Handle(Action::Start),
        (Class::Info, "totalCpuDuration", "()Ljava/util/Optional;") => Self::Handle(Action::Abstract),
        (Class::Snapshot, "totalCpuDuration", "()Ljava/util/Optional;") => Self::Handle(Action::Unknown),
        (Class::Info, "user", "()Ljava/util/Optional;") => Self::Handle(Action::Abstract),
        (Class::Snapshot, "user", "()Ljava/util/Optional;") => Self::Handle(Action::Unknown),
        (Class::Process, "<init>", VOID) => Self::Init,
        (Class::Process, "getInputStream" | "getErrorStream", INPUT) => Self::Abstract,
        (Class::Process, "getOutputStream", OUTPUT) => Self::Abstract,
        (Class::Process, "waitFor" | "exitValue", INT) => Self::Abstract,
        (Class::Process, "waitFor", "(JLjava/util/concurrent/TimeUnit;)Z") => Self::TimedWait,
        (Class::Process, "waitFor", "(Ljava/time/Duration;)Z") => Self::DurationWait,
        (Class::Process, "destroy", VOID) => Self::Abstract,
        (Class::Process | Class::Child, "isAlive", "()Z") => Self::IsAlive,
        (Class::Process | Class::Child, "destroyForcibly", PROCESS) => Self::Destroy(true),
        (Class::Process, "inputReader", "()Ljava/io/BufferedReader;") => Self::Text(0, false),
        (Class::Process, "inputReader", "(Ljava/nio/charset/Charset;)Ljava/io/BufferedReader;") => Self::Text(0, true),
        (Class::Process, "errorReader", "()Ljava/io/BufferedReader;") => Self::Text(2, false),
        (Class::Process, "errorReader", "(Ljava/nio/charset/Charset;)Ljava/io/BufferedReader;") => Self::Text(2, true),
        (Class::Process, "outputWriter", "()Ljava/io/BufferedWriter;") => Self::Text(4, false),
        (Class::Process, "outputWriter", "(Ljava/nio/charset/Charset;)Ljava/io/BufferedWriter;") => Self::Text(4, true),
        (Class::Child, "getInputStream", INPUT) => Self::Stream(1),
        (Class::Child, "getErrorStream", INPUT) => Self::Stream(2),
        (Class::Child, "getOutputStream", OUTPUT) => Self::Stream(3),
        (Class::Child, "waitFor", INT) => Self::Wait,
        (Class::Child, "exitValue", INT) => Self::ExitValue,
        (Class::Child, "destroy", VOID) => Self::Destroy(false),
        (Class::Builder, "<init>", "([Ljava/lang/String;)V") => Self::Command { list: false, init: true },
        (Class::Builder, "<init>", "(Ljava/util/List;)V") => Self::Command { list: true, init: true },
        (Class::Builder, "command", "([Ljava/lang/String;)Ljava/lang/ProcessBuilder;") => Self::Command { list: false, init: false },
        (Class::Builder, "command", "(Ljava/util/List;)Ljava/lang/ProcessBuilder;") => Self::Command { list: true, init: false },
        (Class::Builder, "command", LIST) => Self::CommandList,
        (Class::Builder, "environment", MAP) => Self::Environment,
        (Class::Builder, "directory", "()Ljava/io/File;") => Self::Directory(false),
        (Class::Builder, "directory", "(Ljava/io/File;)Ljava/lang/ProcessBuilder;") => Self::Directory(true),
        (Class::Kind, "values", "()[Ljava/lang/ProcessBuilder$Redirect$Type;") => Self::Redirect(redirect::Action::Values),
        (Class::Kind, "valueOf", "(Ljava/lang/String;)Ljava/lang/ProcessBuilder$Redirect$Type;") => Self::Redirect(redirect::Action::ValueOf),
        (Class::Redirect, "type", "()Ljava/lang/ProcessBuilder$Redirect$Type;") => Self::Abstract,
        (Class::Target, "type", "()Ljava/lang/ProcessBuilder$Redirect$Type;") => Self::Redirect(redirect::Action::Type),
        (Class::Redirect, "file", "()Ljava/io/File;") => Self::Redirect(redirect::Action::File),
        (Class::Redirect, "hashCode", "()I") => Self::Redirect(redirect::Action::Hash),
        (Class::Redirect, "equals", "(Ljava/lang/Object;)Z") => Self::Redirect(redirect::Action::Equals),
        (Class::Target, "toString", "()Ljava/lang/String;") => Self::Redirect(redirect::Action::String),
        (Class::Builder, "inheritIO", "()Ljava/lang/ProcessBuilder;") => Self::Redirect(redirect::Action::Inherit),
        (Class::Builder, "redirectErrorStream", "()Z") => Self::Redirect(redirect::Action::Merge(false)),
        (Class::Builder, "redirectErrorStream", "(Z)Ljava/lang/ProcessBuilder;") => Self::Redirect(redirect::Action::Merge(true)),
        (Class::Redirect, "from", "(Ljava/io/File;)Ljava/lang/ProcessBuilder$Redirect;") => Self::Redirect(redirect::Action::Create(2)),
        (Class::Redirect, "to", "(Ljava/io/File;)Ljava/lang/ProcessBuilder$Redirect;") => Self::Redirect(redirect::Action::Create(3)),
        (Class::Redirect, "appendTo", "(Ljava/io/File;)Ljava/lang/ProcessBuilder$Redirect;") => Self::Redirect(redirect::Action::Create(4)),
        (Class::Builder, "redirectInput", "()Ljava/lang/ProcessBuilder$Redirect;") => Self::Redirect(redirect::Action::Get(3)),
        (Class::Builder, "redirectInput", "(Ljava/io/File;)Ljava/lang/ProcessBuilder;") => Self::Redirect(redirect::Action::Set(3, true)),
        (Class::Builder, "redirectInput", "(Ljava/lang/ProcessBuilder$Redirect;)Ljava/lang/ProcessBuilder;") => Self::Redirect(redirect::Action::Set(3, false)),
        (Class::Builder, "redirectOutput", "()Ljava/lang/ProcessBuilder$Redirect;") => Self::Redirect(redirect::Action::Get(4)),
        (Class::Builder, "redirectOutput", "(Ljava/io/File;)Ljava/lang/ProcessBuilder;") => Self::Redirect(redirect::Action::Set(4, true)),
        (Class::Builder, "redirectOutput", "(Ljava/lang/ProcessBuilder$Redirect;)Ljava/lang/ProcessBuilder;") => Self::Redirect(redirect::Action::Set(4, false)),
        (Class::Builder, "redirectError", "()Ljava/lang/ProcessBuilder$Redirect;") => Self::Redirect(redirect::Action::Get(5)),
        (Class::Builder, "redirectError", "(Ljava/io/File;)Ljava/lang/ProcessBuilder;") => Self::Redirect(redirect::Action::Set(5, true)),
        (Class::Builder, "redirectError", "(Ljava/lang/ProcessBuilder$Redirect;)Ljava/lang/ProcessBuilder;") => Self::Redirect(redirect::Action::Set(5, false)),
        (Class::Builder, "start", PROCESS) => Self::Start,
        (Class::Builder, "startPipeline", "(Ljava/util/List;)Ljava/util/List;") => Self::Pipeline,
        (Class::Input, "read", INT) => Self::Read(false),
        (Class::Input, "read", "([BII)I") => Self::Read(true),
        (Class::Input, "available", INT) => Self::Available,
        (Class::Input, "close", VOID) => Self::Close(false),
        (Class::Output, "write", "(I)V") => Self::Write(false),
        (Class::Output, "write", "([BII)V") => Self::Write(true),
        (Class::Output, "close", VOID) => Self::Close(true),
    }

    pub fn flags(self) -> u16 {
        PUBLIC
            | match self {
                Self::Handle(action) => action.flags(),
                Self::Pipeline => crate::java::classfile::STATIC,
                Self::Abstract => ABSTRACT,
                Self::Redirect(action) => action.flags(),
                Self::Text(..) => FINAL,
                Self::Command { list: false, .. } => VARARGS,
                _ => 0,
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let locals = match self {
            Self::Handle(action) => action.emit(class, linker, &mut code)?,
            Self::Init => Vec::new(),
            Self::Abstract => unreachable!("abstract process method"),
            Self::Command { list, init } => builder::command(class, list, init, linker, &mut code)?,
            Self::CommandList => {
                super::documents::field(class, 0, 0, &mut code);
                Vec::new()
            }
            Self::Environment => builder::environment(class, linker, &mut code)?,
            Self::Directory(set) => {
                builder::directory(class, set, &mut code);
                Vec::new()
            }
            Self::Text(slot, explicit) => text::emit(class, slot, explicit, linker, &mut code)?,
            Self::Redirect(action) => action.emit(class, linker, &mut code)?,
            Self::Start => builder::start(class, false, linker, &mut code)?,
            Self::Pipeline => builder::pipeline(class, linker, &mut code)?,
            _ => streams::emit(self, class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
