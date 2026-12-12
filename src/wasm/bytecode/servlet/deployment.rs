//! Servlet registration and WasmGC lifecycle entry points for binary archives.

mod availability;
mod security;

pub(in crate::wasm::bytecode) use security::collect as collect_security;

use std::io::{Read, Seek};

use anyhow::{Result, ensure};
use wasm_encoder::{BlockType, Instruction as W, ValType};

use crate::{
    java::{
        binary_archive::{BinaryArchive, Scope, war_library_name},
        classfile::MethodRef,
    },
    wasm::{
        archive::Resource,
        archive_runtime::{self as abi, Import},
        http::{BinaryContext, BinaryDeployment, BinaryRegistration, binary_registrations},
    },
};

use super::{
    Class, FILTER, FILTER_INIT, INIT, SERVICE, Scope as ListenerScope, asynchronous, emit, error,
    initializers, listeners, registration, upgrade,
};
use crate::wasm::bytecode::{
    Body, Signature, Value,
    classes::OBJECT,
    collections,
    exceptions::{self, Builtin, PAYLOAD, TAG},
    link::{CONSTRUCTOR, Linker, NULL_REF},
};

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(in crate::wasm::bytecode) enum Phase {
    Start,
    Handle,
    Dispatch,
    AsyncRun,
    AsyncDispatch,
    AsyncFinish,
    AsyncRead,
    AsyncWrite,
    AsyncNotify,
    AsyncError,
    AsyncErrorCause,
    UpgradeInit,
    UpgradeDestroy,
    Error,
    Continue,
    RequestInitialize,
    RequestDestroy,
    SessionCreate,
    SessionDestroy,
    SessionIdChange,
    SessionExpire,
    SessionConsume,
    SessionBinding { bound: bool },
    AttributeChange(ListenerScope),
    Stop,
}

const DEPLOYMENT_LOCALS: &[ValType] = &[PAYLOAD; 4];
const START_LOCALS: &[ValType] = &[
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
];
const FIRST_FAILURE: u32 = 1;
const CAUGHT_FAILURE: u32 = 2;

pub(in crate::wasm::bytecode) fn registrations<R: Read + Seek>(
    archive: &mut BinaryArchive<R>,
    entry: Option<&str>,
    remap: bool,
    release: u16,
) -> Result<BinaryDeployment> {
    const WEB_XML: &str = "WEB-INF/web.xml";
    let mut resources = Vec::new();
    let descriptor = archive
        .units()
        .iter()
        .enumerate()
        .find_map(|(unit, contents)| {
            (contents.path == "."
                && matches!(
                    contents.scope,
                    Scope::Application | Scope::WebRoot | Scope::Launcher
                ))
            .then(|| {
                contents
                    .entries
                    .iter()
                    .position(|entry| entry.archive_name == WEB_XML)
            })
            .flatten()
            .map(|entry| (unit, entry))
        });
    if let Some((unit, entry)) = descriptor {
        resources.push(Resource::new(
            WEB_XML.into(),
            archive.read_entry(unit, entry)?,
        ));
    }
    let libraries: Vec<_> = archive
        .units()
        .iter()
        .filter(|unit| unit.scope == Scope::Dependency && war_library_name(&unit.path).is_some())
        .map(|unit| unit.path.clone())
        .collect();
    for path in libraries {
        resources.push(Resource::new(path.clone(), archive.read_member(0, &path)?));
    }
    binary_registrations(archive, resources, entry, remap, |name| {
        let Some(class) = Builtin::by_name(name).filter(|class| class.available(release)) else {
            return Vec::new();
        };
        class
            .parent()
            .into_iter()
            .chain(crate::wasm::bytecode::declarations::interfaces(
                class, release,
            ))
            .map(|parent| parent.name().to_owned())
            .collect()
    })
    .map_err(Into::into)
}

pub(in crate::wasm::bytecode) struct Plan {
    servlets: Components,
    require_security: Option<u32>,
    require_descriptor_security: Option<u32>,
    require_deny_uncovered: Option<u32>,
    require_role_references: Option<u32>,
    require_protected_transport: Option<u32>,
    basic_authentication: Option<u32>,
    basic_session: Option<(u32, u32)>,
    startup: Option<StartupOrder>,
    filters: Option<Filters>,
    context: Context,
    initializers: initializers::Plan,
    listeners: listeners::Plan,
    request_callbacks: Option<RequestCallbacks>,
    request: u32,
    response: u32,
    service: u32,
    default_servlet: u32,
    dispatch: u32,
    errors: Option<(u32, error::Plan)>,
    asynchronous: Option<Asynchronous>,
    streams: StreamCallbacks,
    upgrade: upgrade::Plan,
}

struct Asynchronous {
    context: u32,
    run: u32,
    state: u32,
    notifications: asynchronous::Notifications,
    error_cause: Option<asynchronous::ErrorCause>,
}

struct StartupOrder {
    array: u32,
    sort: u32,
}

struct StreamCallbacks {
    read: [u32; 3],
    write: [u32; 2],
    io_exception: u32,
}

struct RequestCallbacks {
    initialize: u32,
    destroy: u32,
    set_attribute: u32,
    error_attribute: u32,
}

