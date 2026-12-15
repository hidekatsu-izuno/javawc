//! JSR 223 bindings, contexts, and engines supplied by archive service providers.
mod api;
mod context;
mod engine;
mod manager;
mod wasm;
use super::{
    Body, concat,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions,
    exceptions::{Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
};
use crate::java::classfile::{ABSTRACT, INTERFACE, MethodRef, PROTECTED, PUBLIC};
use Class::*;
use anyhow::{Context, Result};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const NIL: W<'static> = W::RefNull(NULL_REF);
const INT: ValType = ValType::I32;
const BAD: Builtin = Builtin::IllegalArgumentException;
const ENGINE: Builtin = Builtin::Script(ScriptEngine);
const CONTEXT: Builtin = Builtin::Script(ScriptContext);
const FACTORY: Builtin = Builtin::Script(ScriptEngineFactory);
const CTX: &str = "()Ljavax/script/ScriptContext;";
const GET: &str = "(I)Ljavax/script/Bindings;";
const SET: &str = "(Ljavax/script/Bindings;I)V";
const PUT: &str = "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;";
const LOOKUP: &str = "(Ljava/lang/Object;)Ljava/lang/Object;";
fn java(name: &str) -> Builtin {
    Builtin::by_name(name).expect("scripting dependency")
}
fn map() -> Builtin {
    java("java/util/Map")
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    WasmFactory,
    WasmEngine,
    WasmCompiled,
    Compilable,
    ScriptException,
    SimpleBindings,
    ScriptContext,
    ScriptEngineFactory,
    ScriptEngine,
    Invocable,
    ScriptEngineManager,
    CompiledScript,
    AbstractScriptEngine,
    Bindings,
    SimpleScriptContext,
}
impl Class {
    pub(super) const ALL: &[Self] = &[
        WasmFactory,
        WasmEngine,
        WasmCompiled,
        Compilable,
        ScriptException,
        SimpleBindings,
        ScriptContext,
        ScriptEngineFactory,
        ScriptEngine,
        Invocable,
        ScriptEngineManager,
        CompiledScript,
        AbstractScriptEngine,
        Bindings,
        SimpleScriptContext,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            WasmFactory => "javawc/internal/script/WasmFactory",
            WasmEngine => "javawc/internal/script/WasmEngine",
            WasmCompiled => "javawc/internal/script/WasmCompiled",
            Compilable => "javax/script/Compilable",
            ScriptException => "javax/script/ScriptException",
            SimpleBindings => "javax/script/SimpleBindings",
            ScriptContext => "javax/script/ScriptContext",
            ScriptEngineFactory => "javax/script/ScriptEngineFactory",
            ScriptEngine => "javax/script/ScriptEngine",
            Invocable => "javax/script/Invocable",
            ScriptEngineManager => "javax/script/ScriptEngineManager",
            CompiledScript => "javax/script/CompiledScript",
            AbstractScriptEngine => "javax/script/AbstractScriptEngine",
            Bindings => "javax/script/Bindings",
            SimpleScriptContext => "javax/script/SimpleScriptContext",
        }
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        match self {
            WasmFactory | WasmEngine | WasmCompiled => PUBLIC | crate::java::classfile::FINAL,
            SimpleScriptContext | SimpleBindings | ScriptEngineManager | ScriptException => PUBLIC,
            CompiledScript | AbstractScriptEngine => PUBLIC | ABSTRACT,
            _ => PUBLIC | ABSTRACT | INTERFACE,
        }
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            ScriptException => Builtin::Exception,
            WasmEngine => Builtin::Script(AbstractScriptEngine),
            WasmCompiled => Builtin::Script(CompiledScript),
            _ => Builtin::Object,
        }
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        match self {
            WasmFactory => vec![FACTORY],
            WasmEngine => vec![
                Builtin::Script(Compilable),
                Builtin::Script(Invocable),
                Builtin::AutoCloseable,
            ],
            Bindings => vec![map()],
            SimpleBindings => vec![Builtin::Script(Bindings)],
            AbstractScriptEngine => vec![ENGINE],
            SimpleScriptContext => vec![CONTEXT],
            _ => vec![],
        }
    }
    pub(super) fn instance_fields(self) -> &'static [(u16, &'static str, &'static str)] {
        match self {
            AbstractScriptEngine => &[(PROTECTED, "context", "Ljavax/script/ScriptContext;")],
            SimpleScriptContext => &[
                (PROTECTED, "writer", "Ljava/io/Writer;"),
                (PROTECTED, "errorWriter", "Ljava/io/Writer;"),
                (PROTECTED, "reader", "Ljava/io/Reader;"),
                (PROTECTED, "engineScope", "Ljavax/script/Bindings;"),
                (PROTECTED, "globalScope", "Ljavax/script/Bindings;"),
            ],
            _ => &[],
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            SimpleScriptContext | ScriptEngineManager => &[PAYLOAD; 5],
            SimpleBindings | AbstractScriptEngine => &[PAYLOAD],
            ScriptException => &[PAYLOAD, INT, INT],
            WasmEngine => &[PAYLOAD, wasm::HANDLE],
            WasmCompiled => &[PAYLOAD, wasm::HANDLE, INT],
            _ => &[],
        }
    }
}
pub(crate) fn method_exceptions(owner: &str, name: &str, desc: &str) -> &'static [&'static str] {
    Class::ALL
        .iter()
        .find(|x| x.name() == owner)
        .and_then(|&x| {
            api::entries(x)
                .iter()
                .find(|(n, d, _, _)| *n == name && *d == desc)
        })
        .map_or(&[], |row| row.2)
}
#[derive(Clone, Copy)]
pub(super) struct Method {
    owner: Class,
    name: &'static str,
    desc: &'static str,
}
impl Method {
    pub(super) fn signatures(owner: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        api::entries(owner).iter().map(|&(n, d, _, _)| (n, d))
    }
    pub(super) fn find(owner: Class, n: &str, d: &str) -> Option<Self> {
        Self::signatures(owner)
            .find(|&(a, b)| (n, d) == (a, b))
            .map(|(name, desc)| Self { owner, name, desc })
    }
    pub(super) fn access(self) -> u16 {
        api::entries(self.owner)
            .iter()
            .find(|&&(n, d, _, _)| (n, d) == (self.name, self.desc))
            .unwrap()
            .3
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;

        let locals = if self.access() & ABSTRACT != 0 {
            c.push(W::Unreachable);
            vec![]
        } else {
            match self.owner {
                SimpleBindings | Bindings => context::bindings(self, class, l, c)?,
                SimpleScriptContext => context::emit(self, class, l, c)?,
                ScriptEngineManager => manager::emit(self, class, l, c)?,
                WasmFactory | WasmEngine | WasmCompiled => wasm::emit(self, class, l, c)?,
                ScriptException => engine::exception(self, class, l, c)?,
                _ => engine::emit(self, class, l, c)?,
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn store(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}
fn set(class: u32, index: u32, local: u32, c: &mut Vec<W<'static>>) {
    c.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(local),
        store(class, index),
    ])
}
fn fail<R: Read + Seek>(error: Builtin, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    throw(error, l, c);
    c.push(W::End)
}
fn init<R: Read + Seek>(kind: Builtin, desc: &str, l: &mut Linker<R>) -> Result<(u32, u32)> {
    let class = l.builtin_instance(kind);
    let method = MethodRef {
        class: kind.name().into(),
        name: "<init>".into(),
        descriptor: desc.into(),
    };
    Ok((
        class,
        l.construct(class, &method, class, class)?
            .context("scripting constructor")?,
    ))
}
fn call<R: Read + Seek>(
    kind: Builtin,
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
) -> Result<W<'static>> {
    Ok(W::Call(virtual_call(kind, name, desc, l)?))
}

fn new<R: Read + Seek>(
    kind: Builtin,
    local: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    let (ty, ctor) = init(kind, "()V", l)?;
    c.extend([
        W::StructNewDefault(ty),
        W::LocalTee(local),
        W::Call(ctor),
        W::LocalGet(local),
    ]);
    Ok(())
}
fn immutable<R: Read + Seek>(class: u32, l: &mut Linker<R>) -> Result<W<'static>> {
    Ok(W::Call(static_call(
        class,
        java("java/util/Collections"),
        "unmodifiableList",
        "(Ljava/util/List;)Ljava/util/List;",
        l,
    )?))
}
