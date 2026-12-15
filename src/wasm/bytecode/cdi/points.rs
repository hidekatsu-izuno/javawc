//! Immutable injection point views. A site wraps the actual reflection member.
use super::super::instant::static_call;
use super::*;

pub(super) const ANNOTATED: &[(&str, &str)] = &[
    ("getTypeClosure", "()Ljava/util/Set;"),
    ("getAnnotations", "()Ljava/util/Set;"),
    (
        "getAnnotation",
        "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;",
    ),
    ("isAnnotationPresent", "(Ljava/lang/Class;)Z"),
];

pub(super) fn api(class: Class) -> &'static [(&'static str, &'static str)] {
    match class {
        Point => &[
            ("getBean", "()Ljakarta/enterprise/inject/spi/Bean;"),
            ("getType", "()Ljava/lang/reflect/Type;"),
            ("getMember", "()Ljava/lang/reflect/Member;"),
            (
                "getAnnotated",
                "()Ljakarta/enterprise/inject/spi/Annotated;",
            ),
            ("getQualifiers", "()Ljava/util/Set;"),
            ("isDelegate", "()Z"),
            ("isTransient", "()Z"),
        ],
        TypeSite => &[
            ("getJavaClass", "()Ljava/lang/Class;"),
            ("getBaseType", "()Ljava/lang/reflect/Type;"),
            ("getFields", "()Ljava/util/Set;"),
            ("getMethods", "()Ljava/util/Set;"),
            ("getConstructors", "()Ljava/util/Set;"),
        ],
        FieldSite => &[
            (
                "getDeclaringType",
                "()Ljakarta/enterprise/inject/spi/AnnotatedType;",
            ),
            ("getJavaMember", "()Ljava/lang/reflect/Member;"),
            ("getJavaMember", "()Ljava/lang/reflect/Field;"),
            ("isStatic", "()Z"),
            ("getBaseType", "()Ljava/lang/reflect/Type;"),
        ],
        ParameterSite => &[
            ("getBaseType", "()Ljava/lang/reflect/Type;"),
            ("getPosition", "()I"),
            (
                "getDeclaringCallable",
                "()Ljakarta/enterprise/inject/spi/AnnotatedCallable;",
            ),
        ],
        MethodSite => &[
            (
                "getDeclaringType",
                "()Ljakarta/enterprise/inject/spi/AnnotatedType;",
            ),
            ("getJavaMember", "()Ljava/lang/reflect/Member;"),
            ("getJavaMember", "()Ljava/lang/reflect/Method;"),
            ("getBaseType", "()Ljava/lang/reflect/Type;"),
            ("isStatic", "()Z"),
            ("getParameters", "()Ljava/util/List;"),
        ],
        ConstructorSite => &[
            (
                "getDeclaringType",
                "()Ljakarta/enterprise/inject/spi/AnnotatedType;",
            ),
            ("getJavaMember", "()Ljava/lang/reflect/Member;"),
            ("getJavaMember", "()Ljava/lang/reflect/Constructor;"),
            ("getBaseType", "()Ljava/lang/reflect/Type;"),
            ("isStatic", "()Z"),
            ("getParameters", "()Ljava/util/List;"),
        ],
        _ => unreachable!(),
    }
}

pub(in crate::wasm::bytecode) fn set<R: Read + Seek>(
    id: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.push(W::Call(static_call(
        id,
        Builtin::by_name("java/util/Set").unwrap(),
        "of",
        "([Ljava/lang/Object;)Ljava/util/Set;",
        l,
    )?));
    Ok(())
}

