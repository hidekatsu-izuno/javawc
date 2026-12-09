use super::*;
use crate::java::{
    JavaVersion,
    compiler::{
        syntax::{
            AnnotationValueKind, CompilationUnit, UnitDeclaration,
            expression::{ExprKind, VariableModifier},
            parse_compilation_unit, parse_unit_headers,
            statement::{ConstructorTarget, StmtKind},
        },
        tokenize,
    },
};

fn parse(source: &str, release: JavaVersion) -> Result<CompilationUnit, ParseError> {
    parse_compilation_unit(&tokenize(
        &source.encode_utf16().collect::<Vec<_>>(),
        release,
    ))
}

fn types(unit: &CompilationUnit) -> &[TypeDeclaration] {
    let UnitDeclaration::Ordinary { types, .. } = &unit.declaration else {
        panic!("ordinary compilation unit");
    };
    types
}

fn declarations(body: &TypeBody) -> &[Member] {
    &body.members.as_ref().unwrap().declarations
}

#[test]
fn parses_fields_methods_initializers_and_nested_class_bodies() {
    let source = "
        class Main<T> {
            volatile int i = 1, a @A[] = {2,3};
            static { ready(); }
            { check(); }
            synchronized <U extends T> @A U[] run(@B Main<T> this, final U value, String @A ... rest)
                    throws First, p.Second {
                class Local { int value() { return 9; } }
                return new U[]{ value };
            }
            native void read();
            Runnable r = new Runnable() { public void run() {} };
        }";
    let unit = parse(source, JavaVersion::Java8).unwrap();
    let decls = declarations(&types(&unit)[0].body);
    let [field, static_init, init, method, native, anonymous] = decls else {
        panic!("six declarations");
    };
    let MemberKind::Field(ref field) = field.kind else {
        panic!("field")
    };
    let size = field.declarators[1].initializer.as_ref().unwrap();
    assert_eq!(field.declarators[1].dimensions[0].annotations.len(), 1);
    assert!(
        matches!(size.get(size.root).kind, ExprKind::ArrayInitializer(ref items) if items.len() == 2)
    );
    assert!(matches!(
        static_init.kind,
        MemberKind::Initializer {
            is_static: true,
            ..
        }
    ));
    assert!(matches!(
        init.kind,
        MemberKind::Initializer {
            is_static: false,
            ..
        }
    ));
    let MemberKind::Method(ref method) = method.kind else {
        panic!("method")
    };
    assert_eq!(method.type_parameters[0].name.text, "U");
    assert_eq!(method.throws.len(), 2);
    assert_eq!(
        method
            .parameters
            .receiver
            .as_ref()
            .unwrap()
            .annotations
            .len(),
        1
    );
    assert!(matches!(
        method.parameters.formals[0].modifiers[..],
        [VariableModifier::Final(_)]
    ));
    assert_eq!(
        method.parameters.formals[1]
            .varargs
            .as_ref()
            .unwrap()
            .annotations
            .len(),
        1
    );
    let body = method.body.as_ref().unwrap();
    let StmtKind::Block(ref statements) = body.get(body.root).kind else {
        panic!("block")
    };
    let StmtKind::LocalType(ref local) = body.get(statements[0]).kind else {
        panic!("local class")
    };
    assert!(matches!(
        declarations(&local.body)[0].kind,
        MemberKind::Method(_)
    ));
    assert!(matches!(
        native.kind,
        MemberKind::Method(MethodDeclaration { body: None, .. })
    ));
    let MemberKind::Field(ref field) = anonymous.kind else {
        panic!("anonymous class initializer")
    };
    let initializer = field.declarators[0].initializer.as_ref().unwrap();
    let ExprKind::NewObject {
        anonymous_body: Some(ref body),
        ..
    } = initializer.get(initializer.root).kind
    else {
        panic!("anonymous class");
    };
    assert!(matches!(
        declarations(&body.body)[0].kind,
        MemberKind::Method(_)
    ));
}

#[test]
fn parses_enum_constant_and_annotation_default_bodies() {
    let unit = parse(
        "
        enum E { @Marker A(1) { int number() { return 2; } }, B(3),;
            private final int value;
            E(int v) { value = v; }
            int number() { return value; }
        }
        @interface Tag { int values()[] default {1, 2}; Nested nested() default @Nested(false); }
        ",
        JavaVersion::Java8,
    )
    .unwrap();
    let [enumeration, annotation] = types(&unit) else {
        panic!("two types")
    };
    let enumeration = enumeration.body.members.as_ref().unwrap();
    assert_eq!(enumeration.constants.len(), 2);
    assert_eq!(
        enumeration.constants[0].annotations[0].name[0].text,
        "Marker"
    );
    assert_eq!(
        enumeration.constants[0].arguments.as_ref().unwrap().len(),
        1
    );
    let override_body = enumeration.constants[0].body.as_ref().unwrap();
    assert!(matches!(
        declarations(&override_body.body)[0].kind,
        MemberKind::Method(_)
    ));
    assert!(matches!(
        enumeration.declarations[1].kind,
        MemberKind::Constructor(_)
    ));
    let annotation = declarations(&annotation.body);
    assert!(matches!(&annotation[0].kind, MemberKind::Method(method)
        if method.dimensions.len() == 1 && matches!(method.default.as_ref().unwrap().kind, AnnotationValueKind::Array(ref values) if values.len() == 2)));
    assert!(matches!(&annotation[1].kind, MemberKind::Method(method)
        if matches!(method.default.as_ref().unwrap().kind, AnnotationValueKind::Annotation(_))));
}

