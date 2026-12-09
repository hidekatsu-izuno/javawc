//! JVM types for the archive runtime's HTTP client and its supporting APIs.

mod emit;
mod file;
mod flow;
pub(super) mod handled;
mod headers;
mod incoming;
mod optional;
mod response;
pub(super) mod upload;
pub(super) mod uri;

use wasm_encoder::{RefType, ValType};

use crate::java::classfile::{ABSTRACT, ENUM, FINAL, INTERFACE, PUBLIC, STATIC, VARARGS};
use crate::wasm::archive_runtime::{
    HTTP_BYTES, HTTP_DISCARD, HTTP_PUBLISH, HTTP_STREAM, HTTP_TEXT,
};

use super::exceptions::{Builtin, PAYLOAD};
use super::resource::StreamMethod;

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
    Redirect,
    Request,
    RequestImpl,
    RequestBuilder,
    RequestBuilderImpl,
    Publisher,
    Publishers,
    BytePublisher,
    ByteSubscription,
    StreamPublisher,
    FilePublisher,
    FileSubscription,
    FlowAdapter,
    Flow,
    FlowPublisher,
    FlowSubscriber,
    FlowSubscription,
    FlowProcessor,
    UploadSubscriber,
    ResponsePublisher,
    ResponseSubscription,
    Upload,
    Handler,
    Handlers,
    BodySubscriber,
    BodySubscribers,
    ResponseInfo,
    ResponseInfoImpl,
    Version,
    ForwardingHandler,
    ReplacementHandler,
    ForwardingSubscriber,
    ReplacementSubscriber,
    BufferedHandler,
    CharsetHandler,
    CollectingSubscriber,
    ResponseFileHandler,
    DownloadFileHandler,
    ResponseFileSubscriber,
    IncomingStream,
    Response,
    ResponseImpl,
    Headers,
    HeaderMap,
    HeaderKeySet,
    HeaderEntrySet,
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
            Self::ClientImpl => "javawc/internal/HttpClient",
            Self::ClientBuilder => "java/net/http/HttpClient$Builder",
            Self::ClientBuilderImpl => "javawc/internal/HttpClientBuilder",
            Self::Redirect => "java/net/http/HttpClient$Redirect",
            Self::Request => "java/net/http/HttpRequest",
            Self::RequestImpl => "javawc/internal/HttpRequest",
            Self::RequestBuilder => "java/net/http/HttpRequest$Builder",
            Self::RequestBuilderImpl => "javawc/internal/HttpRequestBuilder",
            Self::Publisher => "java/net/http/HttpRequest$BodyPublisher",
            Self::Publishers => "java/net/http/HttpRequest$BodyPublishers",
            Self::BytePublisher => "javawc/internal/HttpBytePublisher",
            Self::ByteSubscription => "javawc/internal/HttpByteSubscription",
            Self::StreamPublisher => "jdk/internal/net/http/RequestPublishers$InputStreamPublisher",
            Self::FilePublisher => "jdk/internal/net/http/RequestPublishers$FilePublisher",
            Self::FileSubscription => "javawc/internal/HttpFileSubscription",
            Self::FlowAdapter => "jdk/internal/net/http/RequestPublishers$PublisherAdapter",
            Self::Flow => "java/util/concurrent/Flow",
            Self::FlowPublisher => "java/util/concurrent/Flow$Publisher",
            Self::FlowSubscriber => "java/util/concurrent/Flow$Subscriber",
            Self::FlowSubscription => "java/util/concurrent/Flow$Subscription",
            Self::FlowProcessor => "java/util/concurrent/Flow$Processor",
            Self::UploadSubscriber => "javawc/internal/HttpUploadSubscriber",
            Self::ResponsePublisher => "javawc/internal/HttpResponsePublisher",
            Self::ResponseSubscription => "javawc/internal/HttpResponseSubscription",
            Self::Upload => "javawc/internal/HttpUpload",
            Self::Handler => "java/net/http/HttpResponse$BodyHandler",
            Self::Handlers => "java/net/http/HttpResponse$BodyHandlers",
            Self::BodySubscriber => "java/net/http/HttpResponse$BodySubscriber",
            Self::BodySubscribers => "java/net/http/HttpResponse$BodySubscribers",
            Self::ResponseInfo => "java/net/http/HttpResponse$ResponseInfo",
            Self::ResponseInfoImpl => "javawc/internal/HttpResponseInfo",
            Self::Version => "java/net/http/HttpClient$Version",
            Self::ForwardingHandler => "javawc/internal/HttpForwardingHandler",
            Self::ReplacementHandler => "javawc/internal/HttpReplacementHandler",
            Self::ForwardingSubscriber => "javawc/internal/HttpForwardingSubscriber",
            Self::ReplacementSubscriber => "javawc/internal/HttpReplacementSubscriber",
            Self::BufferedHandler => "javawc/internal/HttpBufferedHandler",
            Self::CharsetHandler => "javawc/internal/HttpCharsetHandler",
            Self::CollectingSubscriber => "javawc/internal/HttpCollectingSubscriber",
            Self::ResponseFileHandler => {
                "jdk/internal/net/http/ResponseBodyHandlers$PathBodyHandler"
            }
            Self::DownloadFileHandler => {
                "jdk/internal/net/http/ResponseBodyHandlers$FileDownloadBodyHandler"
            }
            Self::ResponseFileSubscriber => {
                "jdk/internal/net/http/ResponseSubscribers$PathSubscriber"
            }
            Self::IncomingStream => {
                "jdk/internal/net/http/ResponseSubscribers$HttpResponseInputStream"
            }
            Self::Response => "java/net/http/HttpResponse",
            Self::ResponseImpl => "javawc/internal/HttpResponse",
            Self::Headers => "java/net/http/HttpHeaders",
            Self::HeaderMap => "javawc/internal/HttpHeaderMap",
            Self::HeaderKeySet => "javawc/internal/HttpHeaderKeySet",
            Self::HeaderEntrySet => "javawc/internal/HttpHeaderEntrySet",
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
        Self::Redirect,
        Self::Request,
        Self::RequestImpl,
        Self::RequestBuilder,
        Self::RequestBuilderImpl,
        Self::Publisher,
        Self::Publishers,
        Self::BytePublisher,
        Self::ByteSubscription,
        Self::StreamPublisher,
        Self::FilePublisher,
        Self::FileSubscription,
        Self::FlowAdapter,
        Self::Flow,
        Self::FlowPublisher,
        Self::FlowSubscriber,
        Self::FlowSubscription,
        Self::FlowProcessor,
        Self::UploadSubscriber,
        Self::ResponsePublisher,
        Self::ResponseSubscription,
        Self::Upload,
        Self::Handler,
        Self::Handlers,
        Self::BodySubscriber,
        Self::BodySubscribers,
        Self::ResponseInfo,
        Self::ResponseInfoImpl,
        Self::Version,
        Self::ForwardingHandler,
        Self::ReplacementHandler,
        Self::ForwardingSubscriber,
        Self::ReplacementSubscriber,
        Self::BufferedHandler,
        Self::CharsetHandler,
        Self::CollectingSubscriber,
        Self::ResponseFileHandler,
        Self::DownloadFileHandler,
        Self::ResponseFileSubscriber,
        Self::IncomingStream,
        Self::Response,
        Self::ResponseImpl,
        Self::Headers,
        Self::HeaderMap,
        Self::HeaderKeySet,
        Self::HeaderEntrySet,
    ];

    pub fn parent(self) -> Builtin {
        match self {
            Self::ClientImpl => Builtin::Http(Self::Client),
            Self::Redirect | Self::Version => Builtin::Enum,
            Self::RequestImpl => Builtin::Http(Self::Request),
            Self::Timeout => Builtin::IOException,
            Self::UriSyntax => Builtin::Exception,
            Self::ConnectTimeout => Builtin::Http(Self::Timeout),
            Self::IncomingStream => Builtin::InputStream,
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
            Self::Client if release >= 21 => &[Builtin::AutoCloseable],
            Self::Uri | Self::Duration => &[Builtin::Serializable],
            Self::ClientBuilderImpl => &[Http(Self::ClientBuilder)],
            Self::RequestBuilderImpl => &[Http(Self::RequestBuilder)],
            Self::Publisher => &[Http(Self::FlowPublisher)],
            Self::BytePublisher
            | Self::StreamPublisher
            | Self::FilePublisher
            | Self::FlowAdapter => &[Http(Self::Publisher)],
            Self::FlowProcessor => &[Http(Self::FlowSubscriber), Http(Self::FlowPublisher)],
            Self::UploadSubscriber => &[Http(Self::FlowSubscriber)],
            Self::ResponsePublisher => &[Http(Self::FlowPublisher)],
            Self::ResponseSubscription => &[Http(Self::FlowSubscription)],
            Self::ByteSubscription | Self::FileSubscription => &[Http(Self::FlowSubscription)],
            Self::BufferedHandler
            | Self::CharsetHandler
            | Self::ResponseFileHandler
            | Self::DownloadFileHandler => &[Http(Self::Handler)],
            Self::ForwardingHandler | Self::ReplacementHandler => &[Http(Self::Handler)],
            Self::ResponseInfoImpl => &[Http(Self::ResponseInfo)],
            Self::BodySubscriber => &[Http(Self::FlowSubscriber)],
            Self::ForwardingSubscriber
            | Self::ReplacementSubscriber
            | Self::CollectingSubscriber
            | Self::ResponseFileSubscriber => &[Http(Self::BodySubscriber)],
            Self::ResponseImpl => &[Http(Self::Response)],
            _ => &[],
        }
    }

    pub fn access(self) -> u16 {
        match self {
            Self::ClientBuilder
            | Self::RequestBuilder
            | Self::Publisher
            | Self::FlowPublisher
            | Self::FlowSubscriber
            | Self::FlowSubscription
            | Self::FlowProcessor
            | Self::Handler
            | Self::BodySubscriber
            | Self::ResponseInfo
            | Self::Response => PUBLIC | ABSTRACT | INTERFACE,
            Self::Client | Self::Request => PUBLIC | ABSTRACT,
            Self::Redirect | Self::Version => PUBLIC | FINAL | ENUM,
            Self::Timeout | Self::ConnectTimeout | Self::UriSyntax => PUBLIC,
            _ => PUBLIC | FINAL,
        }
    }

    pub fn fields(self) -> &'static [ValType] {
        match self {
            Self::Uri => &[PAYLOAD, PAYLOAD],
            Self::Optional => &[PAYLOAD],
            Self::Headers | Self::HeaderMap | Self::HeaderKeySet | Self::HeaderEntrySet => {
                &[PAYLOAD; 2]
            }
            Self::UriSyntax => &[PAYLOAD, ValType::I32],
            Self::ClientBuilderImpl => &[PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32],
            Self::Duration => &[ValType::I64, ValType::I32],
            Self::BytePublisher => &[PAYLOAD, ValType::I32, ValType::I32],
            Self::ByteSubscription => &[PAYLOAD, PAYLOAD, ValType::I32],
            Self::StreamPublisher => &[PAYLOAD],
            Self::FilePublisher => &[PAYLOAD, ValType::I64],
            Self::FileSubscription => &[PAYLOAD, ValType::Ref(RefType::EXTERNREF)],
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
            ],
            Self::RequestImpl | Self::RequestBuilderImpl => {
                &[PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32]
            }
            Self::BufferedHandler => &[ValType::I32],
            Self::CharsetHandler => &[PAYLOAD],
            Self::CollectingSubscriber => &[PAYLOAD; 4],
            Self::ResponseFileHandler | Self::DownloadFileHandler => &[PAYLOAD; 2],
            Self::ResponseFileSubscriber => {
                &[PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, PAYLOAD, ValType::I32]
            }
            Self::ResponseInfoImpl => &[ValType::I32, PAYLOAD, ValType::I32],
            Self::ForwardingHandler | Self::ReplacementSubscriber => &[PAYLOAD; 2],
            Self::ReplacementHandler => &[PAYLOAD],
            Self::ForwardingSubscriber => &[PAYLOAD; 3],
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
const STRING: &str = "()Ljava/lang/String;";
const OBJECT: &str = "()Ljava/lang/Object;";
const URI: &str = "()Ljava/net/URI;";
const OPTIONAL: &str = "()Ljava/util/Optional;";
const HEADERS: &str = "()Ljava/net/http/HttpHeaders;";
const HANDLER: &str = "()Ljava/net/http/HttpResponse$BodyHandler;";

