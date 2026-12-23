//! JVM types for the archive runtime's HTTP client and its supporting APIs.

mod aggregate;
pub(super) mod authentication;
pub(super) mod cookie_manager;
mod cookie_store;
mod cookie_value;
mod cookies;
mod datagram_packet;
mod datagram_socket;
mod unix_address;
mod emit;
pub(super) mod executor;
mod file;
mod flow;
pub(super) mod handled;
mod headers;
mod incoming;
pub(super) mod inet_address;
mod iterable;
pub(super) mod lifecycle;
mod network_interface;
mod optional;
pub(super) mod proxy;
mod push;
mod request_builder;
mod request_snapshot;
mod request_value;
mod response;
mod stream_publisher;
pub(super) mod upload;
pub(super) mod uri;
pub(super) mod websocket;

pub(super) use headers::factory::new_collection;
pub(super) use emit::{
    EXCHANGE_FAILURES, connect_timeout, exchange_failure, protocol_failure, request_timeout,
};

use wasm_encoder::{RefType, ValType};

use crate::java::classfile::{
    ABSTRACT, BRIDGE, ENUM, FINAL, INTERFACE, PRIVATE, PROTECTED, PUBLIC, STATIC, SYNCHRONIZED,
    SYNTHETIC, VARARGS,
};
use crate::wasm::archive_runtime::{HTTP_BYTES, HTTP_DISCARD, HTTP_TEXT, http_layout};

use super::exceptions::{Builtin, PAYLOAD};
use super::resource::StreamMethod;
use cookies::{GET as COOKIE_GET, PUT as COOKIE_PUT};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Class {
    Uri,
    UriSyntax,
    Duration,
    Optional,
    Timeout,
    ConnectTimeout,
    Client,
    ClientImpl,
    ClientBuilder,
    ClientBuilderImpl,
    ExecutorContext,
    ExecutorAwaiter,
    ExecutorStart,
    ExecutorCompletion,
    CacheRequest,
    CacheResponse,
    SecureCacheResponse,
    ResponseCache,
    Idn,
    CookieHandler,
    Proxy,
    ProxyType,
    ProxySelector,
    FixedProxySelector,
    DefaultProxySelector,
    Authenticator,
    RequestorType,
    PasswordAuthentication,
    UrlHandlerProvider,
    Resolver,
    LookupPolicy,
    ResolverProvider,
    ResolverConfig,
    BuiltinResolver,
    ResolverConfigImpl,
    DatagramPacket,
    DatagramSocket,
    MulticastSocket,
    UnixAddress,
    InetAddress,
    Inet4Address,
    Inet6Address,
    NetworkInterface,
    InterfaceAddress,
    CookieManager,
    CookiePolicy,
    CookiePolicyImpl,
    CookieStore,
    MemoryCookieStore,
    HttpCookie,
    Redirect,
    Request,
    RequestImpl,
    ImmutableRequest,
    RequestBuilder,
    RequestBuilderImpl,
    Publisher,
    Publishers,
    BytePublisher,
    StringPublisher,
    EmptyPublisher,
    ByteSubscription,
    StreamPublisher,
    StreamSubscription,
    AggregatePublisher,
    AggregateSubscription,
    FilePublisher,
    FileSubscription,
    IterablePublisher,
    IterableSubscription,
    FlowAdapter,
    Flow,
    FlowPublisher,
    FlowSubscriber,
    FlowSubscription,
    FlowProcessor,
    UploadSubscriber,
    ResponsePublisher,
    ResponseSubscription,
    PublishingSubscriber,
    PublishingHandler,
    PublishedBody,
    PublishedSubscription,
    Upload,
    Handler,
    Handlers,
    BodySubscriber,
    BodySubscribers,
    PushPromiseHandler,
    PushMap,
    PushAcceptor,
    ResponseInfo,
    ResponseInfoImpl,
    Version,
    ForwardingHandler,
    ReplacementHandler,
    ForwardingSubscriber,
    ForwardingFinisher,
    ReplacementSubscriber,
    MappingSubscriber,
    BufferingHandler,
    BufferingSubscriber,
    BufferingSubscription,
    LimitingHandler,
    LimitingSubscriber,
    BufferedHandler,
    CharsetHandler,
    CollectingSubscriber,
    ByteConsumerHandler,
    ByteConsumerSubscriber,
    ResponseFileHandler,
    DownloadFileHandler,
    ResponseFileSubscriber,
    IncomingStream,
    SubscriberInputStream,
    InputStreamHandler,
    LineHandler,
    LineSubscriber,
    LineIterator,
    LineAdapterHandler,
    LineAdapter,
    LineAdapterSubscription,
    Response,
    ResponseImpl,
    Headers,
    HeaderMap,
    HeaderKeySet,
    HeaderEntrySet,
    WebSocket,
    WebSocketImpl,
    WebSocketBuilder,
    WebSocketBuilderImpl,
    WebSocketListener,
    WebSocketHandshake,
    WebSocketFuture,
    WebSocketSendFuture,
    WebSocketFrameCompletion,
}

