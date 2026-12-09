use std::io::{Read, Seek};

use anyhow::Result;
use wasm_encoder::{BlockType, HeapType, Instruction as W, ValType};

use crate::wasm::{
    archive_runtime::Import,
    dynamic_class::{ANONYMOUS_CLASS_KIND, CLASS_ID_BASE, LOCAL_CLASS_KIND},
};

use super::{
    super::{
        Body, Signature, Value, classes::Classes, concat, documents, link::NULL_REF,
        resource::class_type::CLASS_KIND,
    },
    Builtin, CLASS_ID, Kind, Linker, MethodRef, PAYLOAD, Registry, defined, exceptions, generic,
    method_object,
};

pub(in crate::wasm::bytecode) struct Linked {
    pub kind: Kind,
    mirror: u32,
    executable: u32,
    enclosing: u32,
    not_found: Vec<W<'static>>,
}

impl Linked {
    pub fn new<R: Read + Seek>(kind: Kind, linker: &mut Linker<R>) -> Result<Self> {
        Ok(Self {
            kind,
            mirror: linker.classes.load_builtin(Builtin::Class),
            executable: linker.builtin_instance(kind.builtin()),
            enclosing: documents::virtual_call(
                Builtin::Class,
                "getEnclosingClass",
                "()Ljava/lang/Class;",
                linker,
            )?,
            not_found: missing_executable(kind, linker),
        })
    }

    pub fn signature(&self) -> Signature {
        Signature {
            params: vec![Value::Ref(self.mirror)],
            result: Some(Value::Ref(self.executable)),
        }
    }

