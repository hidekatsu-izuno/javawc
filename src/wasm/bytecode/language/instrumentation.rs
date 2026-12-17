//! The instrumentation object supplied to a packaged launcher agent.

use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, PUBLIC, VARARGS};
use crate::wasm::bytecode::{
    concat::word,
    documents::{cast, field, nonnull, virtual_call},
    exceptions::{self, Builtin, PAYLOAD},
    link::Linker,
};

use super::Class;
pub(in crate::wasm::bytecode) mod loaded;
pub(in crate::wasm::bytecode) mod size;

pub(in crate::wasm::bytecode) const INTERFACE: Builtin = Builtin::Language(Class::Instrumentation);
pub(in crate::wasm::bytecode) const IMPLEMENTATION: Builtin =
    Builtin::Language(Class::ArchiveInstrumentation);
const TRANSFORMERS: &str = "[Ljava/lang/instrument/ClassFileTransformer;";
const MODULE: Builtin = Builtin::Language(Class::Module);
const REGISTRY: u32 = 0;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Add(bool),
    Remove,
    Capability,
    ModifiableClass,
    ModifiableModule,
    RedefineModule,
    Loaded(bool),
    ObjectSize,
    AppendSearch(bool),
    Unsupported(&'static str),
}

impl Method {
    pub(super) const METHODS: &[(&str, &str, Self)] = &[
        (
            "addTransformer",
            "(Ljava/lang/instrument/ClassFileTransformer;)V",
            Self::Add(false),
        ),
        (
            "addTransformer",
            "(Ljava/lang/instrument/ClassFileTransformer;Z)V",
            Self::Add(true),
        ),
        (
            "removeTransformer",
            "(Ljava/lang/instrument/ClassFileTransformer;)Z",
            Self::Remove,
        ),
        ("isRetransformClassesSupported", "()Z", Self::Capability),
        (
            "retransformClasses",
            "([Ljava/lang/Class;)V",
            Self::Unsupported("retransformClasses"),
        ),
        ("isRedefineClassesSupported", "()Z", Self::Capability),
        (
            "redefineClasses",
            "([Ljava/lang/instrument/ClassDefinition;)V",
            Self::Unsupported("redefineClasses"),
        ),
        (
            "isModifiableClass",
            "(Ljava/lang/Class;)Z",
            Self::ModifiableClass,
        ),
        (
            "getAllLoadedClasses",
            "()[Ljava/lang/Class;",
            Self::Loaded(false),
        ),
        (
            "getInitiatedClasses",
            "(Ljava/lang/ClassLoader;)[Ljava/lang/Class;",
            Self::Loaded(true),
        ),
        ("getObjectSize", "(Ljava/lang/Object;)J", Self::ObjectSize),
        (
            "appendToBootstrapClassLoaderSearch",
            "(Ljava/util/jar/JarFile;)V",
            Self::AppendSearch(false),
        ),
        (
            "appendToSystemClassLoaderSearch",
            "(Ljava/util/jar/JarFile;)V",
            Self::AppendSearch(true),
        ),
        ("isNativeMethodPrefixSupported", "()Z", Self::Capability),
        (
            "setNativeMethodPrefix",
            "(Ljava/lang/instrument/ClassFileTransformer;Ljava/lang/String;)V",
            Self::Unsupported("setNativeMethodPrefix"),
        ),
        (
            "redefineModule",
            "(Ljava/lang/Module;Ljava/util/Set;Ljava/util/Map;Ljava/util/Map;Ljava/util/Set;Ljava/util/Map;)V",
            Self::RedefineModule,
        ),
        (
            "isModifiableModule",
            "(Ljava/lang/Module;)Z",
            Self::ModifiableModule,
        ),
    ];

    pub(super) fn since(self) -> u16 {
        if matches!(self, Self::ModifiableModule | Self::RedefineModule) {
            9
        } else {
            8
        }
    }

