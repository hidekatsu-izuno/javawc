use super::*;
use crate::java::{
    JavaVersion,
    compiler::{
        syntax::{
            expression::{LambdaBody, SwitchBody},
            parse_block, parse_expression,
        },
        tokenize,
    },
};

fn parse(source: &str, release: JavaVersion) -> Result<StatementTree, ParseError> {
    parse_block(&tokenize(
        &source.encode_utf16().collect::<Vec<_>>(),
        release,
    ))
}

fn children(tree: &StatementTree, id: StmtId) -> &[StmtId] {
    let StmtKind::Block(children) = &tree.get(id).kind else {
        panic!("expected block");
    };
    children
}

#[test]
fn resolves_local_variable_and_loop_syntax() {
    let tree = parse(
        "{ final int a = 1, b[] = {2, 3}; record oldName; a < b ? c() : d(); }",
        JavaVersion::Java8,
    );
    assert_eq!(
        tree.unwrap_err().kind,
        ParseErrorKind::StatementExpressionRequired
    );

    let tree = parse(
        "{ final int a = 1, b[] = {2, 3}; record oldName;            for (i = 0, j = 7; i < j; ++i, j--) if (a > i) if (a > j) f(); else g();            for (int n : b) consume(n); while (done) break; do continue; while (done); }",
        JavaVersion::Java8,
    ).unwrap();
    let [first, contextual, counting, each, while_loop, do_loop] = children(&tree, tree.root)
    else {
        panic!("six statements");
    };
    let StmtKind::Local(ref declaration) = tree.get(*first).kind else {
        panic!("local declaration");
    };
    assert!(matches!(
        declaration.modifiers[..],
        [VariableModifier::Final(_)]
    ));
    let array = &declaration.declarators[1];
    assert_eq!(array.dimensions.len(), 1);
    assert!(
        matches!(tree.expression(array.initializer.unwrap()).kind, ExprKind::ArrayInitializer(ref values) if values.len() == 2)
    );
    assert!(matches!(tree.get(*contextual).kind, StmtKind::Local(_)));
    let StmtKind::For {
        initializer: ForInitializer::Expressions(ref init),
        condition: Some(_),
        ref update,
        body,
    } = tree.get(*counting).kind
    else {
        panic!("counting for");
    };
    assert_eq!((init.len(), update.len()), (2, 2));
    let StmtKind::If {
        then_branch,
        else_branch: None,
        ..
    } = tree.get(body).kind
    else {
        panic!("outer if");
    };
    assert!(matches!(
        tree.get(then_branch).kind,
        StmtKind::If {
            else_branch: Some(_),
            ..
        }
    ));
    assert!(matches!(tree.get(*each).kind, StmtKind::ForEach { .. }));
    assert!(matches!(tree.get(*while_loop).kind, StmtKind::While { .. }));
    assert!(matches!(tree.get(*do_loop).kind, StmtKind::DoWhile { .. }));
}

#[test]
fn builds_resource_declarations_and_catch_clauses() {
    let source = "{ try (R existing = acquire(); instance.existing; var _ = acquire();) {                          synchronized (this) { assert ready : detail; }                      } catch (final First | Second _) { throw exception; } finally { cleanup(); } }";
    let tree = parse(source, JavaVersion::Java25).unwrap();
    let StmtKind::Try {
        ref resources,
        body,
        ref catches,
        finally: Some(_),
    } = tree.get(children(&tree, tree.root)[0]).kind
    else {
        panic!("try statement");
    };
    assert!(matches!(
        resources[..],
        [
            Resource::Declaration(_),
            Resource::Access(_),
            Resource::Declaration(_)
        ]
    ));
    let Resource::Declaration(unnamed) = &resources[2] else {
        unreachable!()
    };
    assert!(matches!(unnamed.ty, BindingType::Var(_)));
    assert!(unnamed.declarators[0].name.is_none());
    assert_eq!(catches[0].types.len(), 2);
    assert!(catches[0].name.is_none());
    assert!(matches!(
        tree.get(children(&tree, body)[0]).kind,
        StmtKind::Synchronized { .. }
    ));
    assert!(matches!(
        tree.get(children(&tree, catches[0].body)[0]).kind,
        StmtKind::Throw(_)
    ));

    let access = "{ try (existing) {} }";
    assert!(matches!(
        parse(access, JavaVersion::Java8).unwrap_err().kind,
        ParseErrorKind::FeatureRequiresRelease { since: 9, .. }
    ));
    assert!(parse(access, JavaVersion::Java11).is_ok());
    assert_eq!(
        parse("{ try (acquire()) {} }", JavaVersion::Java25)
            .unwrap_err()
            .kind,
        ParseErrorKind::InvalidResource
    );
    assert_eq!(
        parse("{ try {} }", JavaVersion::Java25).unwrap_err().kind,
        ParseErrorKind::MissingCatchOrFinally
    );
}