#[derive(Clone, Copy)]
pub(super) enum Operation {
    Uri(uri::Method),
    DurationOf(i64),
    DurationToMillis,
    OptionalPresent(bool),
    OptionalGet,
    OptionalOrElse,
    OptionalStream,
    OptionalEmpty,
    OptionalCreate { nullable: bool },
    OptionalMap,
    Optional(optional::Method),
    ClientBuilder,
    ClientTimeout,
    ClientBuild,
    ClientConnectTimeout,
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
    Send { asynchronous: bool },
    RequestBuilder { has_uri: bool },
    RequestUri,
    RequestTimeout,
    RequestHeader { replace: bool },
    RequestMethod(Option<&'static str>, bool),
    RequestBuild,
    RequestCopy,
    RequestHeaders,
    RequestOptional(u32),
    RequestVersion,
    Handler(i32),
    Incoming(StreamMethod),
    File(file::Method),
    PublisherEmpty,
    PublisherString { charset: bool },
    PublisherBytes { range: bool },
    PublisherStream,
    Flow(flow::Method),
    PublisherResponse(response::Method),
    Handled(handled::Method),
    PublisherLength,
    ResponseUri,
    ResponsePrevious,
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
            .chain(response::Method::operation_signatures(class))
            .chain(handled::Method::signatures(class))
            .chain(headers::Method::signatures(class))
    }
    pub fn since(&self) -> u16 {
        match self.operation {
            Op::Shutdown(_) | Op::Terminated | Op::AwaitTermination => 21,
            Op::Incoming(method) => method.since().max(11),
            Op::OptionalStream => 9,
            Op::Optional(method) => method.since(),
            Op::OptionalPresent(false) => 11,
            _ => 8,
        }
    }

