use super::*;
use crate::java::{
    JavaVersion,
    compiler::{TokenKind, tokenize},
};

fn lex(source: &str, release: JavaVersion) -> Tokenization {
    tokenize(&source.encode_utf16().collect::<Vec<_>>(), release)
}

fn names(parts: &[Name]) -> Vec<&str> {
    parts.iter().map(|part| part.text.as_str()).collect()
}

#[test]
fn parses_annotated_generic_types_and_array_dimensions() {
    let source = r"pkg.Outer<@First ? extends A<B<C\u003e\u003e\u003e.@Second Inner<? super int[]> @Dimension(1) [][]";
    let tokens = lex(source, JavaVersion::Java25);
    let ty = parse_type(&tokens).unwrap();
    assert_eq!(
        ty.span,
        Span {
            start: 0,
            end: source.len()
        }
    );
    let TypeKind::Named(segments) = &ty.kind else {
        panic!("qualified named type");
    };
    assert_eq!(segments.len(), 3);
    assert_eq!(segments[1].name.text, "Outer");
    let TypeArgument::Wildcard {
        annotations,
        bound: Some(WildcardBound::Extends(bound)),
        span,
    } = &segments[1].arguments[0]
    else {
        panic!("annotated upper bound");
    };
    assert_eq!(names(&annotations[0].name), ["First"]);
    let closing = source.find(".@Second").unwrap();
    assert_eq!(span.end, closing - r"\u003e".len());
    assert_eq!(bound.span.end, span.end);
    assert_eq!(names(&segments[2].annotations[0].name), ["Second"]);
    let TypeArgument::Wildcard {
        bound: Some(WildcardBound::Super(bound)),
        ..
    } = &segments[2].arguments[0]
    else {
        panic!("lower bound");
    };
    assert!(matches!(
        bound.kind,
        TypeKind::Primitive {
            keyword: Keyword::Int,
            ..
        }
    ));
    assert_eq!(bound.dimensions.len(), 1);
    assert_eq!(ty.dimensions.len(), 2);
    let dimension = &ty.dimensions[0];
    assert_eq!(names(&dimension.annotations[0].name), ["Dimension"]);
    let arguments = dimension.annotations[0].arguments.as_ref().unwrap();
    assert_eq!(arguments.tokens.len(), 3);
    assert_eq!(
        tokens.tokens[arguments.tokens.start].kind,
        TokenKind::Symbol(Symbol::OpenParen)
    );
}

#[test]
fn splits_type_argument_closers_without_consuming_the_trailing_operator() {
    let source = r"T<A<B\u003e>=value";
    let result = parse_type(&lex(source, JavaVersion::Java25)).unwrap_err();
    assert_eq!(result.kind, ParseErrorKind::EndOfInputExpected);
    assert_eq!(result.span.start, source.find('=').unwrap());

    let source = r"T<A\u003e>>";
    let result = parse_type(&lex(source, JavaVersion::Java25)).unwrap_err();
    assert_eq!(result.kind, ParseErrorKind::EndOfInputExpected);
    assert_eq!(result.span.start, source.find('>').unwrap());

    let error = parse_type(&lex("List<int>", JavaVersion::Java25)).unwrap_err();
    assert_eq!(error.kind, ParseErrorKind::ExpectedReferenceType);
    assert_eq!(error.span, Span { start: 5, end: 8 });
}

