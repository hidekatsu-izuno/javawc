//! Deployment listeners and listeners added during context startup.
mod dynamic;
use dynamic::DynamicListeners;
pub(super) use dynamic::Source;

use std::io::{Read, Seek};

use anyhow::{Result, ensure};
use wasm_encoder::{BlockType, Instruction as W};

use super::{
    CONTEXT_ATTRIBUTE_EVENT, CONTEXT_EVENT, Class, REQUEST_ATTRIBUTE_EVENT, REQUEST_EVENT,
    SESSION_BINDING_EVENT, SESSION_EVENT, SESSION_ID_CHANGED, Scope,
    deployment::{GuestInstance, remember_failure, throw_failure},
    emit,
};
use crate::wasm::bytecode::{
    Body, Signature, Value,
    classes::OBJECT,
    concat::word,
    documents::virtual_call,
    exceptions::{self, Builtin, PAYLOAD},
    link::{Linker, NULL_REF},
};

#[derive(Clone, Copy)]
pub(super) enum AttributeChange {
    Added,
    Replaced,
    Removed,
}

#[derive(Default)]
pub(super) struct Plan {
    pub(super) dynamic: Option<DynamicListeners>,
    candidates: Option<std::rc::Rc<Vec<GuestInstance>>>,
    entries: Vec<Listener>,
    callbacks: [Callbacks; 3],
    context_started: Option<u32>,
    session_ids: Option<(u32, u32)>,
}

struct Listener {
    instance: GuestInstance,
    lifecycle: [bool; 3],
    attributes: [bool; 3],
    session_ids: bool,
}

#[derive(Default)]
struct Callbacks {
    lifecycle: Option<Lifecycle>,
    attributes: Option<Attributes>,
}

struct Lifecycle {
    event: u32,
    initialize: u32,
    destroy: u32,
}

struct Attributes {
    event: u32,
    methods: [(AttributeChange, u32); 3],
}

impl Scope {
    const ALL: [Self; 3] = [Self::Request, Self::Context, Self::Session];

    fn lifecycle_listener(self) -> Class {
        match self {
            Self::Request => Class::RequestListener,
            Self::Context => Class::ContextListener,
            Self::Session => Class::SessionListener,
        }
    }

    fn attribute_listener(self) -> Class {
        match self {
            Self::Request => Class::RequestAttributeListener,
            Self::Context => Class::ContextAttributeListener,
            Self::Session => Class::SessionAttributeListener,
        }
    }
}

pub(super) fn check_created_listener<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let expected = Scope::ALL
        .into_iter()
        .flat_map(|scope| [scope.lifecycle_listener(), scope.attribute_listener()])
        .chain([Class::SessionIdListener]);
    code.push(W::I32Const(0));
    for api in expected {
        let listener = linker.classes.load_builtin(Builtin::Servlet(api));
        code.push(W::LocalGet(2));
        linker.type_test(listener, code);
        code.push(W::I32Or);
    }
    code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
    let name = virtual_call(Builtin::Class, "getName", "()Ljava/lang/String;", linker)?;
    code.extend([
        W::Call(word("The type specified [", linker)),
        W::LocalGet(1),
        W::Call(name),
        W::Call(word("] is not one of the expected listener types", linker)),
        W::Call(linker.concatenate_strings(3)),
        W::LocalSet(3),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::LocalGet(3),
        code,
    );
    code.push(W::End);
    Ok(())
}