pub(super) fn emit<R: Read + Seek>(
    owner: Class,
    name: &str,
    descriptor: &str,
    id: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let mut locals = Vec::new();
    if matches!(
        name,
        "getAnnotation" | "getAnnotations" | "isAnnotationPresent"
    ) {
        // The typed getAnnotations(Class) overload keeps the reflection-based
        // SPI default, as in Weld. Only the no-argument overload reaches here.
        let augmented = l.bean_discovery.has_site_markers();
        let slot = if matches!(owner, TypeSite | ParameterSite) {
            5
        } else {
            6
        };
        if augmented && name != "getAnnotations" {
            // Search only CDI additions. Fall through to reflection for
            // declared, inherited and repeatable annotations.
            locals.push(PAYLOAD);
            field(id, slot, 0, c);
            c.extend([
                W::LocalTee(2),
                W::RefIsNull,
                W::I32Eqz,
                W::If(E),
                W::LocalGet(2),
                W::LocalGet(1),
                W::Call(l.query_annotation(super::super::annotation::queries::Query::Find)),
                W::LocalTee(2),
                W::RefIsNull,
                W::I32Eqz,
                W::If(E),
            ]);
            match name {
                "getAnnotation" => c.push(W::LocalGet(2)),
                "isAnnotationPresent" => c.push(W::I32Const(1)),
                _ => unreachable!(),
            }
            c.extend([W::Return, W::End, W::End]);
        }
        let target = match owner {
            ParameterSite => {
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(
                        Builtin::by_name("jakarta/enterprise/inject/spi/AnnotatedParameter")
                            .unwrap(),
                        "getJavaParameter",
                        "()Ljava/lang/reflect/Parameter;",
                        l,
                    )?),
                ]);
                Builtin::by_name("java/lang/reflect/Parameter").unwrap()
            }
            _ => {
                field(id, 0, 0, c);
                match owner {
                    TypeSite => Builtin::Class,
                    FieldSite => Builtin::Field,
                    MethodSite => Builtin::Method,
                    ConstructorSite => Builtin::ReflectConstructor,
                    _ => unreachable!(),
                }
            }
        };
        if name == "getAnnotations" {
            c.push(W::Call(virtual_call(
                target,
                name,
                "()[Ljava/lang/annotation/Annotation;",
                l,
            )?));
            if augmented {
                locals.extend([PAYLOAD, PAYLOAD, PAYLOAD]);
                let row = l.classes.load("[Ljava/lang/annotation/Annotation;")?;
                let copy = W::ArrayCopy {
                    array_type_index_dst: row,
                    array_type_index_src: row,
                };
                c.push(W::LocalSet(1));
                field(id, slot, 0, c);
                c.extend([
                    W::LocalTee(2),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::LocalGet(1),
                    W::Else,
                    W::LocalGet(1),
                    cast(row),
                    W::ArrayLen,
                    W::LocalGet(2),
                    cast(row),
                    W::ArrayLen,
                    W::I32Add,
                    W::ArrayNewDefault(row),
                    W::LocalTee(3),
                    cast(row),
                    W::I32Const(0),
                    W::LocalGet(1),
                    cast(row),
                    W::I32Const(0),
                    W::LocalGet(1),
                    cast(row),
                    W::ArrayLen,
                    copy.clone(),
                    W::LocalGet(3),
                    cast(row),
                    W::LocalGet(1),
                    cast(row),
                    W::ArrayLen,
                    W::LocalGet(2),
                    cast(row),
                    W::I32Const(0),
                    W::LocalGet(2),
                    cast(row),
                    W::ArrayLen,
                    copy,
                    W::LocalGet(3),
                    W::End,
                ]);
            }
            set(id, l, c)?;
        } else {
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(target, name, descriptor, l)?),
            ]);
        }
        return Ok(locals);
    }
    let index = match (owner, name) {
        (Point, "getBean") => 0,
        (Point, "getType") => 1,
        (Point, "getMember") => 2,
        (Point, "getAnnotated") => 3,
        (Point, "getQualifiers") => 4,
        (Point, "isDelegate") => 5,
        (Point, "isTransient") => 6,
        (TypeSite, "getJavaClass" | "getBaseType") => 0,
        (TypeSite, "getFields") => 1,
        (TypeSite, "getMethods") => 2,
        (TypeSite, "getConstructors") => 3,
        (_, "getTypeClosure") => 4,
        (_, "getDeclaringType") => 5,
        (_, "getJavaMember") => 0,
        (_, "getBaseType") => 1,
        (_, "getPosition" | "isStatic") => 2,
        (_, "getDeclaringCallable" | "getParameters") => 3,
        _ => unreachable!(),
    };
    field(id, index, 0, c);
    match name {
        "getFields" | "getMethods" | "getConstructors" | "getTypeClosure" | "getQualifiers" => {
            set(id, l, c)?
        }
        "getParameters" => c.push(W::Call(static_call(
            id,
            Builtin::by_name("java/util/List").unwrap(),
            "of",
            "([Ljava/lang/Object;)Ljava/util/List;",
            l,
        )?)),
        _ => {}
    }
    Ok(locals)
}

// List.of rejects unused null entries. Copy the populated prefix in priority order.
pub(in crate::wasm::bytecode) fn list_prefix<R: Read + Seek>(
    id: u32,
    array: u32,
    source: u32,
    count: u32,
    temp: u32,
    l: &mut Linker<R>,
    c: &mut Vec<W<'static>>,
) -> Result<()> {
    c.extend([
        W::LocalGet(count),
        W::ArrayNewDefault(array),
        W::LocalTee(temp),
        cast(array),
        W::I32Const(0),
        W::LocalGet(source),
        cast(array),
        W::I32Const(0),
        W::LocalGet(count),
        W::ArrayCopy {
            array_type_index_dst: array,
            array_type_index_src: array,
        },
        W::LocalGet(temp),
        W::Call(static_call(
            id,
            Builtin::by_name("java/util/List").unwrap(),
            "of",
            "([Ljava/lang/Object;)Ljava/util/List;",
            l,
        )?),
    ]);
    Ok(())
}
