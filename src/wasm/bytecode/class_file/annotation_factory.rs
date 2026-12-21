//! Unbound annotations use the same slots as the lazy cache for parsed values.
use super::*;
use crate::wasm::bytecode::{Code, boxing::Primitive, documents::throw, memberentry::Class as M};
use W::*;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Factory {
    Annotation(bool, bool),
    Element(bool),
    Convenience(&'static str, &'static str),
    Array(bool),
    Value(A, bool),
    Object,
}

impl Factory {
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Annotation(_, true) | Self::Array(true) | Self::Convenience("ofArray", _) => {
                STATIC | crate::java::classfile::VARARGS
            }
            _ => STATIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        if matches!(self, Self::Object) {
            return object(id, l, c);
        }
        c.extend([RefNull(HeapType::EXTERN), I32Const(0)]);
        let result = match self {
            Self::Annotation(entry, array) => {
                nonnull(0, l, c);
                nonnull(1, l, c);
                c.push(LocalGet(0));
                if !entry {
                    descriptor(l, c)?;
                }
                attributes::immutable_list(id, 1, array, l, c)?;
                ParsedAnnotation
            }
            Self::Element(entry) => {
                nonnull(0, l, c);
                nonnull(1, l, c);
                c.push(LocalGet(0));
                if !entry {
                    utf8(l, c);
                }
                c.push(LocalGet(1));
                ParsedElement
            }
            Self::Convenience(name, desc) => {
                nonnull(0, l, c);
                c.push(LocalGet(0));
                utf8(l, c);
                c.extend([
                    LocalGet(1),
                    Call(static_call(id, AnnotationValue.builtin(), name, desc, l)?),
                ]);
                ParsedElement
            }
            Self::Array(array) => {
                nonnull(0, l, c);
                attributes::immutable_list(id, 0, array, l, c)?;
                c.push(RefNull(NULL_REF));
                ParsedValue(A::Array)
            }
            Self::Value(kind, entry) => {
                if entry || matches!(kind, A::Annotation | A::Class | A::Enum | A::String) {
                    nonnull(0, l, c);
                }
                c.push(LocalGet(0));
                if !entry {
                    match kind {
                        A::Annotation => {}
                        A::Class | A::Enum => descriptor(l, c)?,
                        A::String => utf8(l, c),
                        _ => numeric_entry(kind, l, c),
                    }
                }
                if kind == A::Enum {
                    nonnull(1, l, c);
                    c.push(LocalGet(1));
                    if !entry {
                        utf8(l, c);
                    }
                } else {
                    c.push(RefNull(NULL_REF));
                }
                ParsedValue(kind)
            }
            Self::Object => unreachable!(),
        };
        c.extend([
            RefNull(NULL_REF),
            StructNew(l.builtin_instance(result.builtin())),
        ]);
        Ok(vec![])
    }
}

fn utf8<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) {
    c.extend(unbound_utf8(l));
}
fn descriptor<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.push(Call(virtual_call(
        ClassDesc.builtin(),
        "descriptorString",
        TEXT,
        l,
    )?));
    utf8(l, c);
    Ok(())
}

pub(super) fn numeric_entry<R: Read + Seek>(kind: A, l: &mut Linker<R>, c: &mut Code) {
    let ty = match kind {
        A::Long => M::PoolLongEntry,
        A::Float => M::PoolFloatEntry,
        A::Double => M::PoolDoubleEntry,
        _ => M::PoolIntegerEntry,
    };
    c.extend(super::super::memberentry::detached(ty, l));
}

fn instance<R: Read + Seek>(owner: Builtin, l: &mut Linker<R>, c: &mut Code) {
    c.push(LocalGet(0));
    let ty = l.classes.load_builtin(owner);
    l.type_test(ty, c);
    c.push(If(BlockType::Empty));
}

fn object<R: Read + Seek>(id: u32, l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    nonnull(0, l, c);
    let owner = AnnotationValue.builtin();
    for primitive in Primitive::VALUES {
        let wrapper = Builtin::Wrapper(primitive);
        instance(wrapper, l, c);
        let kind = Primitive::name(primitive);
        let mut suffix = kind.to_owned();
        suffix[..1].make_ascii_uppercase();
        let desc = primitive.descriptor();
        c.extend([
            LocalGet(0),
            Call(virtual_call(
                wrapper,
                &format!("{kind}Value"),
                &format!("(){desc}"),
                l,
            )?),
            Call(static_call(
                id,
                owner,
                &format!("of{suffix}"),
                &format!("({desc})Ljava/lang/classfile/AnnotationValue$Of{suffix};"),
                l,
            )?),
            Return,
            End,
        ]);
    }
    for (ty, name, desc) in [
        (
            Builtin::String,
            "ofString",
            "(Ljava/lang/String;)Ljava/lang/classfile/AnnotationValue$OfString;",
        ),
        (
            ClassDesc.builtin(),
            "ofClass",
            "(Ljava/lang/constant/ClassDesc;)Ljava/lang/classfile/AnnotationValue$OfClass;",
        ),
    ] {
        instance(ty, l, c);
        c.extend([
            LocalGet(0),
            Call(static_call(id, owner, name, desc, l)?),
            Return,
            End,
        ]);
    }
    instance(Builtin::Enum, l, c);
    c.extend([
        LocalGet(0),Call(virtual_call(Builtin::Enum,"getDeclaringClass","()Ljava/lang/Class;",l)?),
        Call(virtual_call(Builtin::Class,"descriptorString",TEXT,l)?),
        Call(static_call(id,ClassDesc.builtin(),"ofDescriptor","(Ljava/lang/String;)Ljava/lang/constant/ClassDesc;",l)?),
        LocalGet(0),Call(virtual_call(Builtin::Enum,"name",TEXT,l)?),
        Call(static_call(id,owner,"ofEnum","(Ljava/lang/constant/ClassDesc;Ljava/lang/String;)Ljava/lang/classfile/AnnotationValue$OfEnum;",l)?),
        Return,End,
        LocalGet(0),RefTestNonNull(ARRAY_HEAP),I32Eqz,If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, l, c);
    c.extend([End, RefNull(HeapType::EXTERN), I32Const(0)]);
    let arr = l.classes.load("[Ljava/lang/Object;")?;
    // Reflective access boxes primitive elements and handles covariant arrays.
    collections::snapshot_list(l, c, |l, c| {
        c.extend([
            LocalGet(0),
            RefCastNonNull(ARRAY_HEAP),
            ArrayLen,
            LocalTee(2),
            ArrayNewDefault(arr),
            LocalSet(1),
        ]);
        code::start(3, 2, c);
        c.extend([
            LocalGet(1),
            cast(arr),
            LocalGet(3),
            LocalGet(0),
            LocalGet(3),
            Call(static_call(
                id,
                Builtin::ReflectArray,
                "get",
                "(Ljava/lang/Object;I)Ljava/lang/Object;",
                l,
            )?),
            Call(static_call(
                id,
                owner,
                "of",
                "(Ljava/lang/Object;)Ljava/lang/classfile/AnnotationValue;",
                l,
            )?),
            ArraySet(arr),
        ]);
        code::end(3, c);
        c.extend([LocalGet(1), cast(arr)]);
        Ok(())
    })?;
    c.extend([
        RefNull(NULL_REF),
        RefNull(NULL_REF),
        StructNew(l.builtin_instance(ParsedValue(A::Array).builtin())),
    ]);
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
}