impl Class {
    pub fn name(self) -> &'static str {
        match self {
            Self::Uri => "java/net/URI",
            Self::UriSyntax => "java/net/URISyntaxException",
            Self::Duration => "java/time/Duration",
            Self::Optional => "java/util/Optional",
            Self::Timeout => "java/net/http/HttpTimeoutException",
            Self::ConnectTimeout => "java/net/http/HttpConnectTimeoutException",
            Self::Client => "java/net/http/HttpClient",
            Self::ClientImpl => "jdk/internal/net/http/HttpClientFacade",
            Self::ClientBuilder => "java/net/http/HttpClient$Builder",
            Self::ClientBuilderImpl => "jdk/internal/net/http/HttpClientBuilderImpl",
            Self::ExecutorContext => "javawc/internal/HttpExecutorContext",
            Self::ExecutorAwaiter => "javawc/internal/HttpExecutorAwaiter",
            Self::ExecutorStart => "javawc/internal/HttpExecutorStart",
            Self::ExecutorCompletion => "javawc/internal/HttpExecutorCompletion",
            Self::CacheRequest => "java/net/CacheRequest",
            Self::CacheResponse => "java/net/CacheResponse",
            Self::SecureCacheResponse => "java/net/SecureCacheResponse",
            Self::ResponseCache => "java/net/ResponseCache",
            Self::Idn => "java/net/IDN",
            Self::CookieHandler => "java/net/CookieHandler",
            Self::Proxy => "java/net/Proxy",
            Self::ProxyType => "java/net/Proxy$Type",
            Self::ProxySelector => "java/net/ProxySelector",
            Self::FixedProxySelector => "java/net/ProxySelector$StaticProxySelector",
            Self::DefaultProxySelector => "sun/net/spi/DefaultProxySelector",
            Self::Authenticator => "java/net/Authenticator",
            Self::RequestorType => "java/net/Authenticator$RequestorType",
            Self::PasswordAuthentication => "java/net/PasswordAuthentication",
            Self::UrlHandlerProvider => "java/net/spi/URLStreamHandlerProvider",
            Self::Resolver => "java/net/spi/InetAddressResolver",
            Self::LookupPolicy => "java/net/spi/InetAddressResolver$LookupPolicy",
            Self::ResolverProvider => "java/net/spi/InetAddressResolverProvider",
            Self::ResolverConfig => "java/net/spi/InetAddressResolverProvider$Configuration",
            Self::BuiltinResolver => "javawc/internal/BuiltinResolver",
            Self::ResolverConfigImpl => "javawc/internal/ResolverConfig",
            Self::DatagramSocket => "java/net/DatagramSocket",
            Self::MulticastSocket => "java/net/MulticastSocket",
            Self::DatagramPacket => "java/net/DatagramPacket",
            Self::UnixAddress => "java/net/UnixDomainSocketAddress",
            Self::InetAddress => "java/net/InetAddress",
            Self::Inet4Address => "java/net/Inet4Address",
            Self::Inet6Address => "java/net/Inet6Address",
            Self::NetworkInterface => "java/net/NetworkInterface",
            Self::InterfaceAddress => "java/net/InterfaceAddress",
            Self::CookieManager => "java/net/CookieManager",
            Self::CookiePolicy => "java/net/CookiePolicy",
            Self::CookiePolicyImpl => "javawc/internal/CookiePolicy",
            Self::CookieStore => "java/net/CookieStore",
            Self::MemoryCookieStore => "java/net/InMemoryCookieStore",
            Self::HttpCookie => "java/net/HttpCookie",
            Self::Redirect => "java/net/http/HttpClient$Redirect",
            Self::Request => "java/net/http/HttpRequest",
            Self::RequestImpl => "jdk/internal/net/http/HttpRequestImpl",
            Self::ImmutableRequest => "jdk/internal/net/http/ImmutableHttpRequest",
            Self::RequestBuilder => "java/net/http/HttpRequest$Builder",
            Self::RequestBuilderImpl => "jdk/internal/net/http/HttpRequestBuilderImpl",
            Self::Publisher => "java/net/http/HttpRequest$BodyPublisher",
            Self::Publishers => "java/net/http/HttpRequest$BodyPublishers",
            Self::BytePublisher => "jdk/internal/net/http/RequestPublishers$ByteArrayPublisher",
            Self::StringPublisher => "jdk/internal/net/http/RequestPublishers$StringPublisher",
            Self::EmptyPublisher => "jdk/internal/net/http/RequestPublishers$EmptyPublisher",
            Self::ByteSubscription => "javawc/internal/HttpByteSubscription",
            Self::StreamPublisher => "jdk/internal/net/http/RequestPublishers$InputStreamPublisher",
            Self::StreamSubscription => "javawc/internal/HttpStreamSubscription",
            Self::AggregatePublisher => {
                "jdk/internal/net/http/RequestPublishers$AggregatePublisher"
            }
            Self::AggregateSubscription => {
                "jdk/internal/net/http/RequestPublishers$AggregateSubscription"
            }
            Self::FilePublisher => "jdk/internal/net/http/RequestPublishers$FilePublisher",
            Self::FileSubscription => "javawc/internal/HttpFileSubscription",
            Self::IterablePublisher => "jdk/internal/net/http/RequestPublishers$IterablePublisher",
            Self::IterableSubscription => "javawc/internal/HttpIterableSubscription",
            Self::FlowAdapter => "jdk/internal/net/http/RequestPublishers$PublisherAdapter",
            Self::Flow => "java/util/concurrent/Flow",
            Self::FlowPublisher => "java/util/concurrent/Flow$Publisher",
            Self::FlowSubscriber => "java/util/concurrent/Flow$Subscriber",
            Self::FlowSubscription => "java/util/concurrent/Flow$Subscription",
            Self::FlowProcessor => "java/util/concurrent/Flow$Processor",
            Self::UploadSubscriber => "javawc/internal/HttpUploadSubscriber",
            Self::ResponsePublisher => "javawc/internal/HttpResponsePublisher",
            Self::ResponseSubscription => "javawc/internal/HttpResponseSubscription",
            Self::PublishingSubscriber => {
                "jdk/internal/net/http/ResponseSubscribers$PublishingBodySubscriber"
            }
            Self::PublishingHandler => "javawc/internal/HttpPublishingHandler",
            Self::PublishedBody => "javawc/internal/HttpPublishedBody",
            Self::PublishedSubscription => {
                "jdk/internal/net/http/ResponseSubscribers$PublishingBodySubscriber$SubscriptionRef"
            }
            Self::Upload => "javawc/internal/HttpUpload",
            Self::Handler => "java/net/http/HttpResponse$BodyHandler",
            Self::Handlers => "java/net/http/HttpResponse$BodyHandlers",
            Self::BodySubscriber => "java/net/http/HttpResponse$BodySubscriber",
            Self::BodySubscribers => "java/net/http/HttpResponse$BodySubscribers",
            Self::PushAcceptor => "javawc/internal/HttpPushAcceptor",
            Self::PushMap => {
                "jdk/internal/net/http/ResponseBodyHandlers$PushPromisesHandlerWithMap"
            }
            Self::PushPromiseHandler => "java/net/http/HttpResponse$PushPromiseHandler",
            Self::ResponseInfo => "java/net/http/HttpResponse$ResponseInfo",
            Self::ResponseInfoImpl => "jdk/internal/net/http/ResponseInfoImpl",
            Self::Version => "java/net/http/HttpClient$Version",
            Self::ForwardingHandler => "javawc/internal/HttpForwardingHandler",
            Self::ReplacementHandler => "javawc/internal/HttpReplacementHandler",
            Self::ForwardingSubscriber => "javawc/internal/HttpForwardingSubscriber",
            Self::ForwardingFinisher => "javawc/internal/HttpForwardingFinisher",
            Self::ReplacementSubscriber => "javawc/internal/HttpReplacementSubscriber",
            Self::MappingSubscriber => {
                "jdk/internal/net/http/ResponseSubscribers$MappingSubscriber"
            }
            Self::BufferingHandler => "javawc/internal/HttpBufferingHandler",
            Self::BufferingSubscriber => "jdk/internal/net/http/BufferingSubscriber",
            Self::BufferingSubscription => {
                "jdk/internal/net/http/BufferingSubscriber$DownstreamSubscription"
            }
            Self::LimitingHandler => "javawc/internal/HttpLimitingHandler",
            Self::LimitingSubscriber => "jdk/internal/net/http/LimitingSubscriber",
            Self::BufferedHandler => "javawc/internal/HttpBufferedHandler",
            Self::CharsetHandler => "javawc/internal/HttpCharsetHandler",
            Self::CollectingSubscriber => "javawc/internal/HttpCollectingSubscriber",
            Self::ByteConsumerHandler => "javawc/internal/HttpByteConsumerHandler",
            Self::ByteConsumerSubscriber => {
                "jdk/internal/net/http/ResponseSubscribers$ConsumerSubscriber"
            }
            Self::ResponseFileHandler => {
                "jdk/internal/net/http/ResponseBodyHandlers$PathBodyHandler"
            }
            Self::DownloadFileHandler => {
                "jdk/internal/net/http/ResponseBodyHandlers$FileDownloadBodyHandler"
            }
            Self::ResponseFileSubscriber => {
                "jdk/internal/net/http/ResponseSubscribers$PathSubscriber"
            }
            Self::IncomingStream => "javawc/internal/HttpIncomingStream",
            Self::SubscriberInputStream => {
                "jdk/internal/net/http/ResponseSubscribers$HttpResponseInputStream"
            }
            Self::InputStreamHandler => "javawc/internal/HttpInputStreamHandler",
            Self::LineHandler => "javawc/internal/HttpLineHandler",
            Self::LineSubscriber => "javawc/internal/HttpLineSubscriber",
            Self::LineIterator => "javawc/internal/HttpLineIterator",
            Self::LineAdapterHandler => "javawc/internal/HttpLineAdapterHandler",
            Self::LineAdapter => "jdk/internal/net/http/LineSubscriberAdapter",
            Self::LineAdapterSubscription => {
                "jdk/internal/net/http/LineSubscriberAdapter$LineSubscription"
            }
            Self::Response => "java/net/http/HttpResponse",
            Self::ResponseImpl => "jdk/internal/net/http/HttpResponseImpl",
            Self::Headers => "java/net/http/HttpHeaders",
            Self::HeaderMap => "javawc/internal/HttpHeaderMap",
            Self::HeaderKeySet => "javawc/internal/HttpHeaderKeySet",
            Self::HeaderEntrySet => "javawc/internal/HttpHeaderEntrySet",
            Self::WebSocket => "java/net/http/WebSocket",
            Self::WebSocketImpl => "javawc/internal/HttpWebSocket",
            Self::WebSocketBuilder => "java/net/http/WebSocket$Builder",
            Self::WebSocketBuilderImpl => "javawc/internal/HttpWebSocketBuilder",
            Self::WebSocketListener => "java/net/http/WebSocket$Listener",
            Self::WebSocketHandshake => "java/net/http/WebSocketHandshakeException",
            Self::WebSocketFuture => "javawc/internal/HttpWebSocketFuture",
            Self::WebSocketSendFuture => "javawc/internal/HttpWebSocketSendFuture",
            Self::WebSocketFrameCompletion => "javawc/internal/HttpWebSocketFrameCompletion",
        }
    }

    pub const ALL: &'static [Self] = &[
        Self::Uri,
        Self::UriSyntax,
        Self::Duration,
        Self::Optional,
        Self::Timeout,
        Self::ConnectTimeout,
        Self::Client,
        Self::ClientImpl,
        Self::ClientBuilder,
        Self::ClientBuilderImpl,
        Self::ExecutorContext,
        Self::ExecutorAwaiter,
        Self::ExecutorStart,
        Self::ExecutorCompletion,
        Self::CacheRequest,
        Self::CacheResponse,
        Self::SecureCacheResponse,
        Self::ResponseCache,
        Self::Idn,
        Self::CookieHandler,
        Self::Proxy,
        Self::ProxyType,
        Self::ProxySelector,
        Self::FixedProxySelector,
        Self::DefaultProxySelector,
        Self::Authenticator,
        Self::RequestorType,
        Self::PasswordAuthentication,
        Self::UrlHandlerProvider,
        Self::Resolver,
        Self::LookupPolicy,
        Self::ResolverProvider,
        Self::ResolverConfig,
        Self::BuiltinResolver,
        Self::ResolverConfigImpl,
        Self::DatagramSocket,
        Self::MulticastSocket,
        Self::DatagramPacket,
        Self::UnixAddress,
        Self::InetAddress,
        Self::Inet4Address,
        Self::Inet6Address,
        Self::NetworkInterface,
        Self::InterfaceAddress,
        Self::CookieManager,
        Self::CookiePolicy,
        Self::CookiePolicyImpl,
        Self::CookieStore,
        Self::MemoryCookieStore,
        Self::HttpCookie,
        Self::Redirect,
        Self::Request,
        Self::RequestImpl,
        Self::ImmutableRequest,
        Self::RequestBuilder,
        Self::RequestBuilderImpl,
        Self::Publisher,
        Self::Publishers,
        Self::BytePublisher,
        Self::StringPublisher,
        Self::EmptyPublisher,
        Self::ByteSubscription,
        Self::StreamPublisher,
        Self::StreamSubscription,
        Self::AggregatePublisher,
        Self::AggregateSubscription,
        Self::FilePublisher,
        Self::FileSubscription,
        Self::IterablePublisher,
        Self::IterableSubscription,
        Self::FlowAdapter,
        Self::Flow,
        Self::FlowPublisher,
        Self::FlowSubscriber,
        Self::FlowSubscription,
        Self::FlowProcessor,
        Self::UploadSubscriber,
        Self::ResponsePublisher,
        Self::ResponseSubscription,
        Self::PublishingSubscriber,
        Self::PublishingHandler,
        Self::PublishedBody,
        Self::PublishedSubscription,
        Self::Upload,
        Self::Handler,
        Self::Handlers,
        Self::BodySubscriber,
        Self::BodySubscribers,
        Self::PushPromiseHandler,
        Self::PushMap,
        Self::PushAcceptor,
        Self::ResponseInfo,
        Self::ResponseInfoImpl,
        Self::Version,
        Self::ForwardingHandler,
        Self::ReplacementHandler,
        Self::ForwardingSubscriber,
        Self::ForwardingFinisher,
        Self::ReplacementSubscriber,
        Self::MappingSubscriber,
        Self::BufferingHandler,
        Self::BufferingSubscriber,
        Self::BufferingSubscription,
        Self::LimitingHandler,
        Self::LimitingSubscriber,
        Self::BufferedHandler,
        Self::CharsetHandler,
        Self::CollectingSubscriber,
        Self::ByteConsumerHandler,
        Self::ByteConsumerSubscriber,
        Self::ResponseFileHandler,
        Self::DownloadFileHandler,
        Self::ResponseFileSubscriber,
        Self::IncomingStream,
        Self::SubscriberInputStream,
        Self::InputStreamHandler,
        Self::LineHandler,
        Self::LineSubscriber,
        Self::LineIterator,
        Self::LineAdapterHandler,
        Self::LineAdapter,
        Self::LineAdapterSubscription,
        Self::Response,
        Self::ResponseImpl,
        Self::Headers,
        Self::HeaderMap,
        Self::HeaderKeySet,
        Self::HeaderEntrySet,
        Self::WebSocket,
        Self::WebSocketImpl,
        Self::WebSocketBuilder,
        Self::WebSocketBuilderImpl,
        Self::WebSocketListener,
        Self::WebSocketHandshake,
        Self::WebSocketFuture,
        Self::WebSocketSendFuture,
        Self::WebSocketFrameCompletion,
    ];

    pub fn parent(self) -> Builtin {
        match self {
            Self::MulticastSocket => Builtin::Http(Self::DatagramSocket),
            Self::UnixAddress => Builtin::Crypto(super::crypto::Class::SocketAddress),
            Self::ClientImpl => Builtin::Http(Self::Client),
            Self::StringPublisher => Builtin::Http(Self::BytePublisher),
            Self::Inet4Address | Self::Inet6Address => Builtin::Http(Self::InetAddress),
            Self::SecureCacheResponse => Builtin::Http(Self::CacheResponse),
            Self::CookieManager => Builtin::Http(Self::CookieHandler),
            Self::Redirect | Self::Version | Self::ProxyType | Self::RequestorType => Builtin::Enum,
            Self::FixedProxySelector | Self::DefaultProxySelector => {
                Builtin::Http(Self::ProxySelector)
            }
            Self::RequestImpl | Self::ImmutableRequest => Builtin::Http(Self::Request),
            Self::Timeout => Builtin::IOException,
            Self::WebSocketHandshake => Builtin::IOException,
            Self::WebSocketFuture | Self::WebSocketSendFuture => {
                Builtin::Concurrent(super::concurrent::Class::Completable)
            }
            Self::UriSyntax => Builtin::Exception,
            Self::ConnectTimeout => Builtin::Http(Self::Timeout),
            Self::IncomingStream | Self::SubscriberInputStream => Builtin::InputStream,
            Self::HeaderMap => Builtin::Collections(super::collections::Class::AbstractMap),
            Self::HeaderKeySet | Self::HeaderEntrySet => {
                Builtin::Collections(super::collections::Class::AbstractSet)
            }
            _ => Builtin::Object,
        }
    }

    pub fn interfaces(self, release: u16) -> &'static [Builtin] {
        use Builtin::Http;
        match self {
            Self::DatagramSocket => &[Builtin::Closeable],
            Self::PushAcceptor => &[Builtin::Sam(super::sam::FUNCTION)],
            Self::PushMap => &[Http(Self::PushPromiseHandler)],
            Self::Client if release >= 21 => &[Builtin::AutoCloseable],
            Self::Uri => &[Builtin::Sam(super::sam::COMPARABLE), Builtin::Serializable],
            Self::UrlHandlerProvider => &[Builtin::UrlStreamHandlerFactory],
            Self::BuiltinResolver => &[Http(Self::Resolver)],
            Self::ResolverConfigImpl => &[Http(Self::ResolverConfig)],
            Self::InetAddress => &[Builtin::Serializable],
            Self::Duration => &[
                Builtin::Temporal(super::temporal::Class::Amount),
                Builtin::Sam(super::sam::COMPARABLE),
                Builtin::Serializable,
            ],
            Self::HttpCookie => &[Builtin::Cloneable],
            Self::CookiePolicyImpl => &[Http(Self::CookiePolicy)],
            Self::MemoryCookieStore => &[Http(Self::CookieStore)],
            Self::ClientBuilderImpl => &[Http(Self::ClientBuilder)],
            Self::ExecutorContext => &[Http(Self::ExecutorAwaiter)],
            Self::ExecutorStart | Self::ExecutorCompletion => &[Builtin::Sam(super::sam::RUNNABLE)],
            Self::RequestBuilderImpl => &[Http(Self::RequestBuilder)],
            Self::Publisher => &[Http(Self::FlowPublisher)],
            Self::BytePublisher
            | Self::EmptyPublisher
            | Self::StreamPublisher
            | Self::AggregatePublisher
            | Self::FilePublisher
            | Self::IterablePublisher
            | Self::FlowAdapter => &[Http(Self::Publisher)],
            Self::FlowProcessor => &[Http(Self::FlowSubscriber), Http(Self::FlowPublisher)],
            Self::AggregateSubscription => {
                &[Http(Self::FlowSubscription), Http(Self::FlowSubscriber)]
            }
            Self::UploadSubscriber => &[Http(Self::FlowSubscriber)],
            Self::ResponsePublisher | Self::PublishedBody => &[Http(Self::FlowPublisher)],
            Self::ResponseSubscription | Self::PublishedSubscription => {
                &[Http(Self::FlowSubscription)]
            }
            Self::ByteSubscription
            | Self::StreamSubscription
            | Self::FileSubscription
            | Self::IterableSubscription
            | Self::BufferingSubscription
            | Self::LineAdapterSubscription => &[Http(Self::FlowSubscription)],
            Self::BufferedHandler
            | Self::ByteConsumerHandler
            | Self::BufferingHandler
            | Self::InputStreamHandler
            | Self::LineHandler
            | Self::LineAdapterHandler
            | Self::CharsetHandler
            | Self::ResponseFileHandler
            | Self::LimitingHandler
            | Self::DownloadFileHandler => &[Http(Self::Handler)],
            Self::ForwardingHandler | Self::ReplacementHandler | Self::PublishingHandler => {
                &[Http(Self::Handler)]
            }
            Self::ResponseInfoImpl => &[Http(Self::ResponseInfo)],
            Self::BodySubscriber => &[Http(Self::FlowSubscriber)],
            Self::ForwardingFinisher => &[Builtin::Sam(super::sam::RUNNABLE)],
            Self::ForwardingSubscriber
            | Self::ReplacementSubscriber
            | Self::MappingSubscriber
            | Self::PublishingSubscriber
            | Self::SubscriberInputStream
            | Self::LineSubscriber
            | Self::LineAdapter
            | Self::BufferingSubscriber
            | Self::LimitingSubscriber
            | Self::CollectingSubscriber
            | Self::ByteConsumerSubscriber
            | Self::ResponseFileSubscriber => &[Http(Self::BodySubscriber)],
            Self::LineIterator => &[
                Builtin::Collections(super::collections::Class::Iterator),
                Builtin::Sam(super::sam::RUNNABLE),
            ],
            Self::ResponseImpl => &[Http(Self::Response)],
            Self::WebSocketImpl => &[Http(Self::WebSocket)],
            Self::WebSocketBuilderImpl => &[Http(Self::WebSocketBuilder)],
            Self::WebSocketFrameCompletion => &[Builtin::Sam(super::sam::BI_CONSUMER)],
            _ => &[],
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Self::Resolver | Self::ResolverConfig => PUBLIC | ABSTRACT | INTERFACE,
            Self::ResolverProvider | Self::UrlHandlerProvider => PUBLIC | ABSTRACT,
            Self::ClientBuilder
            | Self::ExecutorAwaiter
            | Self::CookiePolicy
            | Self::CookieStore
            | Self::RequestBuilder
            | Self::Publisher
            | Self::FlowPublisher
            | Self::FlowSubscriber
            | Self::FlowSubscription
            | Self::FlowProcessor
            | Self::Handler
            | Self::BodySubscriber
            | Self::PushPromiseHandler
            | Self::ResponseInfo
            | Self::Response
            | Self::WebSocket
            | Self::WebSocketBuilder
            | Self::WebSocketListener => PUBLIC | ABSTRACT | INTERFACE,
            Self::Client
            | Self::Request
            | Self::CacheRequest
            | Self::CacheResponse
            | Self::SecureCacheResponse
            | Self::ResponseCache
            | Self::CookieHandler
            | Self::ProxySelector
            | Self::Authenticator => PUBLIC | ABSTRACT,
            Self::DatagramSocket | Self::MulticastSocket => PUBLIC,
            Self::CookieManager | Self::Proxy | Self::DefaultProxySelector => PUBLIC,
            Self::Publishers | Self::Handlers | Self::BodySubscribers => PUBLIC,
            Self::ImmutableRequest => FINAL,
            Self::ResponseImpl | Self::ResponseInfoImpl => 0,
            Self::ClientBuilderImpl | Self::RequestImpl | Self::RequestBuilderImpl => PUBLIC,
            Self::BytePublisher | Self::StringPublisher | Self::EmptyPublisher => PUBLIC,
            Self::Redirect | Self::Version | Self::ProxyType | Self::RequestorType => {
                PUBLIC | FINAL | ENUM
            }
            Self::Timeout | Self::ConnectTimeout | Self::UriSyntax | Self::InetAddress => PUBLIC,
            _ => PUBLIC | FINAL,
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Self::LookupPolicy => &[ValType::I32],
            Self::WebSocketImpl => websocket::SOCKET_FIELDS,
            Self::WebSocketBuilderImpl => websocket::BUILDER_FIELDS,
            Self::WebSocketFuture => websocket::FUTURE_FIELDS,
            Self::WebSocketSendFuture => websocket::frames::SEND_FIELDS,
            Self::WebSocketFrameCompletion => websocket::frames::COMPLETION_FIELDS,
            Self::WebSocketHandshake => &[PAYLOAD],
            Self::HttpCookie => cookie_value::FIELDS,
            Self::PushAcceptor => &[
                ValType::Ref(wasm_encoder::RefType::EXTERNREF),
                PAYLOAD,
                PAYLOAD,
            ],
            Self::CookieManager | Self::PushMap => &[PAYLOAD; 2],
            Self::Proxy => &[PAYLOAD; 2],
            Self::Authenticator => &[
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::Ref(RefType::EXTERNREF),
            ],
            Self::PasswordAuthentication => &[PAYLOAD; 2],
            Self::FixedProxySelector => &[PAYLOAD],
            Self::CookiePolicyImpl => &[ValType::I32],
            Self::MemoryCookieStore => cookie_store::FIELDS,
            Self::Uri => &[PAYLOAD, PAYLOAD],
            Self::UnixAddress => &[PAYLOAD],
            Self::DatagramSocket => datagram_socket::FIELDS,
            Self::MulticastSocket => &[],
            Self::DatagramPacket => datagram_packet::FIELDS,
            Self::InetAddress => &[PAYLOAD, PAYLOAD, ValType::I32, PAYLOAD],
            Self::Inet6Address => &[PAYLOAD, ValType::I32],
            Self::NetworkInterface => network_interface::FIELDS,
            Self::InterfaceAddress => network_interface::BINDING_FIELDS,
            Self::Optional => &[PAYLOAD],
            Self::Headers | Self::HeaderMap | Self::HeaderKeySet | Self::HeaderEntrySet => {
                &[PAYLOAD; 2]
            }
            Self::UriSyntax => &[PAYLOAD, ValType::I32],
            Self::ClientBuilderImpl => &[
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
            ],
            Self::ExecutorContext => &[PAYLOAD],
            Self::ExecutorStart => &[ValType::Ref(RefType::EXTERNREF)],
            Self::ExecutorCompletion => &[PAYLOAD, PAYLOAD, ValType::I32],
            Self::Duration => &[ValType::I64, ValType::I32],
            Self::BytePublisher | Self::EmptyPublisher => &[PAYLOAD, ValType::I32, ValType::I32],
            Self::ByteSubscription => &[PAYLOAD, PAYLOAD, ValType::I32, ValType::I32, ValType::I32],
            Self::StreamPublisher => &[PAYLOAD],
            Self::StreamSubscription => stream_publisher::SUBSCRIPTION_FIELDS,
            Self::AggregatePublisher => &[PAYLOAD],
            Self::AggregateSubscription => aggregate::SUBSCRIPTION_FIELDS,
            Self::FilePublisher => &[PAYLOAD, ValType::I64],
            Self::FileSubscription => &[PAYLOAD, ValType::Ref(RefType::EXTERNREF)],
            Self::IterablePublisher => &[PAYLOAD, ValType::I64],
            Self::IterableSubscription => &[
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I64,
                ValType::I32,
                PAYLOAD,
            ],
            Self::FlowAdapter => &[PAYLOAD, ValType::I64],
            Self::UploadSubscriber => &[ValType::Ref(RefType::EXTERNREF), PAYLOAD, ValType::I32],
            Self::Upload => &[PAYLOAD; 2],
            Self::ClientImpl => &[
                PAYLOAD,
                ValType::I32,
                PAYLOAD,
                ValType::Ref(RefType::EXTERNREF),
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
            ],
            Self::ImmutableRequest | Self::RequestImpl => &[
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
                PAYLOAD,
            ],
            Self::RequestBuilderImpl => &[
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I32,
            ],
            Self::BufferedHandler => &[ValType::I32],
            Self::CharsetHandler => &[PAYLOAD],
            Self::CollectingSubscriber => &[PAYLOAD; 4],
            Self::ByteConsumerHandler => &[PAYLOAD],
            Self::ByteConsumerSubscriber => &[PAYLOAD; 3],
            Self::ResponseFileHandler | Self::DownloadFileHandler => &[PAYLOAD; 2],
            Self::ResponseFileSubscriber => {
                &[PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32]
            }
            Self::ResponseInfoImpl => &[ValType::I32, PAYLOAD, ValType::I32],
            Self::ForwardingHandler => &[PAYLOAD; 2],
            Self::ReplacementSubscriber => &[PAYLOAD, PAYLOAD, ValType::I32],
            Self::ReplacementHandler => &[PAYLOAD],
            Self::ForwardingSubscriber => &[PAYLOAD; 4],
            Self::ForwardingFinisher => &[PAYLOAD],
            Self::MappingSubscriber => &[PAYLOAD; 2],
            Self::PublishingSubscriber => &[PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32],
            Self::PublishedBody | Self::PublishedSubscription => &[PAYLOAD],
            Self::LineSubscriber => &[PAYLOAD; 2],
            Self::LineIterator => &[PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32],
            Self::LineAdapterHandler => &[PAYLOAD; 3],
            Self::LineAdapter => handled::LINE_ADAPTER_FIELDS,
            Self::LineAdapterSubscription => &[PAYLOAD],
            Self::SubscriberInputStream => &[
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
            ],
            Self::BufferingHandler => &[PAYLOAD, ValType::I32],
            Self::BufferingSubscriber => handled::BUFFERING_FIELDS,
            Self::BufferingSubscription => &[PAYLOAD],
            Self::LimitingHandler => &[PAYLOAD, ValType::I64],
            Self::LimitingSubscriber => {
                &[PAYLOAD, ValType::I64, PAYLOAD, ValType::I32, ValType::I64]
            }
            Self::IncomingStream | Self::ResponsePublisher | Self::ResponseSubscription => {
                &[ValType::Ref(RefType::EXTERNREF)]
            }
            Self::ResponseImpl => &[
                ValType::I32,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                PAYLOAD,
                ValType::I32,
                ValType::I64,
            ],
            _ => &[],
        }
    }
}