struct Context {
    jsp: Vec<W<'static>>,
    class: u32,
    global: u32,
    strings: u32,
    name: Option<u32>,
    params: Vec<u32>,
    version: (u8, u8),
    ordered_libraries: Option<OrderedLibraries>,
    session_timeout: i32,
    session_tracking_modes: i32,
    session_cookie: u32,
    session_cookie_name: Option<u32>,
    session_cookie_attributes: Vec<u32>,
    registrations: registration::Plan,
}

struct OrderedLibraries {
    name: u32,
    entries: Vec<u32>,
    objects: u32,
    list: u32,
    attribute: u32,
}

struct Filters {
    components: Components,
    chain: u32,
    continue_chain: u32,
    do_filter: u32,
    filter_at: u32,
    inactive: u32,
}

struct Components {
    entries: Vec<Instance>,
    config: u32,
    init: u32,
    destroy: u32,
    filter: bool,
}

struct Instance {
    availability: Option<availability::Plan>,
    instance: GuestInstance,
    name: u32,
    slot: usize,
}

pub(super) struct GuestInstance {
    pub class: u32,
    pub global: u32,
    initializer: u32,
    constructor: u32,
}

impl Plan {
    pub fn new<R: Read + Seek>(
        deployment: BinaryDeployment,
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        let may_dispatch_async = deployment.may_dispatch_async();
        let require_descriptor_security = (!deployment.mappings.descriptor_security.is_empty())
            .then(|| linker.import(Import::ServletRequireDescriptorSecurity));
        let require_deny_uncovered = deployment
            .mappings
            .deny_uncovered_methods
            .then(|| linker.import(Import::ServletRequireDenyUncovered));
        let role_references = &deployment.mappings.role_references;
        let require_role_references = (!role_references.links.is_empty()
            || role_references.declared_double_star && deployment.mappings.basic.is_none())
        .then(|| linker.import(Import::ServletRequireRoleReferences));
        let require_protected_transport = (!deployment.mappings.protected_transport.is_empty())
            .then(|| linker.import(Import::ServletRequireProtectedTransport));
        let require_security = (!deployment.mappings.security.is_empty()
            || require_descriptor_security.is_some())
        .then(|| linker.import(Import::ServletRequireSecurity));
        let basic_authentication = deployment
            .mappings
            .basic
            .is_some()
            .then(|| linker.import(Import::ServletAuthentication));
        let startup = if deployment.servlets.is_empty() {
            None
        } else {
            Some(StartupOrder {
                array: linker.classes.load("[I")?,
                sort: linker.import(Import::ServletStartupOrder),
            })
        };
        let registrations = registration::Plan::new(&deployment, linker)?;
        let initializers = initializers::Plan::new(deployment.initializers, linker)?;
        if !deployment.annotated_servlets.is_empty() {
            let servlet = linker.classes.load_builtin(Builtin::Servlet(Class::Http));
            for name in deployment.annotated_servlets {
                let class = linker.classes.load(&name.replace('.', "/"))?;
                ensure!(
                    linker.classes.is_assignable(class, servlet),
                    "@WebServlet class {name} must extend jakarta.servlet.http.HttpServlet"
                );
            }
        }
        let listeners = listeners::Plan::new(deployment.listeners, linker)?;
        let request_callbacks = if listeners.has_request() {
            Some(RequestCallbacks {
                initialize: linker.servlet_phase(Phase::RequestInitialize),
                destroy: linker.servlet_phase(Phase::RequestDestroy),
                set_attribute: emit::virtual_method(
                    OBJECT,
                    Class::Request,
                    "setAttribute",
                    "(Ljava/lang/String;Ljava/lang/Object;)V",
                    linker,
                )?,
                error_attribute: text("jakarta.servlet.error.exception", linker),
            })
        } else {
            None
        };
        let filters = if deployment.filters.is_empty() {
            None
        } else {
            Some(Filters {
                components: Components::new(
                    deployment.filters,
                    Class::Filter,
                    Class::FilterConfigImpl,
                    FILTER_INIT,
                    linker,
                )?,
                chain: linker.builtin_instance(Builtin::Servlet(Class::FilterChainImpl)),
                continue_chain: emit::virtual_method(
                    OBJECT,
                    Class::FilterChain,
                    "doFilter",
                    SERVICE,
                    linker,
                )?,
                do_filter: emit::virtual_method(OBJECT, Class::Filter, "doFilter", FILTER, linker)?,
                filter_at: linker.import(Import::ServletFilterAt),
                inactive: linker.exception(Builtin::IllegalStateException),
            })
        };
        let request = linker.builtin_instance(Builtin::Servlet(Class::RequestImpl));
        let basic_session = if deployment
            .mappings
            .basic
            .as_ref()
            .is_some_and(|config| config.session_authentication)
        {
            Some((
                super::program_authentication::rotator(request, linker)?,
                linker.import(Import::ServletCredentials),
            ))
        } else {
            None
        };
        let response = linker.builtin_instance(Builtin::Servlet(Class::ResponseImpl));
        let dispatch = linker.servlet_phase(Phase::Dispatch);
        let has_error_pages =
            !deployment.exception_pages.is_empty() || !deployment.mappings.error_pages.is_empty();
        let asynchronous = if !may_dispatch_async {
            None
        } else {
            let class = linker.builtin_instance(Builtin::Servlet(Class::AsyncContextImpl));
            let run = linker
                .virtual_call(
                    OBJECT,
                    &MethodRef {
                        class: "java/lang/Runnable".into(),
                        name: "run".into(),
                        descriptor: "()V".into(),
                    },
                    true,
                )?
                .0;
            Some(Asynchronous {
                context: class,
                run,
                state: linker.import(Import::ServletAsync),
                notifications: asynchronous::Notifications::new(linker)?,
                error_cause: has_error_pages
                    .then(|| asynchronous::ErrorCause::new(linker))
                    .transpose()?,
            })
        };
        let read = [
            emit::virtual_method(
                OBJECT,
                Class::ReadListener,
                "onDataAvailable",
                "()V",
                linker,
            )?,
            emit::virtual_method(OBJECT, Class::ReadListener, "onAllDataRead", "()V", linker)?,
            emit::virtual_method(
                OBJECT,
                Class::ReadListener,
                "onError",
                "(Ljava/lang/Throwable;)V",
                linker,
            )?,
        ];
        let write = [
            emit::virtual_method(
                OBJECT,
                Class::WriteListener,
                "onWritePossible",
                "()V",
                linker,
            )?,
            emit::virtual_method(
                OBJECT,
                Class::WriteListener,
                "onError",
                "(Ljava/lang/Throwable;)V",
                linker,
            )?,
        ];
        let default_servlet = linker.builtin_instance(Builtin::Servlet(Class::DefaultServlet));
        let mut errors = None;
        if has_error_pages {
            let plan = error::Plan::new(
                deployment.exception_pages,
                request,
                response,
                dispatch,
                linker,
            )?;
            errors = Some((linker.servlet_phase(Phase::Error), plan));
        }
        Ok(Self {
            servlets: Components::new(
                deployment.servlets,
                Class::Servlet,
                Class::ConfigImpl,
                INIT,
                linker,
            )?,
            require_security,
            require_descriptor_security,
            require_deny_uncovered,
            require_role_references,
            require_protected_transport,
            basic_authentication,
            basic_session,
            startup,
            filters,
            context: Context::new(deployment.context, registrations, linker)?,
            initializers,
            listeners,
            request_callbacks,
            request,
            response,
            service: emit::virtual_method(OBJECT, Class::Servlet, "service", SERVICE, linker)?,
            default_servlet,
            dispatch,
            errors,
            asynchronous,
            streams: StreamCallbacks {
                read,
                write,
                io_exception: linker.exception(Builtin::IOException),
            },
            upgrade: upgrade::Plan::new(linker)?,
        })
    }