    pub(super) fn access(self, abstract_method: bool) -> u16 {
        let varargs = match self {
            Self::Unsupported("retransformClasses" | "redefineClasses") => VARARGS,
            _ => 0,
        };
        PUBLIC | varargs | if abstract_method { ABSTRACT } else { 0 }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Add(flag) => return add(class, flag, linker, code),
            Self::Remove => return remove(class, linker, code),
            Self::Capability => code.push(W::I32Const(0)),
            Self::ModifiableClass => {
                require(
                    1,
                    "null passed as 'theClass' in isModifiableClass",
                    linker,
                    code,
                );
                // The class shape query is independent of the agent's capabilities.
                let primitive = virtual_call(Builtin::Class, "isPrimitive", "()Z", linker)?;
                let array = virtual_call(Builtin::Class, "isArray", "()Z", linker)?;
                code.extend([
                    W::LocalGet(1),
                    W::Call(primitive),
                    W::LocalGet(1),
                    W::Call(array),
                    W::I32Or,
                ]);
                if linker.classes.target_release() >= 15 {
                    let hidden = virtual_call(Builtin::Class, "isHidden", "()Z", linker)?;
                    code.extend([W::LocalGet(1), W::Call(hidden), W::I32Or]);
                }
                code.push(W::I32Eqz);
            }
            Self::ModifiableModule => {
                require(1, "'module' is null", linker, code);
                // Match the standard eligibility query. Mutating the archive graph
                // still requires a runtime operation beyond this implementation.
                code.push(W::I32Const(1));
            }
            Self::RedefineModule => {
                nonnull(1, linker, code);
                let named = virtual_call(MODULE, "isNamed", "()Z", linker)?;
                code.extend([W::LocalGet(1), W::Call(named), W::If(BlockType::Empty)]);
                unsupported("redefineModule", linker, code);
                code.push(W::End);
            }
            Self::Loaded(initiated) => return loaded::snapshot(initiated, linker, code),
            Self::ObjectSize => {
                require(
                    1,
                    "null passed as 'objectToSize' in getObjectSize",
                    linker,
                    code,
                );
                code.extend([W::LocalGet(1), W::Call(linker.shallow_size())]);
            }
            Self::AppendSearch(system) => {
                nonnull(1, linker, code);
                if !system || linker.classes.system_loader().is_none() {
                    return crate::wasm::bytecode::resource::agent_path::append(class, system, linker, code);
                }
                if !append_to_system_loader(class, linker, code)? {
                    unsupported("appendToClassLoaderSearch", linker, code);
                }
            }
            Self::Unsupported(operation) => unsupported(operation, linker, code),
        }
        Ok(Vec::new())
    }
}

// The VM looks up the hook on the installed loader even if the application
// does not expose it publicly. Restrict that access to this exact signature.
fn append_to_system_loader<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<bool> {
    use crate::java::classfile::{MethodRef, STATIC};
    use crate::wasm::bytecode::{resource::system, zip_reader};
    const NAME: &str = "appendToClassPathForInstrumentation";
    const DESC: &str = "(Ljava/lang/String;)V";
    let Some(name) = linker.classes.system_loader().map(|n| n.replace('.', "/")) else {
        return Ok(false);
    };
    let mut current = Some(linker.classes.load(&name)?);
    while let Some(owner) = current {
        let Some(file) = linker.classes.file(owner) else {
            break;
        };
        current = linker.classes.parent(owner);
        if !file
            .methods
            .iter()
            .any(|m| m.name == NAME && m.descriptor == DESC && m.access & STATIC == 0)
        {
            continue;
        }
        let target = MethodRef {
            class: linker.classes.name(owner).to_owned(),
            name: NAME.into(),
            descriptor: DESC.into(),
        };
        let (hook, _) = linker.special_call(owner, &target, false)?;
        let zip = Builtin::ZipReader(zip_reader::Class::File);
        code.extend([
            W::Call(system::getter(class, linker)?),
            W::LocalGet(1),
            W::Call(virtual_call(
                zip,
                "getName",
                "()Ljava/lang/String;",
                linker,
            )?),
            W::Call(hook),
        ]);
        return Ok(true);
    }
    Ok(false)
}

fn fail<R: Read + Seek>(
    kind: Builtin,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    exceptions::throw_new_with_message(
        linker.exception(kind),
        W::Call(word(message, linker)),
        code,
    );
}

