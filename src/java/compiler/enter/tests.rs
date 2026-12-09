use super::*;
use crate::java::compiler::{syntax::parse_compilation_unit, tokenize};

fn parse(source: &str, release: JavaVersion) -> CompilationUnit {
    let source: Vec<_> = source.encode_utf16().collect();
    parse_compilation_unit(&tokenize(&source, release)).unwrap()
}

fn source<'a>(file_name: &'a str, tree: &'a CompilationUnit) -> Source<'a> {
    Source {
        file_name,
        module: None,
        tree,
    }
}

#[test]
fn enters_types_in_package_and_member_scopes_on_all_releases() {
    for release in [
        JavaVersion::Java8,
        JavaVersion::Java11,
        JavaVersion::Java17,
        JavaVersion::Java21,
        JavaVersion::Java25,
    ] {
        let outer = parse(
            "package a.b; public class Outer<T> { interface Nested { class Member {} } }",
            release,
        );
        let second = parse("package a.b; class Helper {}", release);
        let declarations = enter(
            &[source("Outer.java", &outer), source("Helper.java", &second)],
            release,
        );
        assert!(declarations.diagnostics().is_empty());
        let outer = declarations.canonical_type(None, "a.b.Outer").unwrap();
        let nested = declarations.member_type(outer, "Nested").unwrap();
        let member = declarations
            .canonical_type(None, "a.b.Outer.Nested.Member")
            .unwrap();
        assert_eq!(declarations.member_type(nested, "Member"), Some(member));
        assert_eq!(
            declarations.binary_type(None, "a.b.Outer$Nested$Member"),
            Some(member)
        );
        assert_eq!(declarations.ty(member).enclosing_type, Some(nested));
        assert_eq!(declarations.sources()[0].top_level_types, [outer]);
        assert_eq!(declarations.sources()[1].package.as_deref(), Some("a.b"));
        assert!(declarations.has_package(None, "a"));
        assert!(declarations.has_package(None, "a.b"));
        assert!(!declarations.has_package(None, "a.b.Outer"));
    }
}

#[test]
fn reports_conflicting_types_and_repeated_type_parameters() {
    let release = JavaVersion::Java25;
    let outer = parse(
        "package p; public class Outer<T, T> { class Inner {} class Inner {} class Owner { class Outer {} } }",
        release,
    );
    let binary_clash = parse("package p; class Outer$Inner {}", release);
    let declarations = enter(
        &[
            source("Wrong.java", &outer),
            source("Else.java", &binary_clash),
        ],
        release,
    );
    let outer = declarations.canonical_type(None, "p.Outer").unwrap();
    let inner = declarations.member_type(outer, "Inner").unwrap();
    let kinds = declarations
        .diagnostics()
        .iter()
        .map(|d| &d.kind)
        .collect::<Vec<_>>();
    assert!(matches!(kinds.as_slice(), [
        DiagnosticKind::PublicTypeFileName { expected },
        DiagnosticKind::DuplicateTypeParameter { .. },
        DiagnosticKind::DuplicateType { previous: sibling },
        DiagnosticKind::EnclosingTypeName { enclosing },
        DiagnosticKind::DuplicateType { previous: conflicting_binary },
    ] if expected == "Outer.java" && *sibling == inner && *enclosing == outer && *conflicting_binary == inner));
    assert!(declarations.sources()[1].top_level_types.is_empty());
}

#[test]
fn checks_package_prefixes_and_package_info_sources() {
    let release = JavaVersion::Java25;
    let package = parse("package p.A.child; class Child {}", release);
    let ty = parse("package p; class A {}", release);
    let info = parse("@Deprecated package p;", release);
    let declarations = enter(
        &[
            source("Child.java", &package),
            source("A.java", &ty),
            source("package-info.java", &info),
            source("package-info.java", &info),
            source("Wrong.java", &info),
        ],
        release,
    );
    let ty = declarations.canonical_type(None, "p.A").unwrap();
    let kinds = declarations
        .diagnostics()
        .iter()
        .map(|d| &d.kind)
        .collect::<Vec<_>>();
    assert!(matches!(kinds.as_slice(), [
        DiagnosticKind::PackageClashesWithType { ty: clash },
        DiagnosticKind::TypeClashesWithPackage { package },
        DiagnosticKind::DuplicatePackageInfo { previous: 2 },
        DiagnosticKind::PackageAnnotationsOutsidePackageInfo,
    ] if *clash == ty && package == "p.A"));
    assert!(!kinds[2].is_error());
    assert_eq!(declarations.package_info(None, "p"), Some(3));
}