#[test]
fn parses_switch_rules_and_lambdas_with_statement_nodes() {
    let tree = parse(
        "{ switch (n) { case 0: n++; break; default: n--; }            var f = () -> { return switch (n) { case 0, 1 -> {                int yield = n; yield++; if (ready) yield (n); yield n + 1;            } default -> 9; }; }; }",
        JavaVersion::Java25,
    ).unwrap();
    let statements = children(&tree, tree.root);
    let StmtKind::Switch { ref arms, .. } = tree.get(statements[0]).kind else {
        panic!("switch statement");
    };
    assert!(matches!(arms[0].body, SwitchBody::Statements(ref children)
        if matches!(tree.get(children[1]).kind, StmtKind::Break(None))));
    let StmtKind::Local(ref declaration) = tree.get(statements[1]).kind else {
        panic!("local with lambda initializer");
    };
    let ExprKind::Lambda {
        body: LambdaBody::Block(body),
        ..
    } = tree
        .expression(declaration.declarators[0].initializer.unwrap())
        .kind
    else {
        panic!("lambda block");
    };
    let StmtKind::Return(Some(value)) = tree.get(children(&tree, body)[0]).kind else {
        panic!("return");
    };
    let ExprKind::Switch { ref arms, .. } = tree.expression(value).kind else {
        panic!("switch expression");
    };
    let SwitchBody::Block(block) = arms[0].body else {
        panic!("switch rule block")
    };
    let [_, increment, conditional, last] = children(&tree, block) else {
        panic!("four statements")
    };
    assert!(matches!(tree.get(*increment).kind, StmtKind::Expression(_)));
    let StmtKind::If { then_branch, .. } = tree.get(*conditional).kind else {
        panic!("branch")
    };
    assert!(matches!(tree.get(then_branch).kind, StmtKind::Yield(_)));
    assert!(matches!(tree.get(*last).kind, StmtKind::Yield(_)));

    let tokens = tokenize(
        &"() -> { yield(); yield(a, b); }"
            .encode_utf16()
            .collect::<Vec<_>>(),
        JavaVersion::Java25,
    );
    let lambda = parse_expression(&tokens).unwrap();
    let ExprKind::Lambda {
        body: LambdaBody::Block(block),
        ..
    } = lambda.get(lambda.root).kind
    else {
        panic!("lambda block");
    };
    let StmtKind::Block(ref body) = lambda.statement(block).kind else {
        panic!("block")
    };
    assert!(
        body.iter()
            .all(|id| matches!(lambda.statement(*id).kind, StmtKind::Expression(_)))
    );
}

#[test]
fn gates_unnamed_variables_and_switch_rules_by_release() {
    let local_enum = "{ enum Local { A } }";
    assert!(matches!(
        parse(local_enum, JavaVersion::Java11).unwrap_err().kind,
        ParseErrorKind::FeatureRequiresRelease { since: 16, .. }
    ));
    assert!(parse(local_enum, JavaVersion::Java17).is_ok());
    let source = "{ for (var _ : entries) {} Object _ = make(); }";
    assert!(matches!(
        parse(source, JavaVersion::Java21).unwrap_err().kind,
        ParseErrorKind::FeatureRequiresRelease { since: 22, .. }
    ));
    assert!(parse(source, JavaVersion::Java25).is_ok());
    assert!(parse("{ int _; }", JavaVersion::Java8).is_ok());
    assert_eq!(
        parse("{ int _; }", JavaVersion::Java25).unwrap_err().kind,
        ParseErrorKind::InvalidLocalVariable
    );
    assert_eq!(
        parse("{ var a=1,b=2; }", JavaVersion::Java11)
            .unwrap_err()
            .kind,
        ParseErrorKind::InvalidLocalVariable
    );
    let rules = "{ switch (n) { case 1 -> n++; default -> { n--; } } }";
    assert!(matches!(
        parse(rules, JavaVersion::Java11).unwrap_err().kind,
        ParseErrorKind::FeatureRequiresRelease { since: 14, .. }
    ));
    assert!(parse(rules, JavaVersion::Java17).is_ok());
    assert_eq!(
        parse("{ switch (n) { default -> 1 + 2; } }", JavaVersion::Java25)
            .unwrap_err()
            .kind,
        ParseErrorKind::StatementExpressionRequired
    );
}
