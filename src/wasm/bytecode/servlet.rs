//! Binary Servlet API types, deployment lifecycle and HTTP host imports.

mod asynchronous;
mod attributes;
pub(super) mod deployment;
mod dispatch;
mod emit;
mod error;
mod input;
mod listeners;
mod multipart;
pub(super) mod output;
mod parameters;
mod resources;
mod sessions;
mod static_output;
mod trailers;
mod upgrade;

pub(super) use sessions::{
    binding as session_binding, consume as session_consume, expiry as session_expiry,
};

use wasm_encoder::ValType;

use crate::{
    java::classfile::{ABSTRACT, ENUM, FINAL, INTERFACE, PROTECTED, PUBLIC, STATIC},
    wasm::archive_runtime as abi,
};

use super::{
    collections::ENUMERATION,
    exceptions::{Builtin, PAYLOAD},
};

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(super) enum Scope {
    Request,
    Context,
    Session,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Servlet,
    DefaultServlet,
    Generic,
    Http,
    Config,
    ConfigImpl,
    Context,
    ContextImpl,
    EventListener,
    EventObject,
    ContextListener,
    ContextAttributeListener,
    ContextEvent,
    ContextAttributeEvent,
    RequestListener,
    RequestAttributeListener,
    RequestEvent,
    RequestAttributeEvent,
    Filter,
    FilterConfig,
    FilterConfigImpl,
    FilterChain,
    FilterChainImpl,
    Dispatcher,
    DispatcherImpl,
    DispatcherType,
    Mapping,
    MappingImpl,
    MappingMatch,
    Request,
    HttpRequest,
    RequestWrapper,
    HttpRequestWrapper,
    RequestImpl,
    UpgradeHandler,
    WebConnection,
    WebConnectionImpl,
    AsyncContext,
    AsyncContextImpl,
    AsyncListener,
    AsyncEvent,
    Part,
    PartImpl,
    PartInput,
    Session,
    SessionImpl,
    SessionAccessor,
    SessionAccessorImpl,
    SessionListener,
    SessionAttributeListener,
    SessionBindingListener,
    SessionIdListener,
    SessionEvent,
    SessionBindingEvent,
    AttributeEntry,
    Input,
    InputImpl,
    ReadListener,
    Output,
    OutputImpl,
    WriteListener,
    Response,
    HttpResponse,
    ResponseWrapper,
    HttpResponseWrapper,
    ResponseImpl,
    Exception,
}