const CLIENT: &str = "()Ljava/net/http/HttpClient;";
const CLIENT_BUILDER: &str = "()Ljava/net/http/HttpClient$Builder;";
const CLIENT_TIMEOUT: &str = "(Ljava/time/Duration;)Ljava/net/http/HttpClient$Builder;";
const CLIENT_REDIRECT: &str =
    "(Ljava/net/http/HttpClient$Redirect;)Ljava/net/http/HttpClient$Builder;";
pub(super) const REDIRECT_CONSTANTS: [&str; 3] = ["NEVER", "ALWAYS", "NORMAL"];
pub(super) const VERSIONS: &[&str] = &["HTTP_1_1", "HTTP_2"];
const REQUEST: &str = "()Ljava/net/http/HttpRequest;";
const REQUEST_SNAPSHOT: &str = "(Ljava/net/http/HttpRequest;)Ljava/net/http/HttpRequest;";
const REQUEST_BUILDER: &str = "()Ljava/net/http/HttpRequest$Builder;";
const REQUEST_URI: &str = "(Ljava/net/URI;)Ljava/net/http/HttpRequest$Builder;";
const REQUEST_TIMEOUT: &str = "(Ljava/time/Duration;)Ljava/net/http/HttpRequest$Builder;";
const REQUEST_DATA: &str =
    "(Ljava/net/http/HttpRequest$BodyPublisher;)Ljava/net/http/HttpRequest$Builder;";
