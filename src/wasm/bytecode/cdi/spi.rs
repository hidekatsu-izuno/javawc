//! CDI 4.1 extension interfaces and their executable default methods.
//! Signatures are erased JVM descriptors, including the covariant member bridges.
mod build;
mod model;
use super::super::{
    Body, Value,
    concat::word,
    documents::{cast, field, nonnull, throw, virtual_call},
    enums,
    exceptions::{self, Builtin, PAYLOAD},
    instant::static_call,
    link::{Linker, NULL_REF},
};
use crate::java::classfile::{ABSTRACT, ENUM, FINAL, INTERFACE, MethodRef, PUBLIC, STATIC};
use crate::java::classfile::{ANNOTATION, BRIDGE, SYNTHETIC, VARARGS};
use Builtin::CdiSpi as B;
use Class::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
type Code = Vec<W<'static>>;
type Entry = (&'static str, &'static str, u16);
const R: ValType = PAYLOAD;
const I: ValType = ValType::I32;
const NIL: W<'static> = W::RefNull(NULL_REF);
const E: BlockType = BlockType::Empty;

macro_rules! api {
    ($($class:ident => $path:literal [$($entry:expr),* $(,)?]),* $(,)?) => {
        #[derive(Clone, Copy, Eq, PartialEq)]
        pub(in crate::wasm::bytecode) enum Class { $($class,)* MatchAll, MatchMethod, MatchField, MatchConstructor, MatchParameter }
        impl Class {
            pub(in crate::wasm::bytecode) const ALL:&[Self]=&[$($class,)* MatchAll, MatchMethod, MatchField, MatchConstructor, MatchParameter];
            pub(in crate::wasm::bytecode) fn name(self)->&'static str {
                match self {
                    $($class=>$path,)*
                    MatchAll=>"javawc/internal/CdiMatchAll",
                    MatchMethod=>"javawc/internal/CdiMatchMethod",
                    MatchField=>"javawc/internal/CdiMatchField",
                    MatchConstructor=>"javawc/internal/CdiMatchConstructor",
                    MatchParameter=>"javawc/internal/CdiMatchParameter",
                }
            }
            fn api(self)->&'static [Entry] {
                match self {
                    $($class=>&[$($entry,)*],)*
                    _=>&[("test","(Ljava/lang/Object;)Z",PUBLIC)],
                }
            }
        }
    }
}