impl Class {
    pub fn name(self) -> &'static str {
        match self {
            Self::DefaultServlet => "javawc/internal/ArchiveDefaultServlet",
            Self::Servlet => "jakarta/servlet/Servlet",
            Self::Generic => "jakarta/servlet/GenericServlet",
            Self::Http => "jakarta/servlet/http/HttpServlet",
            Self::Config => "jakarta/servlet/ServletConfig",
            Self::ConfigImpl => "javawc/internal/ArchiveServletConfig",
            Self::Context => "jakarta/servlet/ServletContext",
            Self::ContextImpl => "javawc/internal/ArchiveServletContext",
            Self::EventListener => "java/util/EventListener",
            Self::EventObject => "java/util/EventObject",
            Self::ContextListener => "jakarta/servlet/ServletContextListener",
            Self::ContextAttributeListener => "jakarta/servlet/ServletContextAttributeListener",
            Self::ContextEvent => "jakarta/servlet/ServletContextEvent",
            Self::ContextAttributeEvent => "jakarta/servlet/ServletContextAttributeEvent",
            Self::RequestListener => "jakarta/servlet/ServletRequestListener",
            Self::RequestAttributeListener => "jakarta/servlet/ServletRequestAttributeListener",
            Self::RequestEvent => "jakarta/servlet/ServletRequestEvent",
            Self::RequestAttributeEvent => "jakarta/servlet/ServletRequestAttributeEvent",
            Self::Filter => "jakarta/servlet/Filter",
            Self::FilterConfig => "jakarta/servlet/FilterConfig",
            Self::FilterConfigImpl => "javawc/internal/ArchiveFilterConfig",
            Self::FilterChain => "jakarta/servlet/FilterChain",
            Self::FilterChainImpl => "javawc/internal/ArchiveFilterChain",
            Self::Dispatcher => "jakarta/servlet/RequestDispatcher",
            Self::DispatcherImpl => "javawc/internal/ArchiveRequestDispatcher",
            Self::DispatcherType => "jakarta/servlet/DispatcherType",
            Self::Mapping => "jakarta/servlet/http/HttpServletMapping",
            Self::MappingImpl => "javawc/internal/ArchiveServletMapping",
            Self::MappingMatch => "jakarta/servlet/http/MappingMatch",
            Self::Request => "jakarta/servlet/ServletRequest",
            Self::HttpRequest => "jakarta/servlet/http/HttpServletRequest",
            Self::RequestWrapper => "jakarta/servlet/ServletRequestWrapper",
            Self::HttpRequestWrapper => "jakarta/servlet/http/HttpServletRequestWrapper",
            Self::RequestImpl => "javawc/internal/ArchiveServletRequest",
            Self::UpgradeHandler => "jakarta/servlet/http/HttpUpgradeHandler",
            Self::WebConnection => "jakarta/servlet/http/WebConnection",
            Self::WebConnectionImpl => "javawc/internal/ArchiveWebConnection",
            Self::AsyncContext => "jakarta/servlet/AsyncContext",
            Self::AsyncContextImpl => "javawc/internal/ArchiveAsyncContext",
            Self::AsyncListener => "jakarta/servlet/AsyncListener",
            Self::AsyncEvent => "jakarta/servlet/AsyncEvent",
            Self::Part => "jakarta/servlet/http/Part",
            Self::PartImpl => "javawc/internal/ArchiveServletPart",
            Self::PartInput => "javawc/internal/ArchiveServletPartInputStream",
            Self::Session => "jakarta/servlet/http/HttpSession",
            Self::SessionImpl => "javawc/internal/ArchiveHttpSession",
            Self::SessionAccessor => "jakarta/servlet/http/HttpSession$Accessor",
            Self::SessionAccessorImpl => "javawc/internal/ArchiveHttpSessionAccessor",
            Self::SessionListener => "jakarta/servlet/http/HttpSessionListener",
            Self::SessionAttributeListener => "jakarta/servlet/http/HttpSessionAttributeListener",
            Self::SessionBindingListener => "jakarta/servlet/http/HttpSessionBindingListener",
            Self::SessionIdListener => "jakarta/servlet/http/HttpSessionIdListener",
            Self::SessionEvent => "jakarta/servlet/http/HttpSessionEvent",
            Self::SessionBindingEvent => "jakarta/servlet/http/HttpSessionBindingEvent",
            Self::AttributeEntry => "javawc/internal/ServletAttributeEntry",
            Self::Input => "jakarta/servlet/ServletInputStream",
            Self::InputImpl => "javawc/internal/ArchiveServletInputStream",
            Self::ReadListener => "jakarta/servlet/ReadListener",
            Self::Output => "jakarta/servlet/ServletOutputStream",
            Self::OutputImpl => "javawc/internal/ArchiveServletOutputStream",
            Self::WriteListener => "jakarta/servlet/WriteListener",
            Self::Response => "jakarta/servlet/ServletResponse",
            Self::HttpResponse => "jakarta/servlet/http/HttpServletResponse",
            Self::ResponseWrapper => "jakarta/servlet/ServletResponseWrapper",
            Self::HttpResponseWrapper => "jakarta/servlet/http/HttpServletResponseWrapper",
            Self::ResponseImpl => "javawc/internal/ArchiveServletResponse",
            Self::Exception => "jakarta/servlet/ServletException",
        }
    }

    pub const ALL: &'static [Self] = &[
        Self::Servlet,
        Self::DefaultServlet,
        Self::Generic,
        Self::Http,
        Self::Config,
        Self::ConfigImpl,
        Self::Context,
        Self::ContextImpl,
        Self::EventListener,
        Self::EventObject,
        Self::ContextListener,
        Self::ContextAttributeListener,
        Self::ContextEvent,
        Self::ContextAttributeEvent,
        Self::RequestListener,
        Self::RequestAttributeListener,
        Self::RequestEvent,
        Self::RequestAttributeEvent,
        Self::Filter,
        Self::FilterConfig,
        Self::FilterConfigImpl,
        Self::FilterChain,
        Self::FilterChainImpl,
        Self::Dispatcher,
        Self::DispatcherImpl,
        Self::DispatcherType,
        Self::Mapping,
        Self::MappingImpl,
        Self::MappingMatch,
        Self::Request,
        Self::HttpRequest,
        Self::RequestWrapper,
        Self::HttpRequestWrapper,
        Self::RequestImpl,
        Self::UpgradeHandler,
        Self::WebConnection,
        Self::WebConnectionImpl,
        Self::AsyncContext,
        Self::AsyncContextImpl,
        Self::AsyncListener,
        Self::AsyncEvent,
        Self::Part,
        Self::PartImpl,
        Self::PartInput,
        Self::Session,
        Self::SessionImpl,
        Self::SessionAccessor,
        Self::SessionAccessorImpl,
        Self::SessionListener,
        Self::SessionAttributeListener,
        Self::SessionBindingListener,
        Self::SessionIdListener,
        Self::SessionEvent,
        Self::SessionBindingEvent,
        Self::AttributeEntry,
        Self::Input,
        Self::InputImpl,
        Self::ReadListener,
        Self::Output,
        Self::OutputImpl,
        Self::WriteListener,
        Self::Response,
        Self::HttpResponse,
        Self::ResponseWrapper,
        Self::HttpResponseWrapper,
        Self::ResponseImpl,
        Self::Exception,
    ];

    pub fn parent(self) -> Builtin {
        match self {
            Self::Http => Builtin::Servlet(Self::Generic),
            Self::Input | Self::PartInput => Builtin::InputStream,
            Self::InputImpl => Builtin::Servlet(Self::Input),
            Self::Output => Builtin::OutputStream,
            Self::OutputImpl => Builtin::Servlet(Self::Output),
            Self::HttpRequestWrapper => Builtin::Servlet(Self::RequestWrapper),
            Self::HttpResponseWrapper => Builtin::Servlet(Self::ResponseWrapper),
            Self::Exception => Builtin::Exception,
            Self::DispatcherType | Self::MappingMatch => Builtin::Enum,
            Self::ContextEvent => Builtin::Servlet(Self::EventObject),
            Self::ContextAttributeEvent => Builtin::Servlet(Self::ContextEvent),
            Self::RequestEvent => Builtin::Servlet(Self::EventObject),
            Self::RequestAttributeEvent => Builtin::Servlet(Self::RequestEvent),
            Self::SessionEvent => Builtin::Servlet(Self::EventObject),
            Self::SessionBindingEvent => Builtin::Servlet(Self::SessionEvent),
            _ => Builtin::Object,
        }
    }

    pub fn interfaces(self) -> &'static [Builtin] {
        use Class::*;
        match self {
            DefaultServlet => &[Builtin::Servlet(Servlet)],
            Generic => &[
                Builtin::Servlet(Servlet),
                Builtin::Servlet(Config),
                Builtin::Serializable,
            ],
            ConfigImpl => &[Builtin::Servlet(Config)],
            ContextImpl => &[Builtin::Servlet(Context)],
            ContextListener
            | ContextAttributeListener
            | RequestListener
            | RequestAttributeListener
            | AsyncListener
            | SessionListener
            | SessionAttributeListener
            | SessionBindingListener
            | SessionIdListener => &[Builtin::Servlet(EventListener)],
            EventObject => &[Builtin::Serializable],
            FilterConfigImpl => &[Builtin::Servlet(FilterConfig)],
            FilterChainImpl => &[Builtin::Servlet(FilterChain)],
            DispatcherImpl => &[Builtin::Servlet(Dispatcher)],
            MappingImpl => &[Builtin::Servlet(Mapping)],
            HttpRequest => &[Builtin::Servlet(Request)],
            RequestWrapper => &[Builtin::Servlet(Request)],
            RequestImpl | HttpRequestWrapper => &[Builtin::Servlet(HttpRequest)],
            WebConnection => &[Builtin::AutoCloseable],
            WebConnectionImpl => &[Builtin::Servlet(WebConnection)],
            AsyncContextImpl => &[Builtin::Servlet(AsyncContext)],
            PartImpl => &[Builtin::Servlet(Part)],
            SessionImpl => &[Builtin::Servlet(Session)],
            SessionAccessorImpl => &[Builtin::Servlet(SessionAccessor)],
            HttpResponse => &[Builtin::Servlet(Response)],
            ResponseWrapper => &[Builtin::Servlet(Response)],
            ResponseImpl | HttpResponseWrapper => &[Builtin::Servlet(HttpResponse)],
            _ => &[],
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Servlet
            | Self::Config
            | Self::Context
            | Self::EventListener
            | Self::ContextListener
            | Self::ContextAttributeListener
            | Self::RequestListener
            | Self::RequestAttributeListener
            | Self::Filter
            | Self::FilterConfig
            | Self::FilterChain
            | Self::Dispatcher
            | Self::Mapping
            | Self::Request
            | Self::HttpRequest
            | Self::UpgradeHandler
            | Self::WebConnection
            | Self::AsyncContext
            | Self::AsyncListener
            | Self::Part
            | Self::Session
            | Self::SessionAccessor
            | Self::SessionListener
            | Self::SessionAttributeListener
            | Self::SessionBindingListener
            | Self::SessionIdListener
            | Self::Response
            | Self::HttpResponse => PUBLIC | ABSTRACT | INTERFACE,
            Self::WriteListener | Self::ReadListener => PUBLIC | ABSTRACT | INTERFACE,
            Self::Generic | Self::Http | Self::Input | Self::Output => PUBLIC | ABSTRACT,
            Self::DefaultServlet
            | Self::RequestImpl
            | Self::WebConnectionImpl
            | Self::AsyncContextImpl
            | Self::PartImpl
            | Self::PartInput
            | Self::SessionImpl
            | Self::SessionAccessorImpl
            | Self::AttributeEntry
            | Self::ResponseImpl
            | Self::ConfigImpl
            | Self::ContextImpl
            | Self::InputImpl
            | Self::OutputImpl
            | Self::FilterConfigImpl
            | Self::FilterChainImpl
            | Self::DispatcherImpl
            | Self::MappingImpl => PUBLIC | FINAL,
            Self::DispatcherType | Self::MappingMatch => PUBLIC | FINAL | ENUM,
            _ => PUBLIC,
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Self::Generic | Self::RequestWrapper | Self::ResponseWrapper => &[PAYLOAD],
            Self::ConfigImpl | Self::FilterConfigImpl => &[PAYLOAD; 3],
            Self::ContextImpl => &[
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
                ValType::I32,
            ],
            Self::EventObject | Self::RequestEvent => &[PAYLOAD],
            Self::AsyncEvent => &[PAYLOAD; 4],
            Self::RequestAttributeEvent
            | Self::ContextAttributeEvent
            | Self::SessionBindingEvent => &[PAYLOAD; 2],
            Self::FilterChainImpl => &[ValType::I64, ValType::I32, PAYLOAD],
            Self::DispatcherImpl => &[PAYLOAD, ValType::I32],
            Self::MappingImpl => &[PAYLOAD; 4],
            Self::DefaultServlet | Self::InputImpl | Self::OutputImpl => &[ValType::I64],
            Self::RequestImpl => &[ValType::I64, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD],
            Self::WebConnectionImpl => &[ValType::I64, PAYLOAD, PAYLOAD],
            Self::AsyncContextImpl => &[
                ValType::I64,
                ValType::I64,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
            ],
            Self::PartImpl => &[ValType::I64, ValType::I32],
            Self::PartInput => &[ValType::I64, ValType::I32, ValType::I64],
            Self::SessionImpl => &[ValType::I64, PAYLOAD, PAYLOAD, PAYLOAD],
            Self::SessionAccessorImpl => &[ValType::I64, PAYLOAD],
            Self::ResponseImpl => &[ValType::I64, PAYLOAD],
            Self::AttributeEntry => &[PAYLOAD; 3],
            _ => &[],
        }
    }

    fn wrapped_api(self) -> Option<Self> {
        Some(match self {
            Self::RequestWrapper => Self::Request,
            Self::HttpRequestWrapper => Self::HttpRequest,
            Self::ResponseWrapper => Self::Response,
            Self::HttpResponseWrapper => Self::HttpResponse,
            _ => return None,
        })
    }
}