    pub fn emit<R: Read + Seek>(
        &self,
        classes: &Classes<R>,
        generics: &generic::Plan,
        runtime: Option<u32>,
    ) -> Body {
        const ID: u32 = 1;
        const OWNER: u32 = 2;
        let mut code = Vec::new();
        documents::field(self.mirror, CLASS_KIND, 0, &mut code);
        code.extend([
            W::I32Const(LOCAL_CLASS_KIND | ANONYMOUS_CLASS_KIND),
            W::I32And,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
            W::LocalGet(0),
            W::Call(self.enclosing),
            W::LocalSet(OWNER),
        ]);
        documents::field(self.mirror, CLASS_ID, 0, &mut code);
        code.push(W::LocalSet(ID));
        if let Some(function) = runtime {
            runtime_class(ID, &mut code);
            code.extend([
                W::If(BlockType::Empty),
                W::LocalGet(ID),
                W::LocalGet(OWNER),
                W::Call(function),
                W::Return,
                W::End,
            ]);
        }
        for class in classes.java_types() {
            let Some(file) = classes.file(class) else {
                continue;
            };
            let Some(enclosing) = &file.enclosing_method else {
                continue;
            };
            let Some((name, descriptor)) = &enclosing.method else {
                continue;
            };
            if name == "<clinit>" || (self.kind == Kind::Constructor) != (name == "<init>") {
                continue;
            }
            code.extend([
                W::LocalGet(ID),
                W::I32Const(class as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            let reference = MethodRef {
                class: enclosing.class.clone(),
                name: name.clone(),
                descriptor: descriptor.clone(),
            };
            if let Some((id, kind)) = generics.enclosing_member(&reference) {
                method_object(kind, self.executable, id, &mut code);
                code.push(W::Return);
            } else {
                code.extend_from_slice(&self.not_found);
            }
            code.push(W::End);
        }
        code.extend([W::RefNull(NULL_REF), W::End]);
        Body::new([ValType::I32, PAYLOAD], code)
    }
}

pub(in crate::wasm::bytecode) struct Runtime {
    kind: Kind,
    mirror: u32,
    executable: u32,
    equals: u32,
    not_found: Vec<W<'static>>,
    code: Vec<W<'static>>,
    locals: Vec<ValType>,
}

impl Runtime {
    const OWNER: u32 = 1;
    const NAME: u32 = 2;
    const DESCRIPTOR: u32 = 3;
    const OWNER_ID: u32 = 4;

    pub fn new<R: Read + Seek>(kind: Kind, linker: &mut Linker<R>) -> Result<Self> {
        let mirror = linker.classes.load_builtin(Builtin::Class);
        let executable = linker.builtin_instance(kind.builtin());
        let not_found = missing_executable(kind, linker);
        let chars = linker.classes.load("[C")?;
        let string = linker.runtime_string();
        let mut code = vec![
            W::LocalGet(0),
            W::I32Const(i32::from(kind == Kind::Constructor)),
            W::I32Const(0),
            W::ArrayNewDefault(chars),
            W::Call(linker.import(Import::DefinedEnclosingExecutable)),
            W::LocalSet(Self::DESCRIPTOR),
            W::LocalTee(Self::NAME),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
        ];
        for local in [Self::NAME, Self::DESCRIPTOR] {
            code.extend([
                W::LocalGet(local),
                W::RefCastNonNull(HeapType::Concrete(chars)),
                W::StructNew(string),
                W::LocalSet(local),
            ]);
        }
        documents::field(mirror, CLASS_ID, Self::OWNER, &mut code);
        code.push(W::LocalSet(Self::OWNER_ID));
        runtime_class(Self::OWNER_ID, &mut code);
        code.push(W::If(BlockType::Empty));
        let mut locals = vec![PAYLOAD, PAYLOAD, ValType::I32];
        locals.extend(defined::enclosing(
            kind,
            defined::EnclosingLocals {
                owner: Self::OWNER,
                owner_id: Self::OWNER_ID,
                name: Self::NAME,
                descriptor: Self::DESCRIPTOR,
                first: Self::OWNER_ID + 1,
            },
            &not_found,
            linker,
            &mut code,
        )?);
        code.push(W::End);
        Ok(Self {
            kind,
            mirror,
            executable,
            equals: linker.string_equals(),
            not_found,
            code,
            locals,
        })
    }

    pub fn signature(&self) -> Signature {
        Signature {
            params: vec![Value::Int, Value::Ref(self.mirror)],
            result: Some(Value::Ref(self.executable)),
        }
    }

    pub fn emit(self, registry: &Registry) -> Body {
        let mut code = self.code;
        for (&(owner, kind), descriptors) in &registry.by_owner {
            if kind != self.kind {
                continue;
            }
            code.extend([
                W::LocalGet(Self::OWNER_ID),
                W::I32Const(owner as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            for &id in descriptors.values() {
                if self.kind == Kind::Method {
                    code.extend([
                        W::LocalGet(Self::NAME),
                        W::Call(registry.members[id as usize].name),
                        W::Call(self.equals),
                    ]);
                }
                code.extend([
                    W::LocalGet(Self::DESCRIPTOR),
                    W::Call(registry.enclosure_descriptors[&id]),
                    W::Call(self.equals),
                ]);
                if self.kind == Kind::Method {
                    code.push(W::I32And);
                }
                code.push(W::If(BlockType::Empty));
                method_object(self.kind, self.executable, id, &mut code);
                code.extend([W::Return, W::End]);
            }
            code.push(W::End);
        }
        code.extend(self.not_found);
        code.push(W::End);
        Body::new(self.locals, code)
    }
}

fn runtime_class(id: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(id),
        W::I32Const(CLASS_ID_BASE),
        W::I32GeS,
        W::LocalGet(id),
        W::I32Const(i32::MAX),
        W::I32Ne,
        W::I32And,
    ]);
}

fn missing_executable<R: Read + Seek>(kind: Kind, linker: &mut Linker<R>) -> Vec<W<'static>> {
    let mut code = Vec::new();
    let message = if kind == Kind::Constructor {
        "Enclosing constructor not found"
    } else {
        "Enclosing method not found"
    };
    exceptions::throw_new_with_message(
        linker.exception(Builtin::InternalError),
        W::Call(concat::word(message, linker)),
        &mut code,
    );
    code
}
