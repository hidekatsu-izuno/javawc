use javawc::java::{JavaVersion::*, ParseOptions, SyntaxKind::*, SyntaxNode, parse};

#[test]
fn selects_language_features_by_release() {
    let versions = [Java8, Java11, Java17, Java21, Java25];
    let cases = [
        (
            Java8,
            "class X { java.util.function.IntUnaryOperator f = x -> x + 1; }",
        ),
        (
            Java11,
            "open module x { requires transitive java.sql; exports x.api; }",
        ),
        (
            Java11,
            "class X { void f(AutoCloseable c) throws Exception { try (c) {} } }",
        ),
        (Java11, "interface X { private void f() {} }"),
        (
            Java11,
            "class X { Object f = new java.util.ArrayList<>() {}; }",
        ),
        (Java17, "class X { String s = \"\"\"\nhello\n\"\"\"; }"),
        (Java17, "class X { String s = \"a\\sb\"; }"),
        (
            Java17,
            "sealed interface X permits Y {} non-sealed class Y implements X {}",
        ),
        (
            Java17,
            "record X(int n) { X { if (n < 0) throw new IllegalArgumentException(); } }",
        ),
        (
            Java17,
            "class X { boolean f(Object o) { return o instanceof String s && s.isEmpty(); } }",
        ),
        (
            Java17,
            "class X { void f(int n) { switch (n) { case 0, 1: break; } } }",
        ),
        (
            Java17,
            "class X { int f(int n) { return switch(n) { case 1 -> 2; default -> { yield 3; } }; } }",
        ),
        (
            Java21,
            "class X { int f(Object o) { return switch(o) { case String s when s.isEmpty() -> 1; case null, default -> 0; }; } }",
        ),
        (
            Java21,
            "class X { int f(Object o, boolean b) { return switch(o) { case String s when b ? s.isEmpty() : b -> 1; default -> 0; }; } }",
        ),
        (
            Java21,
            "class X { int f(Object o, Boolean b) { return switch(o) { case String s when (Boolean) b -> 1; default -> 0; }; } }",
        ),
        (
            Java21,
            "class X { boolean f(Object o) { return o instanceof Pair(String s, Pair(int n, var other)); } }",
        ),
        (
            Java25,
            "record X(int n) { int f(Object o) { return switch(o) { case X(_) -> 1; default -> 0; }; } }",
        ),
        (
            Java25,
            "class X { void f() { int _ = task(); xs.forEach(_ -> task()); } }",
        ),
        (Java25, "import module java.base; class X {}"),
        (Java25, "void main() { System.out.println(\"hello\"); }"),
        (Java25, "class X extends Y { X() { int n = 1; super(n); } }"),
    ];

    for (first_version, source) in cases {
        for version in versions {
            let parsed = parse(
                source,
                ParseOptions {
                    version,
                    enable_preview: false,
                },
            );
            assert_eq!(
                parsed.is_ok(),
                version >= first_version,
                "{version:?}: {source}\n{parsed:?}"
            );
        }
    }
}

#[test]
fn supports_contextual_identifiers_in_their_original_contexts() {
    for version in [Java8, Java11, Java17, Java21, Java25] {
        let options = ParseOptions {
            version,
            enable_preview: false,
        };
        let source =
            "import module.tools; class X { int var, record, yield, when, permits, sealed; }";
        parse(source, options).unwrap();
    }

    // Java 8 treats var as an ordinary type name in the same declaration.
    for source in [
        "class X { void f() { var n = 1; } }",
        "class X { java.util.function.IntUnaryOperator f = (var n) -> n + 1; }",
    ] {
        let old = parse(
            source,
            ParseOptions {
                version: Java8,
                enable_preview: false,
            },
        )
        .unwrap();
        let new = parse(
            source,
            ParseOptions {
                version: Java11,
                enable_preview: false,
            },
        )
        .unwrap();
        assert!(find(&old.root, InferredType).is_none());
        assert!(find(&new.root, InferredType).is_some());
    }

    for (version, source) in [
        (Java8, "class _ { int _; }"),
        (Java8, "class var {}"),
        (
            Java11,
            "class record { void yield() {} void m() { yield(); } }",
        ),
        (Java25, "module transitive { requires transitive; }"),
    ] {
        parse(
            source,
            ParseOptions {
                version,
                enable_preview: false,
            },
        )
        .unwrap();
    }
}