const REQUEST_METHOD: &str = "(Ljava/lang/String;Ljava/net/http/HttpRequest$BodyPublisher;)Ljava/net/http/HttpRequest$Builder;";
const REQUEST_HEADER: &str =
    "(Ljava/lang/String;Ljava/lang/String;)Ljava/net/http/HttpRequest$Builder;";
const SEND: &str = "(Ljava/net/http/HttpRequest;Ljava/net/http/HttpResponse$BodyHandler;)Ljava/net/http/HttpResponse;";
const SEND_ASYNC: &str = "(Ljava/net/http/HttpRequest;Ljava/net/http/HttpResponse$BodyHandler;)Ljava/util/concurrent/CompletableFuture;";
const SEND_MANAGED: &str = "sendManaged";
const STRING: &str = "()Ljava/lang/String;";
const OBJECT: &str = "()Ljava/lang/Object;";
const URI: &str = "()Ljava/net/URI;";
const OPTIONAL: &str = "()Ljava/util/Optional;";
const HEADERS: &str = "()Ljava/net/http/HttpHeaders;";
const HANDLER: &str = "()Ljava/net/http/HttpResponse$BodyHandler;";

#[derive(Clone, Copy)]
pub(super) enum Operation {
    Uri(uri::Method),
    DurationUnit,
    DurationValue(super::instant::Method),
    DurationGet,
    DurationUnits,
    DurationPositive,
    DurationWith(bool),
    DurationShift(i64, bool),
    DurationAdjust(bool),
    DurationFrom,
    DurationTruncate,
    DurationParse,
    DurationArithmetic(i32),
    DurationNegate(bool),
    DurationAdd(bool),
    DurationOf(i64),
    DurationAdjusted,
    DurationBetween,
    DurationWhole(i64),
    DurationTotal(i64),
    DurationSubsecond(i64),
    DurationPart(i64, i64),
    DurationText,
    DurationSign(bool),
    OptionalPresent(bool),
    OptionalGet,
    OptionalOrElse,
    OptionalStream,
    OptionalEmpty,
    OptionalCreate { nullable: bool },
    OptionalMap,
    Optional(optional::Method),
    ClientBuilder,
    WebSocket(websocket::Method),
    ClientExecutor,
    SetClientExecutor,
    SetClientLocalAddress,
    SetClientPriority,
    DatagramSocket(datagram_socket::Method),
    DatagramPacket(datagram_packet::Method),
    UnixAddress(unix_address::Method),
    InetAddress(inet_address::Method),
    NetworkInterface(network_interface::Method),
    ExecutorRun(bool),
    ExecutorAwait,
    PushFactory,
    PushApply,
    AcceptPush,
    SendWithPush,
    SendManaged,
    SetClientProxy,
    ProxyMethod(proxy::Method),
    SetClientAuthenticator,
    Authentication(authentication::Method),
    SetClientCookieHandler,
    PublicConstructor,
    CacheDefault(bool),
    CacheSession,
    Idn(bool, bool),
    CookieValue(cookie_value::Method),
    CookieManager(cookie_manager::Method),
    CookieStore(cookie_store::Method),
    ClientTimeout,
    ClientBuild,
    ClientRedirect,
    ClientTlsContext,
    ClientTlsParameters,
    SetClientTls(bool),
    ClientVersion,
    SetVersion(u32),
    RedirectValues,
    RedirectValueOf,
    Shutdown(Option<i32>),
    Terminated,
    AwaitTermination,
    DefaultLifecycle(lifecycle::DefaultMethod),
    Send { asynchronous: bool },
    RequestBuilder { has_uri: bool },
    ProtectedConstructor,
    RequestSnapshot,
    RequestEquals,
    RequestHash,
    RequestText,
    RequestFrom,
    RequestExpectContinue,
    SetExpectContinue,
    RequestUri,
    RequestTimeout,
    RequestHeader { replace: bool },
    RequestHeaderPairs,
    DefaultHead,
    RequestMethod(Option<&'static str>, bool),
    RequestBuild,
    RequestCopy,
    RequestHeaders,
    RequestOptional(u32),
    NullableField(u32),
    RequestVersion,
    Handler(i32),
    Incoming(StreamMethod),
    File(file::Method),
    Iterable(iterable::Method),
    PublisherEmpty,
    PublisherString { charset: bool },
    PublisherBytes { range: bool },
    PublisherStream,
    StreamPublisherFlow(stream_publisher::Method),
    Aggregate(aggregate::Method),
    Flow(flow::Method),
    PublisherResponse(response::Method),
    Handled(handled::Method),
    PublisherLength,
    ResponseText,
    ResponseUri,
    ResponsePrevious,
    ResponseConnectionLabel,
    ResponseSession,
    Headers(headers::Method),
    Field(u32),
    Abstract,
}

pub(super) struct Method {
    pub(crate) operation: Operation,
    pub(crate) flags: u16,
}

use Class::*;
use Operation as Op;

impl Method {
    pub fn signatures(class: Class) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operation_signatures(class)
            .chain(uri::Method::operation_signatures(class))
            .chain(flow::Method::operation_signatures(class))
            .chain(file::Method::operation_signatures(class))
            .chain(stream_publisher::Method::operation_signatures(class))
            .chain(aggregate::Method::operation_signatures(class))
            .chain(cookie_value::Method::operation_signatures(class))
            .chain(cookie_manager::Method::operation_signatures(class))
            .chain(cookie_store::Method::operation_signatures(class))
            .chain(proxy::Method::operation_signatures(class))
            .chain(authentication::Method::operation_signatures(class))
            .chain(unix_address::Method::operation_signatures(class))
            .chain(datagram_socket::Method::operation_signatures(class))
            .chain(datagram_packet::Method::operation_signatures(class))
            .chain(inet_address::Method::operation_signatures(class))
            .chain(network_interface::Method::operation_signatures(class))
            .chain(iterable::Method::operation_signatures(class))
            .chain(response::Method::operation_signatures(class))
            .chain(websocket::Method::operation_signatures(class))
            .chain(handled::Method::signatures(class))
            .chain(headers::Method::signatures(class))
    }
    pub fn since(&self) -> u16 {
        match self.operation {
            Op::Shutdown(_) | Op::Terminated | Op::AwaitTermination | Op::DefaultLifecycle(_) => 21,
            Op::SetClientLocalAddress => 19,
            Op::ResponseConnectionLabel => 25,
            Op::DurationPositive => 18,
            Op::DurationTruncate => 9,
            Op::CacheSession => 12,
            Op::UnixAddress(_) => 16,
            Op::DatagramSocket(method) => method.since(),
            Op::InetAddress(method) => method.since(),
            Op::NetworkInterface(method) => method.since(),
            Op::Incoming(method) => method.since(),
            Op::DurationArithmetic(crate::wasm::archive_runtime::instant::DURATION_RATIO)
            | Op::DurationPart(..)
            | Op::DurationTotal(1)
            | Op::OptionalStream => 9,
            Op::Optional(method) => method.since(),
            Op::OptionalPresent(false) => 11,
            Op::RequestFrom => 16,
            Op::DefaultHead | Op::RequestMethod(Some("HEAD"), _) => 18,
            Op::Aggregate(_) => 16,
            Op::Handled(method) => method.since(),
            Op::ProxyMethod(method) => method.since(),
            Op::Authentication(method) => method.since(),
            _ => 8,
        }
    }