pub(super) const INIT: &str = "(Ljakarta/servlet/ServletConfig;)V";
const FILTER_INIT: &str = "(Ljakarta/servlet/FilterConfig;)V";
const FILTER: &str = "(Ljakarta/servlet/ServletRequest;Ljakarta/servlet/ServletResponse;Ljakarta/servlet/FilterChain;)V";
pub(super) const SERVICE: &str =
    "(Ljakarta/servlet/ServletRequest;Ljakarta/servlet/ServletResponse;)V";
const HTTP_SERVICE: &str =
    "(Ljakarta/servlet/http/HttpServletRequest;Ljakarta/servlet/http/HttpServletResponse;)V";
const GET_STRING: &str = "()Ljava/lang/String;";
const QUERY_STRING: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const SET_STRING: &str = "(Ljava/lang/String;)V";
const SET_HEADER: &str = "(Ljava/lang/String;Ljava/lang/String;)V";
const CONFIG: &str = "()Ljakarta/servlet/ServletConfig;";
const CONTEXT: &str = "()Ljakarta/servlet/ServletContext;";
const REQUEST_CONTEXT_FIELD: u32 = 3;
const CONTEXT_EVENT: &str = "(Ljakarta/servlet/ServletContextEvent;)V";
const CONTEXT_ATTRIBUTE_EVENT: &str = "(Ljakarta/servlet/ServletContextAttributeEvent;)V";
const REQUEST_EVENT: &str = "(Ljakarta/servlet/ServletRequestEvent;)V";
const REQUEST_ATTRIBUTE_EVENT: &str = "(Ljakarta/servlet/ServletRequestAttributeEvent;)V";
const SESSION_EVENT: &str = "(Ljakarta/servlet/http/HttpSessionEvent;)V";
const SESSION_BINDING_EVENT: &str = "(Ljakarta/servlet/http/HttpSessionBindingEvent;)V";
const SESSION_ID_CHANGED: &str = "(Ljakarta/servlet/http/HttpSessionEvent;Ljava/lang/String;)V";
const SESSION_ACCESSOR: &str = "()Ljakarta/servlet/http/HttpSession$Accessor;";
const SESSION_CONSUMER: &str = "(Ljava/util/function/Consumer;)V";
const SET_REQUEST: &str = "(Ljakarta/servlet/ServletRequest;)V";
const SET_RESPONSE: &str = "(Ljakarta/servlet/ServletResponse;)V";
const DISPATCHER: &str = "(Ljava/lang/String;)Ljakarta/servlet/RequestDispatcher;";

#[derive(Clone, Copy)]
enum Op {
    Abstract,
    Noop,
    Null,
    EmptyString,
    Init,
    GetConfig,
    ConfigName,
    Field(u32),
    Number(i32),
    ContextLoader,
    ContextResource(resources::Operation),
    EventConstructor,
    ConfigParameter,
    ContinueFilter,
    Dispatch(dispatch::Operation),
    SetWrapped,
    GetWrapped,
    Delegate(Class),
    ConfigDelegate,
    ConfigParameterNames,
    Attribute(attributes::Operation),
    Session(sessions::Operation),
    Service,
    StaticService,
    HttpService,
    Head,
    MethodNotAllowed,
    Text(i32, bool),
    GetInput,
    Parameters(parameters::Method),
    Multipart(multipart::Method),
    ReadBody {
        array: bool,
        range: bool,
        fill: bool,
    },
    ReadAll(bool),
    BodyState(i32),
    BodyReady,
    RequestTrailers(trailers::Operation),
    ReadByteBuffer,
    ReadListener,
    Async(asynchronous::Operation),
    Upgrade(upgrade::Operation),
    GetWriter,
    GetOutputStream,
    ResponseOutput(i32),
    OutputStream(output::Method),
    Status(bool),
    SendError(bool),
    IsCommitted,
    Header(i32),
    Redirect,
    RedirectDefault {
        status: bool,
        clear: bool,
    },
    Flush,
}