#[test]
fn supports_primitive_preview_syntax_only_when_enabled() {
    let sources = [
        "class X { boolean f(Object x) { return x instanceof int; } }",
        "class X { boolean f(Object x) { return x instanceof int i && i == 1; } }",
        "class X { int f(long x) { return switch(x) { case int i -> i; default -> 0; }; } }",
    ];
    for source in sources {
        assert!(parse(source, ParseOptions::default()).is_err());
        parse(
            source,
            ParseOptions {
                version: Java25,
                enable_preview: true,
            },
        )
        .unwrap();
        assert!(
            parse(
                source,
                ParseOptions {
                    version: Java21,
                    enable_preview: true
                }
            )
            .is_err()
        );
    }
}

fn find(node: &SyntaxNode, kind: javawc::java::SyntaxKind) -> Option<&SyntaxNode> {
    if node.kind == kind {
        Some(node)
    } else {
        node.children.iter().find_map(|child| find(child, kind))
    }
}

#[test]
fn preserves_source_spans_and_operator_precedence() {
    let source = "/* hi */ cl\\u0061ss Ω { int f(int x) { return (x + 2 * 3) >>> 1; } }";
    let tree = parse(source, ParseOptions::default()).unwrap();
    let class = find(&tree.root, Class).unwrap();
    assert_eq!(&source[tree.span(class).unwrap()], &source[9..]);

    let expr = &find(class, Return).unwrap().children[0];
    assert_eq!(expr.kind, Binary);
    assert_eq!(expr.children[0].kind, Parenthesized);
    assert_eq!(&source[tree.span(expr).unwrap()], "(x + 2 * 3) >>> 1");
    let addition = &expr.children[0].children[0];
    let multiplication = &addition.children[1];
    assert_eq!(&source[tree.span(multiplication).unwrap()], "2 * 3");
}

#[test]
fn parses_java_lexical_edge_cases_and_nested_generics() {
    let source = r#"
        // This escape ends the line comment. \u000a
        class 𐐀 {
            java.util.Map<String, java.util.List<Integer>> map;
            int 떡, €money;
            char surrogate = '\uD800';
            char escapedQuote = '\047';
            String backslash = "\\u0022";
            long n = 0b01_01L + 0_77 + 0XCA_FE + 1__000;
            double d = 0x.8p1 + 0x1.fp-2 + 0x4.p2 + .5e+2 + 1.;
            void op(int a) { a >>= 2; a >>>= 1; if (a >= 4) a <<= 1; }
        }
    "#;
    parse(source, ParseOptions::default()).unwrap();
    parse("class X {}\u{1a}", ParseOptions::default()).unwrap();
}

#[test]
fn accepts_constructor_invocations_in_their_own_context() {
    let source = r#"
        class X extends Outer.Inner {
            X(Outer outer) { outer.<Integer>super(1); }
            X() { this(new Outer()); }
        }
    "#;
    parse(source, ParseOptions::default()).unwrap();
    parse(
        source,
        ParseOptions {
            version: Java8,
            enable_preview: false,
        },
    )
    .unwrap();
    assert!(parse("class X { void m() { this(); } }", ParseOptions::default()).is_err());
    assert!(
        parse(
            "class X { X() { super(); super(); } }",
            ParseOptions::default()
        )
        .is_err()
    );
}

#[test]
fn rejects_malformed_java_and_reports_original_coordinates() {
    for source in [
        "class X { int f(Object o) { return switch (o) { case _ -> 0; }; } }",
        "class X { int n = ; }",
        "class X {} trailing",
        "class X { void f() { 1 + 2; } }",
        "class X { void f() { (x + 1) = 3; } }",
        "class X { int n = 08; }",
        "class X { int n = 1_; }",
        "class X { String s = \"bad\\a\"; }",
        "class X {} /* unfinished",
        "class X { int f(int x) { return x > > 1; } }",
        "class X { void f() { switch (x) { case 1: break; default -> f(); } } }",
    ] {
        assert!(parse(source, ParseOptions::default()).is_err(), "{source}");
    }

    let source = "class X {\r\n  int \\u006e = #;\r\n}";
    let error = parse(source, ParseOptions::default()).unwrap_err();
    assert_eq!(
        (error.offset, error.line, error.column),
        (source.find('#').unwrap(), 2, 16)
    );
}