    runtime_methods! {
        class, name, descriptor => Operation;
            (Uri, "toString", STRING) => Op::Field(0),
            (Duration, "from", "(Ljava/time/temporal/TemporalAmount;)Ljava/time/Duration;") => Op::DurationFrom,
            (Duration, "get", "(Ljava/time/temporal/TemporalUnit;)J") => Op::DurationGet,
            (Duration, "getUnits", "()Ljava/util/List;") => Op::DurationUnits,
            (Duration, "isPositive", "()Z") => Op::DurationPositive,
            (Duration, "withSeconds", "(J)Ljava/time/Duration;") => Op::DurationWith(false),
            (Duration, "withNanos", "(I)Ljava/time/Duration;") => Op::DurationWith(true),
            (Duration, "plus" | "minus", "(JLjava/time/temporal/TemporalUnit;)Ljava/time/Duration;") => Op::DurationShift(0, name == "minus"),
            (Duration, "plusDays" | "minusDays", "(J)Ljava/time/Duration;") => Op::DurationShift(86_400, name.starts_with("minus")),
            (Duration, "plusHours" | "minusHours", "(J)Ljava/time/Duration;") => Op::DurationShift(3_600, name.starts_with("minus")),
            (Duration, "plusMinutes" | "minusMinutes", "(J)Ljava/time/Duration;") => Op::DurationShift(60, name.starts_with("minus")),
            (Duration, "plusSeconds" | "minusSeconds", "(J)Ljava/time/Duration;") => Op::DurationShift(1, name.starts_with("minus")),
            (Duration, "plusMillis" | "minusMillis", "(J)Ljava/time/Duration;") => Op::DurationShift(-1_000, name.starts_with("minus")),
            (Duration, "plusNanos" | "minusNanos", "(J)Ljava/time/Duration;") => Op::DurationShift(-1_000_000_000, name.starts_with("minus")),
            (Duration, "addTo" | "subtractFrom", "(Ljava/time/temporal/Temporal;)Ljava/time/temporal/Temporal;") => Op::DurationAdjust(name == "subtractFrom"),
            (Duration, "truncatedTo", "(Ljava/time/temporal/TemporalUnit;)Ljava/time/Duration;") => Op::DurationTruncate,
            (Duration, "equals", "(Ljava/lang/Object;)Z") => Op::DurationValue(super::instant::Method::Equals),
            (Duration, "hashCode", "()I") => Op::DurationValue(super::instant::Method::Hash),
            (Duration, "compareTo", "(Ljava/time/Duration;)I") => Op::DurationValue(super::instant::Method::Compare(false)),
            (Duration, "compareTo", "(Ljava/lang/Object;)I") => Op::DurationValue(super::instant::Method::Compare(true)),
            (Duration, "of", "(JLjava/time/temporal/TemporalUnit;)Ljava/time/Duration;") => Op::DurationUnit,
            (Duration, "parse", "(Ljava/lang/CharSequence;)Ljava/time/Duration;") => Op::DurationParse,
            (Duration, "negated" | "abs", "()Ljava/time/Duration;") => Op::DurationNegate(name=="abs"),
            (Duration, "plus" | "minus", "(Ljava/time/Duration;)Ljava/time/Duration;") => Op::DurationAdd(name=="minus"),
            (Duration, "multipliedBy", "(J)Ljava/time/Duration;") => Op::DurationArithmetic(crate::wasm::archive_runtime::instant::DURATION_MULTIPLY),
            (Duration, "dividedBy", "(J)Ljava/time/Duration;") => Op::DurationArithmetic(crate::wasm::archive_runtime::instant::DURATION_DIVIDE),
            (Duration, "dividedBy", "(Ljava/time/Duration;)J") => Op::DurationArithmetic(crate::wasm::archive_runtime::instant::DURATION_RATIO),
            (Duration, "between", "(Ljava/time/temporal/Temporal;Ljava/time/temporal/Temporal;)Ljava/time/Duration;") => Op::DurationBetween,
            (Duration, "ofDays", "(J)Ljava/time/Duration;") => Op::DurationWhole(86_400),
            (Duration, "ofHours", "(J)Ljava/time/Duration;") => Op::DurationWhole(3_600),
            (Duration, "ofMinutes", "(J)Ljava/time/Duration;") => Op::DurationWhole(60),
            (Duration, "ofSeconds", "(J)Ljava/time/Duration;") => Op::DurationOf(1),
            (Duration, "ofSeconds", "(JJ)Ljava/time/Duration;") => Op::DurationAdjusted,
            (Duration, "ofMillis", "(J)Ljava/time/Duration;") => Op::DurationOf(1_000),
            (Duration, "ofNanos", "(J)Ljava/time/Duration;") => Op::DurationOf(1_000_000_000),
            (Duration, "getSeconds", "()J") => Op::Field(0),
            (Duration, "getNano", "()I") => Op::Field(1),
            (Duration, "toDays", "()J") => Op::DurationTotal(86_400),
            (Duration, "toHours", "()J") => Op::DurationTotal(3_600),
            (Duration, "toMinutes", "()J") => Op::DurationTotal(60),
            (Duration, "toSeconds", "()J") => Op::DurationTotal(1),
            (Duration, "toMillis", "()J") => Op::DurationSubsecond(1_000),
            (Duration, "toNanos", "()J") => Op::DurationSubsecond(1_000_000_000),
            (Duration, "toDaysPart", "()J") => Op::DurationPart(86_400, 0),
            (Duration, "toHoursPart", "()I") => Op::DurationPart(3_600, 24),
            (Duration, "toMinutesPart", "()I") => Op::DurationPart(60, 60),
            (Duration, "toSecondsPart", "()I") => Op::DurationPart(1, 60),
            (Duration, "toMillisPart", "()I") => Op::DurationPart(0, 1_000_000),
            (Duration, "toNanosPart", "()I") => Op::DurationPart(0, 1),
            (Duration, "toString", "()Ljava/lang/String;") => Op::DurationText,
            (Duration, "isNegative" | "isZero", "()Z") => Op::DurationSign(name == "isNegative"),
            (Optional, "empty", OPTIONAL) => Op::OptionalEmpty,
            (Optional, "of", "(Ljava/lang/Object;)Ljava/util/Optional;") => Op::OptionalCreate { nullable: false },
            (Optional, "ofNullable", "(Ljava/lang/Object;)Ljava/util/Optional;") => Op::OptionalCreate { nullable: true },
            (Optional, "map", "(Ljava/util/function/Function;)Ljava/util/Optional;") => Op::OptionalMap,
            (Optional, "get", OBJECT) => Op::OptionalGet,
            (Optional, "stream", "()Ljava/util/stream/Stream;") => Op::OptionalStream,
            (Optional, "orElse", "(Ljava/lang/Object;)Ljava/lang/Object;") => Op::OptionalOrElse,
            (Optional, "isPresent", "()Z") => Op::OptionalPresent(true),
            (Optional, "isEmpty", "()Z") => Op::OptionalPresent(false),
            (Optional, "filter", "(Ljava/util/function/Predicate;)Ljava/util/Optional;") => Op::Optional(optional::Method::Filter),
            (Optional, "flatMap", "(Ljava/util/function/Function;)Ljava/util/Optional;") => Op::Optional(optional::Method::FlatMap),
            (Optional, "or", "(Ljava/util/function/Supplier;)Ljava/util/Optional;") => Op::Optional(optional::Method::Or),
            (Optional, "orElseGet", "(Ljava/util/function/Supplier;)Ljava/lang/Object;") => Op::Optional(optional::Method::Supplier(false)),
            (Optional, "orElseThrow", "(Ljava/util/function/Supplier;)Ljava/lang/Object;") => Op::Optional(optional::Method::Supplier(true)),
            (Optional, "orElseThrow", OBJECT) => Op::Optional(optional::Method::ThrowEmpty),
            (Optional, "ifPresent", "(Ljava/util/function/Consumer;)V") => Op::Optional(optional::Method::Present(false)),
            (Optional, "ifPresentOrElse", "(Ljava/util/function/Consumer;Ljava/lang/Runnable;)V") => Op::Optional(optional::Method::Present(true)),
            (Optional, "equals", "(Ljava/lang/Object;)Z") => Op::Optional(optional::Method::Equals),
            (Optional, "hashCode", "()I") => Op::Optional(optional::Method::Hash),
            (Optional, "toString", STRING) => Op::Optional(optional::Method::Text),
            (Client, "newHttpClient", CLIENT) => Op::ClientBuild,
            (Client, "newBuilder", CLIENT_BUILDER) => Op::ClientBuilder,
            (Client | Request | ResolverProvider | UrlHandlerProvider, "<init>", "()V") => Op::ProtectedConstructor,
            (Client | ClientImpl, "send", SEND) => Op::Send { asynchronous: false },
            (Client | ClientImpl, "sendAsync", SEND_ASYNC) => Op::Send { asynchronous: true },
            (Client | ClientImpl, "sendAsync", "(Ljava/net/http/HttpRequest;Ljava/net/http/HttpResponse$BodyHandler;Ljava/net/http/HttpResponse$PushPromiseHandler;)Ljava/util/concurrent/CompletableFuture;") => Op::SendWithPush,
            (PushPromiseHandler, "applyPushPromise", "(Ljava/net/http/HttpRequest;Ljava/net/http/HttpRequest;Ljava/util/function/Function;)V") => Op::Abstract,
            (PushPromiseHandler, "of", "(Ljava/util/function/Function;Ljava/util/concurrent/ConcurrentMap;)Ljava/net/http/HttpResponse$PushPromiseHandler;") => Op::PushFactory,
            (PushAcceptor, "apply", "(Ljava/lang/Object;)Ljava/lang/Object;") => Op::AcceptPush,
            (PushMap, "applyPushPromise", "(Ljava/net/http/HttpRequest;Ljava/net/http/HttpRequest;Ljava/util/function/Function;)V") => Op::PushApply,
            (ClientImpl, "sendManaged", SEND_ASYNC) => Op::SendManaged,
            (Client | ClientImpl, "connectTimeout", OPTIONAL) => Op::NullableField(http_layout::CLIENT_CONNECT_TIMEOUT),
            (Client | ClientImpl, "cookieHandler", OPTIONAL) => Op::NullableField(http_layout::CLIENT_COOKIE_HANDLER),
            (Client | ClientImpl, "proxy", OPTIONAL) => Op::NullableField(http_layout::CLIENT_PROXY_SELECTOR),
            (Client | ClientImpl, "executor", OPTIONAL) => Op::ClientExecutor,
            (Client | ClientImpl, "authenticator", OPTIONAL) => Op::NullableField(http_layout::CLIENT_AUTHENTICATOR),
            (Client | ClientImpl, "followRedirects", "()Ljava/net/http/HttpClient$Redirect;") => Op::Field(2),
            (Client | ClientImpl, "sslContext", "()Ljavax/net/ssl/SSLContext;") => Op::ClientTlsContext,
            (Client | ClientImpl, "sslParameters", "()Ljavax/net/ssl/SSLParameters;") => Op::ClientTlsParameters,
            (Client | ClientImpl, "version", "()Ljava/net/http/HttpClient$Version;") => Op::ClientVersion,
            (ClientBuilder | ClientBuilderImpl, "connectTimeout", CLIENT_TIMEOUT) => {
                Op::ClientTimeout
            },
            (ClientBuilder | ClientBuilderImpl, "build", CLIENT) => Op::ClientBuild,
            (ClientBuilder | ClientBuilderImpl, "cookieHandler", "(Ljava/net/CookieHandler;)Ljava/net/http/HttpClient$Builder;") => Op::SetClientCookieHandler,
            (ClientBuilder | ClientBuilderImpl, "proxy", "(Ljava/net/ProxySelector;)Ljava/net/http/HttpClient$Builder;") => Op::SetClientProxy,
            (ClientBuilder | ClientBuilderImpl, "executor", "(Ljava/util/concurrent/Executor;)Ljava/net/http/HttpClient$Builder;") => Op::SetClientExecutor,
            (ClientBuilder | ClientBuilderImpl, "localAddress", "(Ljava/net/InetAddress;)Ljava/net/http/HttpClient$Builder;") => Op::SetClientLocalAddress,
            (ClientBuilder | ClientBuilderImpl, "priority", "(I)Ljava/net/http/HttpClient$Builder;") => Op::SetClientPriority,
            (ExecutorStart, "run", "()V") => Op::ExecutorRun(true),
            (ExecutorCompletion, "run", "()V") => Op::ExecutorRun(false),
            (ExecutorAwaiter | ExecutorContext, "await", "(Ljava/util/concurrent/CompletableFuture;J)V") => Op::ExecutorAwait,
            (ClientBuilder | ClientBuilderImpl, "authenticator", "(Ljava/net/Authenticator;)Ljava/net/http/HttpClient$Builder;") => Op::SetClientAuthenticator,
            (CookieHandler | CacheRequest | CacheResponse | SecureCacheResponse | ResponseCache, "<init>", "()V") => Op::PublicConstructor,
            (CacheRequest, "getBody", "()Ljava/io/OutputStream;") => Op::Abstract,
            (CacheRequest, "abort", "()V") => Op::Abstract,
            (CacheResponse, "getHeaders", "()Ljava/util/Map;") => Op::Abstract,
            (CacheResponse, "getBody", "()Ljava/io/InputStream;") => Op::Abstract,
            (SecureCacheResponse, "getCipherSuite", STRING) => Op::Abstract,
            (SecureCacheResponse, "getLocalCertificateChain" | "getServerCertificateChain", "()Ljava/util/List;") => Op::Abstract,
            (SecureCacheResponse, "getPeerPrincipal" | "getLocalPrincipal", "()Ljava/security/Principal;") => Op::Abstract,
            (SecureCacheResponse, "getSSLSession", "()Ljava/util/Optional;") => Op::CacheSession,
            (ResponseCache, "getDefault", "()Ljava/net/ResponseCache;") => Op::CacheDefault(false),
            (ResponseCache, "setDefault", "(Ljava/net/ResponseCache;)V") => Op::CacheDefault(true),
            (ResponseCache, "get", "(Ljava/net/URI;Ljava/lang/String;Ljava/util/Map;)Ljava/net/CacheResponse;") => Op::Abstract,
            (ResponseCache, "put", "(Ljava/net/URI;Ljava/net/URLConnection;)Ljava/net/CacheRequest;") => Op::Abstract,
            (Idn, "toASCII" | "toUnicode", "(Ljava/lang/String;)Ljava/lang/String;") => Op::Idn(name=="toASCII", false),
            (Idn, "toASCII" | "toUnicode", "(Ljava/lang/String;I)Ljava/lang/String;") => Op::Idn(name=="toASCII", true),
            (CookieHandler, "get", COOKIE_GET) => Op::Abstract,
            (CookieHandler, "put", COOKIE_PUT) => Op::Abstract,
            (ClientBuilder | ClientBuilderImpl, "followRedirects", CLIENT_REDIRECT) => Op::ClientRedirect,
            (ClientBuilder | ClientBuilderImpl, "sslContext", "(Ljavax/net/ssl/SSLContext;)Ljava/net/http/HttpClient$Builder;") => Op::SetClientTls(false),
            (ClientBuilder | ClientBuilderImpl, "sslParameters", "(Ljavax/net/ssl/SSLParameters;)Ljava/net/http/HttpClient$Builder;") => Op::SetClientTls(true),
            (ClientBuilder | ClientBuilderImpl, "version", "(Ljava/net/http/HttpClient$Version;)Ljava/net/http/HttpClient$Builder;") => Op::SetVersion(4),
            (Redirect, "values", "()[Ljava/net/http/HttpClient$Redirect;") => Op::RedirectValues,
            (Redirect, "valueOf", "(Ljava/lang/String;)Ljava/net/http/HttpClient$Redirect;") => Op::RedirectValueOf,
            (Client, "shutdown", "()V") => Op::DefaultLifecycle(lifecycle::DefaultMethod::Shutdown),
            (Client, "close", "()V") => Op::DefaultLifecycle(lifecycle::DefaultMethod::Close),
            (Client, "shutdownNow", "()V") => Op::DefaultLifecycle(lifecycle::DefaultMethod::ShutdownNow),
            (Client, "isTerminated", "()Z") => Op::DefaultLifecycle(lifecycle::DefaultMethod::Terminated),
            (Client, "awaitTermination", "(Ljava/time/Duration;)Z") => Op::DefaultLifecycle(lifecycle::DefaultMethod::AwaitTermination),
            (ClientImpl, "shutdown", "()V") => Op::Shutdown(None),
            (ClientImpl, "close", "()V") => Op::Shutdown(Some(crate::wasm::archive_runtime::HTTP_TASKS_WAIT)),
            (ClientImpl, "shutdownNow", "()V") => Op::Shutdown(Some(crate::wasm::archive_runtime::HTTP_TASKS_CANCEL)),
            (ClientImpl, "isTerminated", "()Z") => Op::Terminated,
            (ClientImpl, "awaitTermination", "(Ljava/time/Duration;)Z") => Op::AwaitTermination,
            (Request, "newBuilder", REQUEST_BUILDER) => Op::RequestBuilder { has_uri: false },
            (Request, "newBuilder", REQUEST_URI) => Op::RequestBuilder { has_uri: true },
            (Request, "newBuilder", "(Ljava/net/http/HttpRequest;Ljava/util/function/BiPredicate;)Ljava/net/http/HttpRequest$Builder;") => Op::RequestFrom,
            (RequestImpl, "snapshotRequest", REQUEST_SNAPSHOT) => Op::RequestSnapshot,
            (Request | ImmutableRequest | RequestImpl, "expectContinue", "()Z") => Op::RequestExpectContinue,
            (Request, "equals", "(Ljava/lang/Object;)Z") => Op::RequestEquals,
            (Request, "hashCode", "()I") => Op::RequestHash,
            (ImmutableRequest | RequestImpl, "toString", STRING) => Op::RequestText,
            (Request | ImmutableRequest | RequestImpl, "uri", URI) => Op::Field(0),
            (Request | ImmutableRequest | RequestImpl, "method", STRING) => Op::Field(1),
            (Request | ImmutableRequest, "bodyPublisher", OPTIONAL) => Op::RequestOptional(2),
            (RequestImpl, "bodyPublisher", OPTIONAL) => Op::NullableField(http_layout::REQUEST_PUBLISHER),
            (Request | ImmutableRequest | RequestImpl, "headers", HEADERS) => Op::RequestHeaders,
            (Request | ImmutableRequest, "timeout", OPTIONAL) => Op::RequestOptional(4),
            (RequestImpl, "timeout", OPTIONAL) => Op::NullableField(http_layout::REQUEST_TIMEOUT),
            (Request | ImmutableRequest | RequestImpl, "version", OPTIONAL) => Op::RequestVersion,
            (RequestBuilder | RequestBuilderImpl, "uri", REQUEST_URI) => Op::RequestUri,
            (RequestBuilder | RequestBuilderImpl, "timeout", REQUEST_TIMEOUT) => Op::RequestTimeout,
            (RequestBuilder | RequestBuilderImpl, "version", "(Ljava/net/http/HttpClient$Version;)Ljava/net/http/HttpRequest$Builder;") => Op::SetVersion(crate::wasm::archive_runtime::http_layout::REQUEST_VERSION),
            (RequestBuilder | RequestBuilderImpl, "expectContinue", "(Z)Ljava/net/http/HttpRequest$Builder;") => Op::SetExpectContinue,
            (RequestBuilder | RequestBuilderImpl, "GET", REQUEST_BUILDER) => {
                Op::RequestMethod(Some("GET"), false)
            },
            (RequestBuilder | RequestBuilderImpl, "DELETE", REQUEST_BUILDER) => {
                Op::RequestMethod(Some("DELETE"), false)
            },
            (RequestBuilder, "HEAD", REQUEST_BUILDER) => Op::DefaultHead,
            (RequestBuilderImpl, "HEAD", REQUEST_BUILDER) => {
                Op::RequestMethod(Some("HEAD"), false)
            },
            (RequestBuilder | RequestBuilderImpl, "POST", REQUEST_DATA) => {
                Op::RequestMethod(Some("POST"), true)
            },
            (RequestBuilder | RequestBuilderImpl, "PUT", REQUEST_DATA) => {
                Op::RequestMethod(Some("PUT"), true)
            },
            (RequestBuilder | RequestBuilderImpl, "method", REQUEST_METHOD) => {
                Op::RequestMethod(None, true)
            },
            (RequestBuilder | RequestBuilderImpl, "header", REQUEST_HEADER) => {
                Op::RequestHeader { replace: false }
            },
            (RequestBuilder | RequestBuilderImpl, "headers", "([Ljava/lang/String;)Ljava/net/http/HttpRequest$Builder;") => Op::RequestHeaderPairs,
            (RequestBuilder | RequestBuilderImpl, "setHeader", REQUEST_HEADER) => {
                Op::RequestHeader { replace: true }
            },
            (RequestBuilder | RequestBuilderImpl, "build", REQUEST) => Op::RequestBuild,
            (RequestBuilder | RequestBuilderImpl, "copy", REQUEST_BUILDER) => Op::RequestCopy,
            (Handlers, "ofString", HANDLER) => Op::Handler(HTTP_TEXT),
            (Handlers, "ofByteArray", HANDLER) => Op::Handler(HTTP_BYTES),
            (Handlers, "discarding", HANDLER) => Op::Handler(HTTP_DISCARD),
            (IncomingStream, "read", "()I") => Op::Incoming(StreamMethod::Read),
            (IncomingStream, "read", "([BII)I") => Op::Incoming(StreamMethod::ReadRange),
            (IncomingStream, "readAllBytes", "()[B") => Op::Incoming(StreamMethod::ReadAll),
            (IncomingStream, "readNBytes", "(I)[B") => Op::Incoming(StreamMethod::ReadN),
            (IncomingStream, "readNBytes", "([BII)I") => Op::Incoming(StreamMethod::ReadNInto),
            (IncomingStream, "skip", "(J)J") => Op::Incoming(StreamMethod::Skip),
            (IncomingStream, "skipNBytes", "(J)V") => Op::Incoming(StreamMethod::SkipN),
            (IncomingStream, "available", "()I") => Op::Incoming(StreamMethod::Available),
            (IncomingStream, "close", "()V") => Op::Incoming(StreamMethod::Close),
            (Publishers, "noBody", "()Ljava/net/http/HttpRequest$BodyPublisher;") => {
                Op::PublisherEmpty
            },
            (
                Publishers,
                "ofString",
                "(Ljava/lang/String;)Ljava/net/http/HttpRequest$BodyPublisher;",
            ) => Op::PublisherString { charset: false },
            (Publishers, "ofString", "(Ljava/lang/String;Ljava/nio/charset/Charset;)Ljava/net/http/HttpRequest$BodyPublisher;") => Op::PublisherString { charset: true },
            (Publishers, "ofByteArray", "([B)Ljava/net/http/HttpRequest$BodyPublisher;") => {
                Op::PublisherBytes { range: false }
            },
            (Publishers, "ofByteArray", "([BII)Ljava/net/http/HttpRequest$BodyPublisher;") => {
                Op::PublisherBytes { range: true }
            },
            (Publishers, "ofInputStream", "(Ljava/util/function/Supplier;)Ljava/net/http/HttpRequest$BodyPublisher;") => Op::PublisherStream,
            (Publisher | BytePublisher | EmptyPublisher | StreamPublisher | FlowAdapter, "contentLength", "()J") => Op::PublisherLength,
            (ResponseImpl, "toString", STRING) => Op::ResponseText,
            (Response | ResponseImpl, "statusCode", "()I") => Op::Field(0),
            (Response | ResponseImpl, "body", OBJECT) => Op::Field(1),
            (Response | ResponseImpl, "request", REQUEST) => Op::Field(2),
            (Response | ResponseImpl, "headers", HEADERS) => Op::Field(3),
            (Response | ResponseImpl, "uri", URI) => Op::ResponseUri,
            (Response | ResponseImpl, "previousResponse", OPTIONAL) => Op::ResponsePrevious,
            (Response | ResponseImpl, "connectionLabel", OPTIONAL) => Op::ResponseConnectionLabel,
            (Response | ResponseImpl, "sslSession", OPTIONAL) => Op::ResponseSession,
    }

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        let operation = Self::operation(class, name, descriptor)
            .or_else(|| uri::Method::find(class, name, descriptor).map(Op::Uri))
            .or_else(|| flow::Method::find(class, name, descriptor).map(Op::Flow))
            .or_else(|| file::Method::operation(class, name, descriptor).map(Op::File))
            .or_else(|| {
                stream_publisher::Method::operation(class, name, descriptor)
                    .map(Op::StreamPublisherFlow)
            })
            .or_else(|| aggregate::Method::operation(class, name, descriptor).map(Op::Aggregate))
            .or_else(|| {
                cookie_value::Method::operation(class, name, descriptor).map(Op::CookieValue)
            })
            .or_else(|| {
                cookie_manager::Method::operation(class, name, descriptor).map(Op::CookieManager)
            })
            .or_else(|| {
                cookie_store::Method::operation(class, name, descriptor).map(Op::CookieStore)
            })
            .or_else(|| unix_address::Method::operation(class, name, descriptor).map(Op::UnixAddress))
            .or_else(|| datagram_socket::Method::operation(class, name, descriptor).map(Op::DatagramSocket))
            .or_else(|| datagram_packet::Method::operation(class, name, descriptor).map(Op::DatagramPacket))
            .or_else(|| proxy::Method::operation(class, name, descriptor).map(Op::ProxyMethod))
            .or_else(|| {
                authentication::Method::operation(class, name, descriptor).map(Op::Authentication)
            })
            .or_else(|| iterable::Method::operation(class, name, descriptor).map(Op::Iterable))
            .or_else(|| {
                inet_address::Method::operation(class, name, descriptor).map(Op::InetAddress)
            })
            .or_else(|| {
                network_interface::Method::operation(class, name, descriptor)
                    .map(Op::NetworkInterface)
            })
            .or_else(|| response::Method::find(class, name, descriptor).map(Op::PublisherResponse))
            .or_else(|| handled::Method::find(class, name, descriptor).map(Op::Handled))
            .or_else(|| websocket::Method::operation(class, name, descriptor).map(Op::WebSocket))
            .or_else(|| headers::Method::find(class, name, descriptor).map(Op::Headers))?;
        let is_static = matches!(
            operation,
            Op::Uri(uri::Method::Create)
                | Op::PushFactory
                | Op::DurationUnit
                | Op::DurationFrom
                | Op::DurationParse
                | Op::DurationWhole(_)
                | Op::DurationOf(_)
                | Op::DurationAdjusted
                | Op::DurationBetween
                | Op::CacheDefault(_) | Op::Idn(..)
                | Op::OptionalEmpty
                | Op::OptionalCreate { .. }
                | Op::Headers(headers::Method::Factory)
                | Op::ClientBuilder
                | Op::RedirectValues
                | Op::RedirectValueOf
                | Op::RequestBuilder { .. }
                | Op::RequestFrom
                | Op::RequestSnapshot
                | Op::Handler(_)
                | Op::PublisherEmpty
                | Op::PublisherString { .. }
                | Op::PublisherStream
                | Op::Aggregate(aggregate::Method::Create | aggregate::Method::Drain)
                | Op::File(file::Method::Create)
                | Op::Iterable(iterable::Method::Create)
                | Op::Flow(flow::Method::Adapter(_) | flow::Method::DefaultBufferSize)
                | Op::PublisherBytes { .. }
        ) || matches!(operation, Op::Handled(method) if method.is_static())
            || matches!(operation, Op::CookieValue(method) if method.is_static())
            || matches!(operation, Op::CookieManager(method) if method.is_static())
            || matches!(operation, Op::ProxyMethod(method) if method.is_static())
            || matches!(operation, Op::Authentication(method) if method.is_static())
            || matches!(operation, Op::UnixAddress(unix_address::Method::Of(_)))
            || matches!(operation, Op::InetAddress(method) if method.is_static())
            || matches!(operation, Op::NetworkInterface(method) if method.is_static())
            || class == Client && matches!(operation, Op::ClientBuild);
        let constructor = matches!(
            operation,
            Op::ProtectedConstructor
                | Op::PublicConstructor
                | Op::ProxyMethod(proxy::Method::SelectorConstructor)
        );
        let is_abstract = !is_static
            && !constructor
            && class.access() & ABSTRACT != 0
            && class != Authenticator
            && !matches!(
                operation,
                Op::DefaultLifecycle(_)
                    | Op::CacheSession
                    | Op::DefaultHead
                    | Op::SetClientLocalAddress
                    | Op::ResponseConnectionLabel
                    | Op::RequestEquals
                    | Op::RequestHash
            )
            && !matches!(operation, Op::WebSocket(method) if method.is_default());
        let varargs = matches!(
            operation,
            Op::RequestHeaderPairs | Op::Aggregate(aggregate::Method::Create)
        ) || matches!(operation, Op::Handled(method) if method.is_varargs())
            || matches!(operation, Op::WebSocket(method) if method.is_varargs());
        let internal = matches!(
            operation,
            Op::Aggregate(aggregate::Method::Drain) | Op::RequestSnapshot | Op::SendManaged
        ) || matches!(operation, Op::StreamPublisherFlow(method) if method.is_internal())
            || matches!(operation, Op::Handled(method) if method.is_internal())
            || matches!(operation, Op::CookieManager(method) if method.is_internal());
        Some(Self {
            operation: if is_abstract { Op::Abstract } else { operation },
            flags: if matches!(operation, Op::DatagramSocket(datagram_socket::Method::Direct)) {
                crate::java::classfile::PROTECTED
            } else if matches!(operation, Op::DatagramSocket(datagram_socket::Method::Factory)) {
                PUBLIC | STATIC | crate::java::classfile::SYNCHRONIZED
            } else if class == DatagramPacket && name != "<init>" {
                PUBLIC | crate::java::classfile::SYNCHRONIZED
            } else if internal {
                PRIVATE | SYNTHETIC
            } else if matches!(
                operation,
                Op::WebSocket(websocket::Method::HandshakeCause { bridge: true })
                    | Op::Uri(uri::Method::Compare(true))
                    | Op::DurationValue(super::instant::Method::Compare(true))
            ) {
                PUBLIC | BRIDGE | SYNTHETIC
            } else if matches!(operation, Op::ProtectedConstructor) {
                PROTECTED
            } else if matches!(
                operation,
                Op::RequestEquals
                    | Op::RequestHash
                    | Op::Headers(headers::Method::Equals | headers::Method::Hash)
                    | Op::ProxyMethod(proxy::Method::Equals | proxy::Method::Hash)
            ) {
                PUBLIC | FINAL
            } else if matches!(
                operation,
                Op::Authentication(authentication::Method::Context(0..=5))
            ) {
                PROTECTED | FINAL
            } else if matches!(
                operation,
                Op::Authentication(
                    authentication::Method::Context(_) | authentication::Method::Password
                )
            ) {
                PROTECTED
            } else {
                PUBLIC
            } | if varargs { VARARGS } else { 0 }
                | if matches!(
                    operation,
                    Op::CacheDefault(_) | Op::Authentication(authentication::Method::Default(true))
                ) {
                    SYNCHRONIZED
                } else {
                    0
                }
                | if is_static {
                    STATIC
                } else if is_abstract {
                    ABSTRACT
                } else {
                    0
                },
        })
    }
}
