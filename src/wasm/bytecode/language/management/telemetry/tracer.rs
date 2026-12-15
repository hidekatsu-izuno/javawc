//! API-only tracing. Provider calls dispatch through the installed Java API.
//! The no-op provider keeps the parent context without allocating a trace ID.
use super::*;
use crate::{java::classfile::MethodRef, wasm::bytecode::documents::cast};

const PROVIDER: &str = "()Lio/opentelemetry/api/trace/TracerProvider;";
const GET_TRACER: &str = "(Ljava/lang/String;)Lio/opentelemetry/api/trace/Tracer;";
const VERSIONED: &str = "(Ljava/lang/String;Ljava/lang/String;)Lio/opentelemetry/api/trace/Tracer;";
const BUILDER: &str = "(Ljava/lang/String;)Lio/opentelemetry/api/trace/TracerBuilder;";
const TRACER: &str = "()Lio/opentelemetry/api/trace/Tracer;";
const NEW_SPAN: &str = "(Ljava/lang/String;)Lio/opentelemetry/api/trace/SpanBuilder;";
const PARENT: &str = "(Lio/opentelemetry/context/Context;)Lio/opentelemetry/api/trace/SpanBuilder;";
const ROOT: &str = "()Lio/opentelemetry/api/trace/SpanBuilder;";
const SPAN: &str = "()Lio/opentelemetry/api/trace/Span;";
const SC: &str = "()Lio/opentelemetry/api/trace/SpanContext;";
const FROM: &str = "(Lio/opentelemetry/context/Context;)Lio/opentelemetry/api/trace/Span;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Abstract,
    Provider(bool),
    Lookup(bool, &'static str),
    Instance(Class),
    Chain,
    Structured,
    Enabled(bool),
    NewSpan,
    SetParent(bool),
    Start,
}
impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Api, "getTracerProvider", PROVIDER) => Self::Abstract,
        (Noop, "getTracerProvider", PROVIDER) => Self::Provider(false),
        (TracerProvider, "noop", PROVIDER) => Self::Provider(true),
        (Global, "getTracerProvider", PROVIDER) => Self::Lookup(true,PROVIDER),
        (Global | Api, "getTracer", GET_TRACER | VERSIONED) => Self::Lookup(class==Global, if descriptor==GET_TRACER {GET_TRACER} else {VERSIONED}),
        (Global | Api, "tracerBuilder", BUILDER) => Self::Lookup(class==Global,BUILDER),
        (TracerProvider, "get", GET_TRACER | VERSIONED) => Self::Abstract,
        (TracerProviderImpl, "get", GET_TRACER | VERSIONED) => Self::Instance(TracerImpl),
        (TracerProvider | TracerProviderImpl, "tracerBuilder", BUILDER) => Self::Instance(TracerBuilderImpl),
        (TracerBuilder, "setSchemaUrl" | "setInstrumentationVersion", BUILDER) => Self::Abstract,
        (TracerBuilderImpl, "setSchemaUrl" | "setInstrumentationVersion", BUILDER) => Self::Chain,
        (TracerBuilder, "build", TRACER) => Self::Abstract,
        (TracerBuilderImpl, "build", TRACER) => Self::Instance(TracerImpl),
        (Tracer | TracerImpl, "isEnabled", "()Z") => Self::Enabled(class==Tracer),
        (Tracer, "spanBuilder", NEW_SPAN) => Self::Abstract,
        (TracerImpl, "spanBuilder", NEW_SPAN) => Self::NewSpan,
        (SpanBuilder, "setParent", PARENT) => Self::Abstract,
        (SpanBuilder, "setNoParent", ROOT) => Self::Abstract,
        (SpanBuilderImpl, "setParent", PARENT) => Self::SetParent(true),
        (SpanBuilderImpl, "setNoParent", ROOT) => Self::SetParent(false),
        (SpanBuilder, "startSpan", SPAN) => Self::Abstract,
        (SpanBuilderImpl, "startSpan", SPAN) => Self::Start,
        (Span, "setAttribute", "(Ljava/lang/String;Lio/opentelemetry/api/common/Value;)Lio/opentelemetry/api/trace/Span;") => Self::Structured,
        (SpanImpl, "setAttribute", "(Ljava/lang/String;Lio/opentelemetry/api/common/Value;)Lio/opentelemetry/api/trace/Span;") => Self::Chain,
        (Span, "setAttribute", "(Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;)Lio/opentelemetry/api/trace/Span;") => Self::Abstract,
        (SpanImpl, "setAttribute", "(Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;)Lio/opentelemetry/api/trace/Span;") => Self::Chain,
        (Span | SpanImpl, "setAttribute", "(Lio/opentelemetry/api/common/AttributeKey;I)Lio/opentelemetry/api/trace/Span;") => Self::Chain,
        (Span | SpanImpl, "setAllAttributes", "(Lio/opentelemetry/api/common/Attributes;)Lio/opentelemetry/api/trace/Span;") => Self::Chain,
        (Span | SpanImpl, "addLink", "(Lio/opentelemetry/api/trace/SpanContext;Lio/opentelemetry/api/common/Attributes;)Lio/opentelemetry/api/trace/Span;") => Self::Chain,
        (Span, "addEvent", "(Ljava/lang/String;Lio/opentelemetry/api/common/Attributes;)Lio/opentelemetry/api/trace/Span;") => Self::Abstract,
        (SpanImpl, "addEvent", "(Ljava/lang/String;Lio/opentelemetry/api/common/Attributes;)Lio/opentelemetry/api/trace/Span;") => Self::Chain,
        (Span, "recordException", "(Ljava/lang/Throwable;Lio/opentelemetry/api/common/Attributes;)Lio/opentelemetry/api/trace/Span;") => Self::Abstract,
        (SpanImpl, "recordException", "(Ljava/lang/Throwable;Lio/opentelemetry/api/common/Attributes;)Lio/opentelemetry/api/trace/Span;") => Self::Chain,
        (SpanBuilder, "setAttribute", "(Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;)Lio/opentelemetry/api/trace/SpanBuilder;") => Self::Abstract,
        (SpanBuilderImpl, "setAttribute", "(Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;)Lio/opentelemetry/api/trace/SpanBuilder;") => Self::Chain,
        (SpanBuilder | SpanBuilderImpl, "setAttribute", "(Lio/opentelemetry/api/common/AttributeKey;I)Lio/opentelemetry/api/trace/SpanBuilder;") => Self::Chain,
        (SpanBuilder | SpanBuilderImpl, "setAllAttributes", "(Lio/opentelemetry/api/common/Attributes;)Lio/opentelemetry/api/trace/SpanBuilder;") => Self::Chain,
        (SpanBuilder, "addLink", "(Lio/opentelemetry/api/trace/SpanContext;Lio/opentelemetry/api/common/Attributes;)Lio/opentelemetry/api/trace/SpanBuilder;") => Self::Abstract,
        (SpanBuilderImpl, "addLink", "(Lio/opentelemetry/api/trace/SpanContext;Lio/opentelemetry/api/common/Attributes;)Lio/opentelemetry/api/trace/SpanBuilder;") => Self::Chain,
        (SpanBuilder, "setAttribute", "(Ljava/lang/String;Ljava/lang/String;)Lio/opentelemetry/api/trace/SpanBuilder;" | "(Ljava/lang/String;J)Lio/opentelemetry/api/trace/SpanBuilder;" | "(Ljava/lang/String;D)Lio/opentelemetry/api/trace/SpanBuilder;" | "(Ljava/lang/String;Z)Lio/opentelemetry/api/trace/SpanBuilder;") => Self::Abstract,
        (SpanBuilderImpl, "setAttribute", "(Ljava/lang/String;Ljava/lang/String;)Lio/opentelemetry/api/trace/SpanBuilder;" | "(Ljava/lang/String;J)Lio/opentelemetry/api/trace/SpanBuilder;" | "(Ljava/lang/String;D)Lio/opentelemetry/api/trace/SpanBuilder;" | "(Ljava/lang/String;Z)Lio/opentelemetry/api/trace/SpanBuilder;") => Self::Chain,
        (Span | SpanImpl, "setAttribute", "(Ljava/lang/String;Ljava/lang/String;)Lio/opentelemetry/api/trace/Span;" | "(Ljava/lang/String;J)Lio/opentelemetry/api/trace/Span;" | "(Ljava/lang/String;D)Lio/opentelemetry/api/trace/Span;" | "(Ljava/lang/String;Z)Lio/opentelemetry/api/trace/Span;") => Self::Chain,
        (Span | SpanImpl, "addEvent" | "updateName", "(Ljava/lang/String;)Lio/opentelemetry/api/trace/Span;") => Self::Chain,
        (Span | SpanImpl, "recordException", "(Ljava/lang/Throwable;)Lio/opentelemetry/api/trace/Span;") => Self::Chain,
    }

    pub(super) fn flags(self) -> u16 {
        match self {
            Self::Abstract => ABSTRACT,
            Self::Provider(true) | Self::Lookup(true, _) => STATIC,
            _ => 0,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        let store = W::StructSet {
            struct_type_index: class,
            field_index: 0,
        };
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::Provider(_) => singleton(TracerProviderImpl, l, c),
            Self::Instance(k) => singleton(k, l, c),
            Self::Enabled(enabled) => c.push(W::I32Const(enabled as i32)),
            Self::Chain => c.push(W::LocalGet(0)),
            Self::Structured => {
                c.extend([
                    W::LocalGet(1),
                    W::RefIsNull,
                    W::LocalGet(2),
                    W::RefIsNull,
                    W::I32Or,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    W::Return,
                    W::End,
                    W::LocalGet(0),
                ]);
                attributes::key(8, 1, l, c);
                c.extend([W::LocalGet(2),trace::call(Span,"setAttribute","(Lio/opentelemetry/api/common/AttributeKey;Ljava/lang/Object;)Lio/opentelemetry/api/trace/Span;",l)?]);
            }
            Self::NewSpan => c.push(W::StructNewDefault(
                l.builtin_instance(builtin(SpanBuilderImpl)),
            )),
            Self::Lookup(global, desc) => {
                let arg = u32::from(!global);
                if global {
                    c.push(W::Call(l.call(
                        class,
                        &MethodRef {
                            class: Global.name().into(),
                            name: "get".into(),
                            descriptor: API.into(),
                        },
                        false,
                    )?));
                } else {
                    c.push(W::LocalGet(0));
                }
                c.push(W::Call(virtual_call(
                    builtin(Api),
                    "getTracerProvider",
                    PROVIDER,
                    l,
                )?));
                if desc != PROVIDER {
                    c.push(W::LocalGet(arg));
                    if desc == VERSIONED {
                        c.push(W::LocalGet(arg + 1));
                    }
                    let method = if desc == BUILDER {
                        "tracerBuilder"
                    } else {
                        "get"
                    };
                    c.push(W::Call(virtual_call(
                        builtin(TracerProvider),
                        method,
                        desc,
                        l,
                    )?));
                }
            }
            Self::SetParent(explicit) => {
                if explicit {
                    c.extend([
                        W::LocalGet(1),
                        W::RefIsNull,
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        W::Return,
                        W::End,
                    ]);
                }
                c.extend([W::LocalGet(0), cast(class)]);
                if explicit {
                    c.extend([
                        W::LocalGet(1),
                        span_call(class, "fromContext", FROM, l)?,
                        W::Call(virtual_call(builtin(Span), "getSpanContext", SC, l)?),
                    ]);
                } else {
                    c.push(W::Call(l.call(
                        class,
                        &MethodRef {
                            class: SpanContext.name().into(),
                            name: "getInvalid".into(),
                            descriptor: SC.into(),
                        },
                        true,
                    )?));
                }
                c.extend([store, W::LocalGet(0)]);
            }
            Self::Start => {
                // An implicit parent is captured on first start, not when the
                // builder is created. Later starts reuse that same context.
                field(class, 0, 0, c);
                c.extend([
                    W::RefIsNull,
                    W::If(BlockType::Empty),
                    W::LocalGet(0),
                    cast(class),
                    span_call(class, "current", SPAN, l)?,
                    W::Call(virtual_call(builtin(Span), "getSpanContext", SC, l)?),
                    store,
                    W::End,
                ]);
                field(class, 0, 0, c);
                c.push(W::StructNew(l.builtin_instance(builtin(SpanImpl))));
            }
        }
        Ok(vec![])
    }
}

fn span_call<R: Read + Seek>(
    class: u32,
    name: &str,
    descriptor: &str,
    l: &mut Linker<R>,
) -> Result<W<'static>> {
    Ok(W::Call(l.call(
        class,
        &MethodRef {
            class: Span.name().into(),
            name: name.into(),
            descriptor: descriptor.into(),
        },
        true,
    )?))
}