    pub fn has_filters(&self) -> bool {
        self.filters.is_some()
    }

    pub fn has_errors(&self) -> bool {
        self.errors.is_some()
    }

    pub fn has_attribute_listeners(&self, scope: ListenerScope) -> bool {
        self.listeners.has_attributes(scope)
    }

    pub fn has_session_event(&self, phase: Phase) -> bool {
        match phase {
            Phase::SessionCreate | Phase::SessionDestroy => self.listeners.has_session_lifecycle(),
            Phase::SessionIdChange => self.listeners.has_session_ids(),
            Phase::SessionExpire | Phase::SessionBinding { .. } => true,
            _ => false,
        }
    }

    pub fn emit(&self, phase: Phase) -> (Signature, Body) {
        let mut code = Vec::new();
        let (params, locals): (_, &[_]) = match phase {
            Phase::Start => {
                if let Some(require_security) = self.require_security {
                    code.push(W::Call(require_security));
                }
                if let Some(require_descriptor_security) = self.require_descriptor_security {
                    code.push(W::Call(require_descriptor_security));
                }
                if let Some(require_deny_uncovered) = self.require_deny_uncovered {
                    code.push(W::Call(require_deny_uncovered));
                }
                if let Some(require_role_references) = self.require_role_references {
                    code.push(W::Call(require_role_references));
                }
                if let Some(require_protected_transport) = self.require_protected_transport {
                    code.push(W::Call(require_protected_transport));
                }
                if let Some(authentication) = self.basic_authentication {
                    code.extend(super::authentication::flag(
                        W::I64Const(0),
                        abi::servlet_authentication::CHECK,
                        authentication,
                    ));
                }
                if let Some((_, credentials)) = self.basic_session {
                    code.extend([
                        W::I64Const(0),
                        W::I32Const(abi::servlet_credentials::CHECK),
                        W::RefNull(super::super::arrays::ARRAY_HEAP),
                        W::RefNull(super::super::arrays::ARRAY_HEAP),
                        W::Call(credentials),
                        W::Drop,
                    ]);
                }
                self.context.start(&mut code);
                self.initializers.start(self.context.global, &mut code);
                self.listeners.start(self.context.global, &mut code);
                throw_failure(&mut code);
                if let Some(filters) = &self.filters {
                    for filter in &filters.components.entries {
                        filters
                            .components
                            .activate(filter, &self.context, 0, &mut code);
                    }
                }
                if let Some(order) = &self.startup {
                    self.servlets
                        .activate_eager(order, &self.context, &mut code);
                }
                (Vec::new(), START_LOCALS)
            }
            Phase::Handle => {
                self.handle(&mut code);
                (
                    vec![Value::Int, Value::Long],
                    &[PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32],
                )
            }
            Phase::AsyncRun => {
                let run = self
                    .asynchronous
                    .as_ref()
                    .expect("asynchronous deployment")
                    .run;
                code.extend([W::LocalGet(0), W::Call(run)]);
                (vec![Value::Ref(OBJECT)], &[][..])
            }
            Phase::AsyncDispatch => {
                let context = self
                    .asynchronous
                    .as_ref()
                    .expect("asynchronous deployment")
                    .context;
                code.extend([W::LocalGet(0), W::LocalGet(1)]);
                code.extend(emit::get(context, 2, 2));
                code.extend(emit::get(context, 3, 2));
                code.push(W::Call(self.dispatch));
                (vec![Value::Int, Value::Long, Value::Ref(OBJECT)], &[][..])
            }
            Phase::AsyncFinish => {
                let context = self
                    .asynchronous
                    .as_ref()
                    .expect("asynchronous deployment")
                    .context;
                if let Some(callbacks) = &self.request_callbacks {
                    code.extend(emit::get(context, asynchronous::ORIGINAL_REQUEST, 0));
                    code.push(W::Call(callbacks.destroy));
                }
                (vec![Value::Ref(OBJECT)], &[][..])
            }
            Phase::AsyncError => {
                if let Some((error, _)) = self.errors.as_ref() {
                    let context = self
                        .asynchronous
                        .as_ref()
                        .expect("asynchronous deployment")
                        .context;
                    code.extend(emit::get(context, 0, 0));
                    code.extend(emit::get(context, asynchronous::ORIGINAL_REQUEST, 0));
                    code.push(W::LocalTee(2));
                    code.extend(emit::get(self.request, asynchronous::REQUEST_RESPONSE, 2));
                    code.extend([W::LocalGet(1), W::Call(*error), W::Drop]);
                }
                (vec![Value::Ref(OBJECT); 2], &[PAYLOAD])
            }
            Phase::AsyncNotify => {
                let plan = self.asynchronous.as_ref().expect("asynchronous deployment");
                return plan.notifications.emit(plan.context);
            }
            Phase::AsyncErrorCause => {
                let plan = self.asynchronous.as_ref().expect("asynchronous deployment");
                return plan
                    .error_cause
                    .as_ref()
                    .expect("configured asynchronous error pages")
                    .emit(plan.context);
            }
            Phase::UpgradeInit | Phase::UpgradeDestroy => {
                return self.upgrade.emit(matches!(phase, Phase::UpgradeInit));
            }
            Phase::AsyncRead | Phase::AsyncWrite => {
                let plan = &self.streams;
                let (callbacks, failure) = if matches!(phase, Phase::AsyncRead) {
                    (&plan.read[..2], plan.read[2])
                } else {
                    (&plan.write[..1], plan.write[1])
                };
                for (event, call) in callbacks.iter().enumerate() {
                    code.extend([
                        W::LocalGet(1),
                        W::I32Const(event as i32),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                        W::LocalGet(0),
                        W::Call(*call),
                        W::Return,
                        W::End,
                    ]);
                }
                code.extend([
                    W::LocalGet(0),
                    W::LocalGet(2),
                    W::RefIsNull,
                    W::If(BlockType::Result(PAYLOAD)),
                    W::StructNewDefault(plan.io_exception),
                    W::Else,
                    W::LocalGet(2),
                    W::End,
                    W::Call(failure),
                ]);
                (
                    vec![Value::Ref(OBJECT), Value::Int, Value::Ref(OBJECT)],
                    &[][..],
                )
            }
            Phase::Error => {
                return self
                    .errors
                    .as_ref()
                    .expect("configured Servlet error pages")
                    .1
                    .emit();
            }
            Phase::Dispatch => {
                for (index, servlet) in self.servlets.entries.iter().enumerate() {
                    code.extend([
                        W::LocalGet(0),
                        W::I32Const(index as i32),
                        W::I32Eq,
                        W::If(BlockType::Empty),
                    ]);
                    let plan = servlet.availability.as_ref().expect("servlet registration");
                    plan.check(&mut code);
                    exceptions::open_catch(&mut code);
                    self.servlets.activate(servlet, &self.context, 4, &mut code);
                    if let Some(filters) = &self.filters {
                        code.extend([
                            W::LocalGet(1),
                            W::I32Const(0),
                            W::GlobalGet(servlet.instance.global),
                            W::StructNew(filters.chain),
                        ]);
                    } else {
                        code.push(W::GlobalGet(servlet.instance.global));
                    }
                    code.extend([
                        W::LocalGet(2),
                        W::LocalGet(3),
                        W::Call(
                            self.filters
                                .as_ref()
                                .map_or(self.service, |filters| filters.continue_chain),
                        ),
                        W::Return,
                    ]);
                    exceptions::close_catch(&mut code);
                    plan.record(4, 5, &mut code);
                    plan.respond(&mut code);
                    plan.unload(servlet.instance.global, self.servlets.destroy, &mut code);
                    code.extend([W::Return, W::End]);
                }
                code.extend([
                    W::LocalGet(0),
                    W::I32Const(abi::web::DEFAULT_SERVLET),
                    W::I32Ne,
                    W::If(BlockType::Empty),
                    W::Unreachable,
                    W::End,
                ]);
                if self.filters.is_some() {
                    code.extend([W::LocalGet(1), W::I32Const(0)]);
                }
                code.extend([W::LocalGet(1), W::StructNew(self.default_servlet)]);
                if let Some(filters) = &self.filters {
                    code.push(W::StructNew(filters.chain));
                }
                code.extend([
                    W::LocalGet(2),
                    W::LocalGet(3),
                    W::Call(
                        self.filters
                            .as_ref()
                            .map_or(self.service, |filters| filters.continue_chain),
                    ),
                ]);
                (
                    vec![
                        Value::Int,
                        Value::Long,
                        Value::Ref(self.request),
                        Value::Ref(self.response),
                    ],
                    &[PAYLOAD, ValType::I32],
                )
            }
            Phase::RequestInitialize => {
                return self.listeners.lifecycle_event(
                    ListenerScope::Request,
                    self.context.global,
                    false,
                );
            }
            Phase::RequestDestroy => {
                return self.listeners.lifecycle_event(
                    ListenerScope::Request,
                    self.context.global,
                    true,
                );
            }
            Phase::SessionCreate | Phase::SessionDestroy => {
                return self.listeners.lifecycle_event(
                    ListenerScope::Session,
                    self.context.global,
                    phase == Phase::SessionDestroy,
                );
            }
            Phase::SessionIdChange => return self.listeners.session_id_event(),
            Phase::AttributeChange(scope) => {
                return self.listeners.attribute_event(scope, self.context.global);
            }
            Phase::Continue => {
                let filters = self.filters.as_ref().expect("linked filter chain");
                filters.advance(self.service, &mut code);
                (vec![Value::Ref(OBJECT); 3], &[ValType::I32])
            }
            Phase::Stop
            | Phase::SessionExpire
            | Phase::SessionConsume
            | Phase::SessionBinding { .. } => {
                unreachable!("emitted by the linker")
            }
        };
        code.push(W::End);
        (
            Signature {
                params,
                result: None,
            },
            Body::new(locals.iter().copied(), code),
        )
    }