#[derive(Clone, Copy)]
pub(super) struct Method {
    operation: Op,
    pub flags: u16,
}

use Class::*;
use asynchronous::EVENT as ASYNC_EVENT;
use upgrade::{INIT as UPGRADE_INIT, INPUT as WEB_INPUT, OUTPUT as WEB_OUTPUT, UPGRADE};

impl Method {
    runtime_methods! {
        class, name, descriptor => Op;
            (Generic | Http, "<init>", "()V") => Op::Noop,
            (Servlet, "init", INIT) => Op::Abstract,
            (Servlet | Generic, "service", SERVICE) => Op::Abstract,
            (Servlet, "destroy", "()V") => Op::Abstract,
            (Servlet, "getServletConfig", CONFIG) => Op::Abstract,
            (Servlet, "getServletInfo", GET_STRING) => Op::Abstract,
            (Generic, "init", INIT) => Op::Init,
            (Generic, "init" | "destroy", "()V") => Op::Noop,
            (Generic, "getServletConfig", CONFIG) => Op::GetConfig,
            (Generic, "getServletInfo", GET_STRING) => Op::EmptyString,
            (Generic, "getServletName", GET_STRING) => Op::ConfigDelegate,
            (Generic, "getInitParameter", QUERY_STRING) => Op::ConfigDelegate,
            (Generic, "getInitParameterNames", ENUMERATION) => Op::ConfigDelegate,
            (Generic, "getServletContext", CONTEXT) => Op::ConfigDelegate,
            (Config, "getServletName", GET_STRING) => Op::Abstract,
            (Config, "getInitParameter", QUERY_STRING) => Op::Abstract,
            (ConfigImpl, "getServletName", GET_STRING) => Op::ConfigName,
            (ConfigImpl, "getInitParameter", QUERY_STRING) => Op::ConfigParameter,
            (Config | FilterConfig, "getInitParameterNames", ENUMERATION) => Op::Abstract,
            (ConfigImpl | FilterConfigImpl, "getInitParameterNames", ENUMERATION) => Op::ConfigParameterNames,
            (Config | FilterConfig, "getServletContext", CONTEXT) => Op::Abstract,
            (ConfigImpl | FilterConfigImpl, "getServletContext", CONTEXT) => Op::Field(2),
            (Request | RequestImpl, "getServletContext", CONTEXT) => Op::Field(REQUEST_CONTEXT_FIELD),
            (Context | ContextImpl, "getServletContextName", GET_STRING) => Op::Field(0),
            (Context | ContextImpl, "getContextPath", GET_STRING) => Op::EmptyString,
            (Context | ContextImpl, "getInitParameter", QUERY_STRING) => Op::ConfigParameter,
            (Context | ContextImpl, "getInitParameterNames", ENUMERATION) => Op::ConfigParameterNames,
            (Context | ContextImpl, "getMajorVersion", "()I") => Op::Number(6),
            (Context | ContextImpl, "getMinorVersion", "()I") => Op::Number(1),
            (Context | ContextImpl, "getEffectiveMajorVersion", "()I") => Op::Field(2),
            (Context | ContextImpl, "getEffectiveMinorVersion", "()I") => Op::Field(3),
            (Context | ContextImpl, "getSessionTimeout", "()I") => Op::Field(5),
            (Context | ContextImpl, "getClassLoader", "()Ljava/lang/ClassLoader;") => Op::ContextLoader,
            (Context | ContextImpl, "getResource", "(Ljava/lang/String;)Ljava/net/URL;") => Op::ContextResource(resources::Operation::Url),
            (Context | ContextImpl, "getResourceAsStream", "(Ljava/lang/String;)Ljava/io/InputStream;") => Op::ContextResource(resources::Operation::Stream),
            (Context | ContextImpl, "getResourcePaths", "(Ljava/lang/String;)Ljava/util/Set;") => Op::ContextResource(resources::Operation::Paths),
            (Context | ContextImpl, "getMimeType", QUERY_STRING) => Op::ContextResource(resources::Operation::MimeType),
            (Context | ContextImpl, "getRealPath", QUERY_STRING) => Op::Null,
            (EventObject, "<init>", "(Ljava/lang/Object;)V") => Op::EventConstructor,
            (EventObject, "getSource", "()Ljava/lang/Object;") => Op::Field(0),
            (ContextEvent, "<init>", "(Ljakarta/servlet/ServletContext;)V") => Op::EventConstructor,
            (ContextEvent, "getServletContext", CONTEXT) => Op::Field(0),
            (ContextAttributeEvent, "<init>", "(Ljakarta/servlet/ServletContext;Ljava/lang/String;Ljava/lang/Object;)V") => Op::EventConstructor,
            (ContextAttributeEvent, "getName", GET_STRING) => Op::Field(1),
            (ContextAttributeEvent, "getValue", "()Ljava/lang/Object;") => Op::Field(2),
            (ContextListener, "contextInitialized" | "contextDestroyed", CONTEXT_EVENT) => Op::Noop,
            (ContextAttributeListener, "attributeAdded" | "attributeReplaced" | "attributeRemoved", CONTEXT_ATTRIBUTE_EVENT) => Op::Noop,
            (RequestEvent, "<init>", "(Ljakarta/servlet/ServletContext;Ljakarta/servlet/ServletRequest;)V") => Op::EventConstructor,
            (RequestEvent, "getServletContext", CONTEXT) => Op::Field(0),
            (RequestEvent, "getServletRequest", "()Ljakarta/servlet/ServletRequest;") => Op::Field(1),
            (RequestAttributeEvent, "<init>", "(Ljakarta/servlet/ServletContext;Ljakarta/servlet/ServletRequest;Ljava/lang/String;Ljava/lang/Object;)V") => Op::EventConstructor,
            (RequestAttributeEvent, "getName", GET_STRING) => Op::Field(2),
            (RequestAttributeEvent, "getValue", "()Ljava/lang/Object;") => Op::Field(3),
            (RequestListener, "requestInitialized" | "requestDestroyed", REQUEST_EVENT) => Op::Noop,
            (RequestAttributeListener, "attributeAdded" | "attributeReplaced" | "attributeRemoved", REQUEST_ATTRIBUTE_EVENT) => Op::Noop,
            (SessionEvent, "<init>", "(Ljakarta/servlet/http/HttpSession;)V") => Op::EventConstructor,
            (SessionEvent, "getSession", "()Ljakarta/servlet/http/HttpSession;") => Op::Field(0),
            (SessionBindingEvent, "<init>", "(Ljakarta/servlet/http/HttpSession;Ljava/lang/String;)V" | "(Ljakarta/servlet/http/HttpSession;Ljava/lang/String;Ljava/lang/Object;)V") => Op::EventConstructor,
            (SessionBindingEvent, "getName", GET_STRING) => Op::Field(1),
            (SessionBindingEvent, "getValue", "()Ljava/lang/Object;") => Op::Field(2),
            (SessionListener, "sessionCreated" | "sessionDestroyed", SESSION_EVENT) => Op::Noop,
            (SessionAttributeListener, "attributeAdded" | "attributeReplaced" | "attributeRemoved", SESSION_BINDING_EVENT) => Op::Noop,
            (SessionBindingListener, "valueBound" | "valueUnbound", SESSION_BINDING_EVENT) => Op::Noop,
            (SessionIdListener, "sessionIdChanged", SESSION_ID_CHANGED) => Op::Abstract,
            (Filter, "init", FILTER_INIT) => Op::Noop,
            (Filter, "destroy", "()V") => Op::Noop,
            (Filter, "doFilter", FILTER) => Op::Abstract,
            (FilterConfig, "getFilterName", GET_STRING) => Op::Abstract,
            (FilterConfig, "getInitParameter", QUERY_STRING) => Op::Abstract,
            (FilterConfigImpl, "getFilterName", GET_STRING) => Op::ConfigName,
            (FilterConfigImpl, "getInitParameter", QUERY_STRING) => Op::ConfigParameter,
            (FilterChain, "doFilter", SERVICE) => Op::Abstract,
            (FilterChainImpl, "doFilter", SERVICE) => Op::ContinueFilter,
            (Context | ContextImpl, "getRequestDispatcher", DISPATCHER) => Op::Dispatch(dispatch::Operation::Lookup(abi::DISPATCH_ABSOLUTE)),
            (Context | ContextImpl, "getNamedDispatcher", DISPATCHER) => Op::Dispatch(dispatch::Operation::Lookup(abi::DISPATCH_NAMED)),
            (Request | RequestImpl, "getRequestDispatcher", DISPATCHER) => Op::Dispatch(dispatch::Operation::Lookup(abi::DISPATCH_RELATIVE)),
            (Request | RequestImpl, "getDispatcherType", "()Ljakarta/servlet/DispatcherType;") => Op::Dispatch(dispatch::Operation::Type),
            (Request | RequestImpl, "isAsyncSupported", "()Z") => Op::Async(asynchronous::Operation::State(abi::ASYNC_SUPPORTED)),
            (Request | RequestImpl, "isAsyncStarted", "()Z") => Op::Async(asynchronous::Operation::State(abi::ASYNC_STARTED)),
            (Request | RequestImpl, "startAsync", "()Ljakarta/servlet/AsyncContext;") => Op::Async(asynchronous::Operation::Start(false)),
            (Request | RequestImpl, "startAsync", "(Ljakarta/servlet/ServletRequest;Ljakarta/servlet/ServletResponse;)Ljakarta/servlet/AsyncContext;") => Op::Async(asynchronous::Operation::Start(true)),
            (Request | RequestImpl, "getAsyncContext", "()Ljakarta/servlet/AsyncContext;") => Op::Async(asynchronous::Operation::Context),
            (HttpRequest | RequestImpl, "upgrade", UPGRADE) => Op::Upgrade(upgrade::Operation::Start),
            (UpgradeHandler, "init", UPGRADE_INIT) => Op::Abstract,
            (UpgradeHandler, "destroy", "()V") => Op::Abstract,
            (WebConnection, "getInputStream", WEB_INPUT) => Op::Abstract,
            (WebConnection, "getOutputStream", WEB_OUTPUT) => Op::Abstract,
            (WebConnectionImpl, "getInputStream", WEB_INPUT) => Op::Field(1),
            (WebConnectionImpl, "getOutputStream", WEB_OUTPUT) => Op::Field(2),
            (WebConnectionImpl, "close", "()V") => Op::Upgrade(upgrade::Operation::Close),
            (AsyncContext | AsyncContextImpl, "getRequest", "()Ljakarta/servlet/ServletRequest;") => Op::Async(asynchronous::Operation::Value(2)),
            (AsyncContext | AsyncContextImpl, "getResponse", "()Ljakarta/servlet/ServletResponse;") => Op::Async(asynchronous::Operation::Value(3)),
            (AsyncContext | AsyncContextImpl, "hasOriginalRequestAndResponse", "()Z") => Op::Async(asynchronous::Operation::Value(5)),
            (AsyncContext | AsyncContextImpl, "start", "(Ljava/lang/Runnable;)V") => Op::Async(asynchronous::Operation::Queue),
            (AsyncContext | AsyncContextImpl, "complete", "()V") => Op::Async(asynchronous::Operation::Complete),
            (AsyncContext | AsyncContextImpl, "setTimeout", "(J)V") => Op::Async(asynchronous::Operation::SetTimeout),
            (AsyncContext | AsyncContextImpl, "getTimeout", "()J") => Op::Async(asynchronous::Operation::Timeout),
            (AsyncContext | AsyncContextImpl, "dispatch", "()V") => Op::Async(asynchronous::Operation::Dispatch(0)),
            (AsyncContext | AsyncContextImpl, "dispatch", "(Ljava/lang/String;)V") => Op::Async(asynchronous::Operation::Dispatch(1)),
            (AsyncContext | AsyncContextImpl, "dispatch", "(Ljakarta/servlet/ServletContext;Ljava/lang/String;)V") => Op::Async(asynchronous::Operation::Dispatch(2)),
            (AsyncContext | AsyncContextImpl, "addListener", "(Ljakarta/servlet/AsyncListener;)V") => Op::Async(asynchronous::Operation::Listen(false)),
            (AsyncContext | AsyncContextImpl, "addListener", "(Ljakarta/servlet/AsyncListener;Ljakarta/servlet/ServletRequest;Ljakarta/servlet/ServletResponse;)V") => Op::Async(asynchronous::Operation::Listen(true)),
            (AsyncContext | AsyncContextImpl, "createListener", "(Ljava/lang/Class;)Ljakarta/servlet/AsyncListener;") => Op::Async(asynchronous::Operation::CreateListener),
            (AsyncListener, "onComplete" | "onTimeout" | "onError" | "onStartAsync", ASYNC_EVENT) => Op::Abstract,
            (AsyncEvent, "<init>", "(Ljakarta/servlet/AsyncContext;)V") => Op::Async(asynchronous::Operation::Event(false, None)),
            (AsyncEvent, "<init>", "(Ljakarta/servlet/AsyncContext;Ljava/lang/Throwable;)V") => Op::Async(asynchronous::Operation::Event(false, Some(2))),
            (AsyncEvent, "<init>", "(Ljakarta/servlet/AsyncContext;Ljakarta/servlet/ServletRequest;Ljakarta/servlet/ServletResponse;)V") => Op::Async(asynchronous::Operation::Event(true, None)),
            (AsyncEvent, "<init>", "(Ljakarta/servlet/AsyncContext;Ljakarta/servlet/ServletRequest;Ljakarta/servlet/ServletResponse;Ljava/lang/Throwable;)V") => Op::Async(asynchronous::Operation::Event(true, Some(4))),
            (AsyncEvent, "getAsyncContext", "()Ljakarta/servlet/AsyncContext;") => Op::Field(0),
            (AsyncEvent, "getSuppliedRequest", "()Ljakarta/servlet/ServletRequest;") => Op::Field(1),
            (AsyncEvent, "getSuppliedResponse", "()Ljakarta/servlet/ServletResponse;") => Op::Field(2),
            (AsyncEvent, "getThrowable", "()Ljava/lang/Throwable;") => Op::Field(3),
            (Dispatcher, "forward" | "include", SERVICE) => Op::Abstract,
            (DispatcherImpl, "forward", SERVICE) => Op::Dispatch(dispatch::Operation::Call(abi::DISPATCH_FORWARD)),
            (DispatcherImpl, "include", SERVICE) => Op::Dispatch(dispatch::Operation::Call(abi::DISPATCH_INCLUDE)),
            (DispatcherType, "values", "()[Ljakarta/servlet/DispatcherType;") => Op::Dispatch(dispatch::Operation::Values),
            (DispatcherType, "valueOf", "(Ljava/lang/String;)Ljakarta/servlet/DispatcherType;") => Op::Dispatch(dispatch::Operation::ValueOf),
            (MappingMatch, "values", "()[Ljakarta/servlet/http/MappingMatch;") => Op::Dispatch(dispatch::Operation::Values),
            (MappingMatch, "valueOf", "(Ljava/lang/String;)Ljakarta/servlet/http/MappingMatch;") => Op::Dispatch(dispatch::Operation::ValueOf),
            (HttpRequest | RequestImpl, "getHttpServletMapping", "()Ljakarta/servlet/http/HttpServletMapping;") => Op::Dispatch(dispatch::Operation::Mapping),
            (Mapping, "getPattern" | "getMatchValue" | "getServletName", GET_STRING) => Op::Abstract,
            (Mapping, "getMappingMatch", "()Ljakarta/servlet/http/MappingMatch;") => Op::Abstract,
            (MappingImpl, "getPattern", GET_STRING) => Op::Field(0),
            (MappingImpl, "getMatchValue", GET_STRING) => Op::Field(1),
            (MappingImpl, "getServletName", GET_STRING) => Op::Field(2),
            (MappingImpl, "getMappingMatch", "()Ljakarta/servlet/http/MappingMatch;") => Op::Field(3),
            (RequestWrapper, "<init>" | "setRequest", SET_REQUEST) => Op::SetWrapped,
            (ResponseWrapper, "<init>" | "setResponse", SET_RESPONSE) => Op::SetWrapped,
            (HttpRequestWrapper, "<init>", "(Ljakarta/servlet/http/HttpServletRequest;)V") => Op::SetWrapped,
            (HttpResponseWrapper, "<init>", "(Ljakarta/servlet/http/HttpServletResponse;)V") => Op::SetWrapped,
            (RequestWrapper, "getRequest", "()Ljakarta/servlet/ServletRequest;") => Op::GetWrapped,
            (ResponseWrapper, "getResponse", "()Ljakarta/servlet/ServletResponse;") => Op::GetWrapped,
            (Http, "service", SERVICE) => Op::Service,
            (DefaultServlet, "service", SERVICE) => Op::StaticService,
            (Http, "service", HTTP_SERVICE) => Op::HttpService,
            (Http, "doHead", HTTP_SERVICE) => Op::Head,
            (
                Http,
                "doGet" | "doPost" | "doPut" | "doDelete" | "doOptions" | "doTrace",
                HTTP_SERVICE,
            ) => Op::MethodNotAllowed,
            (Request | RequestImpl, "getParameter", QUERY_STRING) => Op::Parameters(parameters::Method::Get(abi::servlet_parameters::FIRST)),
            (Request | RequestImpl, "getParameterValues", "(Ljava/lang/String;)[Ljava/lang/String;") => Op::Parameters(parameters::Method::Get(abi::servlet_parameters::VALUES)),
            (Request | RequestImpl, "getParameterNames", ENUMERATION) => Op::Parameters(parameters::Method::Get(abi::servlet_parameters::NAMES)),
            (Request | RequestImpl, "getParameterMap", "()Ljava/util/Map;") => Op::Parameters(parameters::Method::Get(abi::servlet_parameters::MAP)),
            (Request | RequestImpl, "getCharacterEncoding", GET_STRING) => Op::Text(abi::SERVLET_REQUEST_ENCODING, false),
            (Request | RequestImpl, "getContentType", GET_STRING) => Op::Text(abi::SERVLET_REQUEST_CONTENT_TYPE, false),
            (Request | RequestImpl, "setCharacterEncoding", SET_STRING) => Op::Parameters(parameters::Method::SetEncoding(false)),
            (Request, "setCharacterEncoding", "(Ljava/nio/charset/Charset;)V") => Op::Parameters(parameters::Method::DefaultCharset),
            (RequestImpl, "setCharacterEncoding", "(Ljava/nio/charset/Charset;)V") => Op::Parameters(parameters::Method::SetEncoding(true)),
            (Request | RequestImpl, "getInputStream", "()Ljakarta/servlet/ServletInputStream;") => {
                Op::GetInput
            },
            (Request | RequestImpl | Context | ContextImpl | Session | SessionImpl, "getAttribute", "(Ljava/lang/String;)Ljava/lang/Object;") => {
                Op::Attribute(attributes::Operation::Get)
            },
            (Request | RequestImpl | Context | ContextImpl | Session | SessionImpl, "setAttribute", "(Ljava/lang/String;Ljava/lang/Object;)V") => {
                Op::Attribute(attributes::Operation::Set)
            },
            (Request | RequestImpl | Context | ContextImpl | Session | SessionImpl, "removeAttribute", SET_STRING) => Op::Attribute(attributes::Operation::Remove),
            (Request | RequestImpl | Context | ContextImpl | Session | SessionImpl, "getAttributeNames", ENUMERATION) => Op::Attribute(attributes::Operation::Names),
            (Session | SessionImpl, "getServletContext", CONTEXT) => Op::Field(abi::SESSION_CONTEXT_FIELD),
            (Session | SessionImpl, "getValue", "(Ljava/lang/String;)Ljava/lang/Object;") => Op::Attribute(attributes::Operation::Get),
            (Session | SessionImpl, "putValue", "(Ljava/lang/String;Ljava/lang/Object;)V") => Op::Attribute(attributes::Operation::Set),
            (Session | SessionImpl, "removeValue", SET_STRING) => Op::Attribute(attributes::Operation::Remove),
            (Session | SessionImpl, "getValueNames", "()[Ljava/lang/String;") => Op::Attribute(attributes::Operation::NamesArray),
            (Session | SessionImpl, "getId", GET_STRING) => Op::Session(sessions::Operation::Id),
            (Session, "getAccessor", SESSION_ACCESSOR) => Op::Null,
            (SessionImpl, "getAccessor", SESSION_ACCESSOR) => Op::Session(sessions::Operation::Accessor),
            (SessionAccessor, "access", SESSION_CONSUMER) => Op::Abstract,
            (SessionAccessorImpl, "access", SESSION_CONSUMER) => Op::Session(sessions::Operation::Access),
            (Session | SessionImpl, "getCreationTime", "()J") => Op::Session(sessions::Operation::State(abi::SESSION_CREATED)),
            (Session | SessionImpl, "getLastAccessedTime", "()J") => Op::Session(sessions::Operation::State(abi::SESSION_ACCESSED)),
            (Session | SessionImpl, "getMaxInactiveInterval", "()I") => Op::Session(sessions::Operation::State(abi::SESSION_INTERVAL)),
            (Session | SessionImpl, "setMaxInactiveInterval", "(I)V") => Op::Session(sessions::Operation::State(abi::SESSION_SET_INTERVAL)),
            (Session | SessionImpl, "isNew", "()Z") => Op::Session(sessions::Operation::State(abi::SESSION_NEW)),
            (Session | SessionImpl, "invalidate", "()V") => Op::Session(sessions::Operation::State(abi::SESSION_INVALIDATE)),
            (HttpRequest | RequestImpl, "getSession", "()Ljakarta/servlet/http/HttpSession;" | "(Z)Ljakarta/servlet/http/HttpSession;") => Op::Session(sessions::Operation::Get),
            (HttpRequest | RequestImpl, "getPart", "(Ljava/lang/String;)Ljakarta/servlet/http/Part;") => Op::Multipart(multipart::Method::Get(true)),
            (HttpRequest | RequestImpl, "getParts", "()Ljava/util/Collection;") => Op::Multipart(multipart::Method::Get(false)),
            (Part | PartImpl, "getName", GET_STRING) => Op::Multipart(multipart::Method::Text(abi::servlet_multipart::NAME)),
            (Part | PartImpl, "getSubmittedFileName", GET_STRING) => Op::Multipart(multipart::Method::Text(abi::servlet_multipart::FILENAME)),
            (Part | PartImpl, "getContentType", GET_STRING) => Op::Multipart(multipart::Method::Text(abi::servlet_multipart::CONTENT_TYPE)),
            (Part | PartImpl, "getHeader", QUERY_STRING) => Op::Multipart(multipart::Method::Text(abi::servlet_multipart::HEADER)),
            (Part | PartImpl, "getHeaders", "(Ljava/lang/String;)Ljava/util/Collection;") => Op::Multipart(multipart::Method::Text(abi::servlet_multipart::HEADERS)),
            (Part | PartImpl, "getHeaderNames", "()Ljava/util/Collection;") => Op::Multipart(multipart::Method::Text(abi::servlet_multipart::HEADER_NAMES)),
            (Part | PartImpl, "getSize", "()J") => Op::Multipart(multipart::Method::Action(abi::servlet_multipart::SIZE)),
            (Part | PartImpl, "delete", "()V") => Op::Multipart(multipart::Method::Action(abi::servlet_multipart::DELETE)),
            (Part | PartImpl, "write", SET_STRING) => Op::Multipart(multipart::Method::Action(abi::servlet_multipart::WRITE)),
            (Part | PartImpl, "getInputStream", "()Ljava/io/InputStream;") => Op::Multipart(multipart::Method::Action(abi::servlet_multipart::OPEN)),
            (PartInput, "read", "()I") => Op::Multipart(multipart::Method::Read { array: false, range: false }),
            (PartInput, "read", "([B)I" | "([BII)I") => Op::Multipart(multipart::Method::Read { array: true, range: descriptor == "([BII)I" }),
            (PartInput, "available", "()I") => Op::Multipart(multipart::Method::Available),
            (PartInput, "close", "()V") => Op::Multipart(multipart::Method::Close),
            (HttpRequest | RequestImpl, "getRequestedSessionId", GET_STRING) => Op::Session(sessions::Operation::Text(abi::SESSION_REQUESTED_ID)),
            (HttpRequest | RequestImpl, "changeSessionId", GET_STRING) => Op::Session(sessions::Operation::Text(abi::SESSION_ROTATE_ID)),
            (HttpRequest | RequestImpl, "isRequestedSessionIdValid", "()Z") => Op::Session(sessions::Operation::State(abi::SESSION_REQUESTED_VALID)),
            (HttpRequest | RequestImpl, "isRequestedSessionIdFromCookie", "()Z") => Op::Session(sessions::Operation::State(abi::SESSION_REQUESTED_COOKIE)),
            (HttpRequest | RequestImpl, "isRequestedSessionIdFromURL" | "isRequestedSessionIdFromUrl", "()Z") => Op::Session(sessions::Operation::State(abi::SESSION_REQUESTED_URL)),
            (InputImpl, "read", "()I") => Op::ReadBody {
                array: false,
                range: false,
                fill: false,
            },
            (InputImpl, "read", "([B)I") => Op::ReadBody {
                array: true,
                range: false,
                fill: false,
            },
            (InputImpl, "read" | "readNBytes", "([BII)I") => Op::ReadBody {
                array: true,
                range: true,
                fill: name == "readNBytes",
            },
            (InputImpl, "readAllBytes", "()[B") => Op::ReadAll(false),
            (Input | InputImpl, "read", "(Ljava/nio/ByteBuffer;)I") => Op::ReadByteBuffer,
            (Input, "<init>", "()V") => Op::Noop,
            (Input | InputImpl, "setReadListener", "(Ljakarta/servlet/ReadListener;)V") => Op::ReadListener,
            (ReadListener, "onDataAvailable" | "onAllDataRead", "()V") => Op::Abstract,
            (ReadListener, "onError", "(Ljava/lang/Throwable;)V") => Op::Abstract,
            (InputImpl, "readNBytes", "(I)[B") => Op::ReadAll(true),
            (InputImpl, "available", "()I") => Op::BodyState(abi::SERVLET_BODY_AVAILABLE),
            (Input | InputImpl, "isFinished", "()Z") => Op::BodyState(abi::SERVLET_BODY_FINISHED),
            (Input | InputImpl, "isReady", "()Z") => Op::BodyReady,
            (InputImpl, "close", "()V") => Op::BodyState(abi::SERVLET_BODY_CLOSE),
            (HttpRequest | RequestImpl, "getHeader", QUERY_STRING) => {
                Op::Text(abi::SERVLET_HEADER_VALUE, true)
            },
            (HttpRequest, "isTrailerFieldsReady", "()Z") => Op::RequestTrailers(trailers::Operation::DefaultReady),
            (HttpRequest, "getTrailerFields", "()Ljava/util/Map;") => Op::RequestTrailers(trailers::Operation::DefaultMap),
            (RequestImpl, "isTrailerFieldsReady", "()Z") => Op::BodyState(abi::SERVLET_BODY_TRAILERS_READY),
            (RequestImpl, "getTrailerFields", "()Ljava/util/Map;") => Op::RequestTrailers(trailers::Operation::Read),
            (HttpRequest | RequestImpl, "getMethod", GET_STRING) => {
                Op::Text(abi::SERVLET_METHOD, false)
            },
            (HttpRequest | RequestImpl, "getRequestURI", GET_STRING) => {
                Op::Text(abi::SERVLET_URI, false)
            },
            (HttpRequest | RequestImpl, "getQueryString", GET_STRING) => {
                Op::Text(abi::SERVLET_QUERY, false)
            },
            (HttpRequest | RequestImpl, "getServletPath", GET_STRING) => {
                Op::Text(abi::SERVLET_PATH, false)
            },
            (HttpRequest | RequestImpl, "getPathInfo", GET_STRING) => {
                Op::Text(abi::SERVLET_PATH_INFO, false)
            },
            (HttpRequest | RequestImpl, "getContextPath", GET_STRING) => {
                Op::Text(abi::SERVLET_CONTEXT, false)
            },
            (Response | ResponseImpl, "getWriter", "()Ljava/io/PrintWriter;") => Op::GetWriter,
            (Response | ResponseImpl, "getOutputStream", "()Ljakarta/servlet/ServletOutputStream;") => Op::GetOutputStream,
            (Response | ResponseImpl, "getContentType", GET_STRING) => Op::Text(abi::SERVLET_CONTENT_TYPE, false),
            (Response | ResponseImpl, "getCharacterEncoding", GET_STRING) => Op::Text(abi::SERVLET_RESPONSE_ENCODING, false),
            (Response | ResponseImpl, "setContentLength", "(I)V") => Op::ResponseOutput(abi::SERVLET_OUTPUT_LENGTH),
            (Response | ResponseImpl, "setContentLengthLong", "(J)V") => Op::ResponseOutput(abi::SERVLET_OUTPUT_LENGTH),
            (Response | ResponseImpl, "resetBuffer", "()V") => Op::ResponseOutput(abi::SERVLET_OUTPUT_RESET_BUFFER),
            (Response | ResponseImpl, "reset", "()V") => Op::ResponseOutput(abi::SERVLET_OUTPUT_RESET),
            (Response | ResponseImpl, "getBufferSize", "()I") => Op::ResponseOutput(abi::SERVLET_OUTPUT_GET_BUFFER_SIZE),
            (Response | ResponseImpl, "setBufferSize", "(I)V") => Op::ResponseOutput(abi::SERVLET_OUTPUT_SET_BUFFER_SIZE),
            (Response | ResponseImpl, "setContentType", SET_STRING) => Op::Header(2),
            (Response | ResponseImpl, "setCharacterEncoding", SET_STRING) => Op::Header(3),
            (Response | ResponseImpl, "isCommitted", "()Z") => Op::IsCommitted,
            (Response | ResponseImpl, "flushBuffer", "()V") => Op::Flush,
            (HttpResponse | ResponseImpl, "setHeader", SET_HEADER) => Op::Header(0),
            (HttpResponse | ResponseImpl, "addHeader", SET_HEADER) => Op::Header(1),
            (HttpResponse | ResponseImpl, "setStatus", "(I)V") => Op::Status(false),
            (HttpResponse | ResponseImpl, "getStatus", "()I") => Op::Status(true),
            (HttpResponse | ResponseImpl, "sendError", "(I)V" | "(ILjava/lang/String;)V") => Op::SendError(descriptor != "(I)V"),
            (HttpResponse | ResponseImpl, "encodeURL" | "encodeRedirectURL" | "encodeUrl" | "encodeRedirectUrl", QUERY_STRING) => Op::Session(sessions::Operation::EncodeUrl),
            (HttpResponse | ResponseImpl, "sendRedirect", "(Ljava/lang/String;IZ)V") => Op::Redirect,
            (HttpResponse, "sendRedirect", SET_STRING | "(Ljava/lang/String;I)V" | "(Ljava/lang/String;Z)V") => Op::RedirectDefault {
                status: descriptor == "(Ljava/lang/String;I)V",
                clear: descriptor == "(Ljava/lang/String;Z)V",
            },
    }

    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(output::Method::operation_signatures(class))
            .chain(
                class
                    .wrapped_api()
                    .into_iter()
                    .flat_map(Self::operation_signatures),
            )
    }

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        let operation = if let Some(operation) = Self::operation(class, name, descriptor) {
            operation
        } else if let Some(method) = output::Method::find(class, name, descriptor) {
            Op::OutputStream(method)
        } else {
            let api = class.wrapped_api()?;
            Self::operation(api, name, descriptor)?;
            Op::Delegate(api)
        };
        let abstract_api = matches!(
            class,
            Servlet
                | Config
                | Context
                | Request
                | HttpRequest
                | AsyncContext
                | Part
                | Session
                | Response
                | HttpResponse
                | Input
        ) && !matches!(
            operation,
            Op::Null
                | Op::RedirectDefault { .. }
                | Op::ReadByteBuffer
                | Op::RequestTrailers(_)
                | Op::Parameters(parameters::Method::DefaultCharset)
        ) && !(class == Input && name == "<init>");
        let flags = if matches!(class, DispatcherType | MappingMatch) {
            PUBLIC | STATIC
        } else if abstract_api
            || matches!(
                operation,
                Op::Abstract | Op::OutputStream(output::Method::Abstract)
            )
        {
            PUBLIC | ABSTRACT
        } else if class == Http
            && (name.starts_with("do") || name == "service" && descriptor == HTTP_SERVICE)
        {
            PROTECTED
        } else if matches!(class, Input | Output) && name == "<init>" {
            PROTECTED
        } else {
            PUBLIC
        };
        let operation = if flags & ABSTRACT != 0 {
            Op::Abstract
        } else {
            operation
        };
        Some(Self { operation, flags })
    }
}
