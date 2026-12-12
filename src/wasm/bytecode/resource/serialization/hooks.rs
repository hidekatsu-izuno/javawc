//! Dispatch linked serialization substitution hooks with their declared access rules.

use std::io::{Read, Seek};

use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::java::classfile::{ABSTRACT, BRIDGE, MethodRef, PRIVATE, PROTECTED, PUBLIC, STATIC};
use crate::wasm::bytecode::{
    Body, Signature, Value,
    arrays::Helper as ArrayHelper,
    classes::OBJECT,
    collections::{Class as Collection, enum_set::wire as enum_set},
    concat,
    documents::field,
    exceptions::{self, Builtin, PAYLOAD},
    language::comparator::order,
    link::Linker,
    reflection::CLASS_ID,
};

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Kind {
    WriteReplace,
    ReadResolve,
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Callback {
    Read,
    Write,
}

impl Callback {
    pub fn method<R: Read + Seek>(self, class: u32, linker: &Linker<R>) -> Option<MethodRef> {
        let file = linker.classes.file(class)?;
        let (name, descriptor) = match self {
            Self::Read => ("readObject", "(Ljava/io/ObjectInputStream;)V"),
            Self::Write => ("writeObject", "(Ljava/io/ObjectOutputStream;)V"),
        };
        if file.record_components().is_some()
            || file.access & crate::java::classfile::ENUM != 0
            || !file.methods.iter().any(|method| {
                (method.name.as_str(), method.descriptor.as_str()) == (name, descriptor)
                    && method.access & (PRIVATE | STATIC | ABSTRACT) == PRIVATE
            })
        {
            return None;
        }
        Some(MethodRef {
            class: file.name.clone(),
            name: name.into(),
            descriptor: descriptor.into(),
        })
    }
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::WriteReplace => "writeReplace",
            Self::ReadResolve => "readResolve",
        }
    }

    pub fn method<R: Read + Seek>(self, class: u32, linker: &Linker<R>) -> Option<MethodRef> {
        for owner in linker.classes.ancestors(class) {
            let Some(file) = linker.classes.file(owner) else {
                let builtin = linker.classes.builtin(owner);
                let enum_set_replacement = self == Self::WriteReplace
                    && builtin == Some(Builtin::Collections(Collection::EnumSet))
                    && (owner == class || linker.same_runtime_package(class, owner));
                let resolve = self == Self::ReadResolve
                    && owner == class
                    && matches!(
                        builtin,
                        Some(
                            Builtin::Collections(Collection::EmptyList)
                                | super::lambda::PROXY
                                | enum_set::PROXY
                                | order::REVERSE_NATURAL
                                | order::CASE_INSENSITIVE
                        )
                    );
                if enum_set_replacement || resolve {
                    return Some(MethodRef {
                        class: linker.classes.name(owner).into(),
                        name: self.name().into(),
                        descriptor: "()Ljava/lang/Object;".into(),
                    });
                }
                continue;
            };
            let Some(method) = file
                .methods
                .iter()
                .filter(|method| method.name == self.name() && method.descriptor.starts_with("()"))
                .min_by_key(|method| method.access & BRIDGE != 0)
            else {
                continue;
            };
            // The first declaration blocks lookup of a method in an ancestor.
            if method.descriptor != "()Ljava/lang/Object;"
                || method.access & (STATIC | ABSTRACT) != 0
            {
                return None;
            }
            let accessible = owner == class
                || method.access & (PUBLIC | PROTECTED) != 0
                || (method.access & PRIVATE == 0 && linker.same_runtime_package(class, owner));
            return accessible.then(|| MethodRef {
                class: file.name.clone(),
                name: method.name.clone(),
                descriptor: method.descriptor.clone(),
            });
        }
        None
    }
}

pub(in crate::wasm::bytecode) struct Dispatch {
    class: u32,
    object_class: u32,
    passthrough: [u32; 3],
    io: u32,
    unexpected: u32,
}

impl Dispatch {
    pub fn new<R: Read + Seek>(linker: &mut Linker<R>) -> Self {
        let passthrough = [
            Builtin::RuntimeException,
            Builtin::Error,
            Builtin::IoException(exceptions::io::Class::ObjectStream),
        ]
        .map(|class| {
            let target = linker.classes.load_builtin(class);
            linker.array_helper(ArrayHelper::Test(target))
        });
        Self {
            class: linker.builtin_instance(Builtin::Class),
            object_class: linker.object_class_function(),
            passthrough,
            io: linker.exception(Builtin::IOException),
            unexpected: concat::word("unexpected exception type", linker),
        }
    }

    pub fn emit(self, targets: &[(u32, u32)]) -> (Signature, Body) {
        if targets.is_empty() {
            return (signature(), Body::new([], vec![W::LocalGet(0), W::End]));
        }
        let state = 1;
        let mut code = vec![
            W::LocalGet(0),
            W::Call(self.object_class),
            W::LocalSet(state),
        ];
        field(self.class, CLASS_ID, state, &mut code);
        code.push(W::LocalSet(2));
        exceptions::open_catch(&mut code);
        for &(class, hook) in targets {
            code.extend([
                W::LocalGet(2),
                W::I32Const(class as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(0),
                W::Call(hook),
                W::Return,
                W::End,
            ]);
        }
        code.extend([W::LocalGet(0), W::Return]);
        exceptions::close_catch(&mut code);
        code.push(W::LocalSet(state));
        for test in self.passthrough {
            code.extend([
                W::LocalGet(state),
                W::Call(test),
                W::If(BlockType::Empty),
                W::LocalGet(state),
                W::Throw(exceptions::TAG),
                W::End,
            ]);
        }
        code.extend(exceptions::new_throwable(
            self.io,
            W::LocalGet(state),
            W::Call(self.unexpected),
            true,
        ));
        code.extend([W::Throw(exceptions::TAG), W::End]);
        (signature(), Body::new([PAYLOAD, ValType::I32], code))
    }
}

pub(in crate::wasm::bytecode) fn signature() -> Signature {
    Signature {
        params: vec![Value::Ref(OBJECT)],
        result: Some(Value::Ref(OBJECT)),
    }
}