fn require<R: Read + Seek>(
    parameter: u32,
    message: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    code.extend([
        W::LocalGet(parameter),
        W::RefIsNull,
        W::If(BlockType::Empty),
    ]);
    fail(Builtin::NullPointerException, message, linker, code);
    code.push(W::End);
}

fn unsupported<R: Read + Seek>(
    operation: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    fail(
        Builtin::UnsupportedOperationException,
        &format!("{operation} is not supported in this environment"),
        linker,
        code,
    );
}

fn add<R: Read + Seek>(
    class: u32,
    flag: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    require(
        1,
        "null passed as 'transformer' in addTransformer",
        linker,
        code,
    );
    if flag {
        code.extend([W::LocalGet(2), W::If(BlockType::Empty)]);
        fail(
            Builtin::UnsupportedOperationException,
            "adding retransformable transformers is not supported in this environment",
            linker,
            code,
        );
        code.push(W::End);
    }
    let array = linker.classes.load(TRANSFORMERS)?;
    let previous = 2 + u32::from(flag);
    let length = previous + 1;
    let updated = length + 1;
    field(class, REGISTRY, 0, code);
    code.extend([
        W::LocalTee(previous),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(0),
        W::Else,
        W::LocalGet(previous),
        cast(array),
        W::ArrayLen,
        W::End,
        W::LocalTee(length),
        W::I32Const(1),
        W::I32Add,
        W::ArrayNewDefault(array),
        W::LocalSet(updated),
        W::LocalGet(length),
        W::If(BlockType::Empty),
        W::LocalGet(updated),
        cast(array),
        W::I32Const(0),
        W::LocalGet(previous),
        cast(array),
        W::I32Const(0),
        W::LocalGet(length),
        copy(array),
        W::End,
        W::LocalGet(updated),
        cast(array),
        W::LocalGet(length),
        W::LocalGet(1),
        W::ArraySet(array),
    ]);
    publish(class, updated, code);
    Ok(vec![PAYLOAD, ValType::I32, PAYLOAD])
}

fn remove<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const PREVIOUS: u32 = 2;
    const LENGTH: u32 = 3;
    const INDEX: u32 = 4;
    const UPDATED: u32 = 5;
    require(
        1,
        "null passed as 'transformer' in removeTransformer",
        linker,
        code,
    );
    let array = linker.classes.load(TRANSFORMERS)?;
    field(class, REGISTRY, 0, code);
    code.extend([
        W::LocalTee(PREVIOUS),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::I32Const(0),
        W::Return,
        W::End,
        W::LocalGet(PREVIOUS),
        cast(array),
        W::ArrayLen,
        W::LocalTee(LENGTH),
        W::LocalSet(INDEX),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(PREVIOUS),
        cast(array),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Sub,
        W::LocalTee(INDEX),
        W::ArrayGet(array),
        W::LocalGet(1),
        W::RefEq,
        W::I32Eqz,
        W::BrIf(0),
        W::End,
        W::LocalGet(LENGTH),
        W::I32Const(1),
        W::I32Sub,
        W::ArrayNewDefault(array),
        W::LocalSet(UPDATED),
        W::LocalGet(UPDATED),
        cast(array),
        W::I32Const(0),
        W::LocalGet(PREVIOUS),
        cast(array),
        W::I32Const(0),
        W::LocalGet(INDEX),
        copy(array),
        W::LocalGet(UPDATED),
        cast(array),
        W::LocalGet(INDEX),
        W::LocalGet(PREVIOUS),
        cast(array),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalGet(LENGTH),
        W::LocalGet(INDEX),
        W::I32Sub,
        W::I32Const(1),
        W::I32Sub,
        copy(array),
    ]);
    publish(class, UPDATED, code);
    code.extend([W::I32Const(1), W::Return, W::End, W::I32Const(0)]);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32, PAYLOAD])
}

fn copy(array: u32) -> W<'static> {
    W::ArrayCopy {
        array_type_index_dst: array,
        array_type_index_src: array,
    }
}

fn publish(class: u32, updated: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(updated),
        W::StructSet {
            struct_type_index: class,
            field_index: REGISTRY,
        },
    ]);
}