impl Plan {
    pub fn new<R: Read + Seek>(
        registrations: Vec<String>,
        callbacks: Option<&crate::wasm::http::LifecycleMethods>,
        has_initializers: bool,
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        let mut plan = Self::default();
        if registrations.is_empty() && !has_initializers {
            return Ok(plan);
        }
        let mut builtin = |api| linker.classes.load_builtin(Builtin::Servlet(api));
        let lifecycle_interfaces = Scope::ALL.map(|scope| builtin(scope.lifecycle_listener()));
        let attribute_interfaces = Scope::ALL.map(|scope| builtin(scope.attribute_listener()));
        let id_interface = builtin(Class::SessionIdListener);
        for name in registrations {
            let instance = GuestInstance::new(&name, callbacks, linker)?;
            let implements = |api| linker.classes.is_assignable(instance.class, api);
            let lifecycle = lifecycle_interfaces.map(implements);
            let attributes = attribute_interfaces.map(implements);
            let session_ids = implements(id_interface);
            ensure!(
                session_ids
                    || lifecycle
                        .into_iter()
                        .chain(attributes)
                        .any(|matches| matches),
                "{name} must implement a supported Servlet context, request, or session listener interface"
            );
            plan.entries.push(Listener {
                instance,
                lifecycle,
                attributes,
                session_ids,
            });
        }
        let dynamic = has_initializers
            || plan
                .entries
                .iter()
                .any(|entry| entry.lifecycle[Scope::Context as usize]);
        if dynamic {
            plan.dynamic = Some(DynamicListeners::new(linker)?);
        }
        for scope in Scope::ALL {
            let index = scope as usize;
            if dynamic || plan.entries.iter().any(|entry| entry.lifecycle[index]) {
                plan.callbacks[index].lifecycle = Some(Lifecycle::new(scope, linker)?);
            }
            if dynamic || plan.entries.iter().any(|entry| entry.attributes[index]) {
                plan.callbacks[index].attributes = Some(Attributes::new(scope, linker)?);
            }
        }
        if plan.callbacks[Scope::Context as usize].lifecycle.is_some() {
            plan.context_started = Some(if let Some(d) = plan.dynamic {
                d.started
            } else {
                linker.global(Value::Int)
            });
        }
        if dynamic || plan.entries.iter().any(|entry| entry.session_ids) {
            plan.session_ids = Some((
                linker.builtin_instance(Builtin::Servlet(Class::SessionEvent)),
                emit::virtual_method(
                    OBJECT,
                    Class::SessionIdListener,
                    "sessionIdChanged",
                    SESSION_ID_CHANGED,
                    linker,
                )?,
            ));
        }
        Ok(plan)
    }

    pub fn has_request(&self) -> bool {
        self.callbacks[Scope::Request as usize].lifecycle.is_some()
    }

    pub fn has_session_lifecycle(&self) -> bool {
        self.callbacks[Scope::Session as usize].lifecycle.is_some()
    }

    pub fn has_session_ids(&self) -> bool {
        self.session_ids.is_some()
    }

    pub fn has_attributes(&self, scope: Scope) -> bool {
        self.callbacks[scope as usize].attributes.is_some()
    }

    pub fn start(&self, context: u32, code: &mut Vec<W<'static>>) {
        for entry in &self.entries {
            code.extend([
                W::GlobalGet(entry.instance.global),
                W::RefIsNull,
                W::If(BlockType::Empty),
            ]);
            entry.instance.create(0, code);
            code.extend([W::GlobalSet(entry.instance.global), W::End]);
        }
        if let Some(started) = self.context_started {
            code.extend([
                W::GlobalGet(started),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::I32Const(1),
                W::GlobalSet(started),
            ]);
            self.context_event(context, false, code);
            code.push(W::End);
        }
    }

    pub fn stop(&self, context: u32, code: &mut Vec<W<'static>>) {
        if let Some(started) = self.context_started {
            code.extend([
                W::GlobalGet(started),
                W::If(BlockType::Empty),
                W::I32Const(0),
                W::GlobalSet(started),
            ]);
            self.context_event(context, true, code);
            code.push(W::End);
        }
        if let Some(dynamic) = self.dynamic {
            if let Some(candidates) = &self.candidates {
                dynamic.release(candidates, code);
            }
            dynamic.clear(code);
        }
        for entry in self.entries.iter().rev() {
            code.extend([
                W::GlobalGet(entry.instance.global),
                W::LocalTee(0),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::RefNull(NULL_REF),
                W::GlobalSet(entry.instance.global),
            ]);
            entry.instance.before_release(0, code);
            code.push(W::End);
        }
    }

