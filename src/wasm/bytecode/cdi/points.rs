//! Immutable injection point views. A site wraps the actual reflection member.
use super::super::instant::static_call;
use super::*;

pub(super) const ANNOTATED: &[(&str, &str)] = &[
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
        FieldSite => &[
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
            ("getJavaMember", "()Ljava/lang/reflect/Member;"),
            ("getJavaMember", "()Ljava/lang/reflect/Method;"),
            ("getBaseType", "()Ljava/lang/reflect/Type;"),
            ("isStatic", "()Z"),
            ("getParameters", "()Ljava/util/List;"),
        ],
        ConstructorSite => &[
            ("getJavaMember", "()Ljava/lang/reflect/Member;"),
            ("getJavaMember", "()Ljava/lang/reflect/Constructor;"),
            ("getBaseType", "()Ljava/lang/reflect/Type;"),
            ("isStatic", "()Z"),
            ("getParameters", "()Ljava/util/List;"),
        ],
        _ => unreachable!(),
    }
}

pub(super) fn set<R: Read + Seek>(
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
) -> Result<()> {
    if matches!(
        name,
        "getAnnotation" | "getAnnotations" | "isAnnotationPresent"
    ) {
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
            set(id, l, c)?;
        } else {
            c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(target, name, descriptor, l)?),
            ]);
        }
        return Ok(());
    }
    let index = match (owner, name) {
        (Point, "getBean") => 0,
        (Point, "getType") => 1,
        (Point, "getMember") => 2,
        (Point, "getAnnotated") => 3,
        (Point, "getQualifiers") => 4,
        (Point, "isDelegate") => 5,
        (Point, "isTransient") => 6,
        (_, "getJavaMember") => 0,
        (_, "getBaseType") => 1,
        (_, "getPosition" | "isStatic") => 2,
        (_, "getDeclaringCallable" | "getParameters") => 3,
        _ => unreachable!(),
    };
    field(id, index, 0, c);
    match name {
        "getQualifiers" => set(id, l, c)?,
        "getParameters" => c.push(W::Call(static_call(
            id,
            Builtin::by_name("java/util/List").unwrap(),
            "of",
            "([Ljava/lang/Object;)Ljava/util/List;",
            l,
        )?)),
        _ => {}
    }
    Ok(())
}
