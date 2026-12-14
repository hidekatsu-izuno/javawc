//! Visitor dispatch over application and compiler model objects.
use super::super::{boxing::Primitive, collections, documents::cast, language};
use super::*;
use Builtin::Compiler as Api;
const NIL: W<'static> = W::RefNull(NULL_REF);
const MODEL_FIELD: u32 = exceptions::THROWABLE_FIELDS.len() as u32;

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Constructor,
    Init,
    Abstract(u16),
    Visit(bool),
    VisitDefault,
    Forward(u16),
    Default,
    Action,
    Variable,
    Boxed(u8),
    Throw,
    Entity,
    Exception,
    Mirrors(bool),
    MirrorField(u32),
    Unknown,
    Argument,
    EmptyList(u16),
    Unnamed,
    ScanAll,
    Scan,
    ScanOne,
    Children(bool, bool, bool),
    Kind(&'static str, &'static str),
    Filter(Class, &'static [&'static str], bool),
}

impl Method {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (ModuleElement, "getDirectives", "()Ljava/util/List;") => Self::Abstract(9),
        (Directive, "getKind", "()Ljavax/lang/model/element/ModuleElement$DirectiveKind;") => Self::Abstract(9),
        (Directive, "accept", "(Ljavax/lang/model/element/ModuleElement$DirectiveVisitor;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(9),
        (DirectiveVisitor, "visit", "(Ljavax/lang/model/element/ModuleElement$Directive;)Ljava/lang/Object;") => Self::Visit(false),
        (DirectiveVisitor, "visit", "(Ljavax/lang/model/element/ModuleElement$Directive;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Visit(true),
        (DirectiveVisitor, "visitUnknown", "(Ljavax/lang/model/element/ModuleElement$Directive;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Throw,
        (UnknownDirectiveException, "<init>", "(Ljavax/lang/model/element/ModuleElement$Directive;Ljava/lang/Object;)V") => Self::Exception,
        (UnknownDirectiveException, "getUnknownDirective", "()Ljavax/lang/model/element/ModuleElement$Directive;") => Self::Unknown,
        (UnknownDirectiveException, "getArgument", "()Ljava/lang/Object;") => Self::Argument,
        (ExportsDirective | OpensDirective, "getPackage", "()Ljavax/lang/model/element/PackageElement;") => Self::Abstract(9),
        (ExportsDirective | OpensDirective, "getTargetModules", "()Ljava/util/List;") => Self::Abstract(9),
        (ProvidesDirective | UsesDirective, "getService", "()Ljavax/lang/model/element/TypeElement;") => Self::Abstract(9),
        (ProvidesDirective, "getImplementations", "()Ljava/util/List;") => Self::Abstract(9),
        (RequiresDirective, "isStatic" | "isTransitive", "()Z") => Self::Abstract(9),
        (RequiresDirective, "getDependency", "()Ljavax/lang/model/element/ModuleElement;") => Self::Abstract(9),
        (DirectiveVisitor, "visitExports", "(Ljavax/lang/model/element/ModuleElement$ExportsDirective;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(9),
        (ElementFilter, "exportsIn", "(Ljava/lang/Iterable;)Ljava/util/List;") => Self::Filter(ExportsDirective, &["EXPORTS"], false),
        (DirectiveVisitor, "visitOpens", "(Ljavax/lang/model/element/ModuleElement$OpensDirective;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(9),
        (ElementFilter, "opensIn", "(Ljava/lang/Iterable;)Ljava/util/List;") => Self::Filter(OpensDirective, &["OPENS"], false),
        (DirectiveVisitor, "visitProvides", "(Ljavax/lang/model/element/ModuleElement$ProvidesDirective;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(9),
        (ElementFilter, "providesIn", "(Ljava/lang/Iterable;)Ljava/util/List;") => Self::Filter(ProvidesDirective, &["PROVIDES"], false),
        (DirectiveVisitor, "visitRequires", "(Ljavax/lang/model/element/ModuleElement$RequiresDirective;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(9),
        (ElementFilter, "requiresIn", "(Ljava/lang/Iterable;)Ljava/util/List;") => Self::Filter(RequiresDirective, &["REQUIRES"], false),
        (DirectiveVisitor, "visitUses", "(Ljavax/lang/model/element/ModuleElement$UsesDirective;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(9),
        (ElementFilter, "usesIn", "(Ljava/lang/Iterable;)Ljava/util/List;") => Self::Filter(UsesDirective, &["USES"], false),
        (ElementKindVisitor14 | ElementKindVisitor6 | ElementKindVisitor7 | ElementKindVisitor8 | ElementKindVisitor9 | ElementKindVisitorPreview | ElementScanner14 | ElementScanner6 | ElementScanner7 | ElementScanner8 | ElementScanner9 | ElementScannerPreview | TypeKindVisitor14 | TypeKindVisitor6 | TypeKindVisitor7 | TypeKindVisitor8 | TypeKindVisitor9 | TypeKindVisitorPreview, "<init>", "()V") => Self::Constructor,
        (ElementKindVisitor14 | ElementKindVisitor6 | ElementKindVisitor7 | ElementKindVisitor8 | ElementKindVisitor9 | ElementKindVisitorPreview | ElementScanner14 | ElementScanner6 | ElementScanner7 | ElementScanner8 | ElementScanner9 | ElementScannerPreview | TypeKindVisitor14 | TypeKindVisitor6 | TypeKindVisitor7 | TypeKindVisitor8 | TypeKindVisitor9 | TypeKindVisitorPreview, "<init>", "(Ljava/lang/Object;)V") => Self::Init,
        (ElementKindVisitor14, "visitRecordComponent", "(Ljavax/lang/model/element/RecordComponentElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementKindVisitor14, "visitTypeAsRecord", "(Ljavax/lang/model/element/TypeElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementKindVisitor14, "visitVariableAsBindingVariable", "(Ljavax/lang/model/element/VariableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementKindVisitor6, "visitPackage", "(Ljavax/lang/model/element/PackageElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementKindVisitor6, "visitType", "(Ljavax/lang/model/element/TypeElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Kind("visitType", "(Ljavax/lang/model/element/TypeElement;Ljava/lang/Object;)Ljava/lang/Object;"),
        (ElementKindVisitor6, "visitTypeAsAnnotationType", "(Ljavax/lang/model/element/TypeElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementKindVisitor6, "visitTypeAsClass", "(Ljavax/lang/model/element/TypeElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementKindVisitor6, "visitTypeAsEnum", "(Ljavax/lang/model/element/TypeElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementKindVisitor6, "visitTypeAsInterface", "(Ljavax/lang/model/element/TypeElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementKindVisitor6, "visitTypeAsRecord", "(Ljavax/lang/model/element/TypeElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Forward(16),
        (ElementKindVisitor6, "visitVariable", "(Ljavax/lang/model/element/VariableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Kind("visitVariable", "(Ljavax/lang/model/element/VariableElement;Ljava/lang/Object;)Ljava/lang/Object;"),
        (ElementKindVisitor6, "visitVariableAsEnumConstant", "(Ljavax/lang/model/element/VariableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementKindVisitor6, "visitVariableAsExceptionParameter", "(Ljavax/lang/model/element/VariableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementKindVisitor6, "visitVariableAsField", "(Ljavax/lang/model/element/VariableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementKindVisitor6, "visitVariableAsLocalVariable", "(Ljavax/lang/model/element/VariableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementKindVisitor6, "visitVariableAsParameter", "(Ljavax/lang/model/element/VariableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementKindVisitor6, "visitVariableAsResourceVariable", "(Ljavax/lang/model/element/VariableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Forward(8),
        (ElementKindVisitor6, "visitVariableAsBindingVariable", "(Ljavax/lang/model/element/VariableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Forward(16),
        (ElementKindVisitor6, "visitExecutable", "(Ljavax/lang/model/element/ExecutableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Kind("visitExecutable", "(Ljavax/lang/model/element/ExecutableElement;Ljava/lang/Object;)Ljava/lang/Object;"),
        (ElementKindVisitor6, "visitExecutableAsConstructor", "(Ljavax/lang/model/element/ExecutableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementKindVisitor6, "visitExecutableAsInstanceInit", "(Ljavax/lang/model/element/ExecutableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementKindVisitor6, "visitExecutableAsMethod", "(Ljavax/lang/model/element/ExecutableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementKindVisitor6, "visitExecutableAsStaticInit", "(Ljavax/lang/model/element/ExecutableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementKindVisitor6, "visitTypeParameter", "(Ljavax/lang/model/element/TypeParameterElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementKindVisitor7, "visitVariableAsResourceVariable", "(Ljavax/lang/model/element/VariableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementKindVisitor9, "visitModule", "(Ljavax/lang/model/element/ModuleElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementScanner14, "visitType", "(Ljavax/lang/model/element/TypeElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Children(false, true, false),
        (ElementScanner14, "visitExecutable", "(Ljavax/lang/model/element/ExecutableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Children(true, true, false),
        (ElementScanner14, "visitRecordComponent", "(Ljavax/lang/model/element/RecordComponentElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Children(false, false, false),
        (ElementScanner6, "scan", "(Ljava/lang/Iterable;Ljava/lang/Object;)Ljava/lang/Object;") => Self::ScanAll,
        (ElementScanner6, "scan", "(Ljavax/lang/model/element/Element;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Scan,
        (ElementScanner6, "scan", "(Ljavax/lang/model/element/Element;)Ljava/lang/Object;") => Self::ScanOne,
        (ElementScanner6, "visitPackage", "(Ljavax/lang/model/element/PackageElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Children(false, false, false),
        (ElementScanner6, "visitType", "(Ljavax/lang/model/element/TypeElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Children(false, false, false),
        (ElementScanner6, "visitVariable", "(Ljavax/lang/model/element/VariableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Children(false, false, true),
        (ElementScanner6, "visitExecutable", "(Ljavax/lang/model/element/ExecutableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Children(true, false, false),
        (ElementScanner6, "visitTypeParameter", "(Ljavax/lang/model/element/TypeParameterElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Children(false, false, false),
        (ElementScanner6, "visitRecordComponent", "(Ljavax/lang/model/element/RecordComponentElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Forward(16),
        (ElementScanner7, "visitVariable", "(Ljavax/lang/model/element/VariableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Children(false, false, false),
        (ElementScanner9, "visitModule", "(Ljavax/lang/model/element/ModuleElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Children(false, false, false),
        (TypeKindVisitor6, "visitPrimitive", "(Ljavax/lang/model/type/PrimitiveType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Kind("visitPrimitive", "(Ljavax/lang/model/type/PrimitiveType;Ljava/lang/Object;)Ljava/lang/Object;"),
        (TypeKindVisitor6, "visitPrimitiveAsBoolean", "(Ljavax/lang/model/type/PrimitiveType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (TypeKindVisitor6, "visitPrimitiveAsByte", "(Ljavax/lang/model/type/PrimitiveType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (TypeKindVisitor6, "visitPrimitiveAsShort", "(Ljavax/lang/model/type/PrimitiveType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (TypeKindVisitor6, "visitPrimitiveAsInt", "(Ljavax/lang/model/type/PrimitiveType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (TypeKindVisitor6, "visitPrimitiveAsLong", "(Ljavax/lang/model/type/PrimitiveType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (TypeKindVisitor6, "visitPrimitiveAsChar", "(Ljavax/lang/model/type/PrimitiveType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (TypeKindVisitor6, "visitPrimitiveAsFloat", "(Ljavax/lang/model/type/PrimitiveType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (TypeKindVisitor6, "visitPrimitiveAsDouble", "(Ljavax/lang/model/type/PrimitiveType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (TypeKindVisitor6, "visitNoType", "(Ljavax/lang/model/type/NoType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Kind("visitNoType", "(Ljavax/lang/model/type/NoType;Ljava/lang/Object;)Ljava/lang/Object;"),
        (TypeKindVisitor6, "visitNoTypeAsVoid", "(Ljavax/lang/model/type/NoType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (TypeKindVisitor6, "visitNoTypeAsPackage", "(Ljavax/lang/model/type/NoType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (TypeKindVisitor6, "visitNoTypeAsModule", "(Ljavax/lang/model/type/NoType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Forward(9),
        (TypeKindVisitor6, "visitNoTypeAsNone", "(Ljavax/lang/model/type/NoType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (TypeKindVisitor7, "visitUnion", "(Ljavax/lang/model/type/UnionType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (TypeKindVisitor8, "visitIntersection", "(Ljavax/lang/model/type/IntersectionType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (TypeKindVisitor9, "visitNoTypeAsModule", "(Ljavax/lang/model/type/NoType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (ElementFilter, "fieldsIn", "(Ljava/lang/Iterable;)Ljava/util/List;") => Self::Filter(VariableElement, &["FIELD", "ENUM_CONSTANT"], false),
        (ElementFilter, "fieldsIn", "(Ljava/util/Set;)Ljava/util/Set;") => Self::Filter(VariableElement, &["FIELD", "ENUM_CONSTANT"], true),
        (ElementFilter, "constructorsIn", "(Ljava/lang/Iterable;)Ljava/util/List;") => Self::Filter(ExecutableElement, &["CONSTRUCTOR"], false),
        (ElementFilter, "constructorsIn", "(Ljava/util/Set;)Ljava/util/Set;") => Self::Filter(ExecutableElement, &["CONSTRUCTOR"], true),
        (ElementFilter, "methodsIn", "(Ljava/lang/Iterable;)Ljava/util/List;") => Self::Filter(ExecutableElement, &["METHOD"], false),
        (ElementFilter, "methodsIn", "(Ljava/util/Set;)Ljava/util/Set;") => Self::Filter(ExecutableElement, &["METHOD"], true),
        (ElementFilter, "typesIn", "(Ljava/lang/Iterable;)Ljava/util/List;") => Self::Filter(TypeElement, &["CLASS", "ENUM", "ANNOTATION_TYPE", "INTERFACE", "RECORD"], false),
        (ElementFilter, "typesIn", "(Ljava/util/Set;)Ljava/util/Set;") => Self::Filter(TypeElement, &["CLASS", "ENUM", "ANNOTATION_TYPE", "INTERFACE", "RECORD"], true),
        (ElementFilter, "packagesIn", "(Ljava/lang/Iterable;)Ljava/util/List;") => Self::Filter(PackageElement, &["PACKAGE"], false),
        (ElementFilter, "packagesIn", "(Ljava/util/Set;)Ljava/util/Set;") => Self::Filter(PackageElement, &["PACKAGE"], true),
        (ElementFilter, "modulesIn", "(Ljava/lang/Iterable;)Ljava/util/List;") => Self::Filter(ModuleElement, &["MODULE"], false),
        (ElementFilter, "modulesIn", "(Ljava/util/Set;)Ljava/util/Set;") => Self::Filter(ModuleElement, &["MODULE"], true),
        (ElementFilter, "recordComponentsIn", "(Ljava/lang/Iterable;)Ljava/util/List;") => Self::Filter(RecordComponentElement, &["RECORD_COMPONENT"], false),
        (ElementFilter, "recordComponentsIn", "(Ljava/util/Set;)Ljava/util/Set;") => Self::Filter(RecordComponentElement, &["RECORD_COMPONENT"], true),
        (AbstractAnnotationValueVisitor14 | AbstractAnnotationValueVisitor6 | AbstractAnnotationValueVisitor7 | AbstractAnnotationValueVisitor8 | AbstractAnnotationValueVisitor9 | AbstractAnnotationValueVisitorPreview | AbstractElementVisitor14 | AbstractElementVisitor6 | AbstractElementVisitor7 | AbstractElementVisitor8 | AbstractElementVisitor9 | AbstractElementVisitorPreview | AbstractTypeVisitor14 | AbstractTypeVisitor6 | AbstractTypeVisitor7 | AbstractTypeVisitor8 | AbstractTypeVisitor9 | AbstractTypeVisitorPreview | SimpleAnnotationValueVisitor14 | SimpleAnnotationValueVisitor6 | SimpleAnnotationValueVisitor7 | SimpleAnnotationValueVisitor8 | SimpleAnnotationValueVisitor9 | SimpleAnnotationValueVisitorPreview | SimpleElementVisitor14 | SimpleElementVisitor6 | SimpleElementVisitor7 | SimpleElementVisitor8 | SimpleElementVisitor9 | SimpleElementVisitorPreview | SimpleTypeVisitor14 | SimpleTypeVisitor6 | SimpleTypeVisitor7 | SimpleTypeVisitor8 | SimpleTypeVisitor9 | SimpleTypeVisitorPreview, "<init>", "()V") => Self::Constructor,
        (AbstractAnnotationValueVisitor6, "visit", "(Ljavax/lang/model/element/AnnotationValue;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Visit(true),
        (AbstractAnnotationValueVisitor6, "visit", "(Ljavax/lang/model/element/AnnotationValue;)Ljava/lang/Object;") => Self::Visit(false),
        (AbstractAnnotationValueVisitor6, "visitUnknown", "(Ljavax/lang/model/element/AnnotationValue;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Throw,
        (AbstractElementVisitor14, "visitRecordComponent", "(Ljavax/lang/model/element/RecordComponentElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(16),
        (AbstractElementVisitor6, "visit", "(Ljavax/lang/model/element/Element;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Visit(true),
        (AbstractElementVisitor6, "visit", "(Ljavax/lang/model/element/Element;)Ljava/lang/Object;") => Self::Visit(false),
        (AbstractElementVisitor6, "visitUnknown", "(Ljavax/lang/model/element/Element;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Throw,
        (AbstractElementVisitor6 | ElementVisitor, "visitModule", "(Ljavax/lang/model/element/ModuleElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Forward(9),
        (AbstractElementVisitor6 | ElementVisitor, "visitRecordComponent", "(Ljavax/lang/model/element/RecordComponentElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Forward(16),
        (AbstractElementVisitor9, "visitModule", "(Ljavax/lang/model/element/ModuleElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(9),
        (AbstractTypeVisitor6, "visit", "(Ljavax/lang/model/type/TypeMirror;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Visit(true),
        (AbstractTypeVisitor6, "visit", "(Ljavax/lang/model/type/TypeMirror;)Ljava/lang/Object;") => Self::Visit(false),
        (AbstractTypeVisitor6, "visitUnion", "(Ljavax/lang/model/type/UnionType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Forward(8),
        (AbstractTypeVisitor6, "visitIntersection", "(Ljavax/lang/model/type/IntersectionType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Forward(8),
        (AbstractTypeVisitor6, "visitUnknown", "(Ljavax/lang/model/type/TypeMirror;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Throw,
        (AbstractTypeVisitor7 | TypeVisitor, "visitUnion", "(Ljavax/lang/model/type/UnionType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (AbstractTypeVisitor8 | TypeVisitor, "visitIntersection", "(Ljavax/lang/model/type/IntersectionType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (SimpleAnnotationValueVisitor14 | SimpleAnnotationValueVisitor6 | SimpleAnnotationValueVisitor7 | SimpleAnnotationValueVisitor8 | SimpleAnnotationValueVisitor9 | SimpleAnnotationValueVisitorPreview | SimpleElementVisitor14 | SimpleElementVisitor6 | SimpleElementVisitor7 | SimpleElementVisitor8 | SimpleElementVisitor9 | SimpleElementVisitorPreview | SimpleTypeVisitor14 | SimpleTypeVisitor6 | SimpleTypeVisitor7 | SimpleTypeVisitor8 | SimpleTypeVisitor9 | SimpleTypeVisitorPreview, "<init>", "(Ljava/lang/Object;)V") => Self::Init,
        (SimpleAnnotationValueVisitor6, "defaultAction", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Default,
        (SimpleAnnotationValueVisitor6, "visitBoolean", "(ZLjava/lang/Object;)Ljava/lang/Object;") => Self::Boxed(b'Z'),
        (SimpleAnnotationValueVisitor6, "visitByte", "(BLjava/lang/Object;)Ljava/lang/Object;") => Self::Boxed(b'B'),
        (SimpleAnnotationValueVisitor6, "visitChar", "(CLjava/lang/Object;)Ljava/lang/Object;") => Self::Boxed(b'C'),
        (SimpleAnnotationValueVisitor6, "visitDouble", "(DLjava/lang/Object;)Ljava/lang/Object;") => Self::Boxed(b'D'),
        (SimpleAnnotationValueVisitor6, "visitFloat", "(FLjava/lang/Object;)Ljava/lang/Object;") => Self::Boxed(b'F'),
        (SimpleAnnotationValueVisitor6, "visitInt", "(ILjava/lang/Object;)Ljava/lang/Object;") => Self::Boxed(b'I'),
        (SimpleAnnotationValueVisitor6, "visitLong", "(JLjava/lang/Object;)Ljava/lang/Object;") => Self::Boxed(b'J'),
        (SimpleAnnotationValueVisitor6, "visitShort", "(SLjava/lang/Object;)Ljava/lang/Object;") => Self::Boxed(b'S'),
        (SimpleAnnotationValueVisitor6, "visitString", "(Ljava/lang/String;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleAnnotationValueVisitor6, "visitType", "(Ljavax/lang/model/type/TypeMirror;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleAnnotationValueVisitor6, "visitEnumConstant", "(Ljavax/lang/model/element/VariableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleAnnotationValueVisitor6, "visitAnnotation", "(Ljavax/lang/model/element/AnnotationMirror;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleAnnotationValueVisitor6, "visitArray", "(Ljava/util/List;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleElementVisitor14, "visitRecordComponent", "(Ljavax/lang/model/element/RecordComponentElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleElementVisitor6, "defaultAction", "(Ljavax/lang/model/element/Element;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Default,
        (SimpleElementVisitor6, "visitPackage", "(Ljavax/lang/model/element/PackageElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleElementVisitor6, "visitType", "(Ljavax/lang/model/element/TypeElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleElementVisitor6, "visitVariable", "(Ljavax/lang/model/element/VariableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Variable,
        (SimpleElementVisitor6, "visitExecutable", "(Ljavax/lang/model/element/ExecutableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleElementVisitor6, "visitTypeParameter", "(Ljavax/lang/model/element/TypeParameterElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleElementVisitor7, "visitVariable", "(Ljavax/lang/model/element/VariableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleElementVisitor9, "visitModule", "(Ljavax/lang/model/element/ModuleElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleTypeVisitor6, "defaultAction", "(Ljavax/lang/model/type/TypeMirror;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Default,
        (SimpleTypeVisitor6, "visitPrimitive", "(Ljavax/lang/model/type/PrimitiveType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleTypeVisitor6, "visitNull", "(Ljavax/lang/model/type/NullType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleTypeVisitor6, "visitArray", "(Ljavax/lang/model/type/ArrayType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleTypeVisitor6, "visitDeclared", "(Ljavax/lang/model/type/DeclaredType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleTypeVisitor6, "visitError", "(Ljavax/lang/model/type/ErrorType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleTypeVisitor6, "visitTypeVariable", "(Ljavax/lang/model/type/TypeVariable;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleTypeVisitor6, "visitWildcard", "(Ljavax/lang/model/type/WildcardType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleTypeVisitor6, "visitExecutable", "(Ljavax/lang/model/type/ExecutableType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleTypeVisitor6, "visitNoType", "(Ljavax/lang/model/type/NoType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleTypeVisitor7, "visitUnion", "(Ljavax/lang/model/type/UnionType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (SimpleTypeVisitor8, "visitIntersection", "(Ljavax/lang/model/type/IntersectionType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Action,
        (UnknownEntityException, "<init>", "(Ljava/lang/String;)V") => Self::Entity,
        (AnnotatedConstruct | Element, "getAnnotationMirrors", "()Ljava/util/List;") => Self::Abstract(8),
        (TypeMirror, "getAnnotationMirrors", "()Ljava/util/List;") => Self::Abstract(17),
        (AnnotatedConstruct | Element, "getAnnotation", "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;") => Self::Abstract(8),
        (TypeMirror, "getAnnotation", "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;") => Self::Abstract(17),
        (AnnotatedConstruct, "getAnnotationsByType", "(Ljava/lang/Class;)[Ljava/lang/annotation/Annotation;") => Self::Abstract(8),
        (Element | TypeMirror, "getAnnotationsByType", "(Ljava/lang/Class;)[Ljava/lang/annotation/Annotation;") => Self::Abstract(17),
        (Element | PackageElement | TypeElement | VariableElement | ExecutableElement | TypeParameterElement | ModuleElement | RecordComponentElement, "asType", "()Ljavax/lang/model/type/TypeMirror;") => Self::Abstract(8),
        (Element, "getKind", "()Ljavax/lang/model/element/ElementKind;") => Self::Abstract(8),
        (Element, "getModifiers", "()Ljava/util/Set;") => Self::Abstract(8),
        (Element | PackageElement | TypeElement | VariableElement | ExecutableElement | ModuleElement | RecordComponentElement, "getSimpleName", "()Ljavax/lang/model/element/Name;") => Self::Abstract(8),
        (Element | PackageElement | TypeElement | VariableElement | ExecutableElement | TypeParameterElement | ModuleElement | RecordComponentElement, "getEnclosingElement", "()Ljavax/lang/model/element/Element;") => Self::Abstract(8),
        (Element | PackageElement | TypeElement | ModuleElement, "getEnclosedElements", "()Ljava/util/List;") => Self::Abstract(8),
        (Element | Name | TypeMirror, "equals", "(Ljava/lang/Object;)Z") => Self::Abstract(8),
        (Element | Name | TypeMirror, "hashCode", "()I") => Self::Abstract(8),
        (Element, "accept", "(Ljavax/lang/model/element/ElementVisitor;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (ElementVisitor, "visit", "(Ljavax/lang/model/element/Element;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (ElementVisitor, "visit", "(Ljavax/lang/model/element/Element;)Ljava/lang/Object;") => Self::VisitDefault,
        (ElementVisitor, "visitPackage", "(Ljavax/lang/model/element/PackageElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (ElementVisitor, "visitType", "(Ljavax/lang/model/element/TypeElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (ElementVisitor, "visitVariable", "(Ljavax/lang/model/element/VariableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (ElementVisitor, "visitExecutable", "(Ljavax/lang/model/element/ExecutableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (ElementVisitor, "visitTypeParameter", "(Ljavax/lang/model/element/TypeParameterElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (ElementVisitor, "visitUnknown", "(Ljavax/lang/model/element/Element;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (AnnotationValue, "getValue", "()Ljava/lang/Object;") => Self::Abstract(8),
        (AnnotationValue | TypeMirror, "toString", "()Ljava/lang/String;") => Self::Abstract(8),
        (AnnotationValue, "accept", "(Ljavax/lang/model/element/AnnotationValueVisitor;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (AnnotationValueVisitor, "visit", "(Ljavax/lang/model/element/AnnotationValue;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (AnnotationValueVisitor, "visit", "(Ljavax/lang/model/element/AnnotationValue;)Ljava/lang/Object;") => Self::VisitDefault,
        (AnnotationValueVisitor, "visitBoolean", "(ZLjava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (AnnotationValueVisitor, "visitByte", "(BLjava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (AnnotationValueVisitor, "visitChar", "(CLjava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (AnnotationValueVisitor, "visitDouble", "(DLjava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (AnnotationValueVisitor, "visitFloat", "(FLjava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (AnnotationValueVisitor, "visitInt", "(ILjava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (AnnotationValueVisitor, "visitLong", "(JLjava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (AnnotationValueVisitor, "visitShort", "(SLjava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (AnnotationValueVisitor, "visitString", "(Ljava/lang/String;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (AnnotationValueVisitor, "visitType", "(Ljavax/lang/model/type/TypeMirror;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (AnnotationValueVisitor, "visitEnumConstant", "(Ljavax/lang/model/element/VariableElement;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (AnnotationValueVisitor, "visitAnnotation", "(Ljavax/lang/model/element/AnnotationMirror;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (AnnotationValueVisitor, "visitArray", "(Ljava/util/List;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (AnnotationValueVisitor, "visitUnknown", "(Ljavax/lang/model/element/AnnotationValue;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (UnknownElementException, "<init>", "(Ljavax/lang/model/element/Element;Ljava/lang/Object;)V") => Self::Exception,
        (UnknownElementException, "getUnknownElement", "()Ljavax/lang/model/element/Element;") => Self::Unknown,
        (UnknownElementException | UnknownAnnotationValueException | UnknownTypeException, "getArgument", "()Ljava/lang/Object;") => Self::Argument,
        (UnknownAnnotationValueException, "<init>", "(Ljavax/lang/model/element/AnnotationValue;Ljava/lang/Object;)V") => Self::Exception,
        (UnknownAnnotationValueException, "getUnknownAnnotationValue", "()Ljavax/lang/model/element/AnnotationValue;") => Self::Unknown,
        (AnnotationMirror, "getAnnotationType", "()Ljavax/lang/model/type/DeclaredType;") => Self::Abstract(8),
        (AnnotationMirror, "getElementValues", "()Ljava/util/Map;") => Self::Abstract(8),
        (PackageElement | TypeElement | ModuleElement | QualifiedNameable, "getQualifiedName", "()Ljavax/lang/model/element/Name;") => Self::Abstract(8),
        (PackageElement | ModuleElement, "isUnnamed", "()Z") => Self::Abstract(8),
        (TypeElement, "getNestingKind", "()Ljavax/lang/model/element/NestingKind;") => Self::Abstract(8),
        (TypeElement, "getSuperclass", "()Ljavax/lang/model/type/TypeMirror;") => Self::Abstract(8),
        (TypeElement, "getInterfaces", "()Ljava/util/List;") => Self::Abstract(8),
        (TypeElement | ExecutableElement | Parameterizable, "getTypeParameters", "()Ljava/util/List;") => Self::Abstract(8),
        (TypeElement, "getRecordComponents", "()Ljava/util/List;") => Self::EmptyList(16),
        (TypeElement, "getPermittedSubclasses", "()Ljava/util/List;") => Self::EmptyList(17),
        (VariableElement, "getConstantValue", "()Ljava/lang/Object;") => Self::Abstract(8),
        (VariableElement, "isUnnamed", "()Z") => Self::Unnamed,
        (ExecutableElement | ExecutableType, "getReturnType", "()Ljavax/lang/model/type/TypeMirror;") => Self::Abstract(8),
        (ExecutableElement, "getParameters", "()Ljava/util/List;") => Self::Abstract(8),
        (ExecutableElement | ExecutableType, "getReceiverType", "()Ljavax/lang/model/type/TypeMirror;") => Self::Abstract(8),
        (ExecutableElement, "isVarArgs", "()Z") => Self::Abstract(8),
        (ExecutableElement, "isDefault", "()Z") => Self::Abstract(8),
        (ExecutableElement | ExecutableType, "getThrownTypes", "()Ljava/util/List;") => Self::Abstract(8),
        (ExecutableElement, "getDefaultValue", "()Ljavax/lang/model/element/AnnotationValue;") => Self::Abstract(8),
        (TypeParameterElement, "getGenericElement", "()Ljavax/lang/model/element/Element;") => Self::Abstract(8),
        (TypeParameterElement | IntersectionType, "getBounds", "()Ljava/util/List;") => Self::Abstract(8),
        (ModuleElement, "isOpen", "()Z") => Self::Abstract(8),
        (RecordComponentElement, "getAccessor", "()Ljavax/lang/model/element/ExecutableElement;") => Self::Abstract(8),
        (Name, "contentEquals", "(Ljava/lang/CharSequence;)Z") => Self::Abstract(8),
        (TypeMirror, "getKind", "()Ljavax/lang/model/type/TypeKind;") => Self::Abstract(8),
        (TypeMirror, "accept", "(Ljavax/lang/model/type/TypeVisitor;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (TypeVisitor, "visit", "(Ljavax/lang/model/type/TypeMirror;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (TypeVisitor, "visit", "(Ljavax/lang/model/type/TypeMirror;)Ljava/lang/Object;") => Self::VisitDefault,
        (TypeVisitor, "visitPrimitive", "(Ljavax/lang/model/type/PrimitiveType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (TypeVisitor, "visitNull", "(Ljavax/lang/model/type/NullType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (TypeVisitor, "visitArray", "(Ljavax/lang/model/type/ArrayType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (TypeVisitor, "visitDeclared", "(Ljavax/lang/model/type/DeclaredType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (TypeVisitor, "visitError", "(Ljavax/lang/model/type/ErrorType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (TypeVisitor, "visitTypeVariable", "(Ljavax/lang/model/type/TypeVariable;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (TypeVisitor, "visitWildcard", "(Ljavax/lang/model/type/WildcardType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (TypeVisitor, "visitExecutable", "(Ljavax/lang/model/type/ExecutableType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (TypeVisitor, "visitNoType", "(Ljavax/lang/model/type/NoType;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (TypeVisitor, "visitUnknown", "(Ljavax/lang/model/type/TypeMirror;Ljava/lang/Object;)Ljava/lang/Object;") => Self::Abstract(8),
        (MirroredTypesException, "<init>", "(Ljava/util/List;)V") => Self::Mirrors(false),
        (MirroredTypesException, "getTypeMirrors", "()Ljava/util/List;") => Self::MirrorField(MODEL_FIELD),
        (MirroredTypeException, "<init>", "(Ljavax/lang/model/type/TypeMirror;)V") => Self::Mirrors(true),
        (MirroredTypeException, "getTypeMirror", "()Ljavax/lang/model/type/TypeMirror;") => Self::MirrorField(MODEL_FIELD + 1),
        (UnknownTypeException, "<init>", "(Ljavax/lang/model/type/TypeMirror;Ljava/lang/Object;)V") => Self::Exception,
        (UnknownTypeException, "getUnknownType", "()Ljavax/lang/model/type/TypeMirror;") => Self::Unknown,
        (ArrayType, "getComponentType", "()Ljavax/lang/model/type/TypeMirror;") => Self::Abstract(8),
        (DeclaredType | TypeVariable, "asElement", "()Ljavax/lang/model/element/Element;") => Self::Abstract(8),
        (DeclaredType, "getEnclosingType", "()Ljavax/lang/model/type/TypeMirror;") => Self::Abstract(8),
        (DeclaredType, "getTypeArguments", "()Ljava/util/List;") => Self::Abstract(8),
        (TypeVariable, "getUpperBound", "()Ljavax/lang/model/type/TypeMirror;") => Self::Abstract(8),
        (TypeVariable, "getLowerBound", "()Ljavax/lang/model/type/TypeMirror;") => Self::Abstract(8),
        (WildcardType, "getExtendsBound", "()Ljavax/lang/model/type/TypeMirror;") => Self::Abstract(8),
        (WildcardType, "getSuperBound", "()Ljavax/lang/model/type/TypeMirror;") => Self::Abstract(8),
        (ExecutableType, "getTypeVariables", "()Ljava/util/List;") => Self::Abstract(8),
        (ExecutableType, "getParameterTypes", "()Ljava/util/List;") => Self::Abstract(8),
        (UnionType, "getAlternatives", "()Ljava/util/List;") => Self::Abstract(8),
    }

    pub(super) fn access(self, class: Class, release: u16) -> u16 {
        match self {
            Self::VisitDefault if release == 8 => PUBLIC | ABSTRACT,
            Self::Visit(_) if class == DirectiveVisitor => PUBLIC,
            Self::Constructor | Self::Init | Self::Default | Self::Entity => PROTECTED,
            Self::Filter(..) => PUBLIC | STATIC,
            Self::Abstract(_) => PUBLIC | ABSTRACT,
            Self::Visit(_) | Self::ScanAll | Self::ScanOne => PUBLIC | FINAL,
            _ => PUBLIC,
        }
    }

    pub(super) fn since(self) -> u16 {
        match self {
            Self::Forward(since) | Self::Abstract(since) | Self::EmptyList(since) => since,
            Self::Filter(expected, _, _) => expected.since(),
            Self::Unnamed => 22,
            _ => 8,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        owner: Class,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let class = linker.classes.load_builtin(Api(owner));
        let family = Family::of(owner);
        match self {
            Self::ScanAll => return scan_all(class, linker, code),
            Self::ScanOne => code.extend([
                W::LocalGet(0),
                W::LocalGet(1),
                NIL,
                W::Call(virtual_call(Api(ElementScanner6), "scan", SCAN, linker)?),
            ]),
            Self::Scan => {
                super::super::documents::nonnull(1, linker, code);
                code.extend([W::LocalGet(1),W::LocalGet(0),W::LocalGet(2),W::Call(virtual_call(Api(Element),"accept","(Ljavax/lang/model/element/ElementVisitor;Ljava/lang/Object;)Ljava/lang/Object;",linker)?)]);
            }
            Self::Children(exec, params, variable) => {
                return children(exec, params, variable, linker, code);
            }
            Self::Kind(kind, descriptor) => {
                return kind_dispatch(owner, kind, descriptor, linker, code);
            }
            Self::Filter(expected, kinds, set) => {
                return filter(expected, kinds, set, linker, code);
            }
            Self::Abstract(_) => code.push(W::Unreachable),
            Self::Constructor => {}
            Self::Init => set(class, 0, 1, code),
            Self::Default => field(class, 0, 0, code),
            Self::Visit(extended) => {
                let descriptor = format!(
                    "(L{};Ljava/lang/Object;)Ljava/lang/Object;",
                    family.visitor.name()
                );
                super::super::documents::nonnull(1, linker, code);
                code.extend([
                    W::LocalGet(1),
                    W::LocalGet(0),
                    if extended { W::LocalGet(2) } else { NIL },
                    W::Call(virtual_call(
                        Api(family.subject),
                        "accept",
                        &descriptor,
                        linker,
                    )?),
                ]);
            }
            Self::VisitDefault | Self::Forward(_) => {
                let shorthand = matches!(self, Self::VisitDefault);
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    if shorthand { NIL } else { W::LocalGet(2) },
                    W::Call(virtual_call(
                        Api(family.visitor),
                        if shorthand { "visit" } else { "visitUnknown" },
                        &family.visit(),
                        linker,
                    )?),
                ]);
            }
            Self::Action | Self::Boxed(_) | Self::Variable => {
                if matches!(self, Self::Variable) {
                    super::super::documents::nonnull(1, linker, code);
                    let kind = Api(ElementKind);
                    let kind_class = linker.classes.load_builtin(kind);
                    code.extend([
                        W::LocalGet(1),
                        W::Call(virtual_call(
                            Api(Element),
                            "getKind",
                            "()Ljavax/lang/model/element/ElementKind;",
                            linker,
                        )?),
                        W::Call(linker.initialize(kind_class)),
                        W::GlobalGet(linker.object_constant(kind, "RESOURCE_VARIABLE").index),
                        W::RefEq,
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        W::LocalGet(1),
                        W::LocalGet(2),
                        W::Call(virtual_call(
                            Api(ElementVisitor),
                            "visitUnknown",
                            &family.visit(),
                            linker,
                        )?),
                        W::Return,
                        W::End,
                    ]);
                }
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                if let Self::Boxed(tag) = self {
                    let ty = Primitive::of(tag).expect("visitor primitive");
                    let descriptor = format!("({})L{};", ty.descriptor(), ty.wrapper());
                    code.push(W::Call(static_call(
                        Builtin::Wrapper(ty),
                        "valueOf",
                        &descriptor,
                        linker,
                    )?));
                }
                let descriptor = if family.subject == AnnotationValue {
                    "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;".into()
                } else {
                    family.visit()
                };
                // This hook is protected. Resolve it from the declaring visitor family.
                let action = MethodRef {
                    class: family.simple.name().into(),
                    name: "defaultAction".into(),
                    descriptor,
                };
                code.extend([
                    W::LocalGet(2),
                    W::Call(linker.virtual_call(class, &action, false)?.0),
                ]);
            }
            Self::Entity => set(class, exceptions::DETAIL_FIELD, 1, code),
            Self::Mirrors(single) => return mirrors(class, single, linker, code),
            Self::MirrorField(index) => field(class, index, 0, code),
            Self::Exception => {
                set(class, MODEL_FIELD, 1, code);
                set(class, MODEL_FIELD + 1, 2, code);
                let quoted =
                    owner != UnknownDirectiveException && linker.classes.target_release() >= 17;
                let description = match owner {
                    UnknownDirectiveException => "Unknown directive: ",
                    UnknownElementException => "Unknown element: \"",
                    UnknownTypeException => "Unknown type: \"",
                    _ => "Unknown annotation value: \"",
                };
                code.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::Call(concat::word(
                        if quoted {
                            description
                        } else {
                            description.trim_end_matches('"')
                        },
                        linker,
                    )),
                    W::LocalGet(1),
                    W::Call(static_call(
                        Builtin::String,
                        "valueOf",
                        "(Ljava/lang/Object;)Ljava/lang/String;",
                        linker,
                    )?),
                    W::Call(concat::word(if quoted { "\"" } else { "" }, linker)),
                    W::Call(linker.concatenate_strings(3)),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: exceptions::DETAIL_FIELD,
                    },
                ]);
            }
            Self::Argument | Self::Unknown => field(
                class,
                MODEL_FIELD + u32::from(matches!(self, Self::Argument)),
                0,
                code,
            ),
            Self::Throw => {
                let error = Api(family.error);
                let exception = linker.exception(error);
                let descriptor = format!("(L{};Ljava/lang/Object;)V", family.subject.name());
                let init = file_objects::constructor(error, &descriptor, class, linker)?;
                code.extend([
                    W::StructNewDefault(exception),
                    W::LocalTee(3),
                    W::LocalGet(1),
                    W::LocalGet(2),
                    W::Call(init),
                    W::LocalGet(3),
                    W::Throw(exceptions::TAG),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::EmptyList(_) => code.push(W::Call(static_call(
                Builtin::Collections(collections::Class::Collections),
                "emptyList",
                "()Ljava/util/List;",
                linker,
            )?)),
            Self::Unnamed => code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    Api(VariableElement),
                    "getSimpleName",
                    "()Ljavax/lang/model/element/Name;",
                    linker,
                )?),
                W::Call(virtual_call(
                    Builtin::Language(language::Class::CharSequence),
                    "length",
                    "()I",
                    linker,
                )?),
                W::I32Eqz,
            ]),
        }
        Ok(vec![])
    }
}

// Both exception types expose the same read-only list through the superclass.
// Keep the single mirror in a separate slot, as its getter preserves identity.
fn mirrors<R: Read + Seek>(
    class: u32,
    single: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const COPY: u32 = 2;
    super::super::documents::nonnull(1, linker, code);
    let array = Builtin::Collections(collections::Class::ArrayList);
    let ty = linker.builtin_instance(array);
    code.extend([W::StructNewDefault(ty), W::LocalTee(COPY)]);
    let (prefix, text) = if single {
        code.extend([
            W::Call(file_objects::constructor(array, "()V", OBJECT, linker)?),
            W::LocalGet(COPY),
            W::LocalGet(1),
            W::Call(virtual_call(array, "add", "(Ljava/lang/Object;)Z", linker)?),
            W::Drop,
        ]);
        set(class, MODEL_FIELD + 1, 1, code);
        ("Attempt to access Class object for TypeMirror ", 1)
    } else {
        code.extend([
            W::LocalGet(1),
            W::Call(file_objects::constructor(
                array,
                "(Ljava/util/Collection;)V",
                OBJECT,
                linker,
            )?),
        ]);
        ("Attempt to access Class objects for TypeMirrors ", COPY)
    };
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::Call(concat::word(prefix, linker)),
        W::LocalGet(text),
        W::Call(linker.object_to_string()?),
        W::Call(linker.concatenate_strings(2)),
        W::StructSet {
            struct_type_index: class,
            field_index: exceptions::DETAIL_FIELD,
        },
        W::LocalGet(0),
        cast(class),
        W::LocalGet(COPY),
        W::Call(static_call(
            Builtin::Collections(collections::Class::Collections),
            "unmodifiableList",
            "(Ljava/util/List;)Ljava/util/List;",
            linker,
        )?),
        W::StructSet {
            struct_type_index: class,
            field_index: MODEL_FIELD,
        },
    ]);
    Ok(vec![PAYLOAD])
}

fn set(class: u32, field_index: u32, local: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        W::LocalGet(local),
        W::StructSet {
            struct_type_index: class,
            field_index,
        },
    ]);
}

struct Family {
    subject: Class,
    visitor: Class,
    simple: Class,
    error: Class,
}

impl Family {
    fn of(owner: Class) -> Self {
        match owner {
            DirectiveVisitor => Self {
                subject: Directive,
                visitor: DirectiveVisitor,
                simple: DirectiveVisitor,
                error: UnknownDirectiveException,
            },
            ElementKindVisitor6
            | ElementKindVisitor7
            | ElementKindVisitor9
            | ElementKindVisitor14
            | ElementScanner6
            | ElementVisitor
            | AbstractElementVisitor6
            | SimpleElementVisitor6
            | SimpleElementVisitor7
            | SimpleElementVisitor9
            | SimpleElementVisitor14 => Self {
                subject: Element,
                visitor: ElementVisitor,
                simple: SimpleElementVisitor6,
                error: UnknownElementException,
            },
            TypeKindVisitor6 | TypeKindVisitor7 | TypeKindVisitor8 | TypeKindVisitor9
            | TypeVisitor | AbstractTypeVisitor6 | SimpleTypeVisitor6 | SimpleTypeVisitor7
            | SimpleTypeVisitor8 => Self {
                subject: TypeMirror,
                visitor: TypeVisitor,
                simple: SimpleTypeVisitor6,
                error: UnknownTypeException,
            },
            _ => Self {
                subject: AnnotationValue,
                visitor: AnnotationValueVisitor,
                simple: SimpleAnnotationValueVisitor6,
                error: UnknownAnnotationValueException,
            },
        }
    }
    fn visit(&self) -> String {
        format!(
            "(L{};Ljava/lang/Object;)Ljava/lang/Object;",
            self.subject.name()
        )
    }
}

fn require_type<R: Read + Seek>(
    expected: Class,
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let class = linker.classes.load_builtin(Api(expected));
    code.push(W::LocalGet(local));
    linker.type_test(class, code);
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::ClassCastException),
    ));
    code.push(W::End);
}

fn filter<R: Read + Seek>(
    expected: Class,
    kinds: &[&str],
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    const RESULT: u32 = 1;
    const ITER: u32 = 2;
    const ITEM: u32 = 3;
    const KIND: u32 = 4;
    const INDEX: u32 = 5;
    let (container, kind) = if matches!(
        expected,
        ExportsDirective | OpensDirective | ProvidesDirective | RequiresDirective | UsesDirective
    ) {
        (Directive, DirectiveKind)
    } else {
        (Element, ElementKind)
    };
    let output = Builtin::Collections(if set {
        collections::Class::LinkedHashSet
    } else {
        collections::Class::ArrayList
    });
    let ty = linker.builtin_instance(output);
    let init = file_objects::constructor(output, "()V", OBJECT, linker)?;
    let add = virtual_call(output, "add", "(Ljava/lang/Object;)Z", linker)?;
    let iter = task::Iteration::new(linker)?;
    super::super::documents::nonnull(0, linker, code);
    code.extend([W::StructNewDefault(ty), W::LocalTee(RESULT), W::Call(init)]);
    iter.begin(0, ITER, code);
    code.push(W::LocalSet(ITEM));
    super::super::documents::nonnull(ITEM, linker, code);
    require_type(container, ITEM, linker, code);
    code.extend([
        W::LocalGet(ITEM),
        W::Call(virtual_call(
            Api(container),
            "getKind",
            &format!("()L{};", kind.name()),
            linker,
        )?),
        W::LocalSet(KIND),
    ]);
    super::super::documents::nonnull(KIND, linker, code);
    ordinal(KIND, linker, code);
    code.extend([W::LocalSet(INDEX), W::I32Const(0)]);
    for (index, name) in kind
        .constants(linker.classes.target_release())
        .expect("element kinds")
        .iter()
        .enumerate()
    {
        if kinds.contains(name) {
            code.extend([
                W::LocalGet(INDEX),
                W::I32Const(index as i32),
                W::I32Eq,
                W::I32Or,
            ]);
        }
    }
    code.push(W::If(BlockType::Empty));
    require_type(expected, ITEM, linker, code);
    code.extend([
        W::LocalGet(RESULT),
        W::LocalGet(ITEM),
        W::Call(add),
        W::Drop,
        W::End,
    ]);
    iter.finish(code);
    code.push(W::LocalGet(RESULT));
    Ok(vec![PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32])
}

const SCAN: &str = "(Ljavax/lang/model/element/Element;Ljava/lang/Object;)Ljava/lang/Object;";
const SCAN_ALL: &str = "(Ljava/lang/Iterable;Ljava/lang/Object;)Ljava/lang/Object;";

fn scan_all<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let iter = task::Iteration::new(linker)?;
    super::super::documents::nonnull(1, linker, code);
    field(class, 0, 0, code);
    code.push(W::LocalSet(3));
    iter.begin(1, 4, code);
    code.extend([
        W::LocalSet(5),
        W::LocalGet(0),
        W::LocalGet(5),
        W::LocalGet(2),
        W::Call(virtual_call(Api(ElementScanner6), "scan", SCAN, linker)?),
        W::LocalSet(3),
    ]);
    iter.finish(code);
    code.push(W::LocalGet(3));
    Ok(vec![PAYLOAD; 3])
}

fn children<R: Read + Seek>(
    executable: bool,
    type_parameters: bool,
    variable: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    super::super::documents::nonnull(1, linker, code);
    if variable {
        let kind = Api(ElementKind);
        let kind_class = linker.classes.load_builtin(kind);
        code.extend([
            W::LocalGet(1),
            W::Call(virtual_call(
                Api(Element),
                "getKind",
                "()Ljavax/lang/model/element/ElementKind;",
                linker,
            )?),
            W::Call(linker.initialize(kind_class)),
            W::GlobalGet(linker.object_constant(kind, "RESOURCE_VARIABLE").index),
            W::RefEq,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(virtual_call(
                Api(ElementVisitor),
                "visitUnknown",
                SCAN,
                linker,
            )?),
            W::Return,
            W::End,
        ]);
    }
    let (owner, name) = if executable {
        (ExecutableElement, "getParameters")
    } else {
        (Element, "getEnclosedElements")
    };
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(
            Api(owner),
            name,
            "()Ljava/util/List;",
            linker,
        )?),
        W::LocalSet(3),
    ]);
    if type_parameters {
        // Java 14 scanners visit the generic declaration's type parameters first.
        let list = Builtin::Collections(collections::Class::ArrayList);
        let ty = linker.builtin_instance(list);
        let init = file_objects::constructor(list, "(Ljava/util/Collection;)V", OBJECT, linker)?;
        code.extend([
            W::StructNewDefault(ty),
            W::LocalTee(4),
            W::LocalGet(1),
            W::Call(virtual_call(
                Api(Parameterizable),
                "getTypeParameters",
                "()Ljava/util/List;",
                linker,
            )?),
            W::Call(init),
            W::LocalGet(4),
            W::LocalGet(3),
            W::Call(virtual_call(
                list,
                "addAll",
                "(Ljava/util/Collection;)Z",
                linker,
            )?),
            W::Drop,
            W::LocalGet(4),
            W::LocalSet(3),
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::LocalGet(3),
        W::LocalGet(2),
        W::Call(virtual_call(
            Api(ElementScanner6),
            "scan",
            SCAN_ALL,
            linker,
        )?),
    ]);
    Ok(vec![PAYLOAD; 2])
}

fn kind_dispatch<R: Read + Seek>(
    owner: Class,
    method: &str,
    descriptor: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let kinds: &[&str] = match method {
        "visitPrimitive" => &TYPE_KINDS[..8],
        "visitNoType" => &["VOID", "PACKAGE", "MODULE", "NONE"],
        "visitType" => &["ANNOTATION_TYPE", "CLASS", "ENUM", "INTERFACE", "RECORD"],
        "visitVariable" => &[
            "ENUM_CONSTANT",
            "EXCEPTION_PARAMETER",
            "FIELD",
            "LOCAL_VARIABLE",
            "PARAMETER",
            "RESOURCE_VARIABLE",
            "BINDING_VARIABLE",
        ],
        "visitExecutable" => &["CONSTRUCTOR", "INSTANCE_INIT", "METHOD", "STATIC_INIT"],
        _ => unreachable!(),
    };
    let (target, kind) = if owner == ElementKindVisitor6 {
        (Element, ElementKind)
    } else {
        (TypeMirror, TypeKind)
    };
    let get_kind = format!("()L{};", kind.name());
    super::super::documents::nonnull(1, linker, code);
    code.extend([
        W::LocalGet(1),
        W::Call(virtual_call(Api(target), "getKind", &get_kind, linker)?),
        W::LocalSet(3),
    ]);
    super::super::documents::nonnull(3, linker, code);
    ordinal(3, linker, code);
    code.push(W::LocalSet(4));
    for (index, name) in kind
        .constants(linker.classes.target_release())
        .expect("model enum values")
        .iter()
        .enumerate()
    {
        if !kinds.contains(name) {
            continue;
        }
        let mut target = format!("{method}As");
        for part in name.split('_') {
            target.push_str(&part[..1]);
            target.push_str(&part[1..].to_ascii_lowercase());
        }
        code.extend([
            W::LocalGet(4),
            W::I32Const(index as i32),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(virtual_call(Api(owner), &target, descriptor, linker)?),
            W::Return,
            W::End,
        ]);
    }
    code.extend(exceptions::throw_new(
        linker.exception(Builtin::AssertionError),
    ));
    Ok(vec![PAYLOAD, ValType::I32])
}
