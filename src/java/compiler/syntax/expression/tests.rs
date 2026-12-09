use super::*;
use crate::java::{
    JavaVersion,
    compiler::{syntax::parse_expression, tokenize},
};

fn parse(text: &str, release: JavaVersion) -> Result<ExpressionTree, ParseError> {
    parse_expression(&tokenize(&text.encode_utf16().collect::<Vec<_>>(), release))
}

fn java25(text: &str) -> ExpressionTree {
    parse(text, JavaVersion::Java25).unwrap()
}

#[test]
fn operator_precedence_and_right_associative_assignment() {
    let tree = java25("array[i++] += val = a + b * c << d");
    let ExprKind::Assign {
        operator: Symbol::AddAssign,
        target,
        value,
    } = tree.get(tree.root).kind
    else {
        panic!("compound assignment");
    };
    let ExprKind::Index { index, .. } = tree.get(target).kind else {
        panic!("index");
    };
    assert!(matches!(
        tree.get(index).kind,
        ExprKind::Postfix {
            operator: Symbol::Increment,
            ..
        }
    ));
    let ExprKind::Assign {
        operator: Symbol::Assign,
        value,
        ..
    } = tree.get(value).kind
    else {
        panic!("assignment groups on the right");
    };
    let ExprKind::Binary {
        operator: Symbol::ShiftLeft,
        left,
        ..
    } = tree.get(value).kind
    else {
        panic!("shift outside addition");
    };
    let ExprKind::Binary {
        operator: Symbol::Plus,
        right,
        ..
    } = tree.get(left).kind
    else {
        panic!("addition outside multiplication");
    };
    assert!(matches!(
        tree.get(right).kind,
        ExprKind::Binary {
            operator: Symbol::Multiply,
            ..
        }
    ));
}

#[test]
fn recognises_casts_without_consuming_relational_or_arithmetic_operators() {
    let tree = java25("(a) < limit ? (int) -number : (Action & java.io.Serializable) x -> x");
    let ExprKind::Conditional {
        condition,
        then_value,
        else_value,
    } = tree.get(tree.root).kind
    else {
        panic!("conditional expression");
    };
    assert!(matches!(
        tree.get(condition).kind,
        ExprKind::Binary {
            operator: Symbol::Less,
            ..
        }
    ));
    let ExprKind::Cast { operand, .. } = tree.get(then_value).kind else {
        panic!("primitive cast");
    };
    assert!(matches!(
        tree.get(operand).kind,
        ExprKind::Prefix {
            operator: Symbol::Minus,
            ..
        }
    ));
    let ExprKind::Cast {
        ref bounds,
        operand,
        ..
    } = tree.get(else_value).kind
    else {
        panic!("intersection cast");
    };
    assert_eq!(bounds.len(), 1);
    assert!(matches!(tree.get(operand).kind, ExprKind::Lambda { .. }));
    let grouping = java25("(left) + right");
    assert!(matches!(
        grouping.get(grouping.root).kind,
        ExprKind::Binary {
            operator: Symbol::Plus,
            ..
        }
    ));
}

#[test]
fn parses_explicit_invocations_qualified_creation_and_diamond() {
    let tree = java25("receiver.<java.lang.String>copy(new Box<>()).new Inner(3)");
    let ExprKind::NewObject {
        enclosing: Some(enclosing),
        ref arguments,
        ..
    } = tree.get(tree.root).kind
    else {
        panic!("inner class creation");
    };
    assert_eq!(arguments.len(), 1);
    let ExprKind::Call {
        ref type_arguments,
        ref arguments,
        ..
    } = tree.get(enclosing).kind
    else {
        panic!("generic method invocation");
    };
    assert_eq!(type_arguments.len(), 1);
    let ExprKind::NewObject { ref ty, .. } = tree.get(arguments[0]).kind else {
        panic!("object creation");
    };
    assert!(matches!(&ty.kind, super::super::TypeKind::Named(segments) if segments[0].diamond));
    assert!(matches!(
        parse("new X<>() {}", JavaVersion::Java8).unwrap_err().kind,
        ParseErrorKind::FeatureRequiresRelease { since: 9, .. }
    ));
}

#[test]
fn distinguishes_method_references_and_class_literals() {
    let tree = java25("java.util.List<String>::size");
    assert!(
        matches!(&tree.get(tree.root).kind, ExprKind::MethodReference {
        qualifier: ReferenceQualifier::Type(_), member: ReferenceMember::Method(name), ..
    } if name.text == "size")
    );
    let tree = java25("int[]::new");
    assert!(
        matches!(&tree.get(tree.root).kind, ExprKind::MethodReference {
        qualifier: ReferenceQualifier::Type(ty), member: ReferenceMember::Constructor(_), ..
    } if ty.dimensions.len() == 1)
    );
    let tree = java25("receiver::close");
    assert!(matches!(
        tree.get(tree.root).kind,
        ExprKind::MethodReference {
            qualifier: ReferenceQualifier::Expression(_),
            ..
        }
    ));
    let tree = java25("String[][].class");
    assert!(
        matches!(&tree.get(tree.root).kind, ExprKind::ClassLiteral(ClassLiteralType::Type(ty)) if ty.dimensions.len() == 2)
    );
    assert_eq!(
        parse("List<String>.class", JavaVersion::Java25)
            .unwrap_err()
            .kind,
        ParseErrorKind::InvalidClassLiteral
    );
}

