//! JVMS 4.7.16–22. Write through the destination
//! buffer so parsed entries are re-interned in the output pool.
use super::*;

const LIST_TYPE: Builtin = Builtin::Collections(Collection::List);
const VALUE: &str = "()Ljava/lang/classfile/AnnotationValue;";
const INDEX: &str = "(Ljava/lang/classfile/constantpool/PoolEntry;)V";

fn recurse<R: Read + Seek>(l: &mut Linker<R>) -> Result<W<'static>> {
    call(
        Buffer.builtin(),
        "writeAnnotationNode",
        "(Ljava/lang/Object;)V",
        l,
    )
}

fn children<R: Read + Seek>(
    writer: u32,
    list: u32,
    i: u32,
    count: u32,
    parameters: bool,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    c.extend([
        LocalGet(writer),
        LocalGet(list),
        call(LIST_TYPE, "size", "()I", l)?,
        LocalTee(count),
        call(
            Buffer.builtin(),
            if parameters { "writeU1" } else { "writeU2" },
            "(I)V",
            l,
        )?,
    ]);
    code::start(i, count, c);
    c.extend([
        LocalGet(writer),
        LocalGet(list),
        LocalGet(i),
        call(LIST_TYPE, "get", "(I)Ljava/lang/Object;", l)?,
        recurse(l)?,
    ]);
    code::end(i, c);
    Ok(())
}

// Use a separate Wasm frame for each nested list, annotation or value.
pub(super) fn node<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    let w = Buffer.builtin();
    let index = call(w, "writeIndex", INDEX, l)?;
    let type_annotation = l.classes.load_builtin(TypeAnnotation.builtin());
    c.push(LocalGet(1));
    l.type_test(type_annotation, c);
    c.push(If(E));
    c.extend([LocalGet(0), LocalGet(1), RefNull(NULL_REF), write_type(l)?]);
    c.extend([Return, End]);
    for kind in [LIST_TYPE, Annotation.builtin(), AnnotationElement.builtin()] {
        let id = l.classes.load_builtin(kind);
        c.push(LocalGet(1));
        l.type_test(id, c);
        c.push(If(E));
        if kind == LIST_TYPE {
            children(0, 1, 2, 3, false, l, c)?;
        } else {
            let (name, getter, desc) = if kind == Annotation.builtin() {
                ("className", "elements", LIST)
            } else {
                ("name", "value", VALUE)
            };
            c.extend([
                LocalGet(0),
                LocalGet(1),
                call(kind, name, UTF8, l)?,
                index.clone(),
                LocalGet(0),
                LocalGet(1),
                call(kind, getter, desc, l)?,
                recurse(l)?,
            ]);
        }
        c.extend([Return, End]);
    }
    c.extend([
        LocalGet(0),
        LocalGet(1),
        call(AnnotationValue.builtin(), "tag", "()I", l)?,
        LocalTee(2),
        call(w, "writeU1", "(I)V", l)?,
    ]);
    for kind in [A::Class, A::Enum, A::Array, A::Annotation] {
        let owner = ValueType(kind).builtin();
        c.extend([
            LocalGet(2),
            I32Const(kind.tag() as i32),
            I32Eq,
            If(E),
            LocalGet(0),
            LocalGet(1),
        ]);
        match kind {
            A::Class | A::Enum => {
                c.extend([call(owner, "className", UTF8, l)?, index.clone()]);
                if kind == A::Enum {
                    c.extend([
                        LocalGet(0),
                        LocalGet(1),
                        call(owner, "constantName", UTF8, l)?,
                        index.clone(),
                    ]);
                }
            }
            A::Array => c.extend([call(owner, "values", LIST, l)?, recurse(l)?]),
            A::Annotation => c.extend([
                call(owner, "annotation", "()Ljava/lang/classfile/Annotation;", l)?,
                recurse(l)?,
            ]),
            _ => unreachable!(),
        }
        c.extend([Return, End]);
    }
    c.extend([
        LocalGet(0),
        LocalGet(1),
        call(
            OfConstant.builtin(),
            "constant",
            "()Ljava/lang/classfile/constantpool/AnnotationConstantValueEntry;",
            l,
        )?,
        index,
    ]);
    Ok(vec![INT, INT, PAYLOAD, PAYLOAD])
}

