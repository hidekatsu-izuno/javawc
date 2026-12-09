use super::*;
use crate::java::{
    JavaVersion,
    compiler::{
        classpath::ClassPath,
        enter::{Source, enter},
        syntax::{self, parse_compilation_unit},
        tokenize,
    },
};

fn parsed(source: &str) -> syntax::CompilationUnit {
    let units: Vec<_> = source.encode_utf16().collect();
    parse_compilation_unit(&tokenize(&units, JavaVersion::Java25)).unwrap()
}

fn source<'a>(file_name: &'a str, tree: &'a syntax::CompilationUnit) -> Source<'a> {
    Source {
        file_name,
        module: None,
        tree,
    }
}

fn new(class: Class) -> ConstructorCall {
    ConstructorCall::New {
        class,
        enclosing: None,
        static_context: false,
    }
}

#[test]
fn resolves_defaults_same_class_overloads_and_super_calls() {
    let base = parsed(
        "package p; public class Base { protected Base(long n) {} private Base(byte n) {} }",
    );
    let child = parsed(
        "package q; public class Child extends p.Base { public Child() { this(1); } public Child(int n) { super(n); } }",
    );
    let default = parsed("package q; public class Default {}");
    let sources = [
        source("Base.java", &base),
        source("Child.java", &child),
        source("Default.java", &default),
    ];
    let declarations = enter(&sources, JavaVersion::Java25);
    let classpath = ClassPath::default();
    let resolver = Resolver::new(&sources, &declarations, &classpath);
    let child = declarations.canonical_type(None, "q.Child").unwrap();
    let base = Class::Source(declarations.canonical_type(None, "p.Base").unwrap());
    let default = Class::Source(declarations.canonical_type(None, "q.Default").unwrap());
    let argument = &[ArgumentType::Descriptor("I")];
    let outer = resolver
        .resolve_constructor(child, new(default), &[])
        .unwrap();
    assert_eq!(outer.descriptor, "()V");
    assert_eq!(outer.access, PUBLIC);
    assert_eq!(
        resolver
            .resolve_constructor(child, ConstructorCall::This, argument)
            .unwrap()
            .descriptor,
        "(I)V"
    );
    let parent = resolver
        .resolve_constructor(child, ConstructorCall::Super { enclosing: None }, argument)
        .unwrap();
    assert_eq!(parent.constructor.declaring_class, base);
    assert_eq!(parent.descriptor, "(J)V");
    assert_eq!(
        parent.argument_conversions,
        [InvocationConversion::WidenPrimitive]
    );
    assert_eq!(
        resolver.resolve_constructor(child, new(base), argument),
        Err(ConstructorLookupError::NoAccessibleConstructor(base))
    );
}

#[test]
fn handles_explicit_and_implicit_enclosing_constructor_instances() {
    let outer = parsed(
        "package p; public class Outer { public class Member { public Member() { this(1); } public Member(int n) {} } public class Child extends Member { public Child() { super(); } } }",
    );
    let app = parsed(
        "package q; public class App extends p.Outer.Member { public App(p.Outer o) { o.super(1); } }",
    );
    let sources = [source("Outer.java", &outer), source("App.java", &app)];
    let declarations = enter(&sources, JavaVersion::Java25);
    let classpath = ClassPath::default();
    let resolver = Resolver::new(&sources, &declarations, &classpath);
    let outer = declarations.canonical_type(None, "p.Outer").unwrap();
    let member = declarations.member_type(outer, "Member").unwrap();
    let child = declarations.member_type(outer, "Child").unwrap();
    let app = declarations.canonical_type(None, "q.App").unwrap();
    let no_args = resolver
        .resolve_constructor(outer, new(Class::Source(member)), &[])
        .unwrap();
    assert_eq!(no_args.descriptor, "(Lp/Outer;)V");
    assert_eq!(
        no_args.enclosing_instance,
        Some(EnclosingInstance::Lexical(outer))
    );
    let this = resolver
        .resolve_constructor(
            member,
            ConstructorCall::This,
            &[ArgumentType::Descriptor("I")],
        )
        .unwrap();
    assert_eq!(this.descriptor, "(Lp/Outer;I)V");
    assert_eq!(
        this.enclosing_instance,
        Some(EnclosingInstance::ConstructorParameter(outer))
    );
    assert_eq!(
        resolver
            .resolve_constructor(child, ConstructorCall::Super { enclosing: None }, &[])
            .unwrap()
            .enclosing_instance,
        Some(EnclosingInstance::ConstructorParameter(outer))
    );
    let explicit = resolver
        .resolve_constructor(
            app,
            ConstructorCall::Super {
                enclosing: Some(Class::Source(outer)),
            },
            &[ArgumentType::Descriptor("I")],
        )
        .unwrap();
    assert_eq!(explicit.descriptor, "(Lp/Outer;I)V");
    assert_eq!(
        explicit.enclosing_instance,
        Some(EnclosingInstance::Explicit(Class::Source(outer)))
    );
    assert_eq!(
        resolver.resolve_constructor(
            outer,
            ConstructorCall::New {
                class: Class::Source(member),
                enclosing: None,
                static_context: true,
            },
            &[]
        ),
        Err(ConstructorLookupError::MissingEnclosingInstance {
            required: Class::Source(outer)
        })
    );
}

#[test]
fn record_canonical_constructors_and_enum_prefixes_participate_at_source_arity() {
    let tree = parsed(
        "record Choice(int value) { Choice() { this(0); } } record Compact(int... values) { Compact { } } enum Mode { ON(1); Mode(int value) {} } class Example {}",
    );
    let sources = [source("Example.java", &tree)];
    let declarations = enter(&sources, JavaVersion::Java25);
    let classpath = ClassPath::default();
    let resolver = Resolver::new(&sources, &declarations, &classpath);
    let example = declarations.canonical_type(None, "Example").unwrap();
    let choice = Class::Source(declarations.canonical_type(None, "Choice").unwrap());
    let compact = Class::Source(declarations.canonical_type(None, "Compact").unwrap());
    let mode = declarations.canonical_type(None, "Mode").unwrap();
    let argument = ArgumentType::Descriptor("I");
    assert_eq!(
        resolver
            .resolve_constructor(example, new(choice), &[])
            .unwrap()
            .descriptor,
        "()V"
    );
    assert_eq!(
        resolver
            .resolve_constructor(example, new(choice), &[argument])
            .unwrap()
            .descriptor,
        "(I)V"
    );
    let variable = resolver
        .resolve_constructor(example, new(compact), &[argument, argument])
        .unwrap();
    assert_eq!(variable.descriptor, "([I)V");
    assert_eq!(variable.phase, InvocationPhase::VariableArity);
    let constant = resolver
        .resolve_constructor(mode, ConstructorCall::EnumConstant, &[argument])
        .unwrap();
    assert_eq!(constant.descriptor, "(Ljava/lang/String;II)V");
    assert!(constant.enum_parameters);
    assert_eq!(
        constant.argument_conversions,
        [InvocationConversion::Identity]
    );
    assert_eq!(
        resolver.resolve_constructor(example, new(Class::Source(mode)), &[argument]),
        Err(ConstructorLookupError::NotInstantiable(Class::Source(mode)))
    );
}