    pub fn stop(&self, close_sessions: Option<u32>) -> (Signature, Body) {
        let mut code = Vec::new();
        self.servlets.destroy(&mut code);
        if let Some(filters) = &self.filters {
            filters.components.destroy(&mut code);
        }
        if let Some(close) = close_sessions {
            code.push(W::Call(close));
        }
        self.listeners.stop(self.context.global, &mut code);
        code.extend([W::RefNull(NULL_REF), W::GlobalSet(self.context.global)]);
        throw_failure(&mut code);
        code.push(W::End);
        (
            Signature {
                params: Vec::new(),
                result: None,
            },
            Body::new(DEPLOYMENT_LOCALS.iter().copied(), code),
        )
    }

    fn handle(&self, code: &mut Vec<W<'static>>) {
        const REQUEST: u32 = 2;
        const RESPONSE: u32 = 3;
        const FAILURE: u32 = 4;
        const AUTHORIZATION: u32 = 5;
        code.extend([
            W::LocalGet(1),
            W::RefNull(NULL_REF),
            W::StructNew(self.response),
            W::LocalSet(RESPONSE),
            W::LocalGet(1),
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::GlobalGet(self.context.global),
            W::LocalGet(RESPONSE),
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::RefNull(NULL_REF),
            W::StructNew(self.request),
            W::LocalSet(REQUEST),
        ]);
        let dispatch = [
            W::LocalGet(0),
            W::LocalGet(1),
            W::LocalGet(REQUEST),
            W::LocalGet(RESPONSE),
            W::Call(self.dispatch),
        ];
        if self.errors.is_none()
            && self.request_callbacks.is_none()
            && self.asynchronous.is_none()
            && self.require_security.is_none()
            && self.basic_authentication.is_none()
        {
            code.extend(dispatch);
            return;
        }
        if let Some(callbacks) = &self.request_callbacks {
            code.extend([W::LocalGet(REQUEST), W::Call(callbacks.initialize)]);
        }
        if let Some(authentication) = self.basic_authentication {
            code.extend([
                W::LocalGet(1),
                W::I32Const(abi::servlet_authentication::BEGIN),
                W::RefNull(super::super::arrays::ARRAY_HEAP),
                W::Call(authentication),
                W::LocalSet(AUTHORIZATION),
            ]);
            if let Some((rotator, credentials)) = self.basic_session {
                code.extend([
                    W::LocalGet(AUTHORIZATION),
                    W::I32Const(abi::servlet_credentials::ROTATE_FLAG),
                    W::I32And,
                    W::If(BlockType::Empty),
                ]);
                super::program_authentication::rotation(
                    self.request,
                    REQUEST,
                    rotator,
                    credentials,
                    code,
                );
                code.push(W::End);
            }
        }
        code.push(W::Block(BlockType::Empty));
        if self.basic_session.is_some() {
            code.extend([
                W::LocalGet(AUTHORIZATION),
                W::I32Const(abi::servlet_credentials::DENIED_FLAG),
                W::I32And,
                W::BrIf(0),
            ]);
        }
        if self.errors.is_some() || self.require_security.is_some() {
            code.extend([W::LocalGet(0), W::I32Const(0), W::I32LtS, W::BrIf(0)]);
        }
        exceptions::open_catch(code);
        code.extend(dispatch);
        code.push(W::Br(2));
        exceptions::close_catch(code);
        code.extend([W::LocalSet(FAILURE), W::End]);
        if let Some(plan) = &self.asynchronous {
            code.extend([
                W::LocalGet(FAILURE),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            code.extend(asynchronous::request_action(
                self.request,
                REQUEST,
                abi::ASYNC_FAILURE,
                W::LocalGet(FAILURE),
                plan.state,
            ));
            code.extend([
                W::I32WrapI64,
                W::If(BlockType::Empty),
                W::Return,
                W::End,
                W::End,
            ]);
        }
        if let Some((error, _)) = self.errors {
            code.extend([
                W::LocalGet(1),
                W::LocalGet(REQUEST),
                W::LocalGet(RESPONSE),
                W::LocalGet(FAILURE),
                W::Call(error),
                W::LocalSet(FAILURE),
            ]);
        }
        code.extend([W::LocalGet(FAILURE), W::RefIsNull, W::If(BlockType::Empty)]);
        if let Some(callbacks) = &self.request_callbacks {
            if let Some(plan) = &self.asynchronous {
                code.extend(asynchronous::request_state_call(
                    self.request,
                    REQUEST,
                    abi::ASYNC_HAS_CONTEXT,
                    plan.state,
                ));
                code.extend([W::I32WrapI64, W::If(BlockType::Empty), W::Return, W::End]);
            }
            code.extend([W::LocalGet(REQUEST), W::Call(callbacks.destroy)]);
        }
        code.extend([W::Return, W::End]);
        if let Some(callbacks) = &self.request_callbacks {
            // Destruction still runs after a failure. Preserve the exception that
            // escaped request processing even if a listener also throws.
            preserve_failure(
                [
                    W::LocalGet(REQUEST),
                    W::Call(callbacks.error_attribute),
                    W::LocalGet(FAILURE),
                    W::Call(callbacks.set_attribute),
                ],
                code,
            );
            preserve_failure([W::LocalGet(REQUEST), W::Call(callbacks.destroy)], code);
        }
        code.extend([W::LocalGet(FAILURE), W::Throw(TAG)]);
    }
}

fn preserve_failure(body: impl IntoIterator<Item = W<'static>>, code: &mut Vec<W<'static>>) {
    run_and_catch(body, [W::Drop], code);
}

pub(super) fn remember_failure(
    body: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    run_and_catch(
        body,
        [
            W::LocalSet(CAUGHT_FAILURE),
            W::LocalGet(FIRST_FAILURE),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::LocalGet(CAUGHT_FAILURE),
            W::LocalSet(FIRST_FAILURE),
            W::End,
        ],
        code,
    );
}

fn run_and_catch(
    body: impl IntoIterator<Item = W<'static>>,
    handler: impl IntoIterator<Item = W<'static>>,
    code: &mut Vec<W<'static>>,
) {
    code.push(W::Block(BlockType::Empty));
    exceptions::open_catch(code);
    code.extend(body);
    code.push(W::Br(2));
    exceptions::close_catch(code);
    code.extend(handler);
    code.push(W::End);
}

pub(super) fn throw_failure(code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(FIRST_FAILURE),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(FIRST_FAILURE),
        W::Throw(TAG),
        W::End,
    ]);
}