#[test]
fn parses_typed_lambdas_and_array_initializers() {
    let tree = java25("(final @A var first, var second) -> new int[][]{{first, second,}, {},}");
    let ExprKind::Lambda {
        ref parameters,
        body: LambdaBody::Expression(body),
    } = tree.get(tree.root).kind
    else {
        panic!("lambda with expression body");
    };
    assert_eq!(parameters[0].modifiers.len(), 2);
    assert!(matches!(parameters[0].ty, Some(BindingType::Var(_))));
    let ExprKind::NewArray {
        ref dimensions,
        initializer: Some(initializer),
        ..
    } = tree.get(body).kind
    else {
        panic!("array with nested initializer");
    };
    assert!(dimensions.iter().all(|dimension| dimension.size.is_none()));
    assert!(
        matches!(&tree.get(initializer).kind, ExprKind::ArrayInitializer(values) if values.len() == 2)
    );
    let tree = java25("new int @Sized [length] @Empty []");
    assert!(
        matches!(&tree.get(tree.root).kind, ExprKind::NewArray { dimensions, initializer: None, .. }
        if dimensions[0].size.is_some() && dimensions[1].size.is_none() && dimensions[1].annotations.len() == 1)
    );
    assert_eq!(
        parse("(var x, int y) -> x", JavaVersion::Java25)
            .unwrap_err()
            .kind,
        ParseErrorKind::InconsistentLambdaParameters
    );
    assert_eq!(
        parse("new int[1] {2}", JavaVersion::Java25)
            .unwrap_err()
            .kind,
        ParseErrorKind::InvalidArrayCreation
    );
}

#[test]
fn switch_expression_rules_keep_guards_and_patterns() {
    let source = "switch (value) { case Point(var x, _) when enabled -> x; case String _ -> 0; case null, default -> { yield -1; } }";
    let tree = java25(source);
    let ExprKind::Switch { ref arms, .. } = tree.get(tree.root).kind else {
        panic!("switch expression");
    };
    assert_eq!(arms.len(), 3);
    let CaseLabel::Pattern(Pattern { ref kind, .. }) = arms[0].labels[0] else {
        panic!("record pattern");
    };
    assert!(
        matches!(kind, PatternKind::Record { components, .. } if matches!(components[1].kind, PatternKind::Unnamed))
    );
    assert!(
        matches!(&tree.get(arms[0].guard.unwrap()).kind, ExprKind::Name(name) if name.text == "enabled")
    );
    assert!(matches!(
        arms[2].labels.as_slice(),
        [CaseLabel::Null(_), CaseLabel::Default(_)]
    ));
    assert!(matches!(arms[2].body, SwitchBody::Block(_)));
    assert!(parse(source, JavaVersion::Java21).is_err());

    let basic = "switch (i) { case 1, 2 -> 3; default -> throw new RuntimeException(); }";
    let tree = parse(basic, JavaVersion::Java17).unwrap();
    assert!(
        matches!(&tree.get(tree.root).kind, ExprKind::Switch { arms, .. } if matches!(arms[1].body, SwitchBody::Throw(_)))
    );
    assert!(matches!(
        parse(basic, JavaVersion::Java11).unwrap_err().kind,
        ParseErrorKind::FeatureRequiresRelease { since: 14, .. }
    ));
}

#[test]
fn retains_statement_groups_and_binding_spans() {
    let tree = java25("switch (i) { case 1: case 2: yield i + 1; default: { yield 0; } }");
    assert!(
        matches!(&tree.get(tree.root).kind, ExprKind::Switch { arms, .. }
        if matches!(&arms[0].body, SwitchBody::Statements(tokens) if tokens.is_empty()))
    );
    let tree = java25("candidate instanceof Pair(Box(@Tag String name), var count)");
    assert!(matches!(&tree.get(tree.root).kind, ExprKind::InstanceOf {
        test: InstanceOf::Pattern(Pattern { kind: PatternKind::Record { components, .. }, .. }), ..
    } if matches!(components[0].kind, PatternKind::Record { .. })));
    assert_eq!(
        parse(
            "switch (i) { case 1: yield 1; default -> 0; }",
            JavaVersion::Java25
        )
        .unwrap_err()
        .kind,
        ParseErrorKind::MixedSwitchCaseKinds
    );
}

#[test]
fn rejects_annotations_on_record_patterns() {
    for source in [
        "item instanceof @Tag Pair(var one, var two)",
        "item instanceof Pair<@Tag String>(var one, var two)",
        "switch (item) { case @Tag Pair(var one, var two) -> one; default -> null; }",
    ] {
        let error = parse(source, JavaVersion::Java25).unwrap_err();
        assert_eq!(error.kind, ParseErrorKind::RecordPatternAnnotation);
        assert_eq!(error.span.start, source.find('@').unwrap());
    }
}