    runtime_methods! {
        class, name, descriptor => Operation;
            (Uri, "toString", STRING) => Op::Field(0),
            (Duration, "ofSeconds", "(J)Ljava/time/Duration;") => Op::DurationOf(1),
            (Duration, "ofMillis", "(J)Ljava/time/Duration;") => Op::DurationOf(1_000),
            (Duration, "ofNanos", "(J)Ljava/time/Duration;") => Op::DurationOf(1_000_000_000),
            (Duration, "getSeconds", "()J") => Op::Field(0),
            (Duration, "getNano", "()I") => Op::Field(1),
            (Duration, "toMillis", "()J") => Op::DurationToMillis,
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
            (Client | ClientImpl, "send", SEND) => Op::Send { asynchronous: false },
            (Client | ClientImpl, "sendAsync", SEND_ASYNC) => Op::Send { asynchronous: true },
            (Client | ClientImpl, "connectTimeout", OPTIONAL) => Op::ClientConnectTimeout,
            (Client | ClientImpl, "followRedirects", "()Ljava/net/http/HttpClient$Redirect;") => Op::Field(2),
            (Client | ClientImpl, "sslContext", "()Ljavax/net/ssl/SSLContext;") => Op::ClientTlsContext,
            (Client | ClientImpl, "sslParameters", "()Ljavax/net/ssl/SSLParameters;") => Op::ClientTlsParameters,
            (Client | ClientImpl, "version", "()Ljava/net/http/HttpClient$Version;") => Op::ClientVersion,
            (ClientBuilder | ClientBuilderImpl, "connectTimeout", CLIENT_TIMEOUT) => {
                Op::ClientTimeout
            },
            (ClientBuilder | ClientBuilderImpl, "build", CLIENT) => Op::ClientBuild,
            (ClientBuilder | ClientBuilderImpl, "followRedirects", CLIENT_REDIRECT) => Op::ClientRedirect,
            (ClientBuilder | ClientBuilderImpl, "sslContext", "(Ljavax/net/ssl/SSLContext;)Ljava/net/http/HttpClient$Builder;") => Op::SetClientTls(false),
            (ClientBuilder | ClientBuilderImpl, "sslParameters", "(Ljavax/net/ssl/SSLParameters;)Ljava/net/http/HttpClient$Builder;") => Op::SetClientTls(true),
            (ClientBuilder | ClientBuilderImpl, "version", "(Ljava/net/http/HttpClient$Version;)Ljava/net/http/HttpClient$Builder;") => Op::SetVersion(4),
            (Redirect, "values", "()[Ljava/net/http/HttpClient$Redirect;") => Op::RedirectValues,
            (Redirect, "valueOf", "(Ljava/lang/String;)Ljava/net/http/HttpClient$Redirect;") => Op::RedirectValueOf,
            (Client | ClientImpl, "shutdown", "()V") => Op::Shutdown(None),
            (Client | ClientImpl, "close", "()V") => Op::Shutdown(Some(crate::wasm::archive_runtime::HTTP_TASKS_WAIT)),
            (Client | ClientImpl, "shutdownNow", "()V") => Op::Shutdown(Some(crate::wasm::archive_runtime::HTTP_TASKS_CANCEL)),
            (Client | ClientImpl, "isTerminated", "()Z") => Op::Terminated,
            (Client | ClientImpl, "awaitTermination", "(Ljava/time/Duration;)Z") => Op::AwaitTermination,
            (Request, "newBuilder", REQUEST_BUILDER) => Op::RequestBuilder { has_uri: false },
            (Request, "newBuilder", REQUEST_URI) => Op::RequestBuilder { has_uri: true },
            (Request | RequestImpl, "uri", URI) => Op::Field(0),
            (Request | RequestImpl, "method", STRING) => Op::Field(1),
            (Request | RequestImpl, "bodyPublisher", OPTIONAL) => Op::RequestOptional(2),
            (Request | RequestImpl, "headers", HEADERS) => Op::RequestHeaders,
            (Request | RequestImpl, "timeout", OPTIONAL) => Op::RequestOptional(4),
            (Request | RequestImpl, "version", OPTIONAL) => Op::RequestVersion,
            (RequestBuilder | RequestBuilderImpl, "uri", REQUEST_URI) => Op::RequestUri,
            (RequestBuilder | RequestBuilderImpl, "timeout", REQUEST_TIMEOUT) => Op::RequestTimeout,
            (RequestBuilder | RequestBuilderImpl, "version", "(Ljava/net/http/HttpClient$Version;)Ljava/net/http/HttpRequest$Builder;") => Op::SetVersion(crate::wasm::archive_runtime::http_layout::REQUEST_VERSION),
            (RequestBuilder | RequestBuilderImpl, "GET", REQUEST_BUILDER) => {
                Op::RequestMethod(Some("GET"), false)
            },
            (RequestBuilder | RequestBuilderImpl, "DELETE", REQUEST_BUILDER) => {
                Op::RequestMethod(Some("DELETE"), false)
            },
            (RequestBuilder | RequestBuilderImpl, "HEAD", REQUEST_BUILDER) => {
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
            (RequestBuilder | RequestBuilderImpl, "setHeader", REQUEST_HEADER) => {
                Op::RequestHeader { replace: true }
            },
            (RequestBuilder | RequestBuilderImpl, "build", REQUEST) => Op::RequestBuild,
            (RequestBuilder | RequestBuilderImpl, "copy", REQUEST_BUILDER) => Op::RequestCopy,
            (Handlers, "ofString", HANDLER) => Op::Handler(HTTP_TEXT),
            (Handlers, "ofByteArray", HANDLER) => Op::Handler(HTTP_BYTES),
            (Handlers, "discarding", HANDLER) => Op::Handler(HTTP_DISCARD),
            (Handlers, "ofInputStream", HANDLER) => Op::Handler(HTTP_STREAM),
            (Handlers, "ofPublisher", HANDLER) => Op::Handler(HTTP_PUBLISH),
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
            (Publisher | BytePublisher | StreamPublisher | FlowAdapter, "contentLength", "()J") => Op::PublisherLength,
            (Response | ResponseImpl, "statusCode", "()I") => Op::Field(0),
            (Response | ResponseImpl, "body", OBJECT) => Op::Field(1),
            (Response | ResponseImpl, "request", REQUEST) => Op::Field(2),
            (Response | ResponseImpl, "headers", HEADERS) => Op::Field(3),
            (Response | ResponseImpl, "uri", URI) => Op::ResponseUri,
            (Response | ResponseImpl, "previousResponse", OPTIONAL) => Op::ResponsePrevious,
            (Response | ResponseImpl, "sslSession", OPTIONAL) => Op::ResponseSession,
    }

    pub fn find(class: Class, name: &str, descriptor: &str) -> Option<Self> {
        let operation = Self::operation(class, name, descriptor)
            .or_else(|| uri::Method::find(class, name, descriptor).map(Op::Uri))
            .or_else(|| flow::Method::find(class, name, descriptor).map(Op::Flow))
            .or_else(|| file::Method::operation(class, name, descriptor).map(Op::File))
            .or_else(|| response::Method::find(class, name, descriptor).map(Op::PublisherResponse))
            .or_else(|| handled::Method::find(class, name, descriptor).map(Op::Handled))
            .or_else(|| headers::Method::find(class, name, descriptor).map(Op::Headers))?;
        let is_static = matches!(
            operation,
            Op::Uri(uri::Method::Create)
                | Op::DurationOf(_)
                | Op::OptionalEmpty
                | Op::OptionalCreate { .. }
                | Op::Headers(headers::Method::Factory)
                | Op::ClientBuilder
                | Op::RedirectValues
                | Op::RedirectValueOf
                | Op::RequestBuilder { .. }
                | Op::Handler(_)
                | Op::PublisherEmpty
                | Op::PublisherString { .. }
                | Op::PublisherStream
                | Op::File(file::Method::Create)
                | Op::Flow(flow::Method::Adapter(_) | flow::Method::DefaultBufferSize)
                | Op::PublisherBytes { .. }
        ) || matches!(operation, Op::Handled(method) if method.is_static())
            || class == Client && matches!(operation, Op::ClientBuild);
        let is_abstract = !is_static && class.access() & ABSTRACT != 0;
        let varargs = matches!(operation, Op::Handled(method) if method.is_varargs());
        Some(Self {
            operation: if is_abstract { Op::Abstract } else { operation },
            flags: PUBLIC
                | if varargs { VARARGS } else { 0 }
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
