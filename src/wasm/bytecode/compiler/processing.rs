//! Standard annotation processor contracts and the JDK's processor defaults.
use super::super::{
    annotation::Class as A,
    collections::Class as C,
    documents::{cast, nonnull},
};
use super::*;
use crate::java::classfile::{SYNCHRONIZED, VARARGS};
use Builtin::{Collections as J, Compiler as Api};
use W::*;
const E: BlockType = BlockType::Empty;
use crate::wasm::bytecode::Code;
#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Abstract(bool),
    New,
    Init,
    Initialized,
    Preview,
    Empty,
    Exception,
    Message(&'static str, bool),
    Union(bool),
    Supported(A),
}
impl Method {
    runtime_methods! {
    [pub(super) fn] class,name,descriptor=>Self;
           (Processor, "getSupportedOptions", "()Ljava/util/Set;") => Self::Abstract(false),
           (Processor, "getSupportedAnnotationTypes", "()Ljava/util/Set;") => Self::Abstract(false),
           (Processor, "getSupportedSourceVersion", "()Ljavax/lang/model/SourceVersion;") => Self::Abstract(false),
           (Processor, "init", "(Ljavax/annotation/processing/ProcessingEnvironment;)V") => Self::Abstract(false),
           (Processor, "process", "(Ljava/util/Set;Ljavax/annotation/processing/RoundEnvironment;)Z") => Self::Abstract(false),
           (Processor, "getCompletions", "(Ljavax/lang/model/element/Element;Ljavax/lang/model/element/AnnotationMirror;Ljavax/lang/model/element/ExecutableElement;Ljava/lang/String;)Ljava/lang/Iterable;") => Self::Abstract(false),
           (AbstractProcessor, "<init>", "()V") => Self::New,
           (AbstractProcessor, "getSupportedOptions", "()Ljava/util/Set;") => Self::Supported(A::SupportedOptions),
           (AbstractProcessor, "getSupportedAnnotationTypes", "()Ljava/util/Set;") => Self::Supported(A::SupportedAnnotationTypes),
           (AbstractProcessor, "getSupportedSourceVersion", "()Ljavax/lang/model/SourceVersion;") => Self::Supported(A::SupportedSourceVersion),
           (AbstractProcessor, "init", "(Ljavax/annotation/processing/ProcessingEnvironment;)V") => Self::Init,
           (AbstractProcessor, "process", "(Ljava/util/Set;Ljavax/annotation/processing/RoundEnvironment;)Z") => Self::Abstract(false),
           (AbstractProcessor, "getCompletions", "(Ljavax/lang/model/element/Element;Ljavax/lang/model/element/AnnotationMirror;Ljavax/lang/model/element/ExecutableElement;Ljava/lang/String;)Ljava/lang/Iterable;") => Self::Empty,
           (AbstractProcessor, "isInitialized", "()Z") => Self::Initialized,
           (ProcessingEnvironment, "getOptions", "()Ljava/util/Map;") => Self::Abstract(false),
           (ProcessingEnvironment, "getMessager", "()Ljavax/annotation/processing/Messager;") => Self::Abstract(false),
           (ProcessingEnvironment, "getFiler", "()Ljavax/annotation/processing/Filer;") => Self::Abstract(false),
           (ProcessingEnvironment, "getElementUtils", "()Ljavax/lang/model/util/Elements;") => Self::Abstract(false),
           (ProcessingEnvironment, "getTypeUtils", "()Ljavax/lang/model/util/Types;") => Self::Abstract(false),
           (ProcessingEnvironment, "getSourceVersion", "()Ljavax/lang/model/SourceVersion;") => Self::Abstract(false),
           (ProcessingEnvironment, "getLocale", "()Ljava/util/Locale;") => Self::Abstract(false),
           (ProcessingEnvironment, "isPreviewEnabled", "()Z") => Self::Preview,
           (Filer, "createSourceFile", "(Ljava/lang/CharSequence;[Ljavax/lang/model/element/Element;)Ljavax/tools/JavaFileObject;") => Self::Abstract(true),
           (Filer, "createClassFile", "(Ljava/lang/CharSequence;[Ljavax/lang/model/element/Element;)Ljavax/tools/JavaFileObject;") => Self::Abstract(true),
           (Filer, "createResource", "(Ljavax/tools/JavaFileManager$Location;Ljava/lang/CharSequence;Ljava/lang/CharSequence;[Ljavax/lang/model/element/Element;)Ljavax/tools/FileObject;") => Self::Abstract(true),
           (Filer, "getResource", "(Ljavax/tools/JavaFileManager$Location;Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Ljavax/tools/FileObject;") => Self::Abstract(false),
           (FilerException, "<init>", "(Ljava/lang/String;)V") => Self::Exception,
           (Messager, "printMessage", "(Ljavax/tools/Diagnostic$Kind;Ljava/lang/CharSequence;)V") => Self::Abstract(false),
           (Messager, "printMessage", "(Ljavax/tools/Diagnostic$Kind;Ljava/lang/CharSequence;Ljavax/lang/model/element/Element;)V") => Self::Abstract(false),
           (Messager, "printMessage", "(Ljavax/tools/Diagnostic$Kind;Ljava/lang/CharSequence;Ljavax/lang/model/element/Element;Ljavax/lang/model/element/AnnotationMirror;)V") => Self::Abstract(false),
           (Messager, "printMessage", "(Ljavax/tools/Diagnostic$Kind;Ljava/lang/CharSequence;Ljavax/lang/model/element/Element;Ljavax/lang/model/element/AnnotationMirror;Ljavax/lang/model/element/AnnotationValue;)V") => Self::Abstract(false),
           (Messager, "printError", "(Ljava/lang/CharSequence;)V") => Self::Message("ERROR", false),
           (Messager, "printError", "(Ljava/lang/CharSequence;Ljavax/lang/model/element/Element;)V") => Self::Message("ERROR", true),
           (Messager, "printWarning", "(Ljava/lang/CharSequence;)V") => Self::Message("WARNING", false),
           (Messager, "printWarning", "(Ljava/lang/CharSequence;Ljavax/lang/model/element/Element;)V") => Self::Message("WARNING", true),
           (Messager, "printNote", "(Ljava/lang/CharSequence;)V") => Self::Message("NOTE", false),
           (Messager, "printNote", "(Ljava/lang/CharSequence;Ljavax/lang/model/element/Element;)V") => Self::Message("NOTE", true),
           (RoundEnvironment, "processingOver", "()Z") => Self::Abstract(false),
           (RoundEnvironment, "errorRaised", "()Z") => Self::Abstract(false),
           (RoundEnvironment, "getRootElements", "()Ljava/util/Set;") => Self::Abstract(false),
           (RoundEnvironment, "getElementsAnnotatedWith", "(Ljavax/lang/model/element/TypeElement;)Ljava/util/Set;") => Self::Abstract(false),
           (RoundEnvironment, "getElementsAnnotatedWithAny", "([Ljavax/lang/model/element/TypeElement;)Ljava/util/Set;") => Self::Union(true),
           (RoundEnvironment, "getElementsAnnotatedWith", "(Ljava/lang/Class;)Ljava/util/Set;") => Self::Abstract(false),
           (RoundEnvironment, "getElementsAnnotatedWithAny", "(Ljava/util/Set;)Ljava/util/Set;") => Self::Union(false),
    }
    pub(super) fn since(self) -> u16 {
        match self {
            Self::Message(..) => 18,
            Self::Preview => 13,
            Self::Union(_) => 9,
            _ => 8,
        }
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Self::Abstract(varargs) => PUBLIC | ABSTRACT | if varargs { VARARGS } else { 0 },
            Self::Union(true) => PUBLIC | VARARGS,
            Self::New => PROTECTED,
            Self::Initialized => PROTECTED | SYNCHRONIZED,
            Self::Init => PUBLIC | SYNCHRONIZED,
            _ => PUBLIC,
        }
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        l: &mut Linker<R>,
        c: &mut Code,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract(_) => c.push(Unreachable),
            Self::New => {}
            Self::Exception => {
                let id = l.classes.load_builtin(Api(FilerException));
                let init = file_objects::constructor(
                    Builtin::IOException,
                    "(Ljava/lang/String;)V",
                    id,
                    l,
                )?;
                c.extend([LocalGet(0), LocalGet(1), Call(init)]);
            }
            Self::Preview => c.push(I32Const(0)),
            Self::Initialized => field(l.classes.load_builtin(Api(AbstractProcessor)), 1, 0, c),
            Self::Init => {
                let id = l.classes.load_builtin(Api(AbstractProcessor));
                field(id, 1, 0, c);
                c.push(If(E));
                fail(
                    Builtin::IllegalStateException,
                    "Cannot call init more than once.",
                    l,
                    c,
                );
                c.extend([End, LocalGet(1), RefIsNull, If(E)]);
                fail(
                    Builtin::NullPointerException,
                    "Tool provided null ProcessingEnvironment",
                    l,
                    c,
                );
                c.extend([
                    End,
                    LocalGet(0),
                    cast(id),
                    LocalGet(1),
                    StructSet {
                        struct_type_index: id,
                        field_index: 0,
                    },
                    LocalGet(0),
                    cast(id),
                    I32Const(1),
                    StructSet {
                        struct_type_index: id,
                        field_index: 1,
                    },
                ]);
            }
            Self::Empty => c.push(Call(static_call(
                J(C::Collections),
                "emptyList",
                "()Ljava/util/List;",
                l,
            )?)),
            Self::Message(kind, element) => {
                let value = l.object_constant(Api(DiagnosticKind), kind);
                c.extend([
                    Call(l.initialize(value.owner)),
                    LocalGet(0),
                    GlobalGet(value.index),
                    LocalGet(1),
                ]);
                let desc = if element {
                    c.push(LocalGet(2));
                    "(Ljavax/tools/Diagnostic$Kind;Ljava/lang/CharSequence;Ljavax/lang/model/element/Element;)V"
                } else {
                    "(Ljavax/tools/Diagnostic$Kind;Ljava/lang/CharSequence;)V"
                };
                c.push(Call(virtual_call(Api(Messager), "printMessage", desc, l)?));
            }
            Self::Union(array) => return union(array, l, c),
            Self::Supported(annotation) => return supported(annotation, l, c),
        }
        Ok(vec![])
    }
}
fn fail<R: Read + Seek>(kind: Builtin, text: &str, l: &mut Linker<R>, c: &mut Code) {
    exceptions::throw_new_with_message(l.exception(kind), Call(concat::word(text, l)), c);
}
fn set<R: Read + Seek>(slot: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let kind = J(C::LinkedHashSet);
    c.extend([
        StructNewDefault(l.builtin_instance(kind)),
        LocalTee(slot),
        Call(file_objects::constructor(kind, "()V", OBJECT, l)?),
    ]);
    Ok(())
}
fn finish<R: Read + Seek>(slot: u32, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    c.extend([
        LocalGet(slot),
        Call(static_call(
            J(C::Collections),
            "unmodifiableSet",
            "(Ljava/util/Set;)Ljava/util/Set;",
            l,
        )?),
    ]);
    Ok(())
}
fn array_loop<R: Read + Seek>(
    source: u32,
    index: u32,
    l: &mut Linker<R>,
    c: &mut Code,
) -> Result<()> {
    l.classes.load("[Ljava/lang/Object;")?;
    let array = l
        .classes
        .reference_array()
        .expect("reference array storage");
    c.extend([
        Block(E),
        Loop(E),
        LocalGet(index),
        LocalGet(source),
        cast(array),
        ArrayLen,
        I32GeU,
        BrIf(1),
        LocalGet(source),
        cast(array),
        LocalGet(index),
        ArrayGet(array),
        LocalGet(index),
        I32Const(1),
        I32Add,
        LocalSet(index),
    ]);
    Ok(())
}
fn union<R: Read + Seek>(array: bool, l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    nonnull(1, l, c);
    set(2, l, c)?;
    let iter = task::Iteration::new(l)?;
    let desc = if array {
        array_loop(1, 3, l, c)?;
        "(Ljavax/lang/model/element/TypeElement;)Ljava/util/Set;"
    } else {
        iter.begin(1, 3, c);
        "(Ljava/lang/Class;)Ljava/util/Set;"
    };
    c.extend([
        LocalSet(4),
        LocalGet(2),
        LocalGet(0),
        LocalGet(4),
        Call(virtual_call(
            Api(RoundEnvironment),
            "getElementsAnnotatedWith",
            desc,
            l,
        )?),
        Call(virtual_call(
            J(C::LinkedHashSet),
            "addAll",
            "(Ljava/util/Collection;)Z",
            l,
        )?),
        Drop,
    ]);
    if array {
        c.extend([Br(0), End, End]);
    } else {
        iter.finish(c);
    }
    finish(2, l, c)?;
    Ok(vec![
        PAYLOAD,
        if array { ValType::I32 } else { PAYLOAD },
        PAYLOAD,
    ])
}
// Diagnostics go through the processor's own environment. Before init there
// is no Messager, so metadata can be queried without side effects.
fn warning<R: Read + Seek>(a: A, duplicate: bool, l: &mut Linker<R>, c: &mut Code) -> Result<()> {
    let processor = l.classes.load_builtin(Api(AbstractProcessor));
    field(processor, 1, 0, c);
    c.push(If(E));
    let kind = l.object_constant(Api(DiagnosticKind), "WARNING");
    field(processor, 0, 0, c);
    c.extend([
        Call(virtual_call(
            Api(ProcessingEnvironment),
            "getMessager",
            "()Ljavax/annotation/processing/Messager;",
            l,
        )?),
        Call(l.initialize(kind.owner)),
        GlobalGet(kind.index),
    ]);
    let annotation = a.name().rsplit('/').next().unwrap();
    let suffix = if duplicate {
        let label = if a == A::SupportedOptions {
            "option value"
        } else {
            "annotation interface"
        };
        c.extend([
            Call(concat::word(&format!("Duplicate {label} ``"), l)),
            LocalGet(4),
            Call(concat::word("'' for processor ", l)),
        ]);
        format!(" in its @{annotation}annotation.")
    } else {
        c.push(Call(concat::word(
            &format!("No {annotation} annotation found on "),
            l,
        )));
        if a == A::SupportedSourceVersion {
            ", returning RELEASE_6.".into()
        } else {
            ", returning an empty set.".into()
        }
    };
    c.extend([
        LocalGet(0),
        Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        Call(virtual_call(
            Builtin::Class,
            "getName",
            "()Ljava/lang/String;",
            l,
        )?),
        Call(concat::word(&suffix, l)),
        Call(l.concatenate_strings(if duplicate { 5 } else { 3 })),
        Call(virtual_call(
            Api(Messager),
            "printMessage",
            "(Ljavax/tools/Diagnostic$Kind;Ljava/lang/CharSequence;)V",
            l,
        )?),
        End,
    ]);
    Ok(())
}

