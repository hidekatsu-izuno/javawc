//! CDI language model defaults operate on the portable extension's own views.
use super::*;

pub(super) fn interfaces(k: Class) -> Vec<Builtin> {
    match k {
        ModelDeclarationInfo | ModelType => vec![B(ModelAnnotationTarget)],
        ModelClassInfo
        | ModelFieldInfo
        | ModelMethodInfo
        | ModelPackageInfo
        | ModelParameterInfo
        | ModelRecordComponentInfo => vec![B(ModelDeclarationInfo)],
        ModelArrayType
        | ModelClassType
        | ModelParameterizedType
        | ModelPrimitiveType
        | ModelTypeVariable
        | ModelVoidType
        | ModelWildcardType => vec![B(ModelType)],
        _ => vec![],
    }
}

pub(super) fn constants(k: Class) -> Option<&'static [&'static str]> {
    match k {
        ModelAnnotationMemberKind => Some(&[
            "BOOLEAN",
            "BYTE",
            "SHORT",
            "INT",
            "LONG",
            "FLOAT",
            "DOUBLE",
            "CHAR",
            "STRING",
            "ENUM",
            "CLASS",
            "NESTED_ANNOTATION",
            "ARRAY",
        ]),
        ModelPrimitiveTypePrimitiveKind => Some(&[
            "BOOLEAN", "BYTE", "SHORT", "INT", "LONG", "FLOAT", "DOUBLE", "CHAR",
        ]),
        ModelDeclarationInfoKind => Some(&[
            "PACKAGE",
            "CLASS",
            "METHOD",
            "PARAMETER",
            "FIELD",
            "RECORD_COMPONENT",
        ]),
        ModelTypeKind => Some(&[
            "VOID",
            "PRIMITIVE",
            "CLASS",
            "ARRAY",
            "PARAMETERIZED_TYPE",
            "TYPE_VARIABLE",
            "WILDCARD_TYPE",
        ]),
        _ => None,
    }
}

fn kind<T: Read + Seek>(owner: Class, name: &str, l: &mut Linker<T>, c: &mut Code) {
    let class = l.classes.load_builtin(B(owner));
    c.push(W::Call(l.initialize(class)));
    c.push(W::GlobalGet(l.object_constant(B(owner), name).index));
}

fn specialized(k: Class) -> (Class, &'static str) {
    match k {
        ModelPackageInfo => (ModelDeclarationInfoKind, "PACKAGE"),
        ModelClassInfo => (ModelDeclarationInfoKind, "CLASS"),
        ModelMethodInfo => (ModelDeclarationInfoKind, "METHOD"),
        ModelParameterInfo => (ModelDeclarationInfoKind, "PARAMETER"),
        ModelFieldInfo => (ModelDeclarationInfoKind, "FIELD"),
        ModelRecordComponentInfo => (ModelDeclarationInfoKind, "RECORD_COMPONENT"),
        ModelVoidType => (ModelTypeKind, "VOID"),
        ModelPrimitiveType => (ModelTypeKind, "PRIMITIVE"),
        ModelClassType => (ModelTypeKind, "CLASS"),
        ModelArrayType => (ModelTypeKind, "ARRAY"),
        ModelParameterizedType => (ModelTypeKind, "PARAMETERIZED_TYPE"),
        ModelTypeVariable => (ModelTypeKind, "TYPE_VARIABLE"),
        ModelWildcardType => (ModelTypeKind, "WILDCARD_TYPE"),
        _ => unreachable!("no fixed kind for {}", k.name()),
    }
}

pub(super) fn emit<T: Read + Seek>(
    k: Class,
    n: &str,
    _d: &str,
    _id: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    match (k, n) {
        (_, "values") => enums::values(B(k), l, c)?,
        (_, "valueOf") => enums::value_of(B(k), l, c),
        (ModelAnnotationInfo, "name" | "isRepeatable") => {
            c.extend([W::LocalGet(0), call(k, "declaration", l)?]);
            if n == "name" {
                c.push(call(ModelClassInfo, "name", l)?);
            } else {
                let repeatable = l
                    .classes
                    .load_builtin(java("java/lang/annotation/Repeatable"));
                c.push(W::Call(l.class_mirror(repeatable).1));
                c.push(W::Call(virtual_call(
                    B(ModelAnnotationTarget),
                    "hasAnnotation",
                    "(Ljava/lang/Class;)Z",
                    l,
                )?));
            }
        }
        (ModelAnnotationInfo, "hasValue" | "value") => {
            let method = if n == "hasValue" {
                "hasMember"
            } else {
                "member"
            };
            c.extend([
                W::LocalGet(0),
                W::Call(word("value", l)),
                call(k, method, l)?,
            ]);
        }
        (ModelParameterizedType, "declaration") => {
            c.extend([
                W::LocalGet(0),
                call(k, "genericClass", l)?,
                call(ModelClassType, "declaration", l)?,
            ]);
        }
        (ModelDeclarationInfo, "isDeclaration") | (ModelType, "isType") => c.push(W::I32Const(1)),
        (ModelDeclarationInfo, "isType") | (ModelType, "isDeclaration") => c.push(W::I32Const(0)),
        (_, "kind") => {
            let (owner, name) = specialized(k);
            kind(owner, name, l, c);
        }
        (_, name) if name.starts_with("is") => {
            let (owner, method) = match k {
                ModelDeclarationInfo => (ModelDeclarationInfoKind, "kind"),
                ModelType => (ModelTypeKind, "kind"),
                ModelAnnotationMember => (ModelAnnotationMemberKind, "kind"),
                ModelPrimitiveType => (ModelPrimitiveTypePrimitiveKind, "primitiveKind"),
                _ => unreachable!("unknown CDI model predicate {name}"),
            };
            let constant = constants(owner)
                .unwrap()
                .iter()
                .find(|value| value.replace('_', "").eq_ignore_ascii_case(&name[2..]))
                .expect("CDI predicate has a corresponding enum constant");
            c.extend([W::LocalGet(0), call(k, method, l)?]);
            kind(owner, constant, l, c);
            c.push(W::RefEq);
        }
        (ModelType, "asType") | (ModelDeclarationInfo, "asDeclaration") => c.push(W::LocalGet(0)),
        (ModelType | ModelDeclarationInfo, name) => {
            let message = match name {
                "asDeclaration" => "Not a declaration",
                "asType" => "Not a type",
                "asPackage" => "Not a package",
                "asClass" => "Not a class",
                "asMethod" => "Not a method",
                "asParameter" => "Not a parameter",
                "asField" => "Not a field",
                "asRecordComponent" => "Not a record component",
                "asVoid" => "Not a void",
                "asPrimitive" => "Not a primitive",
                "asArray" => "Not an array",
                "asParameterizedType" => "Not a parameterized type",
                "asTypeVariable" => "Not a type variable",
                "asWildcardType" => "Not a wildcard type",
                _ => unreachable!("unknown CDI model conversion {name}"),
            };
            error(Builtin::IllegalStateException, message, l, c);
        }
        (_, name) if name.starts_with("as") => c.push(W::LocalGet(0)),
        _ => unreachable!("unknown CDI model method {}.{n}", k.name()),
    }
    Ok(vec![])
}