fn jsp_configuration<R: Read + Seek>(
    context: &BinaryContext,
    linker: &mut Linker<R>,
) -> Result<Vec<W<'static>>> {
    let jsp = &context.jsp;
    if jsp.taglibs.is_empty() && jsp.groups.is_empty() {
        return Ok(vec![W::RefNull(NULL_REF)]);
    }
    let objects = linker.classes.load("[Ljava/lang/Object;")?;
    let array = |len: usize| W::ArrayNewFixed {
        array_type_index: objects,
        array_size: len as u32,
    };
    let mut code = Vec::new();
    for (uri, location) in &jsp.taglibs {
        code.extend([
            W::Call(text(uri, linker)),
            W::Call(text(location, linker)),
            W::StructNew(linker.builtin_instance(Builtin::Servlet(Class::TaglibImpl))),
        ]);
    }
    code.push(array(jsp.taglibs.len()));
    for group in &jsp.groups {
        for values in [&group.patterns, &group.preludes, &group.codas] {
            code.extend(values.iter().map(|value| W::Call(text(value, linker))));
            code.push(array(values.len()));
        }
        for property in &group.properties {
            code.push(
                property
                    .as_ref()
                    .map_or(W::RefNull(NULL_REF), |value| W::Call(text(value, linker))),
            );
        }
        code.push(W::StructNew(
            linker.builtin_instance(Builtin::Servlet(Class::JspGroupImpl)),
        ));
    }
    code.push(array(jsp.groups.len()));
    code.push(W::StructNew(
        linker.builtin_instance(Builtin::Servlet(Class::JspConfigImpl)),
    ));
    Ok(code)
}