#[test]
fn parses_qualified_constructor_calls_and_gates_flexible_bodies() {
    let qualified = "class Child {
        <T> Child(Outer source) { (source).<T>super(1); finish(); }
        Child(@A Owner Owner.this, int n) { this(make(n)); }
    }";
    let unit = parse(qualified, JavaVersion::Java8).unwrap();
    let decls = declarations(&types(&unit)[0].body);
    let MemberKind::Constructor(ref ctor) = decls[0].kind else {
        panic!("constructor")
    };
    let StmtKind::Block(ref statements) = ctor.body.get(ctor.body.root).kind else {
        panic!("block")
    };
    let StmtKind::ConstructorInvocation {
        target: ConstructorTarget::Super,
        qualifier: Some(qualifier),
        ref type_arguments,
        ref arguments,
    } = ctor.body.get(statements[0]).kind
    else {
        panic!("qualified super call")
    };
    assert!(matches!(
        ctor.body.expression(qualifier).kind,
        ExprKind::Parenthesized(_)
    ));
    assert_eq!((type_arguments.len(), arguments.len()), (1, 1));
    let MemberKind::Constructor(ref ctor) = decls[1].kind else {
        panic!("constructor")
    };
    assert_eq!(
        ctor.parameters
            .as_ref()
            .unwrap()
            .receiver
            .as_ref()
            .unwrap()
            .qualifier
            .as_ref()
            .unwrap()
            .text,
        "Owner"
    );

    let prologue = "class C { C() { int n = calculate(); super(n); finish(); } }";
    assert!(matches!(
        parse(prologue, JavaVersion::Java21).unwrap_err().kind,
        ParseErrorKind::FeatureRequiresRelease { since: 25, .. }
    ));
    assert!(parse(prologue, JavaVersion::Java25).is_ok());
    assert_eq!(
        parse("class C { C() { this(0); super(); } }", JavaVersion::Java25)
            .unwrap_err()
            .kind,
        ParseErrorKind::InvalidConstructorInvocation
    );
    assert!(
        parse(
            "class C { C() { if (true) super(); } }",
            JavaVersion::Java25
        )
        .is_err()
    );
    assert!(parse("class C { void foo() { this(0); } }", JavaVersion::Java25).is_err());
    let record = parse(
        "record Pair(String name, int n) { Pair { check(n); } }",
        JavaVersion::Java17,
    )
    .unwrap();
    assert!(matches!(
        declarations(&types(&record)[0].body)[0].kind,
        MemberKind::Constructor(ConstructorDeclaration {
            parameters: None,
            ..
        })
    ));
}

#[test]
fn parses_compact_source_files_and_retains_header_only_entry_point() {
    let source = "
        import module java.base;
        record Message(String value) {}
        String prefix = \"Hello\";
        void main() { println(prefix); }
        module helper() { return other; }
        int counter = 5;
    ";
    let unit = parse(source, JavaVersion::Java25).unwrap();
    let UnitDeclaration::Compact { members } = unit.declaration else {
        panic!("compact unit")
    };
    assert_eq!(members.len(), 5);
    assert!(matches!(members[0].kind, MemberKind::NestedType(_)));
    assert!(matches!(members[1].kind, MemberKind::Field(_)));
    assert!(matches!(members[2].kind, MemberKind::Method(_)));
    assert!(matches!(members[3].kind, MemberKind::Method(_)));
    let unit = parse("open module() { return null; }", JavaVersion::Java25).unwrap();
    assert!(matches!(unit.declaration, UnitDeclaration::Compact { .. }));
    assert!(matches!(
        parse("open module example {}", JavaVersion::Java25)
            .unwrap()
            .declaration,
        UnitDeclaration::Modular(_)
    ));
    assert!(matches!(
        parse("void main() {}", JavaVersion::Java21)
            .unwrap_err()
            .kind,
        ParseErrorKind::FeatureRequiresRelease { since: 25, .. }
    ));
    assert_eq!(
        parse("int i = 0;", JavaVersion::Java25).unwrap_err().kind,
        ParseErrorKind::CompactUnitRequiresMethod
    );
    assert!(parse("package p; void main() {}", JavaVersion::Java25).is_err());

    let invalid = "class A { void f() { return 1 +; } }";
    let tokens = tokenize(
        &invalid.encode_utf16().collect::<Vec<_>>(),
        JavaVersion::Java25,
    );
    assert!(parse_compilation_unit(&tokens).is_err());
    let headers = parse_unit_headers(&tokens).unwrap();
    assert!(types(&headers)[0].body.members.is_none());
}

#[test]
fn gates_private_interface_methods_by_release() {
    let source = "interface I { default void f() { helper(); } private void helper() {} }";
    assert!(matches!(
        parse(source, JavaVersion::Java8).unwrap_err().kind,
        ParseErrorKind::FeatureRequiresRelease { since: 9, .. }
    ));
    assert!(parse(source, JavaVersion::Java11).is_ok());
}