    fn context_event(&self, context: u32, destroy: bool, code: &mut Vec<W<'static>>) {
        const EVENT: u32 = 3;
        let callbacks = self.callbacks[Scope::Context as usize]
            .lifecycle
            .as_ref()
            .expect("linked context listeners");
        code.extend([
            W::GlobalGet(context),
            W::StructNew(callbacks.event),
            W::LocalSet(EVENT),
        ]);
        if destroy && let Some(dynamic) = self.dynamic {
            dynamic.lifecycle(Scope::Context, EVENT, 5, callbacks.destroy, true, code);
        }
        let mut notify = |entry: &Listener, function| {
            if entry.lifecycle[Scope::Context as usize] {
                remember_failure(
                    [
                        W::GlobalGet(entry.instance.global),
                        W::LocalGet(EVENT),
                        W::Call(function),
                    ],
                    code,
                );
            }
        };
        if destroy {
            for entry in self.entries.iter().rev() {
                notify(entry, callbacks.destroy);
            }
        } else {
            for entry in &self.entries {
                notify(entry, callbacks.initialize);
            }
            if let Some(dynamic) = self.dynamic {
                dynamic.lifecycle(Scope::Context, EVENT, 5, callbacks.initialize, false, code);
            }
        }
    }

    pub fn lifecycle_event(&self, scope: Scope, context: u32, destroy: bool) -> (Signature, Body) {
        let callbacks = self.callbacks[scope as usize]
            .lifecycle
            .as_ref()
            .expect("linked lifecycle listeners");
        let collect_failures = scope == Scope::Session && destroy;
        let event = if collect_failures { 3 } else { 1 };
        let mut code = Vec::new();
        if scope == Scope::Request {
            code.push(W::GlobalGet(context));
        }
        code.extend([
            W::LocalGet(0),
            W::StructNew(callbacks.event),
            W::LocalSet(event),
        ]);
        if destroy && let Some(dynamic) = self.dynamic {
            dynamic.lifecycle(scope, event, event + 1, callbacks.destroy, true, &mut code);
        }
        let mut notify = |entry: &Listener, function| {
            if entry.lifecycle[scope as usize] {
                let call = [
                    W::GlobalGet(entry.instance.global),
                    W::LocalGet(event),
                    W::Call(function),
                ];
                if collect_failures {
                    remember_failure(call, &mut code);
                } else {
                    code.extend(call);
                }
            }
        };
        if destroy {
            for entry in self.entries.iter().rev() {
                notify(entry, callbacks.destroy);
            }
        } else {
            for entry in &self.entries {
                notify(entry, callbacks.initialize);
            }
        }
        if !destroy && let Some(dynamic) = self.dynamic {
            dynamic.lifecycle(
                scope,
                event,
                event + 1,
                callbacks.initialize,
                false,
                &mut code,
            );
        }
        if collect_failures {
            throw_failure(&mut code);
        }
        code.push(W::End);
        (
            Signature {
                params: vec![Value::Ref(OBJECT)],
                result: None,
            },
            Body::new(
                [PAYLOAD; 3]
                    .into_iter()
                    .take(event as usize)
                    .chain([wasm_encoder::ValType::I32, wasm_encoder::ValType::I32]),
                code,
            ),
        )
    }