fn supported<R: Read + Seek>(a: A, l: &mut Linker<R>, c: &mut Code) -> Result<Vec<ValType>> {
    let annotation = Builtin::Annotation(a);
    let id = l.classes.load_builtin(annotation);
    c.extend([
        LocalGet(0),
        Call(virtual_call(
            Builtin::Object,
            "getClass",
            "()Ljava/lang/Class;",
            l,
        )?),
        Call(l.class_mirror(id).1),
        Call(virtual_call(
            Builtin::Class,
            "getAnnotation",
            "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;",
            l,
        )?),
        LocalTee(1),
        RefIsNull,
        If(E),
    ]);
    if a != A::SupportedOptions {
        warning(a, false, l, c)?;
    }
    if a == A::SupportedSourceVersion {
        let fallback = l.object_constant(Api(SourceVersion), "RELEASE_6");
        c.extend([
            Call(l.initialize(fallback.owner)),
            GlobalGet(fallback.index),
            Return,
            End,
            LocalGet(1),
            Call(virtual_call(
                annotation,
                "value",
                "()Ljavax/lang/model/SourceVersion;",
                l,
            )?),
        ]);
        return Ok(vec![PAYLOAD]);
    }
    c.extend([
        Call(static_call(
            J(C::Collections),
            "emptySet",
            "()Ljava/util/Set;",
            l,
        )?),
        Return,
        End,
        LocalGet(1),
        Call(virtual_call(
            annotation,
            "value",
            "()[Ljava/lang/String;",
            l,
        )?),
        LocalSet(1),
    ]);
    set(2, l, c)?;
    let strip = a == A::SupportedAnnotationTypes && l.classes.target_release() >= 9;
    if strip {
        let processor = l.classes.load_builtin(Api(AbstractProcessor));
        field(processor, 1, 0, c);
        c.push(If(E));
        field(processor, 0, 0, c);
        c.extend([
            Call(virtual_call(
                Api(ProcessingEnvironment),
                "getSourceVersion",
                "()Ljavax/lang/model/SourceVersion;",
                l,
            )?),
            Call(virtual_call(Builtin::Enum, "ordinal", "()I", l)?),
            I32Const(8),
            I32LeS,
            LocalSet(5),
            End,
        ]);
    }
    array_loop(1, 3, l, c)?;
    c.push(LocalSet(4));
    if strip {
        c.extend([
            LocalGet(5),
            If(E),
            LocalGet(4),
            I32Const(47),
            Call(virtual_call(Builtin::String, "indexOf", "(I)I", l)?),
            LocalTee(6),
            I32Const(0),
            I32GeS,
            If(E),
            LocalGet(4),
            LocalGet(6),
            I32Const(1),
            I32Add,
            Call(virtual_call(
                Builtin::String,
                "substring",
                "(I)Ljava/lang/String;",
                l,
            )?),
            LocalSet(4),
            End,
            End,
        ]);
    }
    c.extend([
        LocalGet(2),
        LocalGet(4),
        Call(virtual_call(
            J(C::LinkedHashSet),
            "add",
            "(Ljava/lang/Object;)Z",
            l,
        )?),
        I32Eqz,
    ]);
    if strip {
        // Distinct module-qualified names can intentionally collapse to the
        // same name when compiling against a pre-module source version.
        c.extend([
            LocalGet(5),
            I32Eqz,
            LocalGet(6),
            I32Const(0),
            I32LtS,
            I32Or,
            I32And,
        ]);
    }
    c.push(If(E));
    warning(a, true, l, c)?;
    c.extend([End, Br(0), End, End]);
    finish(2, l, c)?;
    Ok(vec![
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
        PAYLOAD,
        ValType::I32,
        ValType::I32,
    ])
}
