//! Java-facing compiler provider and command API.

use anyhow::Context;
use wasm_encoder::HeapType;

use crate::java::classfile::VARARGS;

use super::{
    super::{collections, documents::nonnull, writers},
    *,
};

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Create,
    Documentation,
    Loader,
    Init,
    Name,
    SourceVersions,
    SupportedOption,
    Run,
}

impl Method {
    pub fn access(self, class: Class) -> u16 {
        PUBLIC
            | match self {
                Self::Create | Self::Documentation | Self::Loader => STATIC,
                Self::Run if class == Tool => ABSTRACT | VARARGS,
                Self::Run => VARARGS,
                _ => 0,
            }
    }

    pub fn emit<R: Read + Seek>(
        self,
        class: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Loader => {
                if linker.classes.target_release() >= 9 {
                    code.push(W::RefNull(NULL_REF));
                } else {
                    code.push(W::Call(static_call(
                        Builtin::ClassLoader,
                        "getSystemClassLoader",
                        "()Ljava/lang/ClassLoader;",
                        linker,
                    )?));
                }
            }
            Self::Documentation => code.push(W::StructNewDefault(
                linker.builtin_instance(Builtin::Compiler(JavadocTool)),
            )),
            Self::Create => {
                let implementation = Builtin::Compiler(JavacTool);
                let class = linker.builtin_instance(implementation);
                code.extend([
                    W::Call(linker.initialize(class)),
                    W::StructNewDefault(class),
                ]);
            }
            Self::Init => {}
            Self::Name => {
                let name = match class {
                    Tool => "",
                    JavadocTool => "javadoc",
                    _ => "javac",
                };
                code.push(W::Call(concat::word(name, linker)));
            }
            Self::SourceVersions => source_versions(linker, code)?,
            Self::SupportedOption => {
                nonnull(1, linker, code);
                let string = linker.runtime_string();
                let chars = linker.classes.load("[C")?;
                code.extend(standard::text(1, string, chars));
                code.push(W::I32Const(i32::from(linker.classes.target_release())));
                code.push(W::Call(linker.import(if class == JavadocTool {
                    Import::JavadocOption
                } else {
                    Import::JavaCompilerOption
                })));
            }
            Self::Run if class == Tool => code.push(W::Unreachable),
            Self::Run => return run(class == JavadocTool, linker, code),
        }
        Ok(vec![])
    }
}

fn source_versions<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let version = Builtin::Compiler(SourceVersion);
    let class = linker.classes.load_builtin(version);
    let latest = RELEASES[usize::from(linker.classes.target_release())];
    let range = static_call(
        Builtin::Collections(collections::Class::EnumSet),
        "range",
        "(Ljava/lang/Enum;Ljava/lang/Enum;)Ljava/util/EnumSet;",
        linker,
    )?;
    let unmodifiable = static_call(
        Builtin::Collections(collections::Class::Collections),
        "unmodifiableSet",
        "(Ljava/util/Set;)Ljava/util/Set;",
        linker,
    )?;
    code.extend([
        W::Call(linker.initialize(class)),
        W::GlobalGet(linker.object_constant(version, "RELEASE_3").index),
        W::GlobalGet(linker.object_constant(version, latest).index),
        W::Call(range),
        W::Call(unmodifiable),
    ]);
    Ok(())
}

fn run<R: Read + Seek>(
    docs: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const ERR: u32 = 3;
    const ARGUMENTS: u32 = 4;
    const INDEX: u32 = 5;
    const TEXTS: u32 = 6;
    const ARGUMENT: u32 = 7;
    const STATUS: u32 = 8;
    const DIAGNOSTIC: u32 = 9;
    const WRITER: u32 = 10;

    linker.classes.load("[Ljava/lang/String;")?;
    let array = linker
        .classes
        .reference_array()
        .context("compiler argument storage")?;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let cast = W::RefCastNonNull(HeapType::Concrete(array));
    nonnull(ARGUMENTS, linker, code);
    code.extend([
        W::LocalGet(ARGUMENTS),
        cast.clone(),
        W::ArrayLen,
        W::ArrayNewDefault(array),
        W::LocalSet(TEXTS),
        W::Block(BlockType::Empty),
        W::Loop(BlockType::Empty),
        W::LocalGet(INDEX),
        W::LocalGet(ARGUMENTS),
        cast.clone(),
        W::ArrayLen,
        W::I32GeU,
        W::BrIf(1),
        W::LocalGet(ARGUMENTS),
        cast.clone(),
        W::LocalGet(INDEX),
        W::ArrayGet(array),
        W::LocalSet(ARGUMENT),
    ]);
    nonnull(ARGUMENT, linker, code);
    code.extend([W::LocalGet(TEXTS), cast.clone(), W::LocalGet(INDEX)]);
    code.extend(standard::text(ARGUMENT, string, chars));
    code.extend([
        W::ArraySet(array),
        W::LocalGet(INDEX),
        W::I32Const(1),
        W::I32Add,
        W::LocalSet(INDEX),
        W::Br(0),
        W::End,
        W::End,
        W::LocalGet(TEXTS),
        cast,
        W::I32Const(i32::from(linker.classes.target_release())),
        W::I32Const(0),
        W::ArrayNewDefault(chars),
        W::Call(linker.import(if docs {
            Import::RunJavadoc
        } else {
            Import::RunJavaCompiler
        })),
        W::LocalSet(DIAGNOSTIC),
        W::LocalSet(STATUS),
        W::LocalGet(DIAGNOSTIC),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
    ]);
    let writer = Builtin::Writer(writers::Class::PrintWriter);
    let writer_class = linker.builtin_instance(writer);
    let (system, stderr) = linker.standard_error();
    let init = file_objects::constructor(writer, "(Ljava/io/OutputStream;Z)V", OBJECT, linker)?;
    let println = virtual_call(writer, "println", "(Ljava/lang/String;)V", linker)?;
    code.extend([
        W::StructNewDefault(writer_class),
        W::LocalTee(WRITER),
        W::LocalGet(ERR),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(system),
        W::GlobalGet(stderr),
        W::Else,
        W::LocalGet(ERR),
        W::End,
        W::I32Const(1),
        W::Call(init),
        W::LocalGet(WRITER),
        W::LocalGet(DIAGNOSTIC),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::Call(println),
        W::End,
        W::LocalGet(STATUS),
    ]);
    Ok(vec![
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
    ])
}