api! {
    BceAnnotationBuilder => "jakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder" [
        ("of", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | STATIC),
        ("of", "(Ljakarta/enterprise/lang/model/declarations/ClassInfo;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | STATIC),
        ("value", "(Ljakarta/enterprise/lang/model/AnnotationMember;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "(Z)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "([Z)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "(B)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "([B)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "(S)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "([S)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "(I)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "([I)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "(J)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "([J)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "(F)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "([F)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "(D)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "([D)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "(C)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "([C)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "(Ljava/lang/String;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "([Ljava/lang/String;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "(Ljava/lang/Enum;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "([Ljava/lang/Enum;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "(Ljava/lang/Class;Ljava/lang/String;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "(Ljava/lang/Class;[Ljava/lang/String;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "(Ljakarta/enterprise/lang/model/declarations/ClassInfo;Ljava/lang/String;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "(Ljakarta/enterprise/lang/model/declarations/ClassInfo;[Ljava/lang/String;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "([Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "(Ljakarta/enterprise/lang/model/declarations/ClassInfo;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "([Ljakarta/enterprise/lang/model/declarations/ClassInfo;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "(Ljakarta/enterprise/lang/model/types/Type;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "([Ljakarta/enterprise/lang/model/types/Type;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "(Ljakarta/enterprise/lang/model/AnnotationInfo;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "([Ljakarta/enterprise/lang/model/AnnotationInfo;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("value", "([Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC),
        ("member", "(Ljava/lang/String;Ljakarta/enterprise/lang/model/AnnotationMember;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;Z)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;[Z)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;B)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;[B)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;S)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;[S)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;I)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;[I)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;J)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;[J)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;F)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;[F)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;D)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;[D)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;C)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;[C)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;Ljava/lang/String;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;[Ljava/lang/String;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;Ljava/lang/Enum;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;[Ljava/lang/Enum;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;Ljava/lang/Class;Ljava/lang/String;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;Ljava/lang/Class;[Ljava/lang/String;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;Ljakarta/enterprise/lang/model/declarations/ClassInfo;Ljava/lang/String;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;Ljakarta/enterprise/lang/model/declarations/ClassInfo;[Ljava/lang/String;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;[Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;Ljakarta/enterprise/lang/model/declarations/ClassInfo;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;[Ljakarta/enterprise/lang/model/declarations/ClassInfo;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;Ljakarta/enterprise/lang/model/types/Type;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;[Ljakarta/enterprise/lang/model/types/Type;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;Ljakarta/enterprise/lang/model/AnnotationInfo;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;[Ljakarta/enterprise/lang/model/AnnotationInfo;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;[Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("build", "()Ljakarta/enterprise/lang/model/AnnotationInfo;", PUBLIC | ABSTRACT),
    ],
    BceAnnotationBuilderFactory => "jakarta/enterprise/inject/build/compatible/spi/AnnotationBuilderFactory" [
        ("create", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
        ("create", "(Ljakarta/enterprise/lang/model/declarations/ClassInfo;)Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilder;", PUBLIC | ABSTRACT),
    ],
    BceBeanInfo => "jakarta/enterprise/inject/build/compatible/spi/BeanInfo" [
        ("scope", "()Ljakarta/enterprise/inject/build/compatible/spi/ScopeInfo;", PUBLIC | ABSTRACT),
        ("types", "()Ljava/util/Collection;", PUBLIC | ABSTRACT),
        ("qualifiers", "()Ljava/util/Collection;", PUBLIC | ABSTRACT),
        ("declaringClass", "()Ljakarta/enterprise/lang/model/declarations/ClassInfo;", PUBLIC | ABSTRACT),
        ("isClassBean", "()Z", PUBLIC | ABSTRACT),
        ("isProducerMethod", "()Z", PUBLIC | ABSTRACT),
        ("isProducerField", "()Z", PUBLIC | ABSTRACT),
        ("isSynthetic", "()Z", PUBLIC | ABSTRACT),
        ("producerMethod", "()Ljakarta/enterprise/lang/model/declarations/MethodInfo;", PUBLIC | ABSTRACT),
        ("producerField", "()Ljakarta/enterprise/lang/model/declarations/FieldInfo;", PUBLIC | ABSTRACT),
        ("isAlternative", "()Z", PUBLIC | ABSTRACT),
        ("priority", "()Ljava/lang/Integer;", PUBLIC | ABSTRACT),
        ("name", "()Ljava/lang/String;", PUBLIC | ABSTRACT),
        ("disposer", "()Ljakarta/enterprise/inject/build/compatible/spi/DisposerInfo;", PUBLIC | ABSTRACT),
        ("stereotypes", "()Ljava/util/Collection;", PUBLIC | ABSTRACT),
        ("injectionPoints", "()Ljava/util/Collection;", PUBLIC | ABSTRACT),
        ("isInterceptor", "()Z", PUBLIC),
        ("asInterceptor", "()Ljakarta/enterprise/inject/build/compatible/spi/InterceptorInfo;", PUBLIC),
    ],
    BceBuildCompatibleExtension => "jakarta/enterprise/inject/build/compatible/spi/BuildCompatibleExtension" [
    ],
    BceBuildServices => "jakarta/enterprise/inject/build/compatible/spi/BuildServices" [
        ("annotationBuilderFactory", "()Ljakarta/enterprise/inject/build/compatible/spi/AnnotationBuilderFactory;", PUBLIC | ABSTRACT),
    ],
    BceBuildServicesResolver => "jakarta/enterprise/inject/build/compatible/spi/BuildServicesResolver" [
        ("<init>", "()V", PUBLIC),
        ("setBuildServices", "(Ljakarta/enterprise/inject/build/compatible/spi/BuildServices;)V", PUBLIC | STATIC),
    ],
    BceClassConfig => "jakarta/enterprise/inject/build/compatible/spi/ClassConfig" [
        ("info", "()Ljakarta/enterprise/lang/model/declarations/ClassInfo;", PUBLIC | ABSTRACT),
        ("addAnnotation", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/ClassConfig;", PUBLIC | ABSTRACT),
        ("addAnnotation", "(Ljakarta/enterprise/lang/model/AnnotationInfo;)Ljakarta/enterprise/inject/build/compatible/spi/ClassConfig;", PUBLIC | ABSTRACT),
        ("addAnnotation", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/build/compatible/spi/ClassConfig;", PUBLIC | ABSTRACT),
        ("removeAnnotation", "(Ljava/util/function/Predicate;)Ljakarta/enterprise/inject/build/compatible/spi/ClassConfig;", PUBLIC | ABSTRACT),
        ("removeAllAnnotations", "()Ljakarta/enterprise/inject/build/compatible/spi/ClassConfig;", PUBLIC | ABSTRACT),
        ("constructors", "()Ljava/util/Collection;", PUBLIC | ABSTRACT),
        ("methods", "()Ljava/util/Collection;", PUBLIC | ABSTRACT),
        ("fields", "()Ljava/util/Collection;", PUBLIC | ABSTRACT),
        ("removeAllAnnotations", "()Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("removeAnnotation", "(Ljava/util/function/Predicate;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("addAnnotation", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("addAnnotation", "(Ljakarta/enterprise/lang/model/AnnotationInfo;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("addAnnotation", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("info", "()Ljakarta/enterprise/lang/model/declarations/DeclarationInfo;", PUBLIC | BRIDGE | SYNTHETIC),
    ],
    BceDeclarationConfig => "jakarta/enterprise/inject/build/compatible/spi/DeclarationConfig" [
        ("info", "()Ljakarta/enterprise/lang/model/declarations/DeclarationInfo;", PUBLIC | ABSTRACT),
        ("addAnnotation", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | ABSTRACT),
        ("addAnnotation", "(Ljakarta/enterprise/lang/model/AnnotationInfo;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | ABSTRACT),
        ("addAnnotation", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | ABSTRACT),
        ("removeAnnotation", "(Ljava/util/function/Predicate;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | ABSTRACT),
        ("removeAllAnnotations", "()Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | ABSTRACT),
    ],
    BceDiscovery => "jakarta/enterprise/inject/build/compatible/spi/Discovery" [
    ],
    BceDisposerInfo => "jakarta/enterprise/inject/build/compatible/spi/DisposerInfo" [
        ("disposerMethod", "()Ljakarta/enterprise/lang/model/declarations/MethodInfo;", PUBLIC | ABSTRACT),
        ("disposedParameter", "()Ljakarta/enterprise/lang/model/declarations/ParameterInfo;", PUBLIC | ABSTRACT),
    ],
    BceEnhancement => "jakarta/enterprise/inject/build/compatible/spi/Enhancement" [
        ("types", "()[Ljava/lang/Class;", PUBLIC | ABSTRACT),
        ("withSubtypes", "()Z", PUBLIC | ABSTRACT),
        ("withAnnotations", "()[Ljava/lang/Class;", PUBLIC | ABSTRACT),
    ],
    BceFieldConfig => "jakarta/enterprise/inject/build/compatible/spi/FieldConfig" [
        ("info", "()Ljakarta/enterprise/lang/model/declarations/FieldInfo;", PUBLIC | ABSTRACT),
        ("addAnnotation", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/FieldConfig;", PUBLIC | ABSTRACT),
        ("addAnnotation", "(Ljakarta/enterprise/lang/model/AnnotationInfo;)Ljakarta/enterprise/inject/build/compatible/spi/FieldConfig;", PUBLIC | ABSTRACT),
        ("addAnnotation", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/build/compatible/spi/FieldConfig;", PUBLIC | ABSTRACT),
        ("removeAnnotation", "(Ljava/util/function/Predicate;)Ljakarta/enterprise/inject/build/compatible/spi/FieldConfig;", PUBLIC | ABSTRACT),
        ("removeAllAnnotations", "()Ljakarta/enterprise/inject/build/compatible/spi/FieldConfig;", PUBLIC | ABSTRACT),
        ("removeAllAnnotations", "()Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("removeAnnotation", "(Ljava/util/function/Predicate;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("addAnnotation", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("addAnnotation", "(Ljakarta/enterprise/lang/model/AnnotationInfo;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("addAnnotation", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("info", "()Ljakarta/enterprise/lang/model/declarations/DeclarationInfo;", PUBLIC | BRIDGE | SYNTHETIC),
    ],
    BceInjectionPointInfo => "jakarta/enterprise/inject/build/compatible/spi/InjectionPointInfo" [
        ("type", "()Ljakarta/enterprise/lang/model/types/Type;", PUBLIC | ABSTRACT),
        ("qualifiers", "()Ljava/util/Collection;", PUBLIC | ABSTRACT),
        ("declaration", "()Ljakarta/enterprise/lang/model/declarations/DeclarationInfo;", PUBLIC | ABSTRACT),
    ],
    BceInterceptorInfo => "jakarta/enterprise/inject/build/compatible/spi/InterceptorInfo" [
        ("interceptorBindings", "()Ljava/util/Collection;", PUBLIC | ABSTRACT),
        ("intercepts", "(Ljakarta/enterprise/inject/spi/InterceptionType;)Z", PUBLIC | ABSTRACT),
        ("isInterceptor", "()Z", PUBLIC),
        ("asInterceptor", "()Ljakarta/enterprise/inject/build/compatible/spi/InterceptorInfo;", PUBLIC),
    ],
    BceInvokerFactory => "jakarta/enterprise/inject/build/compatible/spi/InvokerFactory" [
        ("createInvoker", "(Ljakarta/enterprise/inject/build/compatible/spi/BeanInfo;Ljakarta/enterprise/lang/model/declarations/MethodInfo;)Ljakarta/enterprise/invoke/InvokerBuilder;", PUBLIC | ABSTRACT),
    ],
    BceInvokerInfo => "jakarta/enterprise/inject/build/compatible/spi/InvokerInfo" [
    ],
    BceMessages => "jakarta/enterprise/inject/build/compatible/spi/Messages" [
        ("info", "(Ljava/lang/String;)V", PUBLIC | ABSTRACT),
        ("info", "(Ljava/lang/String;Ljakarta/enterprise/lang/model/AnnotationTarget;)V", PUBLIC | ABSTRACT),
        ("info", "(Ljava/lang/String;Ljakarta/enterprise/inject/build/compatible/spi/BeanInfo;)V", PUBLIC | ABSTRACT),
        ("info", "(Ljava/lang/String;Ljakarta/enterprise/inject/build/compatible/spi/ObserverInfo;)V", PUBLIC | ABSTRACT),
        ("warn", "(Ljava/lang/String;)V", PUBLIC | ABSTRACT),
        ("warn", "(Ljava/lang/String;Ljakarta/enterprise/lang/model/AnnotationTarget;)V", PUBLIC | ABSTRACT),
        ("warn", "(Ljava/lang/String;Ljakarta/enterprise/inject/build/compatible/spi/BeanInfo;)V", PUBLIC | ABSTRACT),
        ("warn", "(Ljava/lang/String;Ljakarta/enterprise/inject/build/compatible/spi/ObserverInfo;)V", PUBLIC | ABSTRACT),
        ("error", "(Ljava/lang/String;)V", PUBLIC | ABSTRACT),
        ("error", "(Ljava/lang/String;Ljakarta/enterprise/lang/model/AnnotationTarget;)V", PUBLIC | ABSTRACT),
        ("error", "(Ljava/lang/String;Ljakarta/enterprise/inject/build/compatible/spi/BeanInfo;)V", PUBLIC | ABSTRACT),
        ("error", "(Ljava/lang/String;Ljakarta/enterprise/inject/build/compatible/spi/ObserverInfo;)V", PUBLIC | ABSTRACT),
        ("error", "(Ljava/lang/Exception;)V", PUBLIC | ABSTRACT),
    ],
    BceMetaAnnotations => "jakarta/enterprise/inject/build/compatible/spi/MetaAnnotations" [
        ("addQualifier", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/ClassConfig;", PUBLIC | ABSTRACT),
        ("addInterceptorBinding", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/ClassConfig;", PUBLIC | ABSTRACT),
        ("addStereotype", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/ClassConfig;", PUBLIC | ABSTRACT),
        ("addContext", "(Ljava/lang/Class;Ljava/lang/Class;)V", PUBLIC | ABSTRACT),
        ("addContext", "(Ljava/lang/Class;ZLjava/lang/Class;)V", PUBLIC | ABSTRACT),
    ],
    BceMethodConfig => "jakarta/enterprise/inject/build/compatible/spi/MethodConfig" [
        ("info", "()Ljakarta/enterprise/lang/model/declarations/MethodInfo;", PUBLIC | ABSTRACT),
        ("addAnnotation", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/MethodConfig;", PUBLIC | ABSTRACT),
        ("addAnnotation", "(Ljakarta/enterprise/lang/model/AnnotationInfo;)Ljakarta/enterprise/inject/build/compatible/spi/MethodConfig;", PUBLIC | ABSTRACT),
        ("addAnnotation", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/build/compatible/spi/MethodConfig;", PUBLIC | ABSTRACT),
        ("removeAnnotation", "(Ljava/util/function/Predicate;)Ljakarta/enterprise/inject/build/compatible/spi/MethodConfig;", PUBLIC | ABSTRACT),
        ("removeAllAnnotations", "()Ljakarta/enterprise/inject/build/compatible/spi/MethodConfig;", PUBLIC | ABSTRACT),
        ("parameters", "()Ljava/util/List;", PUBLIC | ABSTRACT),
        ("removeAllAnnotations", "()Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("removeAnnotation", "(Ljava/util/function/Predicate;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("addAnnotation", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("addAnnotation", "(Ljakarta/enterprise/lang/model/AnnotationInfo;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("addAnnotation", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("info", "()Ljakarta/enterprise/lang/model/declarations/DeclarationInfo;", PUBLIC | BRIDGE | SYNTHETIC),
    ],
    BceObserverInfo => "jakarta/enterprise/inject/build/compatible/spi/ObserverInfo" [
        ("eventType", "()Ljakarta/enterprise/lang/model/types/Type;", PUBLIC | ABSTRACT),
        ("qualifiers", "()Ljava/util/Collection;", PUBLIC | ABSTRACT),
        ("declaringClass", "()Ljakarta/enterprise/lang/model/declarations/ClassInfo;", PUBLIC | ABSTRACT),
        ("observerMethod", "()Ljakarta/enterprise/lang/model/declarations/MethodInfo;", PUBLIC | ABSTRACT),
        ("eventParameter", "()Ljakarta/enterprise/lang/model/declarations/ParameterInfo;", PUBLIC | ABSTRACT),
        ("bean", "()Ljakarta/enterprise/inject/build/compatible/spi/BeanInfo;", PUBLIC | ABSTRACT),
        ("isSynthetic", "()Z", PUBLIC | ABSTRACT),
        ("priority", "()I", PUBLIC | ABSTRACT),
        ("isAsync", "()Z", PUBLIC | ABSTRACT),
        ("reception", "()Ljakarta/enterprise/event/Reception;", PUBLIC | ABSTRACT),
        ("transactionPhase", "()Ljakarta/enterprise/event/TransactionPhase;", PUBLIC | ABSTRACT),
    ],
    BceParameterConfig => "jakarta/enterprise/inject/build/compatible/spi/ParameterConfig" [
        ("info", "()Ljakarta/enterprise/lang/model/declarations/ParameterInfo;", PUBLIC | ABSTRACT),
        ("addAnnotation", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/ParameterConfig;", PUBLIC | ABSTRACT),
        ("addAnnotation", "(Ljakarta/enterprise/lang/model/AnnotationInfo;)Ljakarta/enterprise/inject/build/compatible/spi/ParameterConfig;", PUBLIC | ABSTRACT),
        ("addAnnotation", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/build/compatible/spi/ParameterConfig;", PUBLIC | ABSTRACT),
        ("removeAnnotation", "(Ljava/util/function/Predicate;)Ljakarta/enterprise/inject/build/compatible/spi/ParameterConfig;", PUBLIC | ABSTRACT),
        ("removeAllAnnotations", "()Ljakarta/enterprise/inject/build/compatible/spi/ParameterConfig;", PUBLIC | ABSTRACT),
        ("removeAllAnnotations", "()Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("removeAnnotation", "(Ljava/util/function/Predicate;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("addAnnotation", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("addAnnotation", "(Ljakarta/enterprise/lang/model/AnnotationInfo;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("addAnnotation", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/DeclarationConfig;", PUBLIC | BRIDGE | SYNTHETIC),
        ("info", "()Ljakarta/enterprise/lang/model/declarations/DeclarationInfo;", PUBLIC | BRIDGE | SYNTHETIC),
    ],
    BceParameters => "jakarta/enterprise/inject/build/compatible/spi/Parameters" [
        ("get", "(Ljava/lang/String;Ljava/lang/Class;)Ljava/lang/Object;", PUBLIC | ABSTRACT),
        ("get", "(Ljava/lang/String;Ljava/lang/Class;Ljava/lang/Object;)Ljava/lang/Object;", PUBLIC | ABSTRACT),
    ],
    BceRegistration => "jakarta/enterprise/inject/build/compatible/spi/Registration" [
        ("types", "()[Ljava/lang/Class;", PUBLIC | ABSTRACT),
    ],
    BceScannedClasses => "jakarta/enterprise/inject/build/compatible/spi/ScannedClasses" [
        ("add", "(Ljava/lang/String;)V", PUBLIC | ABSTRACT),
    ],
    BceScopeInfo => "jakarta/enterprise/inject/build/compatible/spi/ScopeInfo" [
        ("annotation", "()Ljakarta/enterprise/lang/model/declarations/ClassInfo;", PUBLIC | ABSTRACT),
        ("name", "()Ljava/lang/String;", PUBLIC),
        ("isNormal", "()Z", PUBLIC | ABSTRACT),
    ],
    BceSkipIfPortableExtensionPresent => "jakarta/enterprise/inject/build/compatible/spi/SkipIfPortableExtensionPresent" [
        ("value", "()Ljava/lang/Class;", PUBLIC | ABSTRACT),
    ],
    BceStereotypeInfo => "jakarta/enterprise/inject/build/compatible/spi/StereotypeInfo" [
        ("defaultScope", "()Ljakarta/enterprise/inject/build/compatible/spi/ScopeInfo;", PUBLIC | ABSTRACT),
        ("interceptorBindings", "()Ljava/util/Collection;", PUBLIC | ABSTRACT),
        ("isAlternative", "()Z", PUBLIC | ABSTRACT),
        ("priority", "()Ljava/lang/Integer;", PUBLIC | ABSTRACT),
        ("isNamed", "()Z", PUBLIC | ABSTRACT),
    ],
    BceSynthesis => "jakarta/enterprise/inject/build/compatible/spi/Synthesis" [
    ],
    BceSyntheticBeanBuilder => "jakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder" [
        ("type", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("type", "(Ljakarta/enterprise/lang/model/declarations/ClassInfo;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("type", "(Ljakarta/enterprise/lang/model/types/Type;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("qualifier", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("qualifier", "(Ljakarta/enterprise/lang/model/AnnotationInfo;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("qualifier", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("scope", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("alternative", "(Z)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("priority", "(I)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("name", "(Ljava/lang/String;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("stereotype", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("stereotype", "(Ljakarta/enterprise/lang/model/declarations/ClassInfo;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;Z)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[Z)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;I)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[I)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;J)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[J)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;D)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[D)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;Ljava/lang/String;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[Ljava/lang/String;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;Ljava/lang/Enum;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[Ljava/lang/Enum;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;Ljakarta/enterprise/lang/model/declarations/ClassInfo;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[Ljakarta/enterprise/lang/model/declarations/ClassInfo;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;Ljakarta/enterprise/lang/model/AnnotationInfo;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[Ljakarta/enterprise/lang/model/AnnotationInfo;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;Ljakarta/enterprise/inject/build/compatible/spi/InvokerInfo;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[Ljakarta/enterprise/inject/build/compatible/spi/InvokerInfo;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("createWith", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("disposeWith", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
    ],
    BceSyntheticBeanCreator => "jakarta/enterprise/inject/build/compatible/spi/SyntheticBeanCreator" [
        ("create", "(Ljakarta/enterprise/inject/Instance;Ljakarta/enterprise/inject/build/compatible/spi/Parameters;)Ljava/lang/Object;", PUBLIC | ABSTRACT),
    ],
    BceSyntheticBeanDisposer => "jakarta/enterprise/inject/build/compatible/spi/SyntheticBeanDisposer" [
        ("dispose", "(Ljava/lang/Object;Ljakarta/enterprise/inject/Instance;Ljakarta/enterprise/inject/build/compatible/spi/Parameters;)V", PUBLIC | ABSTRACT),
    ],
    BceSyntheticComponents => "jakarta/enterprise/inject/build/compatible/spi/SyntheticComponents" [
        ("addBean", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticBeanBuilder;", PUBLIC | ABSTRACT),
        ("addObserver", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("addObserver", "(Ljakarta/enterprise/lang/model/types/Type;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
    ],
    BceSyntheticObserver => "jakarta/enterprise/inject/build/compatible/spi/SyntheticObserver" [
        ("observe", "(Ljakarta/enterprise/inject/spi/EventContext;Ljakarta/enterprise/inject/build/compatible/spi/Parameters;)V", PUBLIC | ABSTRACT),
    ],
    BceSyntheticObserverBuilder => "jakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder" [
        ("declaringClass", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("declaringClass", "(Ljakarta/enterprise/lang/model/declarations/ClassInfo;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("qualifier", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("qualifier", "(Ljakarta/enterprise/lang/model/AnnotationInfo;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("qualifier", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("priority", "(I)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("async", "(Z)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("transactionPhase", "(Ljakarta/enterprise/event/TransactionPhase;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;Z)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[Z)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;I)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[I)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;J)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[J)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;D)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[D)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;Ljava/lang/String;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[Ljava/lang/String;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;Ljava/lang/Enum;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[Ljava/lang/Enum;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;Ljakarta/enterprise/lang/model/declarations/ClassInfo;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[Ljakarta/enterprise/lang/model/declarations/ClassInfo;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;Ljakarta/enterprise/lang/model/AnnotationInfo;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[Ljakarta/enterprise/lang/model/AnnotationInfo;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;Ljakarta/enterprise/inject/build/compatible/spi/InvokerInfo;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("withParam", "(Ljava/lang/String;[Ljakarta/enterprise/inject/build/compatible/spi/InvokerInfo;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
        ("observeWith", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/build/compatible/spi/SyntheticObserverBuilder;", PUBLIC | ABSTRACT),
    ],
    BceTypes => "jakarta/enterprise/inject/build/compatible/spi/Types" [
        ("of", "(Ljava/lang/Class;)Ljakarta/enterprise/lang/model/types/Type;", PUBLIC | ABSTRACT),
        ("ofVoid", "()Ljakarta/enterprise/lang/model/types/VoidType;", PUBLIC | ABSTRACT),
        ("ofPrimitive", "(Ljakarta/enterprise/lang/model/types/PrimitiveType$PrimitiveKind;)Ljakarta/enterprise/lang/model/types/PrimitiveType;", PUBLIC | ABSTRACT),
        ("ofClass", "(Ljava/lang/String;)Ljakarta/enterprise/lang/model/types/ClassType;", PUBLIC | ABSTRACT),
        ("ofClass", "(Ljakarta/enterprise/lang/model/declarations/ClassInfo;)Ljakarta/enterprise/lang/model/types/ClassType;", PUBLIC | ABSTRACT),
        ("ofArray", "(Ljakarta/enterprise/lang/model/types/Type;I)Ljakarta/enterprise/lang/model/types/ArrayType;", PUBLIC | ABSTRACT),
        ("parameterized", "(Ljava/lang/Class;[Ljava/lang/Class;)Ljakarta/enterprise/lang/model/types/ParameterizedType;", PUBLIC | ABSTRACT | VARARGS),
        ("parameterized", "(Ljava/lang/Class;[Ljakarta/enterprise/lang/model/types/Type;)Ljakarta/enterprise/lang/model/types/ParameterizedType;", PUBLIC | ABSTRACT | VARARGS),
        ("parameterized", "(Ljakarta/enterprise/lang/model/types/ClassType;[Ljakarta/enterprise/lang/model/types/Type;)Ljakarta/enterprise/lang/model/types/ParameterizedType;", PUBLIC | ABSTRACT | VARARGS),
        ("wildcardWithUpperBound", "(Ljakarta/enterprise/lang/model/types/Type;)Ljakarta/enterprise/lang/model/types/WildcardType;", PUBLIC | ABSTRACT),
        ("wildcardWithLowerBound", "(Ljakarta/enterprise/lang/model/types/Type;)Ljakarta/enterprise/lang/model/types/WildcardType;", PUBLIC | ABSTRACT),
        ("wildcardUnbounded", "()Ljakarta/enterprise/lang/model/types/WildcardType;", PUBLIC | ABSTRACT),
    ],
    BceValidation => "jakarta/enterprise/inject/build/compatible/spi/Validation" [
    ],
    ModelAnnotationInfo => "jakarta/enterprise/lang/model/AnnotationInfo" [
        ("declaration", "()Ljakarta/enterprise/lang/model/declarations/ClassInfo;", PUBLIC | ABSTRACT),
        ("name", "()Ljava/lang/String;", PUBLIC),
        ("isRepeatable", "()Z", PUBLIC),
        ("hasMember", "(Ljava/lang/String;)Z", PUBLIC | ABSTRACT),
        ("member", "(Ljava/lang/String;)Ljakarta/enterprise/lang/model/AnnotationMember;", PUBLIC | ABSTRACT),
        ("hasValue", "()Z", PUBLIC),
        ("value", "()Ljakarta/enterprise/lang/model/AnnotationMember;", PUBLIC),
        ("members", "()Ljava/util/Map;", PUBLIC | ABSTRACT),
    ],
    ModelAnnotationMemberKind => "jakarta/enterprise/lang/model/AnnotationMember$Kind" [
        ("values", "()[Ljakarta/enterprise/lang/model/AnnotationMember$Kind;", PUBLIC | STATIC),
        ("valueOf", "(Ljava/lang/String;)Ljakarta/enterprise/lang/model/AnnotationMember$Kind;", PUBLIC | STATIC),
    ],
    ModelAnnotationMember => "jakarta/enterprise/lang/model/AnnotationMember" [
        ("kind", "()Ljakarta/enterprise/lang/model/AnnotationMember$Kind;", PUBLIC | ABSTRACT),
        ("isBoolean", "()Z", PUBLIC),
        ("isByte", "()Z", PUBLIC),
        ("isShort", "()Z", PUBLIC),
        ("isInt", "()Z", PUBLIC),
        ("isLong", "()Z", PUBLIC),
        ("isFloat", "()Z", PUBLIC),
        ("isDouble", "()Z", PUBLIC),
        ("isChar", "()Z", PUBLIC),
        ("isString", "()Z", PUBLIC),
        ("isEnum", "()Z", PUBLIC),
        ("isClass", "()Z", PUBLIC),
        ("isNestedAnnotation", "()Z", PUBLIC),
        ("isArray", "()Z", PUBLIC),
        ("asBoolean", "()Z", PUBLIC | ABSTRACT),
        ("asByte", "()B", PUBLIC | ABSTRACT),
        ("asShort", "()S", PUBLIC | ABSTRACT),
        ("asInt", "()I", PUBLIC | ABSTRACT),
        ("asLong", "()J", PUBLIC | ABSTRACT),
        ("asFloat", "()F", PUBLIC | ABSTRACT),
        ("asDouble", "()D", PUBLIC | ABSTRACT),
        ("asChar", "()C", PUBLIC | ABSTRACT),
        ("asString", "()Ljava/lang/String;", PUBLIC | ABSTRACT),
        ("asEnum", "(Ljava/lang/Class;)Ljava/lang/Enum;", PUBLIC | ABSTRACT),
        ("asEnumClass", "()Ljakarta/enterprise/lang/model/declarations/ClassInfo;", PUBLIC | ABSTRACT),
        ("asEnumConstant", "()Ljava/lang/String;", PUBLIC | ABSTRACT),
        ("asType", "()Ljakarta/enterprise/lang/model/types/Type;", PUBLIC | ABSTRACT),
        ("asNestedAnnotation", "()Ljakarta/enterprise/lang/model/AnnotationInfo;", PUBLIC | ABSTRACT),
        ("asArray", "()Ljava/util/List;", PUBLIC | ABSTRACT),
    ],
    ModelAnnotationTarget => "jakarta/enterprise/lang/model/AnnotationTarget" [
        ("isDeclaration", "()Z", PUBLIC | ABSTRACT),
        ("isType", "()Z", PUBLIC | ABSTRACT),
        ("asDeclaration", "()Ljakarta/enterprise/lang/model/declarations/DeclarationInfo;", PUBLIC | ABSTRACT),
        ("asType", "()Ljakarta/enterprise/lang/model/types/Type;", PUBLIC | ABSTRACT),
        ("hasAnnotation", "(Ljava/lang/Class;)Z", PUBLIC | ABSTRACT),
        ("hasAnnotation", "(Ljava/util/function/Predicate;)Z", PUBLIC | ABSTRACT),
        ("annotation", "(Ljava/lang/Class;)Ljakarta/enterprise/lang/model/AnnotationInfo;", PUBLIC | ABSTRACT),
        ("repeatableAnnotation", "(Ljava/lang/Class;)Ljava/util/Collection;", PUBLIC | ABSTRACT),
        ("annotations", "(Ljava/util/function/Predicate;)Ljava/util/Collection;", PUBLIC | ABSTRACT),
        ("annotations", "()Ljava/util/Collection;", PUBLIC | ABSTRACT),
    ],
    ModelClassInfo => "jakarta/enterprise/lang/model/declarations/ClassInfo" [
        ("name", "()Ljava/lang/String;", PUBLIC | ABSTRACT),
        ("simpleName", "()Ljava/lang/String;", PUBLIC | ABSTRACT),
        ("packageInfo", "()Ljakarta/enterprise/lang/model/declarations/PackageInfo;", PUBLIC | ABSTRACT),
        ("typeParameters", "()Ljava/util/List;", PUBLIC | ABSTRACT),
        ("superClass", "()Ljakarta/enterprise/lang/model/types/Type;", PUBLIC | ABSTRACT),
        ("superClassDeclaration", "()Ljakarta/enterprise/lang/model/declarations/ClassInfo;", PUBLIC | ABSTRACT),
        ("superInterfaces", "()Ljava/util/List;", PUBLIC | ABSTRACT),
        ("superInterfacesDeclarations", "()Ljava/util/List;", PUBLIC | ABSTRACT),
        ("isPlainClass", "()Z", PUBLIC | ABSTRACT),
        ("isInterface", "()Z", PUBLIC | ABSTRACT),
        ("isEnum", "()Z", PUBLIC | ABSTRACT),
        ("isAnnotation", "()Z", PUBLIC | ABSTRACT),
        ("isRecord", "()Z", PUBLIC | ABSTRACT),
        ("isAbstract", "()Z", PUBLIC | ABSTRACT),
        ("isFinal", "()Z", PUBLIC | ABSTRACT),
        ("modifiers", "()I", PUBLIC | ABSTRACT),
        ("constructors", "()Ljava/util/Collection;", PUBLIC | ABSTRACT),
        ("methods", "()Ljava/util/Collection;", PUBLIC | ABSTRACT),
        ("fields", "()Ljava/util/Collection;", PUBLIC | ABSTRACT),
        ("recordComponents", "()Ljava/util/Collection;", PUBLIC | ABSTRACT),
        ("kind", "()Ljakarta/enterprise/lang/model/declarations/DeclarationInfo$Kind;", PUBLIC),
        ("asClass", "()Ljakarta/enterprise/lang/model/declarations/ClassInfo;", PUBLIC),
    ],
    ModelDeclarationInfoKind => "jakarta/enterprise/lang/model/declarations/DeclarationInfo$Kind" [
        ("values", "()[Ljakarta/enterprise/lang/model/declarations/DeclarationInfo$Kind;", PUBLIC | STATIC),
        ("valueOf", "(Ljava/lang/String;)Ljakarta/enterprise/lang/model/declarations/DeclarationInfo$Kind;", PUBLIC | STATIC),
    ],
    ModelDeclarationInfo => "jakarta/enterprise/lang/model/declarations/DeclarationInfo" [
        ("isDeclaration", "()Z", PUBLIC),
        ("isType", "()Z", PUBLIC),
        ("asDeclaration", "()Ljakarta/enterprise/lang/model/declarations/DeclarationInfo;", PUBLIC),
        ("asType", "()Ljakarta/enterprise/lang/model/types/Type;", PUBLIC),
        ("kind", "()Ljakarta/enterprise/lang/model/declarations/DeclarationInfo$Kind;", PUBLIC | ABSTRACT),
        ("isPackage", "()Z", PUBLIC),
        ("isClass", "()Z", PUBLIC),
        ("isMethod", "()Z", PUBLIC),
        ("isParameter", "()Z", PUBLIC),
        ("isField", "()Z", PUBLIC),
        ("isRecordComponent", "()Z", PUBLIC),
        ("asPackage", "()Ljakarta/enterprise/lang/model/declarations/PackageInfo;", PUBLIC),
        ("asClass", "()Ljakarta/enterprise/lang/model/declarations/ClassInfo;", PUBLIC),
        ("asMethod", "()Ljakarta/enterprise/lang/model/declarations/MethodInfo;", PUBLIC),
        ("asParameter", "()Ljakarta/enterprise/lang/model/declarations/ParameterInfo;", PUBLIC),
        ("asField", "()Ljakarta/enterprise/lang/model/declarations/FieldInfo;", PUBLIC),
        ("asRecordComponent", "()Ljakarta/enterprise/lang/model/declarations/RecordComponentInfo;", PUBLIC),
    ],
    ModelFieldInfo => "jakarta/enterprise/lang/model/declarations/FieldInfo" [
        ("name", "()Ljava/lang/String;", PUBLIC | ABSTRACT),
        ("type", "()Ljakarta/enterprise/lang/model/types/Type;", PUBLIC | ABSTRACT),
        ("isStatic", "()Z", PUBLIC | ABSTRACT),
        ("isFinal", "()Z", PUBLIC | ABSTRACT),
        ("modifiers", "()I", PUBLIC | ABSTRACT),
        ("declaringClass", "()Ljakarta/enterprise/lang/model/declarations/ClassInfo;", PUBLIC | ABSTRACT),
        ("kind", "()Ljakarta/enterprise/lang/model/declarations/DeclarationInfo$Kind;", PUBLIC),
        ("asField", "()Ljakarta/enterprise/lang/model/declarations/FieldInfo;", PUBLIC),
    ],
    ModelMethodInfo => "jakarta/enterprise/lang/model/declarations/MethodInfo" [
        ("name", "()Ljava/lang/String;", PUBLIC | ABSTRACT),
        ("parameters", "()Ljava/util/List;", PUBLIC | ABSTRACT),
        ("returnType", "()Ljakarta/enterprise/lang/model/types/Type;", PUBLIC | ABSTRACT),
        ("receiverType", "()Ljakarta/enterprise/lang/model/types/Type;", PUBLIC | ABSTRACT),
        ("throwsTypes", "()Ljava/util/List;", PUBLIC | ABSTRACT),
        ("typeParameters", "()Ljava/util/List;", PUBLIC | ABSTRACT),
        ("isConstructor", "()Z", PUBLIC | ABSTRACT),
        ("isStatic", "()Z", PUBLIC | ABSTRACT),
        ("isAbstract", "()Z", PUBLIC | ABSTRACT),
        ("isFinal", "()Z", PUBLIC | ABSTRACT),
        ("modifiers", "()I", PUBLIC | ABSTRACT),
        ("declaringClass", "()Ljakarta/enterprise/lang/model/declarations/ClassInfo;", PUBLIC | ABSTRACT),
        ("kind", "()Ljakarta/enterprise/lang/model/declarations/DeclarationInfo$Kind;", PUBLIC),
        ("asMethod", "()Ljakarta/enterprise/lang/model/declarations/MethodInfo;", PUBLIC),
    ],
    ModelPackageInfo => "jakarta/enterprise/lang/model/declarations/PackageInfo" [
        ("name", "()Ljava/lang/String;", PUBLIC | ABSTRACT),
        ("kind", "()Ljakarta/enterprise/lang/model/declarations/DeclarationInfo$Kind;", PUBLIC),
        ("asPackage", "()Ljakarta/enterprise/lang/model/declarations/PackageInfo;", PUBLIC),
    ],
    ModelParameterInfo => "jakarta/enterprise/lang/model/declarations/ParameterInfo" [
        ("name", "()Ljava/lang/String;", PUBLIC | ABSTRACT),
        ("type", "()Ljakarta/enterprise/lang/model/types/Type;", PUBLIC | ABSTRACT),
        ("declaringMethod", "()Ljakarta/enterprise/lang/model/declarations/MethodInfo;", PUBLIC | ABSTRACT),
        ("kind", "()Ljakarta/enterprise/lang/model/declarations/DeclarationInfo$Kind;", PUBLIC),
        ("asParameter", "()Ljakarta/enterprise/lang/model/declarations/ParameterInfo;", PUBLIC),
    ],
    ModelRecordComponentInfo => "jakarta/enterprise/lang/model/declarations/RecordComponentInfo" [
        ("name", "()Ljava/lang/String;", PUBLIC | ABSTRACT),
        ("type", "()Ljakarta/enterprise/lang/model/types/Type;", PUBLIC | ABSTRACT),
        ("field", "()Ljakarta/enterprise/lang/model/declarations/FieldInfo;", PUBLIC | ABSTRACT),
        ("accessor", "()Ljakarta/enterprise/lang/model/declarations/MethodInfo;", PUBLIC | ABSTRACT),
        ("declaringRecord", "()Ljakarta/enterprise/lang/model/declarations/ClassInfo;", PUBLIC | ABSTRACT),
        ("kind", "()Ljakarta/enterprise/lang/model/declarations/DeclarationInfo$Kind;", PUBLIC),
        ("asRecordComponent", "()Ljakarta/enterprise/lang/model/declarations/RecordComponentInfo;", PUBLIC),
    ],
    ModelArrayType => "jakarta/enterprise/lang/model/types/ArrayType" [
        ("componentType", "()Ljakarta/enterprise/lang/model/types/Type;", PUBLIC | ABSTRACT),
        ("kind", "()Ljakarta/enterprise/lang/model/types/Type$Kind;", PUBLIC),
        ("asArray", "()Ljakarta/enterprise/lang/model/types/ArrayType;", PUBLIC),
    ],
    ModelClassType => "jakarta/enterprise/lang/model/types/ClassType" [
        ("declaration", "()Ljakarta/enterprise/lang/model/declarations/ClassInfo;", PUBLIC | ABSTRACT),
        ("kind", "()Ljakarta/enterprise/lang/model/types/Type$Kind;", PUBLIC),
        ("asClass", "()Ljakarta/enterprise/lang/model/types/ClassType;", PUBLIC),
    ],
    ModelParameterizedType => "jakarta/enterprise/lang/model/types/ParameterizedType" [
        ("genericClass", "()Ljakarta/enterprise/lang/model/types/ClassType;", PUBLIC | ABSTRACT),
        ("typeArguments", "()Ljava/util/List;", PUBLIC | ABSTRACT),
        ("declaration", "()Ljakarta/enterprise/lang/model/declarations/ClassInfo;", PUBLIC),
        ("kind", "()Ljakarta/enterprise/lang/model/types/Type$Kind;", PUBLIC),
        ("asParameterizedType", "()Ljakarta/enterprise/lang/model/types/ParameterizedType;", PUBLIC),
    ],
    ModelPrimitiveTypePrimitiveKind => "jakarta/enterprise/lang/model/types/PrimitiveType$PrimitiveKind" [
        ("values", "()[Ljakarta/enterprise/lang/model/types/PrimitiveType$PrimitiveKind;", PUBLIC | STATIC),
        ("valueOf", "(Ljava/lang/String;)Ljakarta/enterprise/lang/model/types/PrimitiveType$PrimitiveKind;", PUBLIC | STATIC),
    ],
    ModelPrimitiveType => "jakarta/enterprise/lang/model/types/PrimitiveType" [
        ("name", "()Ljava/lang/String;", PUBLIC | ABSTRACT),
        ("primitiveKind", "()Ljakarta/enterprise/lang/model/types/PrimitiveType$PrimitiveKind;", PUBLIC | ABSTRACT),
        ("isBoolean", "()Z", PUBLIC),
        ("isByte", "()Z", PUBLIC),
        ("isShort", "()Z", PUBLIC),
        ("isInt", "()Z", PUBLIC),
        ("isLong", "()Z", PUBLIC),
        ("isFloat", "()Z", PUBLIC),
        ("isDouble", "()Z", PUBLIC),
        ("isChar", "()Z", PUBLIC),
        ("kind", "()Ljakarta/enterprise/lang/model/types/Type$Kind;", PUBLIC),
        ("asPrimitive", "()Ljakarta/enterprise/lang/model/types/PrimitiveType;", PUBLIC),
    ],
    ModelTypeKind => "jakarta/enterprise/lang/model/types/Type$Kind" [
        ("values", "()[Ljakarta/enterprise/lang/model/types/Type$Kind;", PUBLIC | STATIC),
        ("valueOf", "(Ljava/lang/String;)Ljakarta/enterprise/lang/model/types/Type$Kind;", PUBLIC | STATIC),
    ],
    ModelType => "jakarta/enterprise/lang/model/types/Type" [
        ("isDeclaration", "()Z", PUBLIC),
        ("isType", "()Z", PUBLIC),
        ("asDeclaration", "()Ljakarta/enterprise/lang/model/declarations/DeclarationInfo;", PUBLIC),
        ("asType", "()Ljakarta/enterprise/lang/model/types/Type;", PUBLIC),
        ("kind", "()Ljakarta/enterprise/lang/model/types/Type$Kind;", PUBLIC | ABSTRACT),
        ("isVoid", "()Z", PUBLIC),
        ("isPrimitive", "()Z", PUBLIC),
        ("isClass", "()Z", PUBLIC),
        ("isArray", "()Z", PUBLIC),
        ("isParameterizedType", "()Z", PUBLIC),
        ("isTypeVariable", "()Z", PUBLIC),
        ("isWildcardType", "()Z", PUBLIC),
        ("asVoid", "()Ljakarta/enterprise/lang/model/types/VoidType;", PUBLIC),
        ("asPrimitive", "()Ljakarta/enterprise/lang/model/types/PrimitiveType;", PUBLIC),
        ("asClass", "()Ljakarta/enterprise/lang/model/types/ClassType;", PUBLIC),
        ("asArray", "()Ljakarta/enterprise/lang/model/types/ArrayType;", PUBLIC),
        ("asParameterizedType", "()Ljakarta/enterprise/lang/model/types/ParameterizedType;", PUBLIC),
        ("asTypeVariable", "()Ljakarta/enterprise/lang/model/types/TypeVariable;", PUBLIC),
        ("asWildcardType", "()Ljakarta/enterprise/lang/model/types/WildcardType;", PUBLIC),
    ],
    ModelTypeVariable => "jakarta/enterprise/lang/model/types/TypeVariable" [
        ("name", "()Ljava/lang/String;", PUBLIC | ABSTRACT),
        ("bounds", "()Ljava/util/List;", PUBLIC | ABSTRACT),
        ("kind", "()Ljakarta/enterprise/lang/model/types/Type$Kind;", PUBLIC),
        ("asTypeVariable", "()Ljakarta/enterprise/lang/model/types/TypeVariable;", PUBLIC),
    ],
    ModelVoidType => "jakarta/enterprise/lang/model/types/VoidType" [
        ("name", "()Ljava/lang/String;", PUBLIC | ABSTRACT),
        ("kind", "()Ljakarta/enterprise/lang/model/types/Type$Kind;", PUBLIC),
        ("asVoid", "()Ljakarta/enterprise/lang/model/types/VoidType;", PUBLIC),
    ],
    ModelWildcardType => "jakarta/enterprise/lang/model/types/WildcardType" [
        ("upperBound", "()Ljakarta/enterprise/lang/model/types/Type;", PUBLIC | ABSTRACT),
        ("lowerBound", "()Ljakarta/enterprise/lang/model/types/Type;", PUBLIC | ABSTRACT),
        ("kind", "()Ljakarta/enterprise/lang/model/types/Type$Kind;", PUBLIC),
        ("asWildcardType", "()Ljakarta/enterprise/lang/model/types/WildcardType;", PUBLIC),
    ],
    AfterBeanDiscovery => "jakarta/enterprise/inject/spi/AfterBeanDiscovery" [
        ("addDefinitionError", "(Ljava/lang/Throwable;)V", PUBLIC | ABSTRACT),
        ("addBean", "(Ljakarta/enterprise/inject/spi/Bean;)V", PUBLIC | ABSTRACT),
        ("addBean", "()Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("addObserverMethod", "(Ljakarta/enterprise/inject/spi/ObserverMethod;)V", PUBLIC | ABSTRACT),
        ("addObserverMethod", "()Ljakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator;", PUBLIC | ABSTRACT),
        ("addContext", "(Ljakarta/enterprise/context/spi/Context;)V", PUBLIC | ABSTRACT),
        ("getAnnotatedType", "(Ljava/lang/Class;Ljava/lang/String;)Ljakarta/enterprise/inject/spi/AnnotatedType;", PUBLIC | ABSTRACT),
        ("getAnnotatedTypes", "(Ljava/lang/Class;)Ljava/lang/Iterable;", PUBLIC | ABSTRACT),
    ],
    AfterDeploymentValidation => "jakarta/enterprise/inject/spi/AfterDeploymentValidation" [
        ("addDeploymentProblem", "(Ljava/lang/Throwable;)V", PUBLIC | ABSTRACT),
    ],
    AfterTypeDiscovery => "jakarta/enterprise/inject/spi/AfterTypeDiscovery" [
        ("getAlternatives", "()Ljava/util/List;", PUBLIC | ABSTRACT),
        ("getInterceptors", "()Ljava/util/List;", PUBLIC | ABSTRACT),
        ("getDecorators", "()Ljava/util/List;", PUBLIC | ABSTRACT),
        ("addAnnotatedType", "(Ljakarta/enterprise/inject/spi/AnnotatedType;Ljava/lang/String;)V", PUBLIC | ABSTRACT),
        ("addAnnotatedType", "(Ljava/lang/Class;Ljava/lang/String;)Ljakarta/enterprise/inject/spi/configurator/AnnotatedTypeConfigurator;", PUBLIC | ABSTRACT),
    ],
    Annotated => "jakarta/enterprise/inject/spi/Annotated" [
        ("getBaseType", "()Ljava/lang/reflect/Type;", PUBLIC | ABSTRACT),
        ("getTypeClosure", "()Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("getAnnotation", "(Ljava/lang/Class;)Ljava/lang/annotation/Annotation;", PUBLIC | ABSTRACT),
        ("getAnnotations", "(Ljava/lang/Class;)Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("getAnnotations", "()Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("isAnnotationPresent", "(Ljava/lang/Class;)Z", PUBLIC | ABSTRACT),
    ],
    AnnotatedCallable => "jakarta/enterprise/inject/spi/AnnotatedCallable" [
        ("getParameters", "()Ljava/util/List;", PUBLIC | ABSTRACT),
    ],
    AnnotatedConstructor => "jakarta/enterprise/inject/spi/AnnotatedConstructor" [
        ("getJavaMember", "()Ljava/lang/reflect/Constructor;", PUBLIC | ABSTRACT),
        ("getAnnotations", "(Ljava/lang/Class;)Ljava/util/Set;", PUBLIC),
        ("getJavaMember", "()Ljava/lang/reflect/Member;", PUBLIC | 0x1040),
    ],
    AnnotatedField => "jakarta/enterprise/inject/spi/AnnotatedField" [
        ("getJavaMember", "()Ljava/lang/reflect/Field;", PUBLIC | ABSTRACT),
        ("getAnnotations", "(Ljava/lang/Class;)Ljava/util/Set;", PUBLIC),
        ("getJavaMember", "()Ljava/lang/reflect/Member;", PUBLIC | 0x1040),
    ],
    AnnotatedMember => "jakarta/enterprise/inject/spi/AnnotatedMember" [
        ("getJavaMember", "()Ljava/lang/reflect/Member;", PUBLIC | ABSTRACT),
        ("isStatic", "()Z", PUBLIC | ABSTRACT),
        ("getDeclaringType", "()Ljakarta/enterprise/inject/spi/AnnotatedType;", PUBLIC | ABSTRACT),
    ],
    AnnotatedMethod => "jakarta/enterprise/inject/spi/AnnotatedMethod" [
        ("getJavaMember", "()Ljava/lang/reflect/Method;", PUBLIC | ABSTRACT),
        ("getAnnotations", "(Ljava/lang/Class;)Ljava/util/Set;", PUBLIC),
        ("getJavaMember", "()Ljava/lang/reflect/Member;", PUBLIC | 0x1040),
    ],
    AnnotatedParameter => "jakarta/enterprise/inject/spi/AnnotatedParameter" [
        ("getPosition", "()I", PUBLIC | ABSTRACT),
        ("getDeclaringCallable", "()Ljakarta/enterprise/inject/spi/AnnotatedCallable;", PUBLIC | ABSTRACT),
        ("getJavaParameter", "()Ljava/lang/reflect/Parameter;", PUBLIC),
        ("getAnnotations", "(Ljava/lang/Class;)Ljava/util/Set;", PUBLIC),
    ],
    AnnotatedType => "jakarta/enterprise/inject/spi/AnnotatedType" [
        ("getJavaClass", "()Ljava/lang/Class;", PUBLIC | ABSTRACT),
        ("getConstructors", "()Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("getMethods", "()Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("getFields", "()Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("getAnnotations", "(Ljava/lang/Class;)Ljava/util/Set;", PUBLIC),
    ],
    Bean => "jakarta/enterprise/inject/spi/Bean" [
        ("getBeanClass", "()Ljava/lang/Class;", PUBLIC | ABSTRACT),
        ("getInjectionPoints", "()Ljava/util/Set;", PUBLIC | ABSTRACT),
    ],
    BeanAttributes => "jakarta/enterprise/inject/spi/BeanAttributes" [
        ("getTypes", "()Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("getQualifiers", "()Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("getScope", "()Ljava/lang/Class;", PUBLIC | ABSTRACT),
        ("getName", "()Ljava/lang/String;", PUBLIC | ABSTRACT),
        ("getStereotypes", "()Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("isAlternative", "()Z", PUBLIC | ABSTRACT),
    ],
    BeanContainer => "jakarta/enterprise/inject/spi/BeanContainer" [
        ("getReference", "(Ljakarta/enterprise/inject/spi/Bean;Ljava/lang/reflect/Type;Ljakarta/enterprise/context/spi/CreationalContext;)Ljava/lang/Object;", PUBLIC | ABSTRACT),
        ("createCreationalContext", "(Ljakarta/enterprise/context/spi/Contextual;)Ljakarta/enterprise/context/spi/CreationalContext;", PUBLIC | ABSTRACT),
        ("getBeans", "(Ljava/lang/reflect/Type;[Ljava/lang/annotation/Annotation;)Ljava/util/Set;", PUBLIC | ABSTRACT | 0x80),
        ("getBeans", "(Ljava/lang/String;)Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("resolve", "(Ljava/util/Set;)Ljakarta/enterprise/inject/spi/Bean;", PUBLIC | ABSTRACT),
        ("resolveObserverMethods", "(Ljava/lang/Object;[Ljava/lang/annotation/Annotation;)Ljava/util/Set;", PUBLIC | ABSTRACT | 0x80),
        ("resolveInterceptors", "(Ljakarta/enterprise/inject/spi/InterceptionType;[Ljava/lang/annotation/Annotation;)Ljava/util/List;", PUBLIC | ABSTRACT | 0x80),
        ("isScope", "(Ljava/lang/Class;)Z", PUBLIC | ABSTRACT),
        ("isNormalScope", "(Ljava/lang/Class;)Z", PUBLIC | ABSTRACT),
        ("isQualifier", "(Ljava/lang/Class;)Z", PUBLIC | ABSTRACT),
        ("isStereotype", "(Ljava/lang/Class;)Z", PUBLIC | ABSTRACT),
        ("isInterceptorBinding", "(Ljava/lang/Class;)Z", PUBLIC | ABSTRACT),
        ("getContext", "(Ljava/lang/Class;)Ljakarta/enterprise/context/spi/Context;", PUBLIC | ABSTRACT),
        ("getContexts", "(Ljava/lang/Class;)Ljava/util/Collection;", PUBLIC | ABSTRACT),
        ("getEvent", "()Ljakarta/enterprise/event/Event;", PUBLIC | ABSTRACT),
        ("createInstance", "()Ljakarta/enterprise/inject/Instance;", PUBLIC | ABSTRACT),
        ("isMatchingBean", "(Ljava/util/Set;Ljava/util/Set;Ljava/lang/reflect/Type;Ljava/util/Set;)Z", PUBLIC | ABSTRACT),
        ("isMatchingEvent", "(Ljava/lang/reflect/Type;Ljava/util/Set;Ljava/lang/reflect/Type;Ljava/util/Set;)Z", PUBLIC | ABSTRACT),
    ],
    BeanManager => "jakarta/enterprise/inject/spi/BeanManager" [
        ("getInjectableReference", "(Ljakarta/enterprise/inject/spi/InjectionPoint;Ljakarta/enterprise/context/spi/CreationalContext;)Ljava/lang/Object;", PUBLIC | ABSTRACT),
        ("getPassivationCapableBean", "(Ljava/lang/String;)Ljakarta/enterprise/inject/spi/Bean;", PUBLIC | ABSTRACT),
        ("validate", "(Ljakarta/enterprise/inject/spi/InjectionPoint;)V", PUBLIC | ABSTRACT),
        ("resolveDecorators", "(Ljava/util/Set;[Ljava/lang/annotation/Annotation;)Ljava/util/List;", PUBLIC | ABSTRACT | 0x80),
        ("isPassivatingScope", "(Ljava/lang/Class;)Z", PUBLIC | ABSTRACT),
        ("getInterceptorBindingDefinition", "(Ljava/lang/Class;)Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("getStereotypeDefinition", "(Ljava/lang/Class;)Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("areQualifiersEquivalent", "(Ljava/lang/annotation/Annotation;Ljava/lang/annotation/Annotation;)Z", PUBLIC | ABSTRACT),
        ("areInterceptorBindingsEquivalent", "(Ljava/lang/annotation/Annotation;Ljava/lang/annotation/Annotation;)Z", PUBLIC | ABSTRACT),
        ("getQualifierHashCode", "(Ljava/lang/annotation/Annotation;)I", PUBLIC | ABSTRACT),
        ("getInterceptorBindingHashCode", "(Ljava/lang/annotation/Annotation;)I", PUBLIC | ABSTRACT),
        ("getELResolver", "()Ljakarta/el/ELResolver;", PUBLIC | ABSTRACT),
        ("wrapExpressionFactory", "(Ljakarta/el/ExpressionFactory;)Ljakarta/el/ExpressionFactory;", PUBLIC | ABSTRACT),
        ("createAnnotatedType", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/spi/AnnotatedType;", PUBLIC | ABSTRACT),
        ("getInjectionTargetFactory", "(Ljakarta/enterprise/inject/spi/AnnotatedType;)Ljakarta/enterprise/inject/spi/InjectionTargetFactory;", PUBLIC | ABSTRACT),
        ("getProducerFactory", "(Ljakarta/enterprise/inject/spi/AnnotatedField;Ljakarta/enterprise/inject/spi/Bean;)Ljakarta/enterprise/inject/spi/ProducerFactory;", PUBLIC | ABSTRACT),
        ("getProducerFactory", "(Ljakarta/enterprise/inject/spi/AnnotatedMethod;Ljakarta/enterprise/inject/spi/Bean;)Ljakarta/enterprise/inject/spi/ProducerFactory;", PUBLIC | ABSTRACT),
        ("createBeanAttributes", "(Ljakarta/enterprise/inject/spi/AnnotatedType;)Ljakarta/enterprise/inject/spi/BeanAttributes;", PUBLIC | ABSTRACT),
        ("createBeanAttributes", "(Ljakarta/enterprise/inject/spi/AnnotatedMember;)Ljakarta/enterprise/inject/spi/BeanAttributes;", PUBLIC | ABSTRACT),
        ("createBean", "(Ljakarta/enterprise/inject/spi/BeanAttributes;Ljava/lang/Class;Ljakarta/enterprise/inject/spi/InjectionTargetFactory;)Ljakarta/enterprise/inject/spi/Bean;", PUBLIC | ABSTRACT),
        ("createBean", "(Ljakarta/enterprise/inject/spi/BeanAttributes;Ljava/lang/Class;Ljakarta/enterprise/inject/spi/ProducerFactory;)Ljakarta/enterprise/inject/spi/Bean;", PUBLIC | ABSTRACT),
        ("createInjectionPoint", "(Ljakarta/enterprise/inject/spi/AnnotatedField;)Ljakarta/enterprise/inject/spi/InjectionPoint;", PUBLIC | ABSTRACT),
        ("createInjectionPoint", "(Ljakarta/enterprise/inject/spi/AnnotatedParameter;)Ljakarta/enterprise/inject/spi/InjectionPoint;", PUBLIC | ABSTRACT),
        ("getExtension", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/spi/Extension;", PUBLIC | ABSTRACT),
        ("createInterceptionFactory", "(Ljakarta/enterprise/context/spi/CreationalContext;Ljava/lang/Class;)Ljakarta/enterprise/inject/spi/InterceptionFactory;", PUBLIC | ABSTRACT),
    ],
    BeforeBeanDiscovery => "jakarta/enterprise/inject/spi/BeforeBeanDiscovery" [
        ("addQualifier", "(Ljava/lang/Class;)V", PUBLIC | ABSTRACT),
        ("addQualifier", "(Ljakarta/enterprise/inject/spi/AnnotatedType;)V", PUBLIC | ABSTRACT),
        ("addScope", "(Ljava/lang/Class;ZZ)V", PUBLIC | ABSTRACT),
        ("addStereotype", "(Ljava/lang/Class;[Ljava/lang/annotation/Annotation;)V", PUBLIC | ABSTRACT | 0x80),
        ("addInterceptorBinding", "(Ljakarta/enterprise/inject/spi/AnnotatedType;)V", PUBLIC | ABSTRACT),
        ("addInterceptorBinding", "(Ljava/lang/Class;[Ljava/lang/annotation/Annotation;)V", PUBLIC | ABSTRACT | 0x80),
        ("addAnnotatedType", "(Ljakarta/enterprise/inject/spi/AnnotatedType;Ljava/lang/String;)V", PUBLIC | ABSTRACT),
        ("addAnnotatedType", "(Ljava/lang/Class;Ljava/lang/String;)Ljakarta/enterprise/inject/spi/configurator/AnnotatedTypeConfigurator;", PUBLIC | ABSTRACT),
        ("configureQualifier", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/spi/configurator/AnnotatedTypeConfigurator;", PUBLIC | ABSTRACT),
        ("configureInterceptorBinding", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/spi/configurator/AnnotatedTypeConfigurator;", PUBLIC | ABSTRACT),
    ],
    BeforeShutdown => "jakarta/enterprise/inject/spi/BeforeShutdown" [
    ],
    CDI => "jakarta/enterprise/inject/spi/CDI" [
        ("<init>", "()V", PUBLIC),
        ("current", "()Ljakarta/enterprise/inject/spi/CDI;", PUBLIC | STATIC),
        ("setCDIProvider", "(Ljakarta/enterprise/inject/spi/CDIProvider;)V", PUBLIC | STATIC),
        ("getBeanManager", "()Ljakarta/enterprise/inject/spi/BeanManager;", PUBLIC | ABSTRACT),
        ("getBeanContainer", "()Ljakarta/enterprise/inject/spi/BeanContainer;", PUBLIC),
    ],
    CDIProvider => "jakarta/enterprise/inject/spi/CDIProvider" [
        ("getCDI", "()Ljakarta/enterprise/inject/spi/CDI;", PUBLIC | ABSTRACT),
        ("getPriority", "()I", PUBLIC),
    ],
    Decorator => "jakarta/enterprise/inject/spi/Decorator" [
        ("getDelegateType", "()Ljava/lang/reflect/Type;", PUBLIC | ABSTRACT),
        ("getDelegateQualifiers", "()Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("getDecoratedTypes", "()Ljava/util/Set;", PUBLIC | ABSTRACT),
    ],
    DefinitionException => "jakarta/enterprise/inject/spi/DefinitionException" [
        ("<init>", "(Ljava/lang/String;Ljava/lang/Throwable;)V", PUBLIC),
        ("<init>", "(Ljava/lang/String;)V", PUBLIC),
        ("<init>", "(Ljava/lang/Throwable;)V", PUBLIC),
    ],
    DeploymentException => "jakarta/enterprise/inject/spi/DeploymentException" [
        ("<init>", "(Ljava/lang/String;Ljava/lang/Throwable;)V", PUBLIC),
        ("<init>", "(Ljava/lang/String;)V", PUBLIC),
        ("<init>", "(Ljava/lang/Throwable;)V", PUBLIC),
    ],
    EventContext => "jakarta/enterprise/inject/spi/EventContext" [
        ("getEvent", "()Ljava/lang/Object;", PUBLIC | ABSTRACT),
        ("getMetadata", "()Ljakarta/enterprise/inject/spi/EventMetadata;", PUBLIC | ABSTRACT),
    ],
    EventMetadata => "jakarta/enterprise/inject/spi/EventMetadata" [
        ("getQualifiers", "()Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("getInjectionPoint", "()Ljakarta/enterprise/inject/spi/InjectionPoint;", PUBLIC | ABSTRACT),
        ("getType", "()Ljava/lang/reflect/Type;", PUBLIC | ABSTRACT),
    ],
    Extension => "jakarta/enterprise/inject/spi/Extension" [
    ],
    InjectionPoint => "jakarta/enterprise/inject/spi/InjectionPoint" [
        ("getType", "()Ljava/lang/reflect/Type;", PUBLIC | ABSTRACT),
        ("getQualifiers", "()Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("getBean", "()Ljakarta/enterprise/inject/spi/Bean;", PUBLIC | ABSTRACT),
        ("getMember", "()Ljava/lang/reflect/Member;", PUBLIC | ABSTRACT),
        ("getAnnotated", "()Ljakarta/enterprise/inject/spi/Annotated;", PUBLIC | ABSTRACT),
        ("isDelegate", "()Z", PUBLIC | ABSTRACT),
        ("isTransient", "()Z", PUBLIC | ABSTRACT),
    ],
    InjectionTarget => "jakarta/enterprise/inject/spi/InjectionTarget" [
        ("inject", "(Ljava/lang/Object;Ljakarta/enterprise/context/spi/CreationalContext;)V", PUBLIC | ABSTRACT),
        ("postConstruct", "(Ljava/lang/Object;)V", PUBLIC | ABSTRACT),
        ("preDestroy", "(Ljava/lang/Object;)V", PUBLIC | ABSTRACT),
    ],
    InjectionTargetFactory => "jakarta/enterprise/inject/spi/InjectionTargetFactory" [
        ("createInjectionTarget", "(Ljakarta/enterprise/inject/spi/Bean;)Ljakarta/enterprise/inject/spi/InjectionTarget;", PUBLIC | ABSTRACT),
        ("configure", "()Ljakarta/enterprise/inject/spi/configurator/AnnotatedTypeConfigurator;", PUBLIC),
    ],
    InterceptionFactory => "jakarta/enterprise/inject/spi/InterceptionFactory" [
        ("ignoreFinalMethods", "()Ljakarta/enterprise/inject/spi/InterceptionFactory;", PUBLIC | ABSTRACT),
        ("configure", "()Ljakarta/enterprise/inject/spi/configurator/AnnotatedTypeConfigurator;", PUBLIC | ABSTRACT),
        ("createInterceptedInstance", "(Ljava/lang/Object;)Ljava/lang/Object;", PUBLIC | ABSTRACT),
    ],
    InterceptionType => "jakarta/enterprise/inject/spi/InterceptionType" [
        ("values", "()[Ljakarta/enterprise/inject/spi/InterceptionType;", PUBLIC | STATIC),
        ("valueOf", "(Ljava/lang/String;)Ljakarta/enterprise/inject/spi/InterceptionType;", PUBLIC | STATIC),
    ],
    Interceptor => "jakarta/enterprise/inject/spi/Interceptor" [
        ("getInterceptorBindings", "()Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("intercepts", "(Ljakarta/enterprise/inject/spi/InterceptionType;)Z", PUBLIC | ABSTRACT),
        ("intercept", "(Ljakarta/enterprise/inject/spi/InterceptionType;Ljava/lang/Object;Ljakarta/interceptor/InvocationContext;)Ljava/lang/Object;", PUBLIC | ABSTRACT),
    ],
    ObserverMethod => "jakarta/enterprise/inject/spi/ObserverMethod" [
        ("getBeanClass", "()Ljava/lang/Class;", PUBLIC | ABSTRACT),
        ("getDeclaringBean", "()Ljakarta/enterprise/inject/spi/Bean;", PUBLIC),
        ("getObservedType", "()Ljava/lang/reflect/Type;", PUBLIC | ABSTRACT),
        ("getObservedQualifiers", "()Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("getReception", "()Ljakarta/enterprise/event/Reception;", PUBLIC | ABSTRACT),
        ("getTransactionPhase", "()Ljakarta/enterprise/event/TransactionPhase;", PUBLIC | ABSTRACT),
        ("getPriority", "()I", PUBLIC),
        ("notify", "(Ljava/lang/Object;)V", PUBLIC),
        ("notify", "(Ljakarta/enterprise/inject/spi/EventContext;)V", PUBLIC),
        ("isAsync", "()Z", PUBLIC),
    ],
    PassivationCapable => "jakarta/enterprise/inject/spi/PassivationCapable" [
        ("getId", "()Ljava/lang/String;", PUBLIC | ABSTRACT),
    ],
    Prioritized => "jakarta/enterprise/inject/spi/Prioritized" [
        ("getPriority", "()I", PUBLIC | ABSTRACT),
    ],
    ProcessAnnotatedType => "jakarta/enterprise/inject/spi/ProcessAnnotatedType" [
        ("getAnnotatedType", "()Ljakarta/enterprise/inject/spi/AnnotatedType;", PUBLIC | ABSTRACT),
        ("setAnnotatedType", "(Ljakarta/enterprise/inject/spi/AnnotatedType;)V", PUBLIC | ABSTRACT),
        ("configureAnnotatedType", "()Ljakarta/enterprise/inject/spi/configurator/AnnotatedTypeConfigurator;", PUBLIC | ABSTRACT),
        ("veto", "()V", PUBLIC | ABSTRACT),
    ],
    ProcessBean => "jakarta/enterprise/inject/spi/ProcessBean" [
        ("getAnnotated", "()Ljakarta/enterprise/inject/spi/Annotated;", PUBLIC | ABSTRACT),
        ("getBean", "()Ljakarta/enterprise/inject/spi/Bean;", PUBLIC | ABSTRACT),
        ("addDefinitionError", "(Ljava/lang/Throwable;)V", PUBLIC | ABSTRACT),
    ],
    ProcessBeanAttributes => "jakarta/enterprise/inject/spi/ProcessBeanAttributes" [
        ("getAnnotated", "()Ljakarta/enterprise/inject/spi/Annotated;", PUBLIC | ABSTRACT),
        ("getBeanAttributes", "()Ljakarta/enterprise/inject/spi/BeanAttributes;", PUBLIC | ABSTRACT),
        ("setBeanAttributes", "(Ljakarta/enterprise/inject/spi/BeanAttributes;)V", PUBLIC | ABSTRACT),
        ("configureBeanAttributes", "()Ljakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator;", PUBLIC | ABSTRACT),
        ("addDefinitionError", "(Ljava/lang/Throwable;)V", PUBLIC | ABSTRACT),
        ("veto", "()V", PUBLIC | ABSTRACT),
        ("ignoreFinalMethods", "()V", PUBLIC | ABSTRACT),
    ],
    ProcessInjectionPoint => "jakarta/enterprise/inject/spi/ProcessInjectionPoint" [
        ("getInjectionPoint", "()Ljakarta/enterprise/inject/spi/InjectionPoint;", PUBLIC | ABSTRACT),
        ("setInjectionPoint", "(Ljakarta/enterprise/inject/spi/InjectionPoint;)V", PUBLIC | ABSTRACT),
        ("configureInjectionPoint", "()Ljakarta/enterprise/inject/spi/configurator/InjectionPointConfigurator;", PUBLIC | ABSTRACT),
        ("addDefinitionError", "(Ljava/lang/Throwable;)V", PUBLIC | ABSTRACT),
    ],
    ProcessInjectionTarget => "jakarta/enterprise/inject/spi/ProcessInjectionTarget" [
        ("getAnnotatedType", "()Ljakarta/enterprise/inject/spi/AnnotatedType;", PUBLIC | ABSTRACT),
        ("getInjectionTarget", "()Ljakarta/enterprise/inject/spi/InjectionTarget;", PUBLIC | ABSTRACT),
        ("setInjectionTarget", "(Ljakarta/enterprise/inject/spi/InjectionTarget;)V", PUBLIC | ABSTRACT),
        ("addDefinitionError", "(Ljava/lang/Throwable;)V", PUBLIC | ABSTRACT),
    ],
    ProcessManagedBean => "jakarta/enterprise/inject/spi/ProcessManagedBean" [
        ("getAnnotatedBeanClass", "()Ljakarta/enterprise/inject/spi/AnnotatedType;", PUBLIC | ABSTRACT),
        ("createInvoker", "(Ljakarta/enterprise/inject/spi/AnnotatedMethod;)Ljakarta/enterprise/invoke/InvokerBuilder;", PUBLIC | ABSTRACT),
    ],
    ProcessObserverMethod => "jakarta/enterprise/inject/spi/ProcessObserverMethod" [
        ("getAnnotatedMethod", "()Ljakarta/enterprise/inject/spi/AnnotatedMethod;", PUBLIC | ABSTRACT),
        ("getObserverMethod", "()Ljakarta/enterprise/inject/spi/ObserverMethod;", PUBLIC | ABSTRACT),
        ("addDefinitionError", "(Ljava/lang/Throwable;)V", PUBLIC | ABSTRACT),
        ("setObserverMethod", "(Ljakarta/enterprise/inject/spi/ObserverMethod;)V", PUBLIC | ABSTRACT),
        ("configureObserverMethod", "()Ljakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator;", PUBLIC | ABSTRACT),
        ("veto", "()V", PUBLIC | ABSTRACT),
    ],
    ProcessProducer => "jakarta/enterprise/inject/spi/ProcessProducer" [
        ("getAnnotatedMember", "()Ljakarta/enterprise/inject/spi/AnnotatedMember;", PUBLIC | ABSTRACT),
        ("getProducer", "()Ljakarta/enterprise/inject/spi/Producer;", PUBLIC | ABSTRACT),
        ("setProducer", "(Ljakarta/enterprise/inject/spi/Producer;)V", PUBLIC | ABSTRACT),
        ("configureProducer", "()Ljakarta/enterprise/inject/spi/configurator/ProducerConfigurator;", PUBLIC | ABSTRACT),
        ("addDefinitionError", "(Ljava/lang/Throwable;)V", PUBLIC | ABSTRACT),
    ],
    ProcessProducerField => "jakarta/enterprise/inject/spi/ProcessProducerField" [
        ("getAnnotatedProducerField", "()Ljakarta/enterprise/inject/spi/AnnotatedField;", PUBLIC | ABSTRACT),
        ("getAnnotatedDisposedParameter", "()Ljakarta/enterprise/inject/spi/AnnotatedParameter;", PUBLIC | ABSTRACT),
    ],
    ProcessProducerMethod => "jakarta/enterprise/inject/spi/ProcessProducerMethod" [
        ("getAnnotatedProducerMethod", "()Ljakarta/enterprise/inject/spi/AnnotatedMethod;", PUBLIC | ABSTRACT),
        ("getAnnotatedDisposedParameter", "()Ljakarta/enterprise/inject/spi/AnnotatedParameter;", PUBLIC | ABSTRACT),
    ],
    ProcessSessionBean => "jakarta/enterprise/inject/spi/ProcessSessionBean" [
        ("getEjbName", "()Ljava/lang/String;", PUBLIC | ABSTRACT),
        ("getSessionBeanType", "()Ljakarta/enterprise/inject/spi/SessionBeanType;", PUBLIC | ABSTRACT),
    ],
    ProcessSyntheticAnnotatedType => "jakarta/enterprise/inject/spi/ProcessSyntheticAnnotatedType" [
        ("getSource", "()Ljakarta/enterprise/inject/spi/Extension;", PUBLIC | ABSTRACT),
    ],
    ProcessSyntheticBean => "jakarta/enterprise/inject/spi/ProcessSyntheticBean" [
        ("getSource", "()Ljakarta/enterprise/inject/spi/Extension;", PUBLIC | ABSTRACT),
    ],
    ProcessSyntheticObserverMethod => "jakarta/enterprise/inject/spi/ProcessSyntheticObserverMethod" [
        ("getSource", "()Ljakarta/enterprise/inject/spi/Extension;", PUBLIC | ABSTRACT),
    ],
    Producer => "jakarta/enterprise/inject/spi/Producer" [
        ("produce", "(Ljakarta/enterprise/context/spi/CreationalContext;)Ljava/lang/Object;", PUBLIC | ABSTRACT),
        ("dispose", "(Ljava/lang/Object;)V", PUBLIC | ABSTRACT),
        ("getInjectionPoints", "()Ljava/util/Set;", PUBLIC | ABSTRACT),
    ],
    ProducerFactory => "jakarta/enterprise/inject/spi/ProducerFactory" [
        ("createProducer", "(Ljakarta/enterprise/inject/spi/Bean;)Ljakarta/enterprise/inject/spi/Producer;", PUBLIC | ABSTRACT),
    ],
    SessionBeanType => "jakarta/enterprise/inject/spi/SessionBeanType" [
        ("values", "()[Ljakarta/enterprise/inject/spi/SessionBeanType;", PUBLIC | STATIC),
        ("valueOf", "(Ljava/lang/String;)Ljakarta/enterprise/inject/spi/SessionBeanType;", PUBLIC | STATIC),
    ],
    UnmanagedInstance => "jakarta/enterprise/inject/spi/Unmanaged$UnmanagedInstance" [
        ("get", "()Ljava/lang/Object;", PUBLIC),
        ("produce", "()Ljakarta/enterprise/inject/spi/Unmanaged$UnmanagedInstance;", PUBLIC),
        ("inject", "()Ljakarta/enterprise/inject/spi/Unmanaged$UnmanagedInstance;", PUBLIC),
        ("postConstruct", "()Ljakarta/enterprise/inject/spi/Unmanaged$UnmanagedInstance;", PUBLIC),
        ("preDestroy", "()Ljakarta/enterprise/inject/spi/Unmanaged$UnmanagedInstance;", PUBLIC),
        ("dispose", "()Ljakarta/enterprise/inject/spi/Unmanaged$UnmanagedInstance;", PUBLIC),
    ],
    Unmanaged => "jakarta/enterprise/inject/spi/Unmanaged" [
        ("<init>", "(Ljakarta/enterprise/inject/spi/BeanManager;Ljava/lang/Class;)V", PUBLIC),
        ("<init>", "(Ljava/lang/Class;)V", PUBLIC),
        ("newInstance", "()Ljakarta/enterprise/inject/spi/Unmanaged$UnmanagedInstance;", PUBLIC),
    ],
    AnnotatedConstructorConfigurator => "jakarta/enterprise/inject/spi/configurator/AnnotatedConstructorConfigurator" [
        ("getAnnotated", "()Ljakarta/enterprise/inject/spi/AnnotatedConstructor;", PUBLIC | ABSTRACT),
        ("add", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/spi/configurator/AnnotatedConstructorConfigurator;", PUBLIC | ABSTRACT),
        ("remove", "(Ljava/util/function/Predicate;)Ljakarta/enterprise/inject/spi/configurator/AnnotatedConstructorConfigurator;", PUBLIC | ABSTRACT),
        ("removeAll", "()Ljakarta/enterprise/inject/spi/configurator/AnnotatedConstructorConfigurator;", PUBLIC),
        ("params", "()Ljava/util/List;", PUBLIC | ABSTRACT),
        ("filterParams", "(Ljava/util/function/Predicate;)Ljava/util/stream/Stream;", PUBLIC),
    ],
    AnnotatedFieldConfigurator => "jakarta/enterprise/inject/spi/configurator/AnnotatedFieldConfigurator" [
        ("getAnnotated", "()Ljakarta/enterprise/inject/spi/AnnotatedField;", PUBLIC | ABSTRACT),
        ("add", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/spi/configurator/AnnotatedFieldConfigurator;", PUBLIC | ABSTRACT),
        ("remove", "(Ljava/util/function/Predicate;)Ljakarta/enterprise/inject/spi/configurator/AnnotatedFieldConfigurator;", PUBLIC | ABSTRACT),
        ("removeAll", "()Ljakarta/enterprise/inject/spi/configurator/AnnotatedFieldConfigurator;", PUBLIC),
    ],
    AnnotatedMethodConfigurator => "jakarta/enterprise/inject/spi/configurator/AnnotatedMethodConfigurator" [
        ("getAnnotated", "()Ljakarta/enterprise/inject/spi/AnnotatedMethod;", PUBLIC | ABSTRACT),
        ("add", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/spi/configurator/AnnotatedMethodConfigurator;", PUBLIC | ABSTRACT),
        ("remove", "(Ljava/util/function/Predicate;)Ljakarta/enterprise/inject/spi/configurator/AnnotatedMethodConfigurator;", PUBLIC | ABSTRACT),
        ("removeAll", "()Ljakarta/enterprise/inject/spi/configurator/AnnotatedMethodConfigurator;", PUBLIC),
        ("params", "()Ljava/util/List;", PUBLIC | ABSTRACT),
        ("filterParams", "(Ljava/util/function/Predicate;)Ljava/util/stream/Stream;", PUBLIC),
    ],
    AnnotatedParameterConfigurator => "jakarta/enterprise/inject/spi/configurator/AnnotatedParameterConfigurator" [
        ("getAnnotated", "()Ljakarta/enterprise/inject/spi/AnnotatedParameter;", PUBLIC | ABSTRACT),
        ("add", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/spi/configurator/AnnotatedParameterConfigurator;", PUBLIC | ABSTRACT),
        ("remove", "(Ljava/util/function/Predicate;)Ljakarta/enterprise/inject/spi/configurator/AnnotatedParameterConfigurator;", PUBLIC | ABSTRACT),
        ("removeAll", "()Ljakarta/enterprise/inject/spi/configurator/AnnotatedParameterConfigurator;", PUBLIC),
    ],
    AnnotatedTypeConfigurator => "jakarta/enterprise/inject/spi/configurator/AnnotatedTypeConfigurator" [
        ("getAnnotated", "()Ljakarta/enterprise/inject/spi/AnnotatedType;", PUBLIC | ABSTRACT),
        ("add", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/spi/configurator/AnnotatedTypeConfigurator;", PUBLIC | ABSTRACT),
        ("remove", "(Ljava/util/function/Predicate;)Ljakarta/enterprise/inject/spi/configurator/AnnotatedTypeConfigurator;", PUBLIC | ABSTRACT),
        ("removeAll", "()Ljakarta/enterprise/inject/spi/configurator/AnnotatedTypeConfigurator;", PUBLIC),
        ("methods", "()Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("filterMethods", "(Ljava/util/function/Predicate;)Ljava/util/stream/Stream;", PUBLIC),
        ("fields", "()Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("filterFields", "(Ljava/util/function/Predicate;)Ljava/util/stream/Stream;", PUBLIC),
        ("constructors", "()Ljava/util/Set;", PUBLIC | ABSTRACT),
        ("filterConstructors", "(Ljava/util/function/Predicate;)Ljava/util/stream/Stream;", PUBLIC),
    ],
    BeanAttributesConfigurator => "jakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator" [
        ("addType", "(Ljava/lang/reflect/Type;)Ljakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator;", PUBLIC | ABSTRACT),
        ("addType", "(Ljakarta/enterprise/util/TypeLiteral;)Ljakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator;", PUBLIC | ABSTRACT),
        ("addTypes", "([Ljava/lang/reflect/Type;)Ljakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator;", PUBLIC | ABSTRACT | 0x80),
        ("addTypes", "(Ljava/util/Set;)Ljakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator;", PUBLIC | ABSTRACT),
        ("addTransitiveTypeClosure", "(Ljava/lang/reflect/Type;)Ljakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator;", PUBLIC | ABSTRACT),
        ("types", "([Ljava/lang/reflect/Type;)Ljakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator;", PUBLIC | ABSTRACT | 0x80),
        ("types", "(Ljava/util/Set;)Ljakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator;", PUBLIC | ABSTRACT),
        ("scope", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator;", PUBLIC | ABSTRACT),
        ("addQualifier", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator;", PUBLIC | ABSTRACT),
        ("addQualifiers", "([Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator;", PUBLIC | ABSTRACT | 0x80),
        ("addQualifiers", "(Ljava/util/Set;)Ljakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator;", PUBLIC | ABSTRACT),
        ("qualifiers", "([Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator;", PUBLIC | ABSTRACT | 0x80),
        ("qualifiers", "(Ljava/util/Set;)Ljakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator;", PUBLIC | ABSTRACT),
        ("addStereotype", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator;", PUBLIC | ABSTRACT),
        ("addStereotypes", "(Ljava/util/Set;)Ljakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator;", PUBLIC | ABSTRACT),
        ("stereotypes", "(Ljava/util/Set;)Ljakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator;", PUBLIC | ABSTRACT),
        ("name", "(Ljava/lang/String;)Ljakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator;", PUBLIC | ABSTRACT),
        ("alternative", "(Z)Ljakarta/enterprise/inject/spi/configurator/BeanAttributesConfigurator;", PUBLIC | ABSTRACT),
    ],
    BeanConfigurator => "jakarta/enterprise/inject/spi/configurator/BeanConfigurator" [
        ("beanClass", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("addInjectionPoint", "(Ljakarta/enterprise/inject/spi/InjectionPoint;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("addInjectionPoints", "([Ljakarta/enterprise/inject/spi/InjectionPoint;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT | 0x80),
        ("addInjectionPoints", "(Ljava/util/Set;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("injectionPoints", "([Ljakarta/enterprise/inject/spi/InjectionPoint;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT | 0x80),
        ("injectionPoints", "(Ljava/util/Set;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("id", "(Ljava/lang/String;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("createWith", "(Ljava/util/function/Function;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("produceWith", "(Ljava/util/function/Function;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("destroyWith", "(Ljava/util/function/BiConsumer;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("disposeWith", "(Ljava/util/function/BiConsumer;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("read", "(Ljakarta/enterprise/inject/spi/AnnotatedType;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("read", "(Ljakarta/enterprise/inject/spi/BeanAttributes;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("addType", "(Ljava/lang/reflect/Type;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("addType", "(Ljakarta/enterprise/util/TypeLiteral;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("addTypes", "([Ljava/lang/reflect/Type;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT | 0x80),
        ("addTypes", "(Ljava/util/Set;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("addTransitiveTypeClosure", "(Ljava/lang/reflect/Type;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("types", "([Ljava/lang/reflect/Type;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT | 0x80),
        ("types", "(Ljava/util/Set;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("scope", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("addQualifier", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("addQualifiers", "([Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT | 0x80),
        ("addQualifiers", "(Ljava/util/Set;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("qualifiers", "([Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT | 0x80),
        ("qualifiers", "(Ljava/util/Set;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("addStereotype", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("addStereotypes", "(Ljava/util/Set;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("stereotypes", "(Ljava/util/Set;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("name", "(Ljava/lang/String;)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("alternative", "(Z)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
        ("priority", "(I)Ljakarta/enterprise/inject/spi/configurator/BeanConfigurator;", PUBLIC | ABSTRACT),
    ],
    InjectionPointConfigurator => "jakarta/enterprise/inject/spi/configurator/InjectionPointConfigurator" [
        ("type", "(Ljava/lang/reflect/Type;)Ljakarta/enterprise/inject/spi/configurator/InjectionPointConfigurator;", PUBLIC | ABSTRACT),
        ("addQualifier", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/spi/configurator/InjectionPointConfigurator;", PUBLIC | ABSTRACT),
        ("addQualifiers", "([Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/spi/configurator/InjectionPointConfigurator;", PUBLIC | ABSTRACT | 0x80),
        ("addQualifiers", "(Ljava/util/Set;)Ljakarta/enterprise/inject/spi/configurator/InjectionPointConfigurator;", PUBLIC | ABSTRACT),
        ("qualifiers", "([Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/spi/configurator/InjectionPointConfigurator;", PUBLIC | ABSTRACT | 0x80),
        ("qualifiers", "(Ljava/util/Set;)Ljakarta/enterprise/inject/spi/configurator/InjectionPointConfigurator;", PUBLIC | ABSTRACT),
        ("delegate", "(Z)Ljakarta/enterprise/inject/spi/configurator/InjectionPointConfigurator;", PUBLIC | ABSTRACT),
        ("transientField", "(Z)Ljakarta/enterprise/inject/spi/configurator/InjectionPointConfigurator;", PUBLIC | ABSTRACT),
    ],
    EventConsumer => "jakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator$EventConsumer" [
        ("accept", "(Ljakarta/enterprise/inject/spi/EventContext;)V", PUBLIC | ABSTRACT),
    ],
    ObserverMethodConfigurator => "jakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator" [
        ("read", "(Ljava/lang/reflect/Method;)Ljakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator;", PUBLIC | ABSTRACT),
        ("read", "(Ljakarta/enterprise/inject/spi/AnnotatedMethod;)Ljakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator;", PUBLIC | ABSTRACT),
        ("read", "(Ljakarta/enterprise/inject/spi/ObserverMethod;)Ljakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator;", PUBLIC | ABSTRACT),
        ("beanClass", "(Ljava/lang/Class;)Ljakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator;", PUBLIC | ABSTRACT),
        ("observedType", "(Ljava/lang/reflect/Type;)Ljakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator;", PUBLIC | ABSTRACT),
        ("addQualifier", "(Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator;", PUBLIC | ABSTRACT),
        ("addQualifiers", "([Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator;", PUBLIC | ABSTRACT | 0x80),
        ("addQualifiers", "(Ljava/util/Set;)Ljakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator;", PUBLIC | ABSTRACT),
        ("qualifiers", "([Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator;", PUBLIC | ABSTRACT | 0x80),
        ("qualifiers", "(Ljava/util/Set;)Ljakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator;", PUBLIC | ABSTRACT),
        ("reception", "(Ljakarta/enterprise/event/Reception;)Ljakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator;", PUBLIC | ABSTRACT),
        ("transactionPhase", "(Ljakarta/enterprise/event/TransactionPhase;)Ljakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator;", PUBLIC | ABSTRACT),
        ("priority", "(I)Ljakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator;", PUBLIC | ABSTRACT),
        ("notifyWith", "(Ljakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator$EventConsumer;)Ljakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator;", PUBLIC | ABSTRACT),
        ("async", "(Z)Ljakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator;", PUBLIC | ABSTRACT),
    ],
    ProducerConfigurator => "jakarta/enterprise/inject/spi/configurator/ProducerConfigurator" [
        ("produceWith", "(Ljava/util/function/Function;)Ljakarta/enterprise/inject/spi/configurator/ProducerConfigurator;", PUBLIC | ABSTRACT),
        ("disposeWith", "(Ljava/util/function/Consumer;)Ljakarta/enterprise/inject/spi/configurator/ProducerConfigurator;", PUBLIC | ABSTRACT),
    ],
    InvokerBuilder => "jakarta/enterprise/invoke/InvokerBuilder" [
        ("withInstanceLookup", "()Ljakarta/enterprise/invoke/InvokerBuilder;", PUBLIC | ABSTRACT),
        ("withArgumentLookup", "(I)Ljakarta/enterprise/invoke/InvokerBuilder;", PUBLIC | ABSTRACT),
        ("build", "()Ljava/lang/Object;", PUBLIC | ABSTRACT),
    ],
    Invoker => "jakarta/enterprise/invoke/Invoker" [
        ("invoke", "(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;", PUBLIC | ABSTRACT),
    ],
}
fn java(name: &str) -> Builtin {
    Builtin::by_name(name).expect("CDI dependency")
}
impl Class {
    pub(in crate::wasm::bytecode) fn since(self) -> u16 {
        8
    }
    pub(in crate::wasm::bytecode) fn access(self) -> u16 {
        match self {
            BceDiscovery
            | BceEnhancement
            | BceRegistration
            | BceSkipIfPortableExtensionPresent
            | BceSynthesis
            | BceValidation => PUBLIC | ABSTRACT | INTERFACE | ANNOTATION,
            BceBuildServicesResolver => PUBLIC | FINAL,
            _ if model::constants(self).is_some() => PUBLIC | FINAL | ENUM,
            InterceptionType | SessionBeanType => PUBLIC | FINAL | ENUM,
            DefinitionException | DeploymentException | Unmanaged | UnmanagedInstance => PUBLIC,
            CDI => PUBLIC | ABSTRACT,
            MatchAll | MatchMethod | MatchConstructor | MatchField | MatchParameter => FINAL,
            _ => PUBLIC | INTERFACE | ABSTRACT,
        }
    }
    pub(in crate::wasm::bytecode) fn parent(self) -> Builtin {
        match self {
            _ if model::constants(self).is_some() => Builtin::Enum,
            InterceptionType | SessionBeanType => Builtin::Enum,
            DefinitionException | DeploymentException => Builtin::RuntimeException,
            _ => Builtin::Object,
        }
    }
    pub(in crate::wasm::bytecode) fn fields(self) -> &'static [ValType] {
        match self {
            Unmanaged => &[R, R],
            UnmanagedInstance => &[R, R, R, I],
            MatchMethod | MatchConstructor | MatchField | MatchParameter => &[R],
            _ => &[],
        }
    }
    pub(in crate::wasm::bytecode) fn interfaces(self) -> Vec<Builtin> {
        match self {
            BceDiscovery
            | BceEnhancement
            | BceRegistration
            | BceSkipIfPortableExtensionPresent
            | BceSynthesis
            | BceValidation => vec![java("java/lang/annotation/Annotation")],
            BceClassConfig | BceFieldConfig | BceMethodConfig | BceParameterConfig => {
                vec![B(BceDeclarationConfig)]
            }
            BceInterceptorInfo => vec![B(BceBeanInfo)],
            BceBuildServices => vec![B(Prioritized)],
            AnnotatedCallable | AnnotatedField => vec![B(AnnotatedMember)],
            AnnotatedMethod | AnnotatedConstructor => vec![B(AnnotatedCallable)],
            AnnotatedMember | AnnotatedParameter | AnnotatedType => vec![B(Annotated)],
            Bean => vec![
                java("jakarta/enterprise/context/spi/Contextual"),
                B(BeanAttributes),
            ],
            BeanManager => vec![B(BeanContainer)],
            CDI => vec![java("jakarta/enterprise/inject/Instance")],
            CDIProvider | ObserverMethod => vec![B(Prioritized)],
            Decorator | Interceptor => vec![B(Bean)],
            InjectionTarget => vec![B(Producer)],
            ProcessManagedBean
            | ProcessProducerField
            | ProcessProducerMethod
            | ProcessSyntheticBean => vec![B(ProcessBean)],
            ProcessSessionBean => vec![B(ProcessManagedBean)],
            ProcessSyntheticAnnotatedType => vec![B(ProcessAnnotatedType)],
            ProcessSyntheticObserverMethod => vec![B(ProcessObserverMethod)],
            MatchAll | MatchMethod | MatchConstructor | MatchField | MatchParameter => {
                vec![java("java/util/function/Predicate")]
            }
            _ => model::interfaces(self),
        }
    }
}
pub(in crate::wasm::bytecode) fn object_constants(class: Class) -> Option<&'static [&'static str]> {
    match class {
        InterceptionType => Some(&[
            "AROUND_INVOKE",
            "AROUND_TIMEOUT",
            "AROUND_CONSTRUCT",
            "POST_CONSTRUCT",
            "PRE_DESTROY",
            "PRE_PASSIVATE",
            "POST_ACTIVATE",
        ]),
        SessionBeanType => Some(&["STATELESS", "STATEFUL", "SINGLETON"]),
        _ => model::constants(class),
    }
}
pub(in crate::wasm::bytecode) fn method_exceptions(
    owner: &str,
    n: &str,
    _d: &str,
) -> &'static [&'static str] {
    match (owner, n) {
        ("jakarta/enterprise/inject/build/compatible/spi/SyntheticObserver", "observe")
        | ("jakarta/enterprise/inject/spi/Interceptor", "intercept")
        | (
            "jakarta/enterprise/inject/spi/configurator/ObserverMethodConfigurator$EventConsumer",
            "accept",
        )
        | ("jakarta/enterprise/invoke/Invoker", "invoke") => &["java/lang/Exception"],
        _ => &[],
    }
}

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) struct Method(Class, Entry);
impl Method {
    pub(in crate::wasm::bytecode) fn signatures(
        owner: Class,
    ) -> impl Iterator<Item = (&'static str, &'static str)> {
        owner.api().iter().map(|&(n, d, _)| (n, d))
    }
    pub(in crate::wasm::bytecode) fn find(owner: Class, n: &str, d: &str) -> Option<Self> {
        owner
            .api()
            .iter()
            .find(|&&(name, desc, _)| (name, desc) == (n, d))
            .map(|&e| Self(owner, e))
    }
    pub(in crate::wasm::bytecode) fn since(self) -> u16 {
        8
    }
    pub(in crate::wasm::bytecode) fn access(self) -> u16 {
        self.1.2
    }
    pub(in crate::wasm::bytecode) fn emit<T: Read + Seek>(
        self,
        id: u32,
        l: &mut Linker<T>,
        mut code: Code,
    ) -> Result<Body> {
        let Self(k, (n, d, flags)) = self;
        let c = &mut code;
        let mut locals = vec![];
        match (k, n) {
            _ if flags & ABSTRACT != 0 => c.push(W::Unreachable),
            _ if k.name().starts_with("jakarta/enterprise/lang/model/") => {
                locals = model::emit(k, n, d, id, l, c)?
            }
            _ if k.name().starts_with("jakarta/enterprise/inject/build/") => {
                locals = build::emit(k, n, d, id, l, c)?
            }
            (InterceptionType | SessionBeanType, "values") => enums::values(B(k), l, c)?,
            (InterceptionType | SessionBeanType, "valueOf") => enums::value_of(B(k), l, c),
            (DefinitionException | DeploymentException, "<init>") => {
                let parent = k.parent();
                let ancestor = l.classes.load_builtin(parent);
                c.extend((0..=d.matches(';').count() as u32).map(W::LocalGet));
                c.push(ctor(id, ancestor, id, parent, d, l)?);
            }
            (ObserverMethod, "getPriority") => c.push(W::I32Const(2500)),
            (ObserverMethod, "getDeclaringBean") => c.push(NIL),
            (ObserverMethod, "isAsync") | (CDIProvider, "getPriority") => c.push(W::I32Const(0)),
            (ObserverMethod, "notify") => {
                if d != "(Ljava/lang/Object;)V" {
                    nonnull(1, l, c);
                    c.extend([
                        W::LocalGet(0),
                        W::LocalGet(1),
                        call(EventContext, "getEvent", l)?,
                        W::Call(virtual_call(
                            B(ObserverMethod),
                            "notify",
                            "(Ljava/lang/Object;)V",
                            l,
                        )?),
                    ]);
                }
            }
            (InjectionTargetFactory, "configure") => error(
                Builtin::UnsupportedOperationException,
                "Configuration not supported here",
                l,
                c,
            ),
            (CDI, "<init>") => {}
            (CDI, "getBeanContainer") => {
                c.extend([W::LocalGet(0), call(CDI, "getBeanManager", l)?])
            }
            (CDI, "current" | "setCDIProvider") => locals = provider(n, id, l, c)?,
            (Unmanaged, _) => locals = create(n, d, id, l, c)?,
            (UnmanagedInstance, _) => lifecycle(n, id, l, c)?,
            (AnnotatedParameter, "getJavaParameter") => locals = parameter(l, c)?,
            (_, "getJavaMember") => c.extend([W::LocalGet(0), call(k, "getJavaMember", l)?]),
            (_, "getAnnotations") => {
                annotations(k, id, l, c)?;
                locals.push(R);
            }
            (_, "removeAll") => {
                let desc = format!("(Ljava/util/function/Predicate;)L{};", k.name());
                c.extend([
                    W::LocalGet(0),
                    W::StructNew(l.builtin_instance(B(MatchAll))),
                    W::Call(virtual_call(B(k), "remove", &desc, l)?),
                ]);
            }
            (_, "filterMethods" | "filterConstructors" | "filterFields" | "filterParams") => {
                let (list, wrapper) = match n {
                    "filterMethods" => ("methods", MatchMethod),
                    "filterFields" => ("fields", MatchField),
                    "filterConstructors" => ("constructors", MatchConstructor),
                    _ => ("params", MatchParameter),
                };
                c.extend([
                    W::LocalGet(0),
                    call(k, list, l)?,
                    W::Call(virtual_call(
                        java("java/util/Collection"),
                        "stream",
                        "()Ljava/util/stream/Stream;",
                        l,
                    )?),
                    W::LocalGet(1),
                    W::StructNew(l.builtin_instance(B(wrapper))),
                    W::Call(virtual_call(
                        java("java/util/stream/Stream"),
                        "filter",
                        "(Ljava/util/function/Predicate;)Ljava/util/stream/Stream;",
                        l,
                    )?),
                ]);
            }
            (MatchAll, "test") => c.push(W::I32Const(1)),
            (_, "test") => {
                let owner = match k {
                    MatchMethod => AnnotatedMethodConfigurator,
                    MatchField => AnnotatedFieldConfigurator,
                    MatchConstructor => AnnotatedConstructorConfigurator,
                    _ => AnnotatedParameterConfigurator,
                };
                field(id, 0, 0, c);
                c.extend([
                    W::LocalGet(1),
                    call(owner, "getAnnotated", l)?,
                    W::Call(virtual_call(
                        java("java/util/function/Predicate"),
                        "test",
                        "(Ljava/lang/Object;)Z",
                        l,
                    )?),
                ]);
            }
            _ => unreachable!("unhandled CDI SPI {}.{n}", k.name()),
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

// The first getJavaMember entry is the covariant declaration, before the synthetic bridge.
fn call<T: Read + Seek>(owner: Class, n: &str, l: &mut Linker<T>) -> Result<W<'static>> {
    let d = owner
        .api()
        .iter()
        .find(|e| e.0 == n)
        .expect("CDI SPI declaration")
        .1;
    Ok(W::Call(virtual_call(B(owner), n, d, l)?))
}
fn ctor<T: Read + Seek>(
    from: u32,
    id: u32,
    receiver: u32,
    b: Builtin,
    d: &str,
    l: &mut Linker<T>,
) -> Result<W<'static>> {
    Ok(W::Call(
        l.construct(
            from,
            &MethodRef {
                class: b.name().into(),
                name: "<init>".into(),
                descriptor: d.into(),
            },
            id,
            receiver,
        )?
        .expect("CDI constructor"),
    ))
}
fn error<T: Read + Seek>(kind: Builtin, msg: &str, l: &mut Linker<T>, c: &mut Code) {
    let text = word(msg, l);
    exceptions::throw_new_with_message(l.exception(kind), W::Call(text), c);
}
fn put(id: u32, index: u32) -> W<'static> {
    W::StructSet {
        struct_type_index: id,
        field_index: index,
    }
}

// Resolve a manually selected provider first. Otherwise discover providers with
// the loader defining CDI, and cache the highest-priority usable implementation.
fn provider<T: Read + Seek>(
    n: &str,
    id: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    let api = l.classes.load_builtin(B(CDIProvider));
    let slot = if let Some(g) = l.cdi_provider {
        g
    } else {
        let g = l.builtin_global(
            "jakarta/enterprise/inject/spi/CDI/configuredProvider",
            Value::Ref(api),
        );
        l.cdi_provider = Some(g);
        g
    };
    if n == "setCDIProvider" {
        c.extend([W::LocalGet(0), W::RefIsNull, W::If(E)]);
        error(
            Builtin::IllegalArgumentException,
            "CDIProvider must not be null",
            l,
            c,
        );
        c.push(W::End);
        l.publish_shared_object(0, c);
        c.extend([W::LocalGet(0), W::GlobalSet(slot)]);
        return Ok(vec![]);
    }
    let get = call(CDIProvider, "getCDI", l)?;
    c.extend([
        W::GlobalGet(slot),
        W::RefIsNull,
        W::I32Eqz,
        W::If(E),
        W::GlobalGet(slot),
        get.clone(),
        W::RefIsNull,
        W::I32Eqz,
        W::If(E),
        W::GlobalGet(slot),
        get.clone(),
        W::Return,
        W::End,
        W::End,
        NIL,
        W::GlobalSet(slot),
    ]);
    let loader = java("java/util/ServiceLoader");
    let iter = java("java/util/Iterator");
    c.extend([
        W::Call(l.class_mirror(api).1),
        W::Call(l.class_mirror(id).1),
        W::Call(virtual_call(
            Builtin::Class,
            "getClassLoader",
            "()Ljava/lang/ClassLoader;",
            l,
        )?),
        W::Call(static_call(
            id,
            loader,
            "load",
            "(Ljava/lang/Class;Ljava/lang/ClassLoader;)Ljava/util/ServiceLoader;",
            l,
        )?),
        W::Call(virtual_call(
            loader,
            "iterator",
            "()Ljava/util/Iterator;",
            l,
        )?),
        W::LocalSet(0),
        W::Block(E),
        W::Loop(E),
        W::LocalGet(0),
        W::Call(virtual_call(iter, "hasNext", "()Z", l)?),
        W::I32Eqz,
        W::BrIf(1),
        W::LocalGet(0),
        W::Call(virtual_call(iter, "next", "()Ljava/lang/Object;", l)?),
        W::LocalTee(1),
        call(CDIProvider, "getPriority", l)?,
        W::LocalSet(2),
        W::LocalGet(4),
        W::RefIsNull,
        W::I32Eqz,
        W::LocalGet(2),
        W::LocalGet(3),
        W::I32LeS,
        W::I32And,
        W::BrIf(0),
    ]);
    // Providers may be present while their backing container is inactive.
    exceptions::open_catch(c);
    c.extend([
        W::LocalGet(1),
        get.clone(),
        W::RefIsNull,
        W::BrIf(2),
        W::LocalGet(1),
        W::LocalSet(4),
        W::LocalGet(2),
        W::LocalSet(3),
        W::Br(2),
    ]);
    exceptions::close_catch(c);
    c.push(W::LocalTee(5));
    let illegal = l.classes.load_builtin(Builtin::IllegalStateException);
    l.type_test(illegal, c);
    c.extend([
        W::BrIf(0),
        W::LocalGet(5),
        W::Throw(exceptions::TAG),
        W::End,
        W::End,
        W::LocalGet(1),
        W::RefIsNull,
        W::If(E),
    ]);
    error(
        Builtin::IllegalStateException,
        "Unable to locate CDIProvider",
        l,
        c,
    );
    c.extend([W::End, W::LocalGet(4), W::RefIsNull, W::If(E)]);
    error(Builtin::IllegalStateException, "Unable to access CDI", l, c);
    c.push(W::End);
    l.publish_shared_object(4, c);
    c.extend([W::LocalGet(4), W::GlobalSet(slot), W::LocalGet(4), get]);
    Ok(vec![R, R, I, I, R, R])
}

// Both constructors resolve the same InjectionTarget. The class-only
// overload obtains its BeanManager from the currently active CDI provider.
fn create<T: Read + Seek>(
    n: &str,
    d: &str,
    id: u32,
    l: &mut Linker<T>,
    c: &mut Code,
) -> Result<Vec<ValType>> {
    if n == "newInstance" {
        field(id, 0, 0, c);
        c.extend([NIL, call(BeanContainer, "createCreationalContext", l)?]);
        field(id, 1, 0, c);
        c.extend([
            NIL,
            W::I32Const(0),
            W::StructNew(l.builtin_instance(B(UnmanagedInstance))),
        ]);
        return Ok(vec![]);
    }
    let implicit = d == "(Ljava/lang/Class;)V";
    if implicit {
        c.extend([
            W::LocalGet(1),
            W::LocalSet(2),
            W::Call(static_call(
                id,
                B(CDI),
                "current",
                "()Ljakarta/enterprise/inject/spi/CDI;",
                l,
            )?),
            call(CDI, "getBeanManager", l)?,
            W::LocalSet(1),
        ]);
    }
    nonnull(1, l, c);
    c.extend([
        W::LocalGet(0),
        cast(id),
        W::LocalGet(1),
        put(id, 0),
        W::LocalGet(0),
        cast(id),
        W::LocalGet(1),
        W::LocalGet(1),
        W::LocalGet(2),
        call(BeanManager, "createAnnotatedType", l)?,
        call(BeanManager, "getInjectionTargetFactory", l)?,
        NIL,
        call(InjectionTargetFactory, "createInjectionTarget", l)?,
        put(id, 1),
    ]);
    Ok(if implicit { vec![R] } else { vec![] })
}

fn lifecycle<T: Read + Seek>(n: &str, id: u32, l: &mut Linker<T>, c: &mut Code) -> Result<()> {
    if n == "get" {
        field(id, 2, 0, c);
        return Ok(());
    }
    field(id, 2, 0, c);
    c.push(W::RefIsNull);
    if n == "produce" {
        c.push(W::I32Eqz);
    }
    c.push(W::If(E));
    let message = if n == "produce" {
        "Trying to call produce() on already constructed instance".to_owned()
    } else {
        format!("Trying to call {n}() before produce() was called")
    };
    error(Builtin::IllegalStateException, &message, l, c);
    c.push(W::End);
    field(id, 3, 0, c);
    c.push(W::If(E));
    let article = if n == "produce" { "an " } else { "" };
    error(
        Builtin::IllegalStateException,
        &format!("Trying to call {n}() on {article}already disposed instance"),
        l,
        c,
    );
    c.push(W::End);
    if n == "dispose" {
        c.extend([W::LocalGet(0), cast(id), W::I32Const(1), put(id, 3)]);
    }
    if n == "produce" {
        c.extend([W::LocalGet(0), cast(id)]);
    }
    field(id, 1, 0, c);
    if n != "produce" {
        field(id, 2, 0, c);
    }
    if matches!(n, "produce" | "inject") {
        field(id, 0, 0, c);
    }
    let method = if matches!(n, "produce" | "dispose") {
        Producer
    } else {
        InjectionTarget
    };
    c.push(call(method, n, l)?);
    if n == "produce" {
        c.push(put(id, 2));
    }
    if n == "dispose" {
        field(id, 0, 0, c);
        c.push(W::Call(virtual_call(
            java("jakarta/enterprise/context/spi/CreationalContext"),
            "release",
            "()V",
            l,
        )?));
    }
    c.push(W::LocalGet(0));
    Ok(())
}

fn parameter<T: Read + Seek>(l: &mut Linker<T>, c: &mut Code) -> Result<Vec<ValType>> {
    c.extend([
        W::LocalGet(0),
        call(AnnotatedParameter, "getDeclaringCallable", l)?,
        call(AnnotatedMember, "getJavaMember", l)?,
        W::LocalTee(1),
    ]);
    let exec = l.classes.load_builtin(Builtin::Executable);
    l.type_test(exec, c);
    c.extend([W::I32Eqz, W::If(E)]);
    throw(Builtin::IllegalStateException, l, c);
    c.extend([
        W::End,
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Executable,
            "getParameters",
            "()[Ljava/lang/reflect/Parameter;",
            l,
        )?),
        W::LocalSet(1),
        W::LocalGet(0),
        call(AnnotatedParameter, "getPosition", l)?,
        W::LocalSet(2),
    ]);
    super::super::arrays::check_index(
        1,
        2,
        l.exception(Builtin::ArrayIndexOutOfBoundsException),
        c,
    );
    let arr = l.classes.load("[Ljava/lang/reflect/Parameter;")?;
    c.extend([W::LocalGet(1), cast(arr), W::LocalGet(2), W::ArrayGet(arr)]);
    Ok(vec![R, I])
}

fn annotations<T: Read + Seek>(k: Class, id: u32, l: &mut Linker<T>, c: &mut Code) -> Result<()> {
    let (getter, owner) = match k {
        AnnotatedType => ("getJavaClass", Builtin::Class),
        AnnotatedParameter => ("getJavaParameter", java("java/lang/reflect/Parameter")),
        AnnotatedMethod => ("getJavaMember", Builtin::Method),
        AnnotatedField => ("getJavaMember", Builtin::Field),
        AnnotatedConstructor => ("getJavaMember", Builtin::ReflectConstructor),
        _ => unreachable!(),
    };
    let set = java("java/util/LinkedHashSet");
    let layout = l.builtin_instance(set);
    c.extend([
        W::StructNewDefault(layout),
        W::LocalTee(2),
        W::LocalGet(0),
        call(k, getter, l)?,
        W::LocalGet(1),
        W::Call(virtual_call(
            owner,
            "getAnnotationsByType",
            "(Ljava/lang/Class;)[Ljava/lang/annotation/Annotation;",
            l,
        )?),
        W::Call(static_call(
            id,
            java("java/util/Arrays"),
            "asList",
            "([Ljava/lang/Object;)Ljava/util/List;",
            l,
        )?),
        ctor(id, layout, layout, set, "(Ljava/util/Collection;)V", l)?,
        W::LocalGet(2),
    ]);
    Ok(())
}