    pub fn session_id_event(&self) -> (Signature, Body) {
        let (event, method) = self.session_ids.expect("linked session ID listeners");
        let mut code = vec![W::LocalGet(0), W::StructNew(event), W::LocalSet(2)];
        for entry in self.entries.iter().filter(|entry| entry.session_ids) {
            code.extend([
                W::GlobalGet(entry.instance.global),
                W::LocalGet(2),
                W::LocalGet(1),
                W::Call(method),
            ]);
        }
        if let Some(dynamic) = self.dynamic {
            dynamic.session_id(method, &mut code);
        }
        code.push(W::End);
        (
            Signature {
                params: vec![Value::Ref(OBJECT); 2],
                result: None,
            },
            Body::new(
                [
                    PAYLOAD,
                    wasm_encoder::ValType::I32,
                    wasm_encoder::ValType::I32,
                ],
                code,
            ),
        )
    }

    pub fn attribute_event(&self, scope: Scope, context: u32) -> (Signature, Body) {
        let callbacks = self.callbacks[scope as usize]
            .attributes
            .as_ref()
            .expect("linked attribute listeners");
        let mut code = Vec::new();
        if scope == Scope::Request {
            code.push(W::GlobalGet(context));
        }
        code.extend([
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(2),
            W::StructNew(callbacks.event),
            W::LocalSet(4),
        ]);
        for (change, function) in callbacks.methods {
            code.extend([
                W::LocalGet(3),
                W::I32Const(change as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            for entry in self
                .entries
                .iter()
                .filter(|entry| entry.attributes[scope as usize])
            {
                code.extend([
                    W::GlobalGet(entry.instance.global),
                    W::LocalGet(4),
                    W::Call(function),
                ]);
            }
            if let Some(dynamic) = self.dynamic {
                dynamic.attribute(scope, function, &mut code);
            }
            code.extend([W::Return, W::End]);
        }
        code.extend([W::Unreachable, W::End]);
        (
            Signature {
                params: vec![
                    Value::Ref(OBJECT),
                    Value::Ref(OBJECT),
                    Value::Ref(OBJECT),
                    Value::Int,
                ],
                result: None,
            },
            Body::new(
                [
                    PAYLOAD,
                    wasm_encoder::ValType::I32,
                    wasm_encoder::ValType::I32,
                ],
                code,
            ),
        )
    }
}

impl Lifecycle {
    fn new<R: Read + Seek>(scope: Scope, linker: &mut Linker<R>) -> Result<Self> {
        let (event, signature, initialize, destroy) = match scope {
            Scope::Request => (
                Class::RequestEvent,
                REQUEST_EVENT,
                "requestInitialized",
                "requestDestroyed",
            ),
            Scope::Context => (
                Class::ContextEvent,
                CONTEXT_EVENT,
                "contextInitialized",
                "contextDestroyed",
            ),
            Scope::Session => (
                Class::SessionEvent,
                SESSION_EVENT,
                "sessionCreated",
                "sessionDestroyed",
            ),
        };
        let api = scope.lifecycle_listener();
        Ok(Self {
            event: linker.builtin_instance(Builtin::Servlet(event)),
            initialize: emit::virtual_method(OBJECT, api, initialize, signature, linker)?,
            destroy: emit::virtual_method(OBJECT, api, destroy, signature, linker)?,
        })
    }
}

impl Attributes {
    fn new<R: Read + Seek>(scope: Scope, linker: &mut Linker<R>) -> Result<Self> {
        let (event, signature) = match scope {
            Scope::Request => (Class::RequestAttributeEvent, REQUEST_ATTRIBUTE_EVENT),
            Scope::Context => (Class::ContextAttributeEvent, CONTEXT_ATTRIBUTE_EVENT),
            Scope::Session => (Class::SessionBindingEvent, SESSION_BINDING_EVENT),
        };
        let api = scope.attribute_listener();
        let mut method = |name| emit::virtual_method(OBJECT, api, name, signature, linker);
        let methods = [
            (AttributeChange::Added, method("attributeAdded")?),
            (AttributeChange::Replaced, method("attributeReplaced")?),
            (AttributeChange::Removed, method("attributeRemoved")?),
        ];
        Ok(Self {
            event: linker.builtin_instance(Builtin::Servlet(event)),
            methods,
        })
    }
}