#[allow(clippy::too_many_arguments)]
pub(super) fn attributes<R: Read + Seek>(
    item: u32,
    writer: u32,
    offset: u32,
    list: u32,
    i: u32,
    count: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    let w = Buffer.builtin();
    let size = call(w, "size", "()I", l)?;
    for kind in [
        Kind::RuntimeVisibleTypeAnnotations,
        Kind::RuntimeInvisibleTypeAnnotations,
        Kind::RuntimeVisibleAnnotations,
        Kind::RuntimeInvisibleAnnotations,
        Kind::RuntimeVisibleParameterAnnotations,
        Kind::RuntimeInvisibleParameterAnnotations,
        Kind::AnnotationDefault,
    ] {
        let a = AttributeType(kind).builtin();
        let id = l.classes.load_builtin(a);
        c.push(LocalGet(item));
        l.type_test(id, c);
        c.extend([
            If(E),
            LocalGet(writer),
            size.clone(),
            LocalSet(offset),
            LocalGet(writer),
            I32Const(0),
            call(w, "writeInt", "(I)V", l)?,
        ]);
        if matches!(
            kind,
            Kind::RuntimeVisibleParameterAnnotations | Kind::RuntimeInvisibleParameterAnnotations
        ) {
            c.extend([
                LocalGet(item),
                call(a, "parameterAnnotations", LIST, l)?,
                LocalSet(list),
            ]);
            children(writer, list, i, count, true, l, c)?;
        } else {
            let (getter, desc) = if kind == Kind::AnnotationDefault {
                ("defaultValue", VALUE)
            } else {
                ("annotations", LIST)
            };
            c.extend([
                LocalGet(writer),
                LocalGet(item),
                call(a, getter, desc, l)?,
                recurse(l)?,
            ]);
        }
        c.extend([
            LocalGet(writer),
            LocalGet(offset),
            I32Const(4),
            LocalGet(writer),
            size.clone(),
            LocalGet(offset),
            I32Sub,
            I32Const(4),
            I32Sub,
            call(w, "patchInt", "(III)V", l)?,
            Br(1),
            End,
        ]);
    }
    Ok(())
}

pub(super) fn write_type<R: Read + Seek>(l: &mut Linker<R>) -> Result<W<'static>> {
    call(
        Buffer.builtin(),
        "writeTypeAnnotation",
        "(Ljava/lang/classfile/TypeAnnotation;Ljava/lang/classfile/CodeBuilder;)V",
        l,
    )
}

// Local 2 supplies the label context for Code attributes only.
pub(super) fn type_use<R: Read + Seek>(l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    use crate::wasm::bytecode::opcodes::Class as Opcode;
    let w = Buffer.builtin();
    let annotation = TypeAnnotation.builtin();
    let path = TypePathComponent.builtin();
    let u1 = call(w, "writeU1", "(I)V", l)?;
    let u2 = call(w, "writeU2", "(I)V", l)?;
    const I: u32 = 3;
    const COUNT: u32 = 4;
    const TARGET: u32 = 5;
    const PATH: u32 = 6;
    c.extend([
        LocalGet(0),
        LocalGet(1),
        call(
            annotation,
            "targetInfo",
            "()Ljava/lang/classfile/TypeAnnotation$TargetInfo;",
            l,
        )?,
        LocalTee(TARGET),
        call(
            TargetInfo.builtin(),
            "targetType",
            "()Ljava/lang/classfile/TypeAnnotation$TargetType;",
            l,
        )?,
        call(
            Builtin::Opcodes(Opcode::TargetType),
            "targetTypeValue",
            "()I",
            l,
        )?,
        LocalTee(I),
        u1.clone(),
        LocalGet(I),
        I32Const(0x40),
        I32GeU,
        If(E),
    ]);
    body::type_annotations::target(l, c)?;
    c.push(End);
    for (target, name, width) in [
        (TypeParameterTarget, "typeParameterIndex", 1),
        (SupertypeTarget, "supertypeIndex", 2),
        (TypeParameterBoundTarget, "typeParameterIndex", 1),
        (FormalParameterTarget, "formalParameterIndex", 1),
        (ThrowsTarget, "throwsTargetIndex", 2),
    ] {
        let owner = target.builtin();
        let id = l.classes.load_builtin(owner);
        c.push(LocalGet(TARGET));
        l.type_test(id, c);
        c.extend([
            If(E),
            LocalGet(0),
            LocalGet(TARGET),
            call(owner, name, "()I", l)?,
            if width == 1 { u1.clone() } else { u2.clone() },
        ]);
        if target == TypeParameterBoundTarget {
            c.extend([
                LocalGet(0),
                LocalGet(TARGET),
                call(owner, "boundIndex", "()I", l)?,
                u1.clone(),
            ]);
        }
        c.push(End);
    }
    c.extend([
        LocalGet(0),
        LocalGet(1),
        call(annotation, "targetPath", LIST, l)?,
        LocalTee(PATH),
        call(LIST_TYPE, "size", "()I", l)?,
        LocalTee(COUNT),
        u1.clone(),
    ]);
    code::start(I, COUNT, c);
    c.extend([
        LocalGet(0),
        LocalGet(PATH),
        LocalGet(I),
        call(LIST_TYPE, "get", "(I)Ljava/lang/Object;", l)?,
        LocalTee(TARGET),
        call(
            path,
            "typePathKind",
            "()Ljava/lang/classfile/TypeAnnotation$TypePathComponent$Kind;",
            l,
        )?,
        call(Builtin::Opcodes(Opcode::TypePathKind), "tag", "()I", l)?,
        u1.clone(),
        LocalGet(0),
        LocalGet(TARGET),
        call(path, "typeArgumentIndex", "()I", l)?,
        u1,
    ]);
    code::end(I, c);
    c.extend([
        LocalGet(0),
        LocalGet(1),
        call(
            annotation,
            "annotation",
            "()Ljava/lang/classfile/Annotation;",
            l,
        )?,
        recurse(l)?,
    ]);
    Ok(vec![INT, INT, PAYLOAD, PAYLOAD, PAYLOAD, INT, PAYLOAD])
}
