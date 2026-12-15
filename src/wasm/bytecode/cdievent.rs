//! CDI events are local to a deployment. Each injected emitter captures its
//! static type and qualifier matches. Sub-selections keep the parent immutable.
use super::{
    Body, collections, concurrent,
    documents::{cast, field, nonnull, virtual_call},
    enums,
    exceptions::{self, Builtin, PAYLOAD, TAG},
    instant::static_call,
    link::{Linker, NULL_REF},
    sam,
    servlet::deployment::injection::event,
};
use crate::java::classfile::{ABSTRACT, ENUM, FINAL, INTERFACE, MethodRef, PUBLIC, STATIC};
use Builtin::CdiEvent as B;
use Class::*;
use anyhow::Result;
use std::io::{Read, Seek};
use wasm_encoder::{BlockType, Instruction as W, ValType};
const R: ValType = PAYLOAD;
const NIL: W<'static> = W::RefNull(NULL_REF);
const MAP: Builtin = Builtin::Collections(collections::Class::HashMap);
const GET_EXECUTOR: &str = "()Ljava/util/concurrent/Executor;";
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Event,
    Emitter,
    NotificationOptions,
    Builder,
    Options,
    OptionsBuilder,
    ObserverException,
    Reception,
    TransactionPhase,
    Startup,
    Shutdown,
    AsyncTask,
    LocalExecutor,
}
impl Class {
    pub(super) const ALL: &[Self] = &[
        Event,
        Emitter,
        NotificationOptions,
        Builder,
        Options,
        OptionsBuilder,
        ObserverException,
        Reception,
        TransactionPhase,
        Startup,
        Shutdown,
        AsyncTask,
        LocalExecutor,
    ];
    pub(super) fn name(self) -> &'static str {
        match self {
            Event => "jakarta/enterprise/event/Event",
            Emitter => "javawc/internal/CdiEmitter",
            NotificationOptions => "jakarta/enterprise/event/NotificationOptions",
            Builder => "jakarta/enterprise/event/NotificationOptions$Builder",
            Options => "javawc/internal/CdiOptions",
            OptionsBuilder => "javawc/internal/CdiOptionsBuilder",
            ObserverException => "jakarta/enterprise/event/ObserverException",
            Reception => "jakarta/enterprise/event/Reception",
            TransactionPhase => "jakarta/enterprise/event/TransactionPhase",
            Startup => "jakarta/enterprise/event/Startup",
            Shutdown => "jakarta/enterprise/event/Shutdown",
            AsyncTask => "javawc/internal/CdiNotification",
            LocalExecutor => "javawc/internal/CdiLocalExecutor",
        }
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        match self {
            Event | NotificationOptions | Builder => PUBLIC | INTERFACE | ABSTRACT,
            Reception | TransactionPhase => PUBLIC | FINAL | ENUM,
            ObserverException | Startup | Shutdown => PUBLIC,
            _ => FINAL,
        }
    }
    pub(super) fn parent(self) -> Builtin {
        match self {
            Reception | TransactionPhase => Builtin::Enum,
            ObserverException => Builtin::RuntimeException,
            _ => Builtin::Object,
        }
    }
    pub(super) fn fields(self) -> &'static [ValType] {
        match self {
            Emitter => &[R, R, R, R, R, ValType::I32, R, ValType::I32],
            Options | OptionsBuilder | AsyncTask => &[R; 2],
            _ => &[],
        }
    }
    pub(super) fn interfaces(self) -> Vec<Builtin> {
        match self {
            Emitter => vec![B(Event), Builtin::Serializable],
            Options => vec![B(NotificationOptions)],
            OptionsBuilder => vec![B(Builder)],
            AsyncTask => vec![Builtin::Sam(sam::SUPPLIER)],
            LocalExecutor => vec![Builtin::Sam(sam::EXECUTOR)],
            _ => vec![],
        }
    }
}
#[derive(Clone, Copy)]
pub(super) struct Method(Class, &'static str, &'static str);
impl Method {
    pub(super) fn signatures(owner: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        const OPT: &[(&str, &str)] = &[
            ("getExecutor", GET_EXECUTOR),
            ("get", "(Ljava/lang/String;)Ljava/lang/Object;"),
            (
                "ofExecutor",
                "(Ljava/util/concurrent/Executor;)Ljakarta/enterprise/event/NotificationOptions;",
            ),
            (
                "of",
                "(Ljava/lang/String;Ljava/lang/Object;)Ljakarta/enterprise/event/NotificationOptions;",
            ),
            (
                "builder",
                "()Ljakarta/enterprise/event/NotificationOptions$Builder;",
            ),
        ];
        let entries: &'static [(&str, &str)] = match owner {
            Event | Emitter => &[
                ("fire", "(Ljava/lang/Object;)V"),
                (
                    "fireAsync",
                    "(Ljava/lang/Object;)Ljava/util/concurrent/CompletionStage;",
                ),
                (
                    "fireAsync",
                    "(Ljava/lang/Object;Ljakarta/enterprise/event/NotificationOptions;)Ljava/util/concurrent/CompletionStage;",
                ),
                (
                    "select",
                    "([Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/event/Event;",
                ),
                (
                    "select",
                    "(Ljava/lang/Class;[Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/event/Event;",
                ),
                (
                    "select",
                    "(Ljakarta/enterprise/util/TypeLiteral;[Ljava/lang/annotation/Annotation;)Ljakarta/enterprise/event/Event;",
                ),
            ],
            NotificationOptions => OPT,
            Options => &OPT[..2],
            Builder | OptionsBuilder => &[
                (
                    "setExecutor",
                    "(Ljava/util/concurrent/Executor;)Ljakarta/enterprise/event/NotificationOptions$Builder;",
                ),
                (
                    "set",
                    "(Ljava/lang/String;Ljava/lang/Object;)Ljakarta/enterprise/event/NotificationOptions$Builder;",
                ),
                ("build", "()Ljakarta/enterprise/event/NotificationOptions;"),
            ],
            AsyncTask => &[("get", "()Ljava/lang/Object;")],
            LocalExecutor => &[("execute", "(Ljava/lang/Runnable;)V")],
            ObserverException => &[
                ("<init>", "()V"),
                ("<init>", "(Ljava/lang/String;)V"),
                ("<init>", "(Ljava/lang/Throwable;)V"),
                ("<init>", "(Ljava/lang/String;Ljava/lang/Throwable;)V"),
            ],
            Startup | Shutdown => &[("<init>", "()V")],
            Reception => &[
                ("values", "()[Ljakarta/enterprise/event/Reception;"),
                (
                    "valueOf",
                    "(Ljava/lang/String;)Ljakarta/enterprise/event/Reception;",
                ),
            ],
            TransactionPhase => &[
                ("values", "()[Ljakarta/enterprise/event/TransactionPhase;"),
                (
                    "valueOf",
                    "(Ljava/lang/String;)Ljakarta/enterprise/event/TransactionPhase;",
                ),
            ],
        };
        entries.iter().copied()
    }
    pub(super) fn find(owner: Class, n: &str, d: &str) -> Option<Self> {
        Self::signatures(owner)
            .find(|&(x, y)| (x, y) == (n, d))
            .map(|(x, y)| Self(owner, x, y))
    }
    pub(super) fn since(self) -> u16 {
        8
    }
    pub(super) fn access(self) -> u16 {
        let mut flags = PUBLIC;
        if matches!(
            self.1,
            "of" | "ofExecutor" | "builder" | "values" | "valueOf"
        ) {
            flags |= STATIC
        } else if self.0.access() & INTERFACE != 0 {
            flags |= ABSTRACT
        }
        if self.1 == "select" {
            flags |= 0x80
        }
        flags
    }
    pub(super) fn emit<T: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<T>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let c = &mut code;
        let Self(owner, n, d) = self;
        let mut locals = vec![];
        match (owner, n) {
            _ if self.access() & ABSTRACT != 0 => c.push(W::Unreachable),
            (Reception | TransactionPhase, "values") => enums::values(B(owner), l, c)?,
            (Reception | TransactionPhase, "valueOf") => enums::value_of(B(owner), l, c),
            (ObserverException, _) => {
                let parent = owner.parent();
                let ancestor = l.classes.load_builtin(parent);
                let init = l
                    .construct(
                        class,
                        &MethodRef {
                            class: parent.name().into(),
                            name: n.into(),
                            descriptor: d.into(),
                        },
                        ancestor,
                        class,
                    )?
                    .expect("RuntimeException constructor");
                c.extend((0..=d.matches(';').count() as u32).map(W::LocalGet));
                c.push(W::Call(init));
            }
            (Startup | Shutdown, _) => {}
            (Emitter, "select") => {
                let arg = if d.starts_with("([") { 1 } else { 2 };
                nonnull(1, l, c);
                if arg == 2 {
                    nonnull(2, l, c)
                }
                let array = l.classes.load("[Ljava/lang/annotation/Annotation;")?;
                c.extend([W::LocalGet(arg), W::Call(l.validate_cdi_qualifiers())]);
                let qualifiers = arg + 1;
                let subtype = arg + 2;
                locals.extend([R, R]);
                let source = [W::LocalGet(arg), cast(array)];
                c.extend(source.clone());
                c.extend([
                    W::ArrayLen,
                    W::ArrayNewDefault(array),
                    W::LocalTee(qualifiers),
                    cast(array),
                    W::I32Const(0),
                ]);
                c.extend(source.clone());
                c.push(W::I32Const(0));
                c.extend(source);
                c.extend([
                    W::ArrayLen,
                    W::ArrayCopy {
                        array_type_index_dst: array,
                        array_type_index_src: array,
                    },
                ]);
                if d.starts_with("(Ljakarta/") {
                    c.extend([
                        W::LocalGet(0),
                        W::LocalGet(1),
                        W::Call(virtual_call(
                            Builtin::Object,
                            "getClass",
                            "()Ljava/lang/Class;",
                            l,
                        )?),
                        W::LocalGet(qualifiers),
                        W::Call(l.event_literal_lookup()),
                        W::End,
                    ]);
                    return Ok(Body::new(locals, code));
                }
                if arg == 1 {
                    field(class, 3, 0, c)
                } else {
                    c.push(W::LocalGet(1));
                }
                c.push(W::LocalSet(subtype));
                if arg == 2 {
                    field(class, 3, 0, c);
                    c.extend([
                        W::LocalGet(subtype),
                        W::Call(virtual_call(
                            Builtin::Class,
                            "isAssignableFrom",
                            "(Ljava/lang/Class;)Z",
                            l,
                        )?),
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                    ]);
                    c.extend(super::exceptions::throw_new(
                        l.exception(Builtin::IllegalArgumentException),
                    ));
                    c.push(W::End);
                }
                field(class, 0, 0, c);
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(qualifiers),
                    W::LocalGet(subtype),
                ]);
                // Selections share the original injection point qualifiers.
                field(class, 4, 0, c);
                field(class, 5, 0, c);
                if arg == 1 {
                    field(class, 6, 0, c);
                } else {
                    c.push(NIL);
                }
                field(class, 7, 0, c);
                c.push(W::StructNew(class));
            }
            (Emitter, "fire") | (AsyncTask, "get") => {
                locals = event::dispatch(owner == AsyncTask, class, l, c)?
            }
            (Emitter, "fireAsync") => {
                nonnull(1, l, c);
                let options = d.contains("NotificationOptions");
                if options {
                    nonnull(2, l, c)
                }
                let task = l.builtin_instance(B(AsyncTask));
                let future = Builtin::Concurrent(concurrent::Class::Completable);
                let supply = static_call(
                    class,
                    future,
                    "supplyAsync",
                    "(Ljava/util/function/Supplier;)Ljava/util/concurrent/CompletableFuture;",
                    l,
                )?;
                let custom = static_call(
                    class,
                    future,
                    "supplyAsync",
                    "(Ljava/util/function/Supplier;Ljava/util/concurrent/Executor;)Ljava/util/concurrent/CompletableFuture;",
                    l,
                )?;
                let action = if options { 3 } else { 2 };
                let temp = action + 1;
                locals.extend([R, R]);
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::StructNew(task),
                    W::LocalSet(action),
                ]);
                if options {
                    let exec =
                        virtual_call(B(NotificationOptions), "getExecutor", GET_EXECUTOR, l)?;
                    c.extend([
                        W::LocalGet(2),
                        W::Call(exec),
                        W::LocalTee(temp),
                        W::RefIsNull,
                        W::I32Eqz,
                        W::If(BlockType::Empty),
                        W::LocalGet(action),
                        W::LocalGet(temp),
                        W::Call(custom),
                        W::Return,
                        W::End,
                    ]);
                }
                // Some Wasmtime servlet hosts cannot start pool workers.
                // Only fall back for an unsupported default pool. Observer
                // failures still complete the returned stage exceptionally.
                exceptions::open_catch(c);
                c.extend([W::LocalGet(action), W::Call(supply), W::Return]);
                exceptions::close_catch(c);
                c.push(W::LocalTee(temp));
                let unsupported = l
                    .classes
                    .load_builtin(Builtin::UnsupportedOperationException);
                l.type_test(unsupported, c);
                let fallback = l.builtin_instance(B(LocalExecutor));
                c.extend([
                    W::I32Eqz,
                    W::If(BlockType::Empty),
                    W::LocalGet(temp),
                    W::Throw(TAG),
                    W::End,
                    W::LocalGet(action),
                    W::StructNewDefault(fallback),
                    W::Call(custom),
                ]);
            }
            (LocalExecutor, "execute") => c.extend([
                W::LocalGet(1),
                W::Call(virtual_call(Builtin::Sam(sam::RUNNABLE), "run", "()V", l)?),
            ]),
            (NotificationOptions, _) | (OptionsBuilder, "build") => {
                let build = n == "build";
                let tmp = match n {
                    "of" => 2,
                    "builder" => 0,
                    _ => 1,
                };
                let (map, init) = collections::constructor(
                    class,
                    MAP,
                    if build { "(Ljava/util/Map;)V" } else { "()V" },
                    l,
                )?;
                locals.push(R);
                c.extend([W::StructNewDefault(map), W::LocalTee(tmp)]);
                if build {
                    field(class, 1, 0, c)
                }
                c.push(W::Call(init));
                if n == "of" {
                    nonnull(0, l, c);
                    nonnull(1, l, c);
                    c.push(W::LocalGet(tmp));
                    put(0, l, c)?;
                }
                match n {
                    "ofExecutor" => {
                        nonnull(0, l, c);
                        c.push(W::LocalGet(0))
                    }
                    "build" => field(class, 0, 0, c),
                    _ => c.push(NIL),
                }
                let result = l.builtin_instance(B(if n == "builder" {
                    OptionsBuilder
                } else {
                    Options
                }));
                c.extend([W::LocalGet(tmp), W::StructNew(result)])
            }
            (OptionsBuilder, "setExecutor") => {
                nonnull(1, l, c);
                c.extend([
                    W::LocalGet(0),
                    cast(class),
                    W::LocalGet(1),
                    W::StructSet {
                        struct_type_index: class,
                        field_index: 0,
                    },
                    W::LocalGet(0),
                ])
            }
            (OptionsBuilder, "set") => {
                nonnull(1, l, c);
                nonnull(2, l, c);
                field(class, 1, 0, c);
                put(1, l, c)?;
                c.push(W::LocalGet(0))
            }
            (Options, "getExecutor") => field(class, 0, 0, c),
            (Options, "get") => {
                field(class, 1, 0, c);
                c.extend([
                    W::LocalGet(1),
                    W::Call(virtual_call(
                        MAP,
                        "get",
                        "(Ljava/lang/Object;)Ljava/lang/Object;",
                        l,
                    )?),
                ])
            }
            _ => unreachable!(),
        }
        c.push(W::End);
        Ok(Body::new(locals, code))
    }
}
fn put<T: Read + Seek>(key: u32, l: &mut Linker<T>, c: &mut Vec<W<'static>>) -> Result<()> {
    c.extend([
        W::LocalGet(key),
        W::LocalGet(key + 1),
        W::Call(virtual_call(
            MAP,
            "put",
            "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
            l,
        )?),
        W::Drop,
    ]);
    Ok(())
}
