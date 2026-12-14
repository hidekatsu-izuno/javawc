//! CDI programmatic lookup. Views contain an immutable prefix of candidate
//! records. Iterators own their cursor and instantiate only on next().
mod context;
pub(super) mod control;
pub(super) mod conversation;
mod handles;
mod points;
mod se;
pub(super) mod spi;
use super::{
    Body,
    documents::{cast, field, nonnull, throw, virtual_call},
    exceptions::{Builtin, PAYLOAD},
    link::Linker,
};
use crate::java::classfile::{ABSTRACT, FINAL, INTERFACE, PUBLIC};
use Builtin::Cdi as B;
use Class::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const I: ValType = ValType::I32;
const GET: &str = "()Ljava/lang/Object;";
const PROVIDER: &str = "jakarta/inject/Provider";
const ITER: &str = "()Ljava/util/Iterator;";
const E: BlockType = BlockType::Empty;
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    SeContainer,
    SeContainerInitializer,
    Conversation,
    ConversationProxy,
    RequestContextController,
    Controller,
    Context,
    AlterableContext,
    Contextual,
    CreationalContext,
    Handle,
    LazyHandle,
    HandleView,
    HandleCursor,
    BeanDescriptor,
    Point,
    FieldSite,
    ParameterSite,
    MethodSite,
    ConstructorSite,
    Instance,
    View,
    Cursor,
}
impl Class {
    pub(super) const ALL: &[Self] = &[
        SeContainer,
        SeContainerInitializer,
        Conversation,
        ConversationProxy,
        RequestContextController,
        Controller,
        Context,
        AlterableContext,
        Contextual,
        CreationalContext,
        Instance,
        View,
        Cursor,
        Handle,
        LazyHandle,
        HandleView,
        HandleCursor,
        BeanDescriptor,
        Point,
        FieldSite,
        ParameterSite,
        MethodSite,
        ConstructorSite,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            SeContainer => "jakarta/enterprise/inject/se/SeContainer",
            SeContainerInitializer => "jakarta/enterprise/inject/se/SeContainerInitializer",
            Conversation => "jakarta/enterprise/context/Conversation",
            ConversationProxy => "javawc/internal/CdiConversation",
            RequestContextController => {
                "jakarta/enterprise/context/control/RequestContextController"
            }
            Controller => "javawc/internal/CdiRequestContextController",
            Context | AlterableContext | Contextual | CreationalContext => context::name(self),
            Handle => "jakarta/enterprise/inject/Instance$Handle",
            LazyHandle => "javawc/internal/CdiHandle",
            HandleView => "javawc/internal/CdiHandles",
            HandleCursor => "javawc/internal/CdiHandleIterator",
            Point => "javawc/internal/CdiPoint",
            FieldSite => "javawc/internal/CdiFieldSite",
            ParameterSite => "javawc/internal/CdiParameterSite",
            MethodSite => "javawc/internal/CdiMethodSite",
            ConstructorSite => "javawc/internal/CdiConstructorSite",
            BeanDescriptor => "javawc/internal/CdiBean",
            Instance => "jakarta/enterprise/inject/Instance",
            View => "javawc/internal/CdiInstance",
            Cursor => "javawc/internal/CdiIterator",
        }
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        if self == SeContainerInitializer {
            return PUBLIC | ABSTRACT;
        }
        if self == SeContainer {
            return PUBLIC | ABSTRACT | INTERFACE;
        }
        if matches!(
            self,
            Conversation
                | RequestContextController
                | Context
                | AlterableContext
                | Contextual
                | CreationalContext
                | Instance
                | Handle
        ) {
            PUBLIC | INTERFACE | ABSTRACT
        } else {
            FINAL
        }
    }
    pub(super) fn parent(self) -> Builtin {
        Builtin::Object
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        match self {
            SeContainerInitializer => vec![],
            SeContainer => vec![B(Instance), Builtin::AutoCloseable],
            Conversation | RequestContextController => vec![],
            ConversationProxy => vec![
                B(Conversation),
                Builtin::by_name("java/io/Serializable").unwrap(),
            ],
            Controller => vec![B(RequestContextController)],
            Context | AlterableContext | Contextual | CreationalContext => {
                context::interfaces(self)
            }
            Instance => vec![
                Builtin::by_name("java/lang/Iterable").unwrap(),
                Builtin::by_name(PROVIDER).unwrap(),
            ],
            Handle => vec![Builtin::AutoCloseable],
            LazyHandle => vec![B(Handle)],
            HandleView => vec![Builtin::by_name("java/lang/Iterable").unwrap()],
            HandleCursor => vec![Builtin::by_name("java/util/Iterator").unwrap()],
            Point => {
                vec![Builtin::by_name("jakarta/enterprise/inject/spi/InjectionPoint").unwrap()]
            }
            FieldSite => {
                vec![Builtin::by_name("jakarta/enterprise/inject/spi/AnnotatedField").unwrap()]
            }
            ParameterSite => {
                vec![Builtin::by_name("jakarta/enterprise/inject/spi/AnnotatedParameter").unwrap()]
            }
            MethodSite => {
                vec![Builtin::by_name("jakarta/enterprise/inject/spi/AnnotatedMethod").unwrap()]
            }
            ConstructorSite => vec![
                Builtin::by_name("jakarta/enterprise/inject/spi/AnnotatedConstructor").unwrap(),
            ],
            BeanDescriptor => vec![
                Builtin::by_name("jakarta/enterprise/inject/spi/Bean").unwrap(),
                Builtin::by_name(PROVIDER).unwrap(),
            ],
            View => vec![B(Instance)],
            Cursor => vec![Builtin::by_name("java/util/Iterator").unwrap()],
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            SeContainer | SeContainerInitializer => &[],
            Conversation
            | ConversationProxy
            | RequestContextController
            | Controller
            | Context
            | AlterableContext
            | Contextual
            | CreationalContext
            | Instance
            | Handle => &[],
            Point => &[PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, I, I],
            FieldSite | ParameterSite | MethodSite | ConstructorSite => {
                &[PAYLOAD, PAYLOAD, I, PAYLOAD]
            }
            BeanDescriptor => &[
                PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, I, PAYLOAD, PAYLOAD, PAYLOAD, I,
                PAYLOAD,
            ],
            LazyHandle => &[PAYLOAD, PAYLOAD, I],
            HandleView | View => &[PAYLOAD, I],
            HandleCursor | Cursor => &[PAYLOAD, I, I],
        }
    }
}
#[derive(Clone, Copy)]
pub(super) struct Method(Class, &'static str, &'static str);
impl Method {
    pub(super) fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        let api: &[(&str, &str)] = match class {
            SeContainer | SeContainerInitializer => se::signatures(class),
            Conversation | ConversationProxy => conversation::METHODS,
            RequestContextController | Controller => &[("activate", "()Z"), ("deactivate", "()V")],
            Context | AlterableContext | Contextual | CreationalContext => {
                context::signatures(class)
            }
            Instance | View => &[
                (
                    "select",
                    "([Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/Instance;",
                ),
                (
                    "select",
                    "(Ljakarta/enterprise/util/TypeLiteral;[Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/Instance;",
                ),
                ("isResolvable", "()Z"),
                ("destroy", "(Ljava/lang/Object;)V"),
                ("getHandle", "()Ljakarta/enterprise/inject/Instance$Handle;"),
                ("handles", "()Ljava/lang/Iterable;"),
                ("stream", "()Ljava/util/stream/Stream;"),
                ("handlesStream", "()Ljava/util/stream/Stream;"),
                ("isAmbiguous", "()Z"),
                ("isUnsatisfied", "()Z"),
                (
                    "select",
                    "(Ljava/lang/Class;[Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/inject/Instance;",
                ),
            ],
            Handle | LazyHandle => &[
                ("get", GET),
                ("getBean", "()Ljakarta/enterprise/inject/spi/Bean;"),
                ("destroy", "()V"),
                ("close", "()V"),
            ],
            Point | FieldSite | ParameterSite | MethodSite | ConstructorSite => points::api(class),
            BeanDescriptor => handles::BEAN_API,
            HandleView => &[("iterator", ITER)],
            HandleCursor | Cursor => &[("hasNext", "()Z"), ("next", GET)],
        };
        api.iter()
            .copied()
            .chain(
                [("get", GET), ("iterator", ITER)]
                    .into_iter()
                    .filter(move |_| class == View),
            )
            .chain(points::ANNOTATED.iter().copied().filter(move |_| {
                matches!(
                    class,
                    FieldSite | ParameterSite | ConstructorSite | MethodSite
                )
            }))
    }
    pub(super) fn find(class: Class, n: &str, d: &str) -> Option<Self> {
        Self::signatures(class)
            .find(|&(a, b)| (n, d) == (a, b))
            .map(|(a, b)| Self(class, a, b))
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        if matches!(self.0, SeContainer | SeContainerInitializer) {
            return se::access(self.1);
        }
        let mut flags = PUBLIC;
        if matches!(
            self.0,
            Conversation
                | RequestContextController
                | Context
                | AlterableContext
                | Contextual
                | CreationalContext
                | Handle
        ) || (self.0 == Instance
            && !matches!(self.1, "isResolvable" | "stream" | "handlesStream"))
        {
            flags |= ABSTRACT
        }
        if self.1 == "select" {
            flags |= 0x80
        }
        flags
    }
    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let Self(owner, n, descriptor) = self;
        if matches!(owner, SeContainer | SeContainerInitializer) {
            return se::emit(n, class, l, code);
        }
        let c = &mut code;
        let mut locals = vec![];
        let array = l.classes.load("[Ljava/lang/Object;")?;
        match (owner, n) {
            (Instance, "isResolvable") => {
                c.extend([
                    W::LocalGet(0),
                    W::Call(virtual_call(B(Instance), "isUnsatisfied", "()Z", l)?),
                    W::If(E),
                    W::I32Const(0),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                    W::Call(virtual_call(B(Instance), "isAmbiguous", "()Z", l)?),
                    W::I32Eqz,
                ]);
            }
            (View | Instance, "stream" | "handlesStream") => handles::stream(n, class, l, c)?,
            (ConversationProxy, _) => return conversation::emit(n, descriptor, l, code),
            (Controller, _) => return control::emit(n, l, code),
            (
                Conversation
                | RequestContextController
                | Context
                | AlterableContext
                | Contextual
                | CreationalContext
                | Instance
                | Handle,
                _,
            ) => c.push(W::Unreachable),
            (Point | FieldSite | ParameterSite | MethodSite | ConstructorSite, _) => {
                points::emit(owner, n, descriptor, class, l, c)?;
            }
            (BeanDescriptor | LazyHandle, _) | (View, "destroy" | "handles") => {
                locals = handles::emit(owner, n, class, array, l, c)?;
            }
            (View, "isUnsatisfied" | "isAmbiguous" | "isResolvable") => {
                field(class, 1, 0, c);
                match n {
                    "isUnsatisfied" => c.push(W::I32Eqz),
                    "isAmbiguous" => c.extend([W::I32Const(1), W::I32GtU]),
                    _ => c.extend([W::I32Const(1), W::I32Eq]),
                }
            }
            (View | HandleView, "iterator") => {
                field(class, 0, 0, c);
                field(class, 1, 0, c);
                c.extend([
                    W::I32Const(0),
                    W::StructNew(l.builtin_instance(B(if owner == View {
                        Cursor
                    } else {
                        HandleCursor
                    }))),
                ]);
            }
            (Cursor | HandleCursor, "hasNext") => {
                field(class, 2, 0, c);
                field(class, 1, 0, c);
                c.push(W::I32LtU);
            }
            (View, "get" | "getHandle") | (Cursor | HandleCursor, "next") => {
                if owner == View {
                    field(class, 1, 0, c);
                    c.extend([W::I32Eqz, W::If(E)]);
                    throw(Builtin::UnsatisfiedResolutionException, l, c);
                    c.push(W::End);
                    field(class, 1, 0, c);
                    c.extend([W::I32Const(1), W::I32GtU, W::If(E)]);
                    throw(Builtin::AmbiguousResolutionException, l, c);
                    c.push(W::End);
                    field(class, 0, 0, c);
                    c.extend([cast(array), W::I32Const(0)]);
                } else {
                    field(class, 2, 0, c);
                    field(class, 1, 0, c);
                    c.extend([W::I32GeU, W::If(E)]);
                    throw(Builtin::NoSuchElementException, l, c);
                    c.push(W::End);
                    field(class, 0, 0, c);
                    c.push(cast(array));
                    field(class, 2, 0, c);
                    c.extend([W::LocalGet(0), cast(class)]);
                    field(class, 2, 0, c);
                    c.extend([
                        W::I32Const(1),
                        W::I32Add,
                        W::StructSet {
                            struct_type_index: class,
                            field_index: 2,
                        },
                    ]);
                }
                c.extend([
                    W::ArrayGet(array),
                    cast(array),
                    W::I32Const(0),
                    W::ArrayGet(array),
                ]);
                if n == "getHandle" || owner == HandleCursor {
                    c.extend([
                        W::RefNull(super::link::NULL_REF),
                        W::I32Const(0),
                        W::StructNew(l.builtin_instance(B(LazyHandle))),
                    ]);
                } else {
                    c.push(W::Call(virtual_call(
                        Builtin::by_name(PROVIDER).unwrap(),
                        "get",
                        GET,
                        l,
                    )?));
                }
            }
            (View, "select") => {
                nonnull(1, l, c);
                let extras = l.classes.load("[Ljava/lang/annotation/Annotation;")?;
                if descriptor.starts_with("([") {
                    locals.push(PAYLOAD);
                    let root = l.classes.load_builtin(Builtin::Object);
                    c.extend([
                        W::LocalGet(1),
                        W::LocalSet(2),
                        W::Call(l.class_mirror(root).1),
                        W::LocalSet(1),
                    ]);
                } else {
                    nonnull(2, l, c);
                    if descriptor.starts_with("(Ljakarta/enterprise/util/") {
                        c.extend([
                            W::LocalGet(1),
                            W::Call(virtual_call(
                                Builtin::by_name("jakarta/enterprise/util/TypeLiteral").unwrap(),
                                "getRawType",
                                "()Ljava/lang/Class;",
                                l,
                            )?),
                            W::LocalSet(1),
                        ]);
                    }
                }
                locals.extend([PAYLOAD, I, I, PAYLOAD, I]);
                field(class, 1, 0, c);
                c.extend([
                    W::ArrayNewDefault(array),
                    W::LocalSet(3),
                    W::Block(E),
                    W::Loop(E),
                    W::LocalGet(4),
                ]);
                field(class, 1, 0, c);
                c.extend([W::I32GeU, W::BrIf(1), W::LocalGet(1)]);
                field(class, 0, 0, c);
                c.extend([
                    cast(array),
                    W::LocalGet(4),
                    W::ArrayGet(array),
                    W::LocalTee(6),
                    cast(array),
                    W::I32Const(1),
                    W::ArrayGet(array),
                    W::Call(virtual_call(
                        Builtin::by_name("java/lang/Class").unwrap(),
                        "isAssignableFrom",
                        "(Ljava/lang/Class;)Z",
                        l,
                    )?),
                    W::If(E),
                    W::I32Const(0),
                    W::LocalSet(7),
                    W::Block(E),
                    W::Loop(E),
                    W::LocalGet(7),
                    W::LocalGet(2),
                    cast(extras),
                    W::ArrayLen,
                    W::I32GeU,
                    W::BrIf(1),
                    W::LocalGet(6),
                    cast(array),
                    W::I32Const(2),
                    W::ArrayGet(array),
                    W::LocalGet(2),
                    cast(extras),
                    W::LocalGet(7),
                    W::ArrayGet(extras),
                    W::Call(virtual_call(
                        Builtin::by_name("java/util/function/Predicate").unwrap(),
                        "test",
                        "(Ljava/lang/Object;)Z",
                        l,
                    )?),
                    W::I32Eqz,
                    W::BrIf(2),
                    W::LocalGet(7),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(7),
                    W::Br(0),
                    W::End,
                    W::End,
                    W::LocalGet(3),
                    cast(array),
                    W::LocalGet(5),
                    W::LocalGet(6),
                    W::ArraySet(array),
                    W::LocalGet(5),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(5),
                    W::End,
                    W::LocalGet(4),
                    W::I32Const(1),
                    W::I32Add,
                    W::LocalSet(4),
                    W::Br(0),
                    W::End,
                    W::End,
                    W::LocalGet(3),
                    W::LocalGet(5),
                    W::StructNew(class),
                ]);
            }
            _ => unreachable!(),
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}