impl Context {
    fn new<R: Read + Seek>(
        context: BinaryContext,
        registrations: registration::Plan,
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        let class = linker.builtin_instance(Builtin::Servlet(Class::ContextImpl));
        let jsp = jsp_configuration(&context, linker)?;
        Ok(Self {
            jsp,
            class,
            global: linker.global(Value::Ref(class)),
            strings: linker.classes.load("[Ljava/lang/String;")?,
            name: context.name.as_deref().map(|name| text(name, linker)),
            params: parameters(context.params, linker),
            version: context.effective_version,
            ordered_libraries: context
                .ordered_libraries
                .map(|libraries| OrderedLibraries::new(libraries, linker))
                .transpose()?,
            session_timeout: context.session_timeout,
            session_tracking_modes: context.session_tracking_modes,
            session_cookie: linker
                .builtin_instance(Builtin::Servlet(Class::SessionCookieConfigImpl)),
            session_cookie_name: context
                .session_cookie_name
                .as_deref()
                .map(|name| text(name, linker)),
            session_cookie_attributes: parameters(context.session_cookie_attributes, linker),
            registrations,
        })
    }

    fn start(&self, code: &mut Vec<W<'static>>) {
        code.extend([
            W::GlobalGet(self.global),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        code.push(self.name.map_or(W::RefNull(NULL_REF), W::Call));
        emit_text_array(&self.params, self.strings, code);
        code.extend([
            W::I32Const(i32::from(self.version.0)),
            W::I32Const(i32::from(self.version.1)),
        ]);
        if let Some(libraries) = &self.ordered_libraries {
            libraries.emit(code);
        } else {
            code.push(W::RefNull(NULL_REF));
        }
        code.push(W::I32Const(self.session_timeout));
        self.registrations.emit(code);
        code.push(
            self.session_cookie_name
                .map_or(W::RefNull(NULL_REF), W::Call),
        );
        emit_text_array(&self.session_cookie_attributes, self.strings, code);
        code.extend([W::RefNull(NULL_REF), W::StructNew(self.session_cookie)]);
        code.push(W::I32Const(self.session_tracking_modes));
        code.extend_from_slice(&self.jsp);
        code.extend([W::StructNew(self.class), W::GlobalSet(self.global), W::End]);
    }
}

impl OrderedLibraries {
    fn new<R: Read + Seek>(libraries: Vec<String>, linker: &mut Linker<R>) -> Result<Self> {
        Ok(Self {
            name: text("jakarta.servlet.context.orderedLibs", linker),
            entries: libraries.iter().map(|name| text(name, linker)).collect(),
            objects: linker.classes.load("[Ljava/lang/Object;")?,
            list: linker.builtin_instance(Builtin::Collections(collections::Class::ArrayList)),
            attribute: linker.builtin_instance(Builtin::Servlet(Class::AttributeEntry)),
        })
    }

    fn emit(&self, code: &mut Vec<W<'static>>) {
        code.extend([W::Call(self.name), W::I32Const(0)]);
        emit_text_array(&self.entries, self.objects, code);
        code.extend([
            W::I32Const(self.entries.len() as i32),
            W::StructNew(self.list),
            W::RefNull(NULL_REF),
            W::StructNew(self.attribute),
        ]);
    }
}

impl Filters {
    fn advance(&self, service: u32, code: &mut Vec<W<'static>>) {
        const SLOT: u32 = 3;
        code.extend(emit::get(self.chain, 0, 0));
        code.extend(emit::get(self.chain, 1, 0));
        code.extend([
            W::Call(self.filter_at),
            W::LocalTee(SLOT),
            W::I32Const(abi::SERVLET_FILTER_INACTIVE),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        code.extend(exceptions::throw_new(self.inactive));
        code.extend([
            W::End,
            W::LocalGet(SLOT),
            W::I32Const(abi::SERVLET_FILTER_END),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        code.extend(emit::get(self.chain, 2, 0));
        code.extend([
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(service),
            W::Return,
            W::End,
        ]);

        code.extend([W::LocalGet(0), emit::cast(self.chain)]);
        code.extend(emit::get(self.chain, 1, 0));
        code.extend([W::I32Const(1), W::I32Add, emit::set(self.chain, 1)]);
        for (index, filter) in self.components.entries.iter().enumerate() {
            code.extend([
                W::LocalGet(SLOT),
                W::I32Const(index as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::GlobalGet(filter.instance.global),
                W::LocalGet(1),
                W::LocalGet(2),
                W::LocalGet(0),
                W::Call(self.do_filter),
                W::Return,
                W::End,
            ]);
        }
        code.push(W::Unreachable);
    }
}

impl Components {
    fn new<R: Read + Seek>(
        registrations: Vec<BinaryRegistration>,
        api: Class,
        config: Class,
        init: &str,
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        let interface = linker.classes.load_builtin(Builtin::Servlet(api));
        let mut entries = Vec::new();
        for (slot, registration) in registrations.into_iter().enumerate() {
            let instance = GuestInstance::new(&registration.class, linker)?;
            ensure!(
                linker.classes.is_assignable(instance.class, interface),
                "{} does not implement {}",
                registration.class,
                api.name().replace('/', ".")
            );
            entries.push(Instance {
                availability: (api == Class::Servlet)
                    .then(|| availability::Plan::new(&registration.name, linker))
                    .transpose()?,
                instance,
                name: text(&registration.name, linker),
                slot,
            });
        }
        Ok(Self {
            entries,
            config: linker.builtin_instance(Builtin::Servlet(config)),
            init: emit::virtual_method(OBJECT, api, "init", init, linker)?,
            destroy: emit::virtual_method(OBJECT, api, "destroy", "()V", linker)?,
            filter: api == Class::Filter,
        })
    }

    fn activate_eager(&self, order: &StartupOrder, context: &Context, code: &mut Vec<W<'static>>) {
        const ORDER: u32 = 4;
        const COUNT: u32 = 5;
        const INDEX: u32 = 6;
        const SLOT: u32 = 7;
        for entry in &self.entries {
            context
                .registrations
                .startup_priority(context.class, context.global, entry.slot, code);
        }
        code.extend([
            W::ArrayNewFixed {
                array_type_index: order.array,
                array_size: self.entries.len() as u32,
            },
            W::LocalTee(ORDER),
            emit::cast(order.array),
            W::Call(order.sort),
            W::LocalSet(COUNT),
            W::Block(BlockType::Empty),
            W::Loop(BlockType::Empty),
            W::LocalGet(INDEX),
            W::LocalGet(COUNT),
            W::I32GeU,
            W::BrIf(1),
            W::LocalGet(ORDER),
            emit::cast(order.array),
            W::LocalGet(INDEX),
            W::ArrayGet(order.array),
            W::LocalSet(SLOT),
        ]);
        for entry in &self.entries {
            code.extend([
                W::LocalGet(SLOT),
                W::I32Const(entry.slot as i32),
                W::I32Eq,
                W::If(BlockType::Empty),
            ]);
            code.push(W::Block(BlockType::Empty));
            exceptions::open_catch(code);
            self.activate(entry, context, 0, code);
            code.push(W::Br(2));
            exceptions::close_catch(code);
            entry
                .availability
                .as_ref()
                .expect("servlet registration")
                .record(0, 8, code);
            code.extend([W::End, W::End]);
        }
        code.extend([
            W::LocalGet(INDEX),
            W::I32Const(1),
            W::I32Add,
            W::LocalSet(INDEX),
            W::Br(0),
            W::End,
            W::End,
        ]);
    }

    fn activate(
        &self,
        entry: &Instance,
        context: &Context,
        local: u32,
        code: &mut Vec<W<'static>>,
    ) {
        code.extend([
            W::GlobalGet(entry.instance.global),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        entry.instance.create(local, code);
        code.push(W::Call(entry.name));
        context.registrations.parameters(
            context.class,
            context.global,
            self.filter,
            entry.slot,
            code,
        );
        code.extend([
            W::GlobalGet(context.global),
            W::StructNew(self.config),
            W::Call(self.init),
            W::LocalGet(local),
            W::GlobalSet(entry.instance.global),
            W::End,
        ]);
    }

    fn destroy(&self, code: &mut Vec<W<'static>>) {
        const INSTANCE: u32 = 0;
        for entry in self.entries.iter().rev() {
            code.extend([
                W::GlobalGet(entry.instance.global),
                W::LocalTee(INSTANCE),
                W::RefIsNull,
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::RefNull(NULL_REF),
                W::GlobalSet(entry.instance.global),
            ]);
            remember_failure([W::LocalGet(INSTANCE), W::Call(self.destroy)], code);
            code.push(W::End);
        }
    }
}

impl GuestInstance {
    pub fn new<R: Read + Seek>(name: &str, linker: &mut Linker<R>) -> Result<Self> {
        let name = name.replace('.', "/");
        let class = linker.allocate(OBJECT, &name)?;
        let constructor = MethodRef {
            class: name,
            name: CONSTRUCTOR.into(),
            descriptor: "()V".into(),
        };
        let constructor = linker
            .construct(OBJECT, &constructor, class, class)?
            .ok_or_else(|| anyhow::anyhow!("{} is not a web component", constructor.class))?;
        Ok(Self {
            class,
            global: linker.global(Value::Ref(class)),
            initializer: linker.initialize(class),
            constructor,
        })
    }

    pub fn create(&self, local: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::Call(self.initializer),
            W::StructNewDefault(self.class),
            W::LocalTee(local),
            W::Call(self.constructor),
            W::LocalGet(local),
        ]);
    }
}

fn parameters<R: Read + Seek>(params: Vec<(String, String)>, linker: &mut Linker<R>) -> Vec<u32> {
    params
        .iter()
        .flat_map(|(key, value)| [text(key, linker), text(value, linker)])
        .collect()
}

fn emit_text_array(entries: &[u32], array: u32, code: &mut Vec<W<'static>>) {
    code.extend(entries.iter().copied().map(W::Call));
    code.push(W::ArrayNewFixed {
        array_type_index: array,
        array_size: entries.len() as u32,
    });
}

fn text<R: Read + Seek>(value: &str, linker: &mut Linker<R>) -> u32 {
    linker
        .string_literal(&value.encode_utf16().collect::<Vec<_>>())
        .1
}
