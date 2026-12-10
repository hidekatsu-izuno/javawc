//! Java subprocess configuration and piped process handles.

mod builder;
mod runtime_exec;
mod streams;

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
    Process,
    Child,
    Input,
    Output,
}

impl Class {
    pub const ALL: [Self; 5] = [
        Self::Builder,
        Self::Process,
        Self::Child,
        Self::Input,
        Self::Output,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Builder => "java/lang/ProcessBuilder",
            Self::Process => "java/lang/Process",
            Self::Child => "javawc/internal/ChildProcess",
            Self::Input => "javawc/internal/ProcessInputStream",
            Self::Output => "javawc/internal/ProcessOutputStream",
        }
    }

    pub fn parent(self) -> Builtin {
        match self {
            Self::Child => Builtin::Process(Self::Process),
            Self::Input => Builtin::InputStream,
            Self::Output => Builtin::OutputStream,
            _ => Builtin::Object,
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Builder => PUBLIC | FINAL,
            Self::Process => PUBLIC | ABSTRACT,
            _ => FINAL,
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Self::Builder => &[PAYLOAD, PAYLOAD, PAYLOAD],
            Self::Child => &[HANDLE, PAYLOAD, PAYLOAD, PAYLOAD],
            Self::Input => &[HANDLE, ValType::I32],
            Self::Output => &[HANDLE],
            Self::Process => &[],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Method {
    Init,
    Abstract,
    Command { list: bool, init: bool },
    CommandList,
    Environment,
    Directory(bool),
    Start,
    Stream(u32),
    Wait,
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
        (Class::Process, "<init>", VOID) => Self::Init,
        (Class::Process, "getInputStream" | "getErrorStream", INPUT) => Self::Abstract,
        (Class::Process, "getOutputStream", OUTPUT) => Self::Abstract,
        (Class::Process, "waitFor" | "exitValue", INT) => Self::Abstract,
        (Class::Process, "destroy", VOID) => Self::Abstract,
        (Class::Process | Class::Child, "isAlive", "()Z") => Self::IsAlive,
        (Class::Process | Class::Child, "destroyForcibly", PROCESS) => Self::Destroy(true),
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
        (Class::Builder, "start", PROCESS) => Self::Start,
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
                Self::Abstract => ABSTRACT,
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
            Self::Start => builder::start(class, linker, &mut code)?,
            _ => streams::emit(self, class, linker, &mut code)?,
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
