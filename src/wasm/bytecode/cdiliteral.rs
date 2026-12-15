//! CDI type capture and immutable platform annotation literals.
mod api;
mod members;
pub(super) use members::binding_members;
mod types;
use super::{
    Body, concat,
    documents::{cast, field, throw, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    instant::static_call,
    link::Linker,
};
use crate::java::classfile::{ABSTRACT, FINAL, MethodRef, PUBLIC, STATIC};
use Class::*;
use anyhow::Result;
pub(super) use api::Class;
pub(crate) use api::class_signature;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const INT: ValType = ValType::I32;
const TEXT: &str = "()Ljava/lang/String;";
const CLASS: &str = "()Ljava/lang/Class;";
const TYPE: &str = "()Ljava/lang/reflect/Type;";
const T: Builtin = Builtin::CdiLiteral(TypeLiteral);
const A: Builtin = Builtin::CdiLiteral(AnnotationLiteral);
const ANNOTATION: Builtin = Builtin::Annotation(super::annotation::Class::Annotation);
const ERR: Builtin = Builtin::RuntimeException;
fn contract(name: &str) -> Builtin {
    Builtin::by_name(name).unwrap_or_else(|| panic!("CDI dependency {name}"))
}
impl Class {
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        PUBLIC
            | if matches!(self, TypeLiteral | AnnotationLiteral) {
                ABSTRACT
            } else if self.name().contains('$') {
                FINAL | STATIC
            } else {
                FINAL
            }
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            TypeLiteral | AnnotationLiteral => Builtin::Object,
            _ => A,
        }
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        match self {
            TypeLiteral => vec![Builtin::Serializable],
            AnnotationLiteral => vec![ANNOTATION, Builtin::Serializable],
            _ => vec![contract(self.annotation())],
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            TypeLiteral
            | AnnotationLiteral
            | BeforeDestroyedLiteral
            | DestroyedLiteral
            | InitializedLiteral
            | NamedLiteral
            | TypedLiteral => &[PAYLOAD],
            _ => &[],
        }
    }
}
pub(super) fn object_constants(kind: Class) -> Option<&'static [&'static str]> {
    match kind {
        TypeLiteral | AnnotationLiteral => None,
        BeforeDestroyedLiteral | DestroyedLiteral | InitializedLiteral => {
            Some(&["REQUEST", "CONVERSATION", "SESSION", "APPLICATION"])
        }
        _ => Some(&["INSTANCE"]),
    }
}
fn mirror<R: Read + Seek>(name: &str, l: &mut Linker<R>) -> Result<W<'static>> {
    let id = l.classes.load(name)?;
    Ok(W::Call(l.class_mirror(id).1))
}
pub(super) fn emit_constant<R: Read + Seek>(
    kind: Class,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.push(mirror(kind.annotation(), l)?);
    match kind {
        BeforeDestroyedLiteral | DestroyedLiteral | InitializedLiteral => {
            let annotation = match name {
                "REQUEST" => RequestScopedLiteral,
                "CONVERSATION" => ConversationScopedLiteral,
                "SESSION" => SessionScopedLiteral,
                "APPLICATION" => ApplicationScopedLiteral,
                _ => unreachable!(),
            };
            c.push(mirror(annotation.annotation(), l)?)
        }
        NamedLiteral => c.push(W::Call(concat::word("", l))),
        TypedLiteral => c.extend([
            W::I32Const(0),
            W::ArrayNewDefault(l.classes.load("[Ljava/lang/Class;")?),
        ]),
        _ => {}
    }
    c.push(W::StructNew(l.builtin_instance(Builtin::CdiLiteral(kind))));
    Ok(())
}
#[derive(Clone, Copy)]
pub(super) struct Method {
    owner: Class,
    name: &'static str,
    desc: &'static str,
    flags: u16,
}
impl Method {
    pub(super) fn signatures(owner: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        api::entries(owner).iter().map(|&(n, d, _)| (n, d))
    }
    pub(super) fn find(owner: Class, n: &str, d: &str) -> Option<Self> {
        api::entries(owner)
            .iter()
            .find(|&&(a, b, _)| (a, b) == (n, d))
            .map(|&(name, desc, flags)| Self {
                owner,
                name,
                desc,
                flags,
            })
    }
    pub(super) fn since(self) -> u16 {
        self.owner.since()
    }
    pub(super) fn access(self) -> u16 {
        self.flags
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;

        let locals = match (self.owner, self.name) {
            (TypeLiteral | AnnotationLiteral, "<init>") => vec![],
            (TypeLiteral, _) | (AnnotationLiteral, "annotationType") => {
                types::emit(self, class, l, c)?
            }
            (AnnotationLiteral, _) => members::emit(self, class, l, c)?,
            (kind, "<init>") => {
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    mirror(kind.annotation(), l)?,
                    store(class, 0),
                ]);
                vec![]
            }
            (kind, "of") => {
                c.extend([
                    mirror(kind.annotation(), l)?,
                    W::LocalGet(0),
                    W::StructNew(l.builtin_instance(Builtin::CdiLiteral(kind))),
                ]);
                vec![]
            }
            (_, "value") => {
                field(class, 1, 0, c);
                vec![]
            }
            _ => unreachable!(),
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
fn call<R: Read + Seek>(
    kind: Builtin,
    name: &str,
    desc: &str,
    l: &mut Linker<R>,
) -> Result<W<'static>> {
    Ok(W::Call(virtual_call(kind, name, desc, l)?))
}