#[test]
fn parses_compilation_units_with_sealed_types_and_records() {
    let source = r#"
        @Origin({@Note("]"), @Note("}")}) package pkg;
        import java.util.List;
        import java.util.*;
        import static pkg.Marker.ONE;
        import static pkg.Marker.*;
        import module.example.Type;
        import module java.base;

        public sealed interface Shape<@Name T extends A<B<C>> & Marker>
            extends I<T>, J permits pkg.Square, Circle {
                default int size() { return 16 >> 2; }
            }
        non\u002dsealed class Square<V> implements Shape<V> {}
        record Circle(@A int size, java.lang.String @B [] @C ... names)
            implements Shape<Circle> {}
        @interface Marker { int value(); }
        enum Choice implements I<Choice> { X }
    "#;
    let tokens = lex(source, JavaVersion::Java25);
    let unit = parse_unit_headers(&tokens).unwrap();
    assert_eq!(
        unit.imports
            .iter()
            .map(|entry| entry.kind)
            .collect::<Vec<_>>(),
        [
            ImportKind::Type,
            ImportKind::TypeOnDemand,
            ImportKind::Static,
            ImportKind::StaticOnDemand,
            ImportKind::Type,
            ImportKind::Module
        ],
    );
    let UnitDeclaration::Ordinary {
        package: Some(package),
        types,
    } = unit.declaration
    else {
        panic!("ordinary compilation unit");
    };
    assert_eq!(names(&package.name), ["pkg"]);
    assert_eq!(names(&package.annotations[0].name), ["Origin"]);
    let [shape, square, circle, marker, choice] = types.as_slice() else {
        panic!("five type declarations");
    };
    assert!(
        matches!(shape.kind, TypeDeclarationKind::Interface { ref interfaces } if interfaces.len() == 2)
    );
    assert!(matches!(shape.modifiers[1], Modifier::Sealed(_)));
    assert_eq!(shape.parameters[0].bounds.len(), 2);
    assert_eq!(names(&shape.permits[0]), ["pkg", "Square"]);
    assert!(
        tokens.tokens[shape.body.tokens.clone()]
            .iter()
            .any(|token| token.kind == TokenKind::Symbol(Symbol::ShiftRight))
    );
    assert!(matches!(square.modifiers[0], Modifier::NonSealed(_)));
    let TypeDeclarationKind::Record {
        components,
        interfaces,
    } = &circle.kind
    else {
        panic!("record");
    };
    assert_eq!(interfaces.len(), 1);
    assert_eq!(names(&components[0].annotations[0].name), ["A"]);
    assert_eq!(components[1].name.text, "names");
    assert_eq!(
        names(&components[1].ty.dimensions[0].annotations[0].name),
        ["B"]
    );
    assert_eq!(
        names(&components[1].varargs.as_ref().unwrap().annotations[0].name),
        ["C"]
    );
    assert!(matches!(
        marker.kind,
        TypeDeclarationKind::AnnotationInterface
    ));
    assert!(
        matches!(choice.kind, TypeDeclarationKind::Enum { ref interfaces } if interfaces.len() == 1)
    );
}

#[test]
fn parses_module_directives_contextually() {
    let source = r#"
        import pkg.A;
        @A open module main.module {
            requires static transitive dep.one;
            requires transitive.two;
            requires transitive;
            exports pkg.api to first, second.third;
            opens pkg.internal;
            uses pkg.Service;
            provides pkg.Service with pkg.A, pkg.B;
        }
    "#;
    let unit = parse_unit_headers(&lex(source, JavaVersion::Java11)).unwrap();
    let UnitDeclaration::Modular(module) = unit.declaration else {
        panic!("module declaration");
    };
    assert!(module.open);
    assert_eq!(names(&module.name), ["main", "module"]);
    assert_eq!(module.directives.len(), 7);
    assert!(matches!(
        &module.directives[0].directive,
        Directive::Requires { static_phase: true, transitive: true, module }
            if names(module) == ["dep", "one"]
    ));
    assert!(matches!(
        &module.directives[1].directive,
        Directive::Requires { static_phase: false, transitive: false, module }
            if names(module) == ["transitive", "two"]
    ));
    assert!(matches!(
        &module.directives[2].directive,
        Directive::Requires { transitive: false, module, .. } if names(module) == ["transitive"]
    ));
    assert!(
        matches!(&module.directives[3].directive, Directive::Exports { targets, .. } if targets.len() == 2)
    );
    assert!(
        matches!(&module.directives[4].directive, Directive::Opens { targets, .. } if targets.is_empty())
    );
    assert!(
        matches!(&module.directives[5].directive, Directive::Uses(service) if names(service) == ["pkg", "Service"])
    );
    assert!(
        matches!(&module.directives[6].directive, Directive::Provides { implementations, .. } if implementations.len() == 2)
    );
    assert_eq!(
        parse_unit_headers(&lex(source, JavaVersion::Java8))
            .unwrap_err()
            .kind,
        ParseErrorKind::FeatureRequiresRelease {
            feature: "module declarations",
            since: 9
        }
    );
}

