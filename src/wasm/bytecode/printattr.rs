//! Headless print attributes and live, category-indexed attribute sets.
mod api;
mod ranges;
mod reasons;
mod sets;
mod size;
mod syntax;
use super::{
    Body, concat,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
};
use crate::java::classfile::{ABSTRACT, MethodRef};
use Builtin::PrintAttr as B;
use Class::*;
use anyhow::Result;
pub(super) use api::{Class, object_constants};
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const INT: ValType = ValType::I32;
const TEXT: &str = "()Ljava/lang/String;";
const CLASS: &str = "()Ljava/lang/Class;";
const EQUALS: &str = "(Ljava/lang/Object;)Z";
const GET: &str = "(Ljava/lang/Class;)Ljavax/print/attribute/Attribute;";
const E: BlockType = BlockType::Empty;
fn contract(n: &str) -> Builtin {
    Builtin::by_name(n).expect("print attribute type")
}
impl Class {
    pub(super) fn since(self) -> u16 {
        match self { OutputBin => 23, DialogOwner => 11, _ => 8 }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            DialogOwner => &[PAYLOAD],
            ReasonSet => &[PAYLOAD;2],
            ReasonIterator => &[PAYLOAD;3],
            HashAttributeSet | TextSyntax => &[PAYLOAD, PAYLOAD],
            SetOfIntegerSyntax | DateTimeSyntax | URISyntax => &[PAYLOAD],
            MediaPrintableArea => &[INT; 4],
            MediaSize => &[PAYLOAD],
            Size2DSyntax | ResolutionSyntax => &[INT; 2],
            IntegerSyntax | EnumSyntax => &[INT],
            _ if self.name().contains("AttributeSetUtilities$") => &[PAYLOAD, INT],
            _ => &[],
        }
    }
}
pub(super) fn request_attribute<R: Read + Seek>(
    kind: Class,
    request: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(request),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(request),
        mirror(kind, l),
        call(B(AttributeSet), "get", GET, l)?,
        W::End,
    ]);
    Ok(())
}
pub(super) fn emit_constant<R: Read + Seek>(
    kind: Class,
    name: &str,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    if kind.name().contains("MediaSize$") {
        size::constant(kind, name, l, c);
        return Ok(());
    }
    let value = kind
        .enumeration()
        .iter()
        .find(|v| v.0 == name)
        .expect("print constant")
        .1;
    // Constants are initialized from the last entry back to the first.
    // Sides.DUPLEX and TUMBLE share identity with their TWO_SIDED aliases.
    if let Some(&(canonical, _, _)) = kind.enumeration().iter().rev().find(|v| v.1 == value)
        && canonical != name
    {
        c.push(W::GlobalGet(l.object_constant(B(kind), canonical).index));
        return Ok(());
    }
    c.extend([
        W::I32Const(value),
        W::StructNew(l.builtin_instance(B(kind))),
    ]);
    Ok(())
}
fn mirror<R: Read + Seek>(kind: Class, l: &mut Linker<R>) -> W<'static> {
    let id = l.classes.load_builtin(B(kind));
    W::Call(l.class_mirror(id).1)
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
        owner.methods().iter().map(|&(n, d, _)| (n, d))
    }
    pub(super) fn find(owner: Class, n: &str, d: &str) -> Option<Self> {
        owner
            .methods()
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
        let locals = if self.flags & ABSTRACT != 0 {
            throw(Builtin::AbstractMethodError, l, c);
            vec![]
        } else if self.owner.name().contains("AttributeSet") {
            sets::emit(self, class, l, c)?
        } else if self.name == "getName" || self.name == "getCategory" {
            let (kind, name) = self.owner.category();
            c.push(if self.name == "getName" {
                word(name, l)
            } else {
                mirror(kind, l)
            });
            vec![]
        } else {
            if matches!(self.owner, DialogOwner | JobStateReasons | PrinterStateReasons | ReasonSet | ReasonIterator) {
                reasons::emit(self, class, l, c)?
            } else if matches!(
                self.owner,
                MediaPrintableArea
                    | MediaSize
                    | Size2DSyntax
                    | ResolutionSyntax
                    | PrinterResolution
            ) {
                size::emit(self, class, l, c)?
            } else if self.owner == SetOfIntegerSyntax
                || self.owner.parent() == B(SetOfIntegerSyntax)
            {
                ranges::emit(self, class, l, c)?
            } else {
                syntax::emit(self, class, l, c)?
            }
        };
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn check<R: Read + Seek>(error: Builtin, l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    c.push(W::If(BlockType::Empty));
    throw(error, l, c);
    c.push(W::End)
}
fn put(class: u32, index: u32, value: W<'static>, c: &mut Vec<W<'static>>) {
    c.extend([W::LocalGet(0), cast(class), value, store(class, index)])
}
fn store(class: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: class,
        field_index: index,
    }
}
fn init<R: Read + Seek>(
    class: u32,
    kind: Builtin,
    desc: &str,
    l: &mut Linker<R>,
) -> Result<W<'static>> {
    let owner = l.builtin_instance(kind);
    // A super constructor receives this subclass instance. In particular,
    // InitialContext(boolean) is protected across the package boundary.
    let receiver = if l.classes.is_subclass(class, owner) {
        class
    } else {
        owner
    };
    Ok(W::Call(
        l.construct(
            class,
            &MethodRef {
                class: kind.name().into(),
                name: "<init>".into(),
                descriptor: desc.into(),
            },
            owner,
            receiver,
        )?
        .expect("JNDI constructor"),
    ))
}
fn word<R: Read + Seek>(s: &str, l: &mut Linker<R>) -> W<'static> {
    W::Call(concat::word(s, l))
}
fn call<R: Read + Seek>(kind: Builtin, n: &str, d: &str, l: &mut Linker<R>) -> Result<W<'static>> {
    Ok(W::Call(virtual_call(kind, n, d, l)?))
}