#[test]
fn scopes_same_class_and_package_names_to_their_modules() {
    let release = JavaVersion::Java25;
    let first = parse("module first {}", release);
    let second = parse("module second {}", release);
    let common = parse("package p; public class A {}", release);
    let nested_package = parse("package p.A.child; class Other {}", release);
    let declarations = enter(
        &[
            source("module-info.java", &first),
            source("module-info.java", &second),
            Source {
                module: Some("first"),
                ..source("A.java", &common)
            },
            Source {
                module: Some("second"),
                ..source("A.java", &common)
            },
            Source {
                module: Some("second"),
                ..source("Other.java", &nested_package)
            },
        ],
        release,
    );
    let first_type = declarations.canonical_type(Some("first"), "p.A").unwrap();
    let second_type = declarations.canonical_type(Some("second"), "p.A").unwrap();
    assert_ne!(first_type, second_type);
    assert_eq!(declarations.module_info("first"), Some(0));
    assert_eq!(declarations.module_info("second"), Some(1));
    assert_eq!(declarations.diagnostics().len(), 2);
    assert_eq!(declarations.diagnostics()[0].source, 3);
    assert_eq!(
        declarations.diagnostics()[1].kind,
        DiagnosticKind::PackageClashesWithType { ty: second_type }
    );
}

#[test]
fn infers_single_module_and_reports_module_layout_errors() {
    let release = JavaVersion::Java21;
    let module = parse("module example {}", release);
    let wrong_descriptor = parse("module other {}", release);
    let named = parse("package p; class Named {}", release);
    let unnamed = parse("class Unnamed {}", release);
    let declarations = enter(
        &[
            source("module-info.java", &module),
            source("Named.java", &named),
            source("Unnamed.java", &unnamed),
            source("Wrong.java", &wrong_descriptor),
            source("module-info.java", &module),
        ],
        release,
    );
    assert!(
        declarations
            .canonical_type(Some("example"), "p.Named")
            .is_some()
    );
    let kinds = declarations
        .diagnostics()
        .iter()
        .map(|d| &d.kind)
        .collect::<Vec<_>>();
    assert!(matches!(
        kinds.as_slice(),
        [
            DiagnosticKind::UnnamedPackageInNamedModule,
            DiagnosticKind::ModuleDeclarationFileName,
            DiagnosticKind::DuplicateModule { previous: 0 },
        ]
    ));
}

#[test]
fn enters_compact_class_and_member_binary_names_without_source_visibility() {
    let release = JavaVersion::Java25;
    let compact = parse("class Demo {} void main() {}", release);
    let declarations = enter(
        &[
            source("Demo.java", &compact),
            source("var.java", &compact),
            source("not-valid.java", &compact),
        ],
        release,
    );
    let demo = declarations.binary_type(None, "Demo").unwrap();
    let member = declarations.member_type(demo, "Demo").unwrap();
    assert_eq!(declarations.ty(member).binary_name, "Demo$Demo");
    assert_eq!(declarations.ty(member).canonical_name, "Demo.Demo");
    assert_eq!(declarations.canonical_type(None, "Demo"), None);
    assert_eq!(declarations.canonical_type(None, "Demo.Demo"), None);
    assert!(declarations.binary_type(None, "var").is_some());
    assert!(
        matches!(declarations.diagnostics(), [Diagnostic { source: 2, kind: DiagnosticKind::InvalidImplicitClassName { name }, .. }] if name == "not-valid")
    );
}