#[test]
fn applies_release_rules_to_type_names_and_declarations() {
    assert!(parse_type(&lex("var", JavaVersion::Java8)).is_ok());
    assert!(parse_type(&lex("record", JavaVersion::Java11)).is_ok());
    assert_eq!(
        parse_type(&lex("record", JavaVersion::Java17))
            .unwrap_err()
            .kind,
        ParseErrorKind::RestrictedTypeIdentifier
    );
    assert!(parse_type(&lex("var.Leading", JavaVersion::Java25)).is_ok());
    assert_eq!(
        parse_unit_headers(&lex("class var {}", JavaVersion::Java11))
            .unwrap_err()
            .kind,
        ParseErrorKind::RestrictedTypeIdentifier
    );
    for (source, feature, since) in [
        ("record R() {}", "records", 16),
        ("sealed interface I {}", "sealed declarations", 17),
        ("interface I permits R {}", "permits clauses", 17),
        (
            "import module java.base; class Main {}",
            "module imports",
            25,
        ),
    ] {
        let error = parse_unit_headers(&lex(source, JavaVersion::Java11)).unwrap_err();
        assert_eq!(
            error.kind,
            ParseErrorKind::FeatureRequiresRelease { feature, since }
        );
    }
    assert_eq!(
        parse_unit_headers(&lex("record R(int... xs, int y) {}", JavaVersion::Java25))
            .unwrap_err()
            .kind,
        ParseErrorKind::VarargsComponentMustBeLast
    );
}

#[test]
fn preserves_structural_errors_from_lexing_and_delimited_bodies() {
    let error = parse_unit_headers(&lex("class R { void f(]", JavaVersion::Java25)).unwrap_err();
    assert_eq!(
        error.kind,
        ParseErrorKind::ExpectedSymbol(Symbol::CloseParen)
    );
    assert_eq!(error.span, Span { start: 17, end: 18 });
    let error = parse_unit_headers(&lex("class X { # }", JavaVersion::Java25)).unwrap_err();
    assert_eq!(
        error.kind,
        ParseErrorKind::Lexical(DiagnosticKind::IllegalCharacter(35))
    );
    let error = parse_unit_headers(&lex(
        "import static Single; class X {}",
        JavaVersion::Java25,
    ))
    .unwrap_err();
    assert_eq!(error.kind, ParseErrorKind::ExpectedSymbol(Symbol::Dot));

    let error = parse_unit_headers(&lex(
        "module demo { requires transitive transitive other; }",
        JavaVersion::Java25,
    ))
    .unwrap_err();
    assert_eq!(error.kind, ParseErrorKind::DuplicateRequiresModifier);
}

#[test]
fn parses_annotation_values_with_the_expression_parser() {
    use expression::{ClassLiteralType, ExprKind};

    let source =
        r#"@Config(level=1 + 2 * 3, names={"a", "b",}, detail=@Info(String[].class)) class C {}"#;
    let unit = parse_unit_headers(&lex(source, JavaVersion::Java25)).unwrap();
    let UnitDeclaration::Ordinary { types, .. } = unit.declaration else {
        panic!("ordinary compilation unit");
    };
    let Modifier::Annotation(annotation) = &types[0].modifiers[0] else {
        panic!("configuration annotation");
    };
    let Some(AnnotationArguments {
        kind: AnnotationArgumentsKind::Pairs(pairs),
        ..
    }) = &annotation.arguments
    else {
        panic!("named annotation values");
    };
    assert_eq!(
        pairs
            .iter()
            .map(|pair| pair.name.text.as_str())
            .collect::<Vec<_>>(),
        ["level", "names", "detail"]
    );
    let AnnotationValueKind::Expression(expression) = &pairs[0].value.kind else {
        panic!("arithmetic annotation value");
    };
    let ExprKind::Binary {
        operator: Symbol::Plus,
        right,
        ..
    } = expression.get(expression.root).kind
    else {
        panic!("addition");
    };
    assert!(matches!(
        expression.get(right).kind,
        ExprKind::Binary {
            operator: Symbol::Multiply,
            ..
        }
    ));
    assert!(
        matches!(&pairs[1].value.kind, AnnotationValueKind::Array(values) if values.len() == 2)
    );
    let AnnotationValueKind::Annotation(info) = &pairs[2].value.kind else {
        panic!("nested annotation");
    };
    let Some(AnnotationArguments {
        kind: AnnotationArgumentsKind::Single(value),
        ..
    }) = &info.arguments
    else {
        panic!("positional annotation value");
    };
    assert!(
        matches!(&value.kind, AnnotationValueKind::Expression(expression)
        if matches!(&expression.get(expression.root).kind, ExprKind::ClassLiteral(ClassLiteralType::Type(ty))
            if ty.dimensions.len() == 1))
    );

    let error =
        parse_unit_headers(&lex("@A(a=, b=2) class C {}", JavaVersion::Java25)).unwrap_err();
    assert_eq!(error.kind, ParseErrorKind::ExpectedExpression);
}
