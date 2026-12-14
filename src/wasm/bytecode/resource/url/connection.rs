//! Live URL connections using the archive filesystem and HTTP transports.

mod auth;
mod cache_defaults;
mod cookies;
mod output;

use super::*;
use crate::{
    java::classfile::{ABSTRACT, PROTECTED, PUBLIC, STATIC},
    wasm::{
        archive_runtime::{url, url_connection as op, url_output},
        bytecode::{
            arrays::ARRAY_HEAP,
            collections,
            documents::{cast, nonnull, throw},
            http, standard,
        },
    },
};
use wasm_encoder::RefType;

pub(in crate::wasm::bytecode) const USE_CACHES: u32 = 1;
const REQUEST_HEADERS: u32 = 2;
const CONNECT_TIMEOUT: u32 = 3;
const READ_TIMEOUT: u32 = 4;
const DO_OUTPUT: u32 = 5;
pub(super) const CONNECTED: u32 = 6;
const DO_INPUT: u32 = 7;
const INTERACTION: u32 = 8;
const MODIFIED_SINCE: u32 = 9;

pub(in crate::wasm::bytecode) fn connection_field(
    name: &str,
    descriptor: &str,
) -> Option<(u32, Value)> {
    Some(match (name, descriptor) {
        ("useCaches", "Z") => (USE_CACHES, Value::Int),
        ("doOutput", "Z") => (DO_OUTPUT, Value::Int),
        ("connected", "Z") => (CONNECTED, Value::Int),
        ("doInput", "Z") => (DO_INPUT, Value::Int),
        ("allowUserInteraction", "Z") => (INTERACTION, Value::Int),
        ("ifModifiedSince", "J") => (MODIFIED_SINCE, Value::Long),
        _ => return None,
    })
}

pub(in crate::wasm::bytecode) const FIELDS: &[ValType] = &[
    PAYLOAD,
    ValType::I32,
    PAYLOAD,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I32,
    ValType::I64,
];
const FIXED_INT: u32 = FIELDS.len() as u32;
const FIXED_LONG: u32 = FIXED_INT + 1;
const CHUNK_SIZE: u32 = FIXED_LONG + 1;
pub(in crate::wasm::bytecode) const HTTP_FIELDS: &[ValType] =
    &[ValType::I32, ValType::I64, ValType::I32];
const STATE: u32 = FIELDS.len() as u32 + HTTP_FIELDS.len() as u32;
const STREAM: u32 = STATE + 1;
const OUTPUT_STREAM: u32 = STREAM + 1;
const AUTH: u32 = OUTPUT_STREAM + 1;
const COOKIE_HANDLER: u32 = AUTH + 1;
const FILE_STREAM: u32 = FIELDS.len() as u32;
const FILE_ENTRY: u32 = FILE_STREAM + 1;
const HOST_FILE: i32 = -1;
const MISSING_FILE: i32 = -2;
const STRING: &str = "()Ljava/lang/String;";
const STRING_KEY: &str = "(Ljava/lang/String;)Ljava/lang/String;";
const SET_STRING: &str = "(Ljava/lang/String;)V";
const SET_HEADER: &str = "(Ljava/lang/String;Ljava/lang/String;)V";
const INPUT: &str = "()Ljava/io/InputStream;";
const OUTPUT: &str = "()Ljava/io/OutputStream;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Method {
    Constructor,
    Abstract,
    Property(u32, bool),
    DefaultInteraction(bool),
    DefaultCaches {
        set: bool,
        protocol: bool,
    },
    Timeout {
        read: bool,
        set: bool,
    },
    GuessContent(bool),
    HandlerConstructor,
    GetMap,
    SetMap,
    MapLookup,
    GuessName,
    HandlerTyped,
    SetContentFactory,
    NoResponseHeader,
    IndexedHeader(bool),
    NoLastModified,
    RequestHeader(bool),
    CurrentUrl,
    Permission,
    Connect,
    Disconnect,
    Response,
    ResponseMessage,
    Follow(bool),
    UsingProxy,
    Content {
        file: bool,
        operation: i32,
        narrow: bool,
    },
    Text {
        operation: i32,
        params: u32,
        setter: bool,
    },
    FileInput(bool),
    FileType,
    FileHeader,
    HttpInput(bool),
    Authenticator(bool),
    Output(output::Method),
}

impl Method {
    const BASE: &[(&str, &str, Self)] = &[
        (
            "getPermission",
            "()Ljava/security/Permission;",
            Self::Permission,
        ),
        ("<init>", "(Ljava/net/URL;)V", Self::Constructor),
        ("getFileNameMap", content::GET_MAP, Self::GetMap),
        ("setFileNameMap", "(Ljava/net/FileNameMap;)V", Self::SetMap),
        ("guessContentTypeFromName", STRING_KEY, Self::GuessName),
        (
            "guessContentTypeFromStream",
            "(Ljava/io/InputStream;)Ljava/lang/String;",
            Self::GuessContent(true),
        ),
        (
            "setContentHandlerFactory",
            "(Ljava/net/ContentHandlerFactory;)V",
            Self::SetContentFactory,
        ),
        ("getUseCaches", "()Z", Self::Property(USE_CACHES, false)),
        ("setUseCaches", "(Z)V", Self::Property(USE_CACHES, true)),
        ("getDoInput", "()Z", Self::Property(DO_INPUT, false)),
        ("setDoInput", "(Z)V", Self::Property(DO_INPUT, true)),
        (
            "getAllowUserInteraction",
            "()Z",
            Self::Property(INTERACTION, false),
        ),
        (
            "setAllowUserInteraction",
            "(Z)V",
            Self::Property(INTERACTION, true),
        ),
        (
            "getIfModifiedSince",
            "()J",
            Self::Property(MODIFIED_SINCE, false),
        ),
        (
            "setIfModifiedSince",
            "(J)V",
            Self::Property(MODIFIED_SINCE, true),
        ),
        (
            "getDefaultAllowUserInteraction",
            "()Z",
            Self::DefaultInteraction(false),
        ),
        (
            "setDefaultAllowUserInteraction",
            "(Z)V",
            Self::DefaultInteraction(true),
        ),
        (
            "getDefaultUseCaches",
            "()Z",
            Self::DefaultCaches {
                set: false,
                protocol: false,
            },
        ),
        (
            "setDefaultUseCaches",
            "(Z)V",
            Self::DefaultCaches {
                set: true,
                protocol: false,
            },
        ),
        (
            "getDefaultUseCaches",
            cache_defaults::GET_PROTOCOL,
            Self::DefaultCaches {
                set: false,
                protocol: true,
            },
        ),
        (
            "setDefaultUseCaches",
            cache_defaults::SET_PROTOCOL,
            Self::DefaultCaches {
                set: true,
                protocol: true,
            },
        ),
        (
            "getDoOutput",
            "()Z",
            Self::Output(output::Method::Property(false)),
        ),
        (
            "setDoOutput",
            "(Z)V",
            Self::Output(output::Method::Property(true)),
        ),
        (
            "getOutputStream",
            OUTPUT,
            Self::Output(output::Method::Unsupported),
        ),
        (
            "getConnectTimeout",
            "()I",
            Self::Timeout {
                read: false,
                set: false,
            },
        ),
        (
            "setConnectTimeout",
            "(I)V",
            Self::Timeout {
                read: false,
                set: true,
            },
        ),
        (
            "getReadTimeout",
            "()I",
            Self::Timeout {
                read: true,
                set: false,
            },
        ),
        (
            "setReadTimeout",
            "(I)V",
            Self::Timeout {
                read: true,
                set: true,
            },
        ),
        ("getLastModified", "()J", Self::NoLastModified),
        ("getHeaderField", STRING_KEY, Self::NoResponseHeader),
        (
            "getHeaderField",
            "(I)Ljava/lang/String;",
            Self::NoResponseHeader,
        ),
        (
            "getHeaderFieldKey",
            "(I)Ljava/lang/String;",
            Self::NoResponseHeader,
        ),
        ("getRequestProperty", STRING_KEY, Self::RequestHeader(false)),
        ("setRequestProperty", SET_HEADER, Self::RequestHeader(true)),
        ("addRequestProperty", SET_HEADER, Self::RequestHeader(true)),
    ];
    const HTTP: &[(&str, &str, Self)] = &[
        (
            "getPermission",
            "()Ljava/security/Permission;",
            Self::Permission,
        ),
        (
            "setFixedLengthStreamingMode",
            "(I)V",
            Self::Output(output::Method::Mode(url_output::FIXED_INT)),
        ),
        (
            "setFixedLengthStreamingMode",
            "(J)V",
            Self::Output(output::Method::Mode(url_output::FIXED_LONG)),
        ),
        (
            "setChunkedStreamingMode",
            "(I)V",
            Self::Output(output::Method::Mode(url_output::CHUNKED)),
        ),
        ("disconnect", "()V", Self::Abstract),
        ("getResponseCode", "()I", Self::Response),
        ("getResponseMessage", STRING, Self::ResponseMessage),
        (
            "getRequestMethod",
            STRING,
            Self::Text {
                operation: op::REQUEST_METHOD,
                params: 1,
                setter: false,
            },
        ),
        (
            "setRequestMethod",
            SET_STRING,
            Self::Text {
                operation: op::SET_REQUEST_METHOD,
                params: 2,
                setter: true,
            },
        ),
        ("getInstanceFollowRedirects", "()Z", Self::Follow(false)),
        ("setInstanceFollowRedirects", "(Z)V", Self::Follow(true)),
        ("getErrorStream", INPUT, Self::NoResponseHeader),
        ("usingProxy", "()Z", Self::Abstract),
        (
            "setAuthenticator",
            "(Ljava/net/Authenticator;)V",
            Self::Authenticator(false),
        ),
    ];
    const LIVE_HTTP: &[(&str, &str, Self)] = &[
        ("connect", "()V", Self::Connect),
        ("getURL", "()Ljava/net/URL;", Self::CurrentUrl),
        ("disconnect", "()V", Self::Disconnect),
        ("getInputStream", INPUT, Self::HttpInput(false)),
        (
            "getOutputStream",
            OUTPUT,
            Self::Output(output::Method::Open),
        ),
        ("getErrorStream", INPUT, Self::HttpInput(true)),
        (
            "getHeaderField",
            "(I)Ljava/lang/String;",
            Self::IndexedHeader(false),
        ),
        (
            "getHeaderFieldKey",
            "(I)Ljava/lang/String;",
            Self::IndexedHeader(true),
        ),
        ("usingProxy", "()Z", Self::UsingProxy),
        (
            "setAuthenticator",
            "(Ljava/net/Authenticator;)V",
            Self::Authenticator(true),
        ),
        (
            "getContentLength",
            "()I",
            Self::Content {
                file: false,
                operation: op::CONTENT_LENGTH,
                narrow: true,
            },
        ),
        (
            "getContentLengthLong",
            "()J",
            Self::Content {
                file: false,
                operation: op::CONTENT_LENGTH,
                narrow: false,
            },
        ),
        (
            "getLastModified",
            "()J",
            Self::Content {
                file: false,
                operation: op::LAST_MODIFIED,
                narrow: false,
            },
        ),
        (
            "getHeaderField",
            STRING_KEY,
            Self::Text {
                operation: op::RESPONSE_HEADER,
                params: 2,
                setter: false,
            },
        ),
        (
            "getContentType",
            STRING,
            Self::Text {
                operation: op::RESPONSE_HEADER,
                params: 1,
                setter: false,
            },
        ),
        (
            "getRequestProperty",
            STRING_KEY,
            Self::Text {
                operation: op::GET_REQUEST_HEADER,
                params: 2,
                setter: false,
            },
        ),
        (
            "setRequestProperty",
            SET_HEADER,
            Self::Text {
                operation: op::SET_REQUEST_HEADER,
                params: 3,
                setter: true,
            },
        ),
        (
            "addRequestProperty",
            SET_HEADER,
            Self::Text {
                operation: op::ADD_REQUEST_HEADER,
                params: 3,
                setter: true,
            },
        ),
    ];
    const FILE: &[(&str, &str, Self)] = &[
        (
            "getPermission",
            "()Ljava/security/Permission;",
            Self::Permission,
        ),
        ("getContentType", STRING, Self::FileType),
        ("getHeaderField", STRING_KEY, Self::FileHeader),
        ("connect", "()V", Self::FileInput(false)),
        ("getInputStream", INPUT, Self::FileInput(true)),
        (
            "getContentLength",
            "()I",
            Self::Content {
                file: true,
                operation: op::CONTENT_LENGTH,
                narrow: true,
            },
        ),
        (
            "getContentLengthLong",
            "()J",
            Self::Content {
                file: true,
                operation: op::CONTENT_LENGTH,
                narrow: false,
            },
        ),
        (
            "getLastModified",
            "()J",
            Self::Content {
                file: true,
                operation: op::LAST_MODIFIED,
                narrow: false,
            },
        ),
    ];

    const WRITE: &[(&str, &str, Self)] = &[
        ("write", "(I)V", Self::Output(output::Method::Write(false))),
        (
            "write",
            "([BII)V",
            Self::Output(output::Method::Write(true)),
        ),
        (
            "flush",
            "()V",
            Self::Output(output::Method::Control(url_output::FLUSH)),
        ),
        (
            "close",
            "()V",
            Self::Output(output::Method::Control(url_output::CLOSE)),
        ),
    ];

    fn operations(
        owner: Builtin,
    ) -> impl Iterator<Item = &'static (&'static str, &'static str, Self)> {
        let primary: &[(&str, &str, Self)] = match owner {
            Builtin::FileNameMap => &[("getContentTypeFor", STRING_KEY, Self::Abstract)],
            Builtin::DefaultFileNameMap => &[("getContentTypeFor", STRING_KEY, Self::MapLookup)],
            Builtin::ContentHandler => &[
                ("<init>", "()V", Self::HandlerConstructor),
                ("getContent", content::HANDLE, Self::Abstract),
                ("getContent", content::HANDLE_TYPED, Self::HandlerTyped),
            ],
            Builtin::ContentHandlerFactory => {
                &[("createContentHandler", content::CREATE, Self::Abstract)]
            }
            Builtin::UrlConnection => Self::BASE,
            Builtin::ArchiveJarUrlConnection => &[(
                "getPermission",
                "()Ljava/security/Permission;",
                Self::Permission,
            )],
            Builtin::HttpUrlConnection => Self::HTTP,
            Builtin::LiveHttpUrlConnection => Self::LIVE_HTTP,
            Builtin::FileUrlConnection => Self::FILE,
            Builtin::HttpUrlRequestOutputStream => Self::WRITE,
            _ => &[],
        };
        primary.iter().chain(Self::HTTP.iter().filter(move |entry| {
            owner == Builtin::LiveHttpUrlConnection
                && !matches!(
                    entry.2,
                    Self::Abstract | Self::NoResponseHeader | Self::Authenticator(_)
                )
        }))
    }

    pub(super) fn find(owner: Builtin, name: &str, descriptor: &str) -> Option<Self> {
        if owner == Builtin::HttpUrlConnection
            && name == "<init>"
            && descriptor == "(Ljava/net/URL;)V"
        {
            return Some(Self::Constructor);
        }
        Self::operations(owner)
            .find(|entry| (entry.0, entry.1) == (name, descriptor))
            .map(|entry| entry.2)
    }

    pub(super) fn signatures(owner: Builtin) -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::operations(owner)
            .map(|entry| (entry.0, entry.1))
            .chain((owner == Builtin::HttpUrlConnection).then_some(("<init>", "(Ljava/net/URL;)V")))
    }

    pub(in crate::wasm::bytecode) fn access(self) -> u16 {
        match self {
            Self::Constructor => PROTECTED,
            Self::SetContentFactory => PUBLIC | STATIC | crate::java::classfile::SYNCHRONIZED,
            Self::Abstract => PUBLIC | ABSTRACT,
            Self::SetMap
            | Self::GetMap
            | Self::GuessName
            | Self::GuessContent(_)
            | Self::DefaultInteraction(_)
            | Self::DefaultCaches { protocol: true, .. } => PUBLIC | STATIC,
            _ => PUBLIC,
        }
    }

    pub(in crate::wasm::bytecode) fn since(self) -> u16 {
        if matches!(
            self,
            Self::Authenticator(_) | Self::DefaultCaches { protocol: true, .. }
        ) {
            9
        } else {
            8
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        linker: &mut Linker<R>,
        mut code: Vec<W<'static>>,
    ) -> Result<Body> {
        let base = linker.classes.load_builtin(Builtin::UrlConnection);
        let start = code.len();
        let mut locals = match self {
            Self::HandlerConstructor => Vec::new(),
            Self::GetMap => return content::get_map(linker, code),
            Self::SetMap => return content::set_map(linker, code),
            Self::GuessName => return content::guess_name(class, linker, code),
            Self::MapLookup => return content::guess(false, linker, code),
            Self::HandlerTyped => return content::handler_typed(linker, code),
            Self::SetContentFactory => return content::install(linker, code),
            Self::GuessContent(stream) => return content::guess(stream, linker, code),
            Self::Abstract => unreachable!("abstract URL connection method"),
            Self::Constructor => {
                initialize(base, true, linker, &mut code)?;
                if linker.classes.builtin(class) == Some(Builtin::HttpUrlConnection) {
                    store(class, FIXED_INT, W::I32Const(-1), &mut code);
                    store(class, FIXED_LONG, W::I64Const(-1), &mut code);
                    store(class, CHUNK_SIZE, W::I32Const(-1), &mut code);
                }
                Vec::new()
            }
            Self::Property(slot, false) => {
                field(base, slot, 0, &mut code);
                Vec::new()
            }
            Self::DefaultInteraction(set) => {
                let global = linker.url_connection_default_interaction();
                if set {
                    code.extend([W::LocalGet(0), W::GlobalSet(global)]);
                } else {
                    code.push(W::GlobalGet(global));
                }
                Vec::new()
            }
            Self::Property(slot, true) => {
                disconnected(slot != DO_INPUT, linker, &mut code);
                store(base, slot, W::LocalGet(1), &mut code);
                if slot == MODIFIED_SINCE {
                    let live = linker.classes.load_builtin(Builtin::LiveHttpUrlConnection);
                    code.extend([
                        W::LocalGet(0),
                        W::RefTestNonNull(HeapType::Concrete(live)),
                        W::If(BlockType::Empty),
                    ]);
                    native(linker, &mut code);
                    code.extend([
                        W::LocalGet(1),
                        W::Call(linker.import(Import::HttpUrlIfModifiedSince)),
                        W::End,
                    ]);
                }
                Vec::new()
            }
            Self::DefaultCaches { set, protocol } => {
                cache_defaults::emit(set, protocol, linker, &mut code)?
            }
            Self::Timeout { read, set } => {
                timeout(base, read, set, linker, &mut code);
                Vec::new()
            }
            Self::NoResponseHeader => {
                code.push(W::RefNull(NULL_REF));
                Vec::new()
            }
            Self::IndexedHeader(key) => indexed_header(key, linker, &mut code)?,
            Self::NoLastModified => {
                code.push(W::I64Const(0));
                Vec::new()
            }
            Self::RequestHeader(set) => base_header(base, set, linker, &mut code)?,
            Self::Permission => {
                super::super::url_loader::permissions::connection(class, base, linker, &mut code)?
            }
            Self::CurrentUrl => current_url(base, linker, &mut code)?,
            Self::Connect | Self::Response => {
                number(
                    if matches!(self, Self::Response) {
                        op::RESPONSE_CODE
                    } else {
                        op::CONNECT
                    },
                    W::I32Const(0),
                    linker,
                    &mut code,
                );
                code.extend([
                    W::I32WrapI64,
                    W::LocalTee(1),
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                ]);
                ordinary::transport_error(1, linker, &mut code);
                code.push(W::End);
                if matches!(self, Self::Response) {
                    code.push(W::LocalGet(1));
                }
                vec![ValType::I32]
            }
            Self::ResponseMessage => {
                number(op::RESPONSE_CODE, W::I32Const(0), linker, &mut code);
                code.extend([
                    W::I32WrapI64,
                    W::LocalTee(3),
                    W::I32Const(0),
                    W::I32LtS,
                    W::If(BlockType::Empty),
                ]);
                ordinary::transport_error(3, linker, &mut code);
                code.push(W::End);
                let mut locals = text(op::RESPONSE_MESSAGE, 1, false, linker, &mut code)?;
                locals.push(ValType::I32);
                locals
            }
            Self::Disconnect => {
                number(op::DISCONNECT, W::I32Const(0), linker, &mut code);
                code.push(W::Drop);
                let implementation = linker.classes.load_builtin(Builtin::LiveHttpUrlConnection);
                store(implementation, STREAM, W::RefNull(NULL_REF), &mut code);
                store(
                    implementation,
                    OUTPUT_STREAM,
                    W::RefNull(NULL_REF),
                    &mut code,
                );
                Vec::new()
            }
            Self::Follow(set) => {
                number(
                    if set { op::SET_FOLLOW } else { op::GET_FOLLOW },
                    if set { W::LocalGet(1) } else { W::I32Const(0) },
                    linker,
                    &mut code,
                );
                code.push(if set { W::Drop } else { W::I32WrapI64 });
                Vec::new()
            }
            Self::UsingProxy => {
                code.push(W::I32Const(0));
                Vec::new()
            }
            Self::Content {
                file,
                operation,
                narrow,
            } => content(base, file, operation, narrow, linker, &mut code)?,
            Self::Text {
                operation,
                params,
                setter,
            } => text(operation, params, setter, linker, &mut code)?,
            Self::FileType => file_type(base, linker, &mut code)?,
            Self::FileHeader => file_header(base, linker, &mut code)?,
            Self::FileInput(returned) => file_stream(class, base, returned, linker, &mut code)?,
            Self::HttpInput(error_stream) => http_stream(error_stream, linker, &mut code)?,
            Self::Authenticator(live) => {
                auth::set(live, linker, &mut code)?;
                if live { Vec::new() } else { vec![PAYLOAD] }
            }
            Self::Output(method) => method.emit(class, base, linker, &mut code)?,
        };
        if matches!(
            self,
            Self::FileType | Self::FileHeader | Self::Content { file: true, .. }
        ) {
            // FileURLConnection initializes headers by connecting. An I/O
            // failure leaves metadata readable, and connect() can be retried.
            let body = code.split_off(start);
            let error = 1 + u32::from(matches!(self, Self::FileHeader)) + locals.len() as u32;
            locals.push(PAYLOAD);
            field(base, CONNECTED, 0, &mut code);
            code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
            exceptions::open_catch(&mut code);
            code.extend([
                W::LocalGet(0),
                W::Call(virtual_call(
                    Builtin::FileUrlConnection,
                    "connect",
                    "()V",
                    linker,
                )?),
                W::Br(2),
            ]);
            exceptions::close_catch(&mut code);
            code.extend([
                W::LocalTee(error),
                W::RefTestNonNull(HeapType::Concrete(linker.exception(Builtin::IOException))),
                W::I32Eqz,
                W::If(BlockType::Empty),
                W::LocalGet(error),
                W::Throw(TAG),
                W::End,
                W::End,
            ]);
            code.extend(body);
        }
        let response_params = match self {
            Self::Response
            | Self::ResponseMessage
            | Self::HttpInput(false)
            | Self::Content { file: false, .. } => Some(1),
            Self::IndexedHeader(_) => Some(2),
            Self::Text {
                operation: op::RESPONSE_HEADER,
                params,
                ..
            } => Some(params),
            _ => None,
        };
        if let Some(params) = response_params {
            let operations = code.split_off(start);
            locals.extend(auth::response(
                params + locals.len() as u32,
                linker,
                &mut code,
            )?);
            code.extend(operations);
        }
        code.push(W::End);
        Ok(Body::new(locals, code))
    }
}

fn timeout<R: Read + Seek>(
    base: u32,
    read: bool,
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    let index = if read { READ_TIMEOUT } else { CONNECT_TIMEOUT };
    if !set {
        field(base, index, 0, code);
        return;
    }
    let live = linker.classes.load_builtin(Builtin::LiveHttpUrlConnection);
    code.extend([
        W::LocalGet(1),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(live)),
        W::If(BlockType::Empty),
    ]);
    let detail = concat::word("timeouts can't be negative", linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(detail),
        code,
    );
    code.push(W::End);
    let detail = concat::word("timeout can not be negative", linker);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalArgumentException),
        W::Call(detail),
        code,
    );
    code.push(W::End);
    store(base, index, W::LocalGet(1), code);
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(live)),
        W::If(BlockType::Empty),
    ]);
    number(
        if read {
            op::SET_READ_TIMEOUT
        } else {
            op::SET_CONNECT_TIMEOUT
        },
        W::LocalGet(1),
        linker,
        code,
    );
    code.extend([W::Drop, W::End]);
}

fn disconnected<R: Read + Seek>(
    jar_delegates: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    // Live HTTP keeps transport state on the host. Other implementations
    // (including user-defined Java subclasses) own the protected flag.
    let live = linker.classes.load_builtin(Builtin::LiveHttpUrlConnection);
    let base = linker.classes.load_builtin(Builtin::UrlConnection);
    code.extend([
        W::LocalGet(0),
        W::RefTestNonNull(HeapType::Concrete(live)),
        W::If(BlockType::Result(ValType::I32)),
    ]);
    number(op::CONNECTED, W::I32Const(0), linker, code);
    code.extend([W::I64Const(0), W::I64Ne, W::Else]);
    field(base, CONNECTED, 0, code);
    if jar_delegates {
        // The JDK JAR handler forwards cache, interaction, timestamp and
        // header settings to the underlying connection. Reading the embedded
        // JAR does not connect that delegate. Input/output flags stay local.
        let embedded = linker
            .classes
            .load_builtin(Builtin::ArchiveJarUrlConnection);
        code.extend([
            W::LocalGet(0),
            W::RefTestNonNull(HeapType::Concrete(embedded)),
            W::I32Eqz,
            W::I32And,
        ]);
    }
    code.extend([W::End, W::If(BlockType::Empty)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IllegalStateException),
        W::Call(concat::word("Already connected", linker)),
        code,
    );
    code.push(W::End);
}

fn base_header<R: Read + Seek>(
    base: u32,
    set: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let map = Builtin::Collections(collections::Class::LinkedHashMap);
    disconnected(true, linker, code);
    if set {
        nonnull(1, linker, code);
        field(base, REQUEST_HEADERS, 0, code);
        code.extend([W::LocalTee(3), W::RefIsNull, W::If(BlockType::Empty)]);
        let implementation = linker.builtin_instance(map);
        let constructor = linker
            .construct(
                base,
                &MethodRef {
                    class: map.name().into(),
                    name: "<init>".into(),
                    descriptor: "()V".into(),
                },
                implementation,
                implementation,
            )?
            .expect("LinkedHashMap constructor");
        code.extend([
            W::StructNewDefault(implementation),
            W::LocalTee(3),
            W::Call(constructor),
        ]);
        store(base, REQUEST_HEADERS, W::LocalGet(3), code);
        code.extend([
            W::End,
            W::LocalGet(3),
            W::LocalGet(1),
            W::LocalGet(2),
            W::Call(virtual_call(
                map,
                "put",
                "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;",
                linker,
            )?),
            W::Drop,
        ]);
    } else {
        field(base, REQUEST_HEADERS, 0, code);
        code.extend([
            W::LocalTee(2),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::RefNull(NULL_REF),
            W::Return,
            W::End,
            W::LocalGet(2),
            W::LocalGet(1),
            W::Call(virtual_call(
                map,
                "get",
                "(Ljava/lang/Object;)Ljava/lang/Object;",
                linker,
            )?),
        ]);
    }
    Ok(vec![PAYLOAD])
}

fn store(class: u32, index: u32, value: W<'static>, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(0),
        cast(class),
        value,
        W::StructSet {
            struct_type_index: class,
            field_index: index,
        },
    ]);
}

pub(super) fn initialize<R: Read + Seek>(
    base: u32,
    nullable_url: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    store(base, 0, W::LocalGet(1), code);
    store(base, DO_INPUT, W::I32Const(1), code);
    store(
        base,
        INTERACTION,
        W::GlobalGet(linker.url_connection_default_interaction()),
        code,
    );
    code.extend([W::LocalGet(0), cast(base)]);
    cache_defaults::initial(1, nullable_url, linker, code)?;
    code.push(W::StructSet {
        struct_type_index: base,
        field_index: USE_CACHES,
    });
    Ok(())
}

fn current_url<R: Read + Seek>(
    base: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let mut locals = text(op::REDIRECT_LOCATION, 1, false, linker, code)?;
    code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
    field(base, 0, 0, code);
    code.extend([W::Return, W::End]);
    let class = linker.builtin_instance(Builtin::Url);
    let constructor = linker
        .construct(
            base,
            &MethodRef {
                class: Builtin::Url.name().into(),
                name: "<init>".into(),
                descriptor: SET_STRING.into(),
            },
            class,
            class,
        )?
        .expect("URL constructor");
    code.extend([
        W::StructNewDefault(class),
        W::LocalTee(3),
        W::LocalGet(1),
        W::Call(constructor),
    ]);
    store(base, 0, W::LocalGet(3), code);
    code.push(W::LocalGet(3));
    locals.push(PAYLOAD);
    Ok(locals)
}

fn native<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) {
    let implementation = linker.classes.load_builtin(Builtin::LiveHttpUrlConnection);
    field(implementation, STATE, 0, code);
    code.push(W::RefAsNonNull);
}

fn number<R: Read + Seek>(
    operation: i32,
    value: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) {
    native(linker, code);
    code.extend([
        W::I32Const(operation),
        value,
        W::Call(linker.import(Import::HttpUrlConnectionNumber)),
    ]);
}

fn initial_fields<R: Read + Seek>(
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    cache_defaults::initial(0, false, linker, code)?;
    code.extend([
        W::RefNull(NULL_REF),
        W::I32Const(0),
        W::I32Const(0),
        W::I32Const(0),
        W::I32Const(0),
        W::I32Const(1),
        W::GlobalGet(linker.url_connection_default_interaction()),
        W::I64Const(0),
    ]);
    Ok(())
}

pub(super) fn open<R: Read + Seek>(
    url: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(url, 0, 0, code);
    code.extend([
        W::I32Const(super::parts::ENTRY),
        W::I32LeS,
        W::If(BlockType::Empty),
    ]);
    ordinary::protocol(url, "http", linker, code)?;
    ordinary::protocol(url, "https", linker, code)?;
    code.extend([W::I32Or, W::If(BlockType::Empty), W::LocalGet(0)]);
    initial_fields(linker, code)?;
    code.extend([W::I32Const(-1), W::I64Const(-1), W::I32Const(-1)]);
    ordinary::source_chars(url, 0, linker, code)?;
    code.extend([
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::NewHttpUrlConnection)),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::RefNull(NULL_REF),
        W::Call(linker.call(
            url,
            &MethodRef {
                class: http::Class::CookieHandler.name().into(),
                name: "getDefault".into(),
                descriptor: "()Ljava/net/CookieHandler;".into(),
            },
            false,
        )?),
        W::StructNew(linker.builtin_instance(Builtin::LiveHttpUrlConnection)),
        W::Return,
        W::End,
    ]);
    ordinary::protocol(url, "file", linker, code)?;
    code.push(W::If(BlockType::Empty));
    file_connection(W::I32Const(HOST_FILE), linker, code)?;
    code.push(W::End);
    let table = linker.resource_table()?;
    if table.directory.is_some() {
        // Reconstructed and relative URLs have no entry id. Resolve the
        // deployment key before trying the generic JarURLConnection path.
        ordinary::protocol(url, "jar", linker, code)?;
        code.push(W::If(BlockType::Empty));
        field(url, 1, 0, code);
        let chars = linker.classes.load("[C")?;
        let string = linker.runtime_string();
        code.extend(standard::backing(string, chars));
        code.extend([
            W::I32Const(url::DIRECTORY_ADDRESS),
            W::I32Const(i32::from(linker.classes.target_release())),
            W::Call(linker.import(Import::UrlText)),
            W::LocalTee(1),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(1),
            cast(chars),
            W::StructNew(string),
            W::Call(linker.resource_url_by_address()),
            W::LocalTee(1),
            W::RefIsNull,
            W::If(BlockType::Empty),
        ]);
        file_connection(W::I32Const(MISSING_FILE), linker, code)?;
        code.push(W::End);
        field(url, 0, 1, code);
        code.push(W::LocalSet(2));
        table.is_file(2, code);
        code.push(W::If(BlockType::Empty));
        file_connection(W::LocalGet(2), linker, code)?;
        code.extend([W::End, W::End, W::End]);
    }
    jar::open(linker, code)?;
    field(url, 1, 0, code);
    code.extend([
        W::Call(linker.resource_url_by_address()),
        W::LocalTee(1),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::Call(virtual_call(
            Builtin::Url,
            "openConnection",
            "()Ljava/net/URLConnection;",
            linker,
        )?),
        W::Return,
        W::End,
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IOException),
        W::Call(concat::word(
            "URL protocol has no connection handler",
            linker,
        )),
        code,
    );
    code.push(W::End);
    // Indexed directory snapshots retain their synthetic deployment URL,
    // but have the same stream ownership and metadata as file connections.
    if table.directory.is_some() {
        field(url, 0, 0, code);
        code.extend([
            W::LocalTee(2),
            W::I32Const(0),
            W::I32GeS,
            W::If(BlockType::Empty),
        ]);
        table.is_file(2, code);
        code.push(W::If(BlockType::Empty));
        file_connection(W::LocalGet(2), linker, code)?;
        code.extend([W::End, W::End]);
    }
    jar::open(linker, code)?;
    code.push(W::LocalGet(0));
    initial_fields(linker, code)?;
    code.extend([W::StructNew(
        linker.builtin_instance(Builtin::ArchiveUrlConnection),
    )]);
    Ok(())
}

// Preserve URLConnection.getURL() identity, including a caller's original
// escape spelling. The extra index belongs to the connection, not the URL.
fn file_connection<R: Read + Seek>(
    entry: W<'static>,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.push(W::LocalGet(0));
    initial_fields(linker, code)?;
    code.extend([
        W::RefNull(NULL_REF),
        entry,
        W::StructNew(linker.builtin_instance(Builtin::FileUrlConnection)),
        W::Return,
    ]);
    Ok(())
}

fn file_directory<R: Read + Seek>(
    entry: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    field(
        linker.classes.load_builtin(Builtin::FileUrlConnection),
        FILE_ENTRY,
        0,
        code,
    );
    code.extend([
        W::LocalTee(entry),
        W::I32Const(0),
        W::I32GeS,
        W::If(BlockType::Result(ValType::I32)),
    ]);
    let table = linker.resource_table()?;
    table.entries.init(table.ints, code);
    table.int(table.entries, entry, super::super::ENTRY_FLAGS, code);
    code.extend([
        W::I32Const(super::super::DIRECTORY_LISTING),
        W::I32And,
        W::Else,
        W::I32Const(0),
        W::End,
    ]);
    Ok(())
}

fn file_type<R: Read + Seek>(
    base: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    file_directory(1, linker, code)?;
    code.extend([
        W::If(BlockType::Empty),
        W::Call(concat::word("text/plain", linker)),
        W::Return,
        W::End,
    ]);
    field(base, 0, 0, code);
    code.extend([
        W::Call(virtual_call(Builtin::Url, "getPath", STRING, linker)?),
        W::Call(crate::wasm::bytecode::instant::static_call(
            base,
            Builtin::UrlConnection,
            "guessContentTypeFromName",
            STRING_KEY,
            linker,
        )?),
        W::LocalTee(2),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::Call(concat::word("content/unknown", linker)),
        W::Else,
        W::LocalGet(2),
        W::End,
    ]);
    Ok(vec![ValType::I32, PAYLOAD])
}

fn file_header<R: Read + Seek>(
    base: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let equals = virtual_call(
        Builtin::String,
        "equalsIgnoreCase",
        "(Ljava/lang/String;)Z",
        linker,
    )?;
    code.extend([
        W::Call(concat::word("content-type", linker)),
        W::LocalGet(1),
        W::Call(equals),
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::UrlConnection,
            "getContentType",
            STRING,
            linker,
        )?),
        W::Return,
        W::End,
        W::Call(concat::word("content-length", linker)),
        W::LocalGet(1),
        W::Call(equals),
        W::If(BlockType::Empty),
    ]);
    file_directory(2, linker, code)?;
    code.extend([
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::UrlConnection,
            "getContentLengthLong",
            "()J",
            linker,
        )?),
        W::LocalTee(3),
        W::I64Const(0),
        W::I64GeS,
        W::If(BlockType::Empty),
        W::LocalGet(3),
        W::Call(crate::wasm::bytecode::instant::static_call(
            base,
            Builtin::String,
            "valueOf",
            "(J)Ljava/lang/String;",
            linker,
        )?),
        W::Return,
        W::End,
        W::End,
        W::End,
        W::RefNull(NULL_REF),
    ]);
    Ok(vec![ValType::I32, ValType::I64])
}

fn file_stream<R: Read + Seek>(
    class: u32,
    base: u32,
    returned: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    field(class, FILE_STREAM, 0, code);
    code.extend([W::LocalTee(1), W::RefIsNull, W::If(BlockType::Empty)]);
    field(class, FILE_ENTRY, 0, code);
    code.extend([
        W::LocalTee(2),
        W::I32Const(MISSING_FILE),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    field(base, 0, 0, code);
    code.extend([
        W::Call(virtual_call(Builtin::Url, "getPath", STRING, linker)?),
        W::LocalSet(1),
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::FileNotFoundException),
        W::LocalGet(1),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(2),
        W::I32Const(HOST_FILE),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(base, 0, 0, code);
    code.extend([
        W::Call(virtual_call(Builtin::Url, "openStream", INPUT, linker)?),
        W::Else,
    ]);
    linker.resource_table()?.open_stream(2, 3, true, code);
    code.extend([W::End, W::LocalSet(1)]);
    store(class, FILE_STREAM, W::LocalGet(1), code);
    store(base, CONNECTED, W::I32Const(1), code);
    code.push(W::End);
    if returned {
        code.push(W::LocalGet(1));
    }
    Ok(vec![PAYLOAD, ValType::I32, ValType::I32])
}

fn content<R: Read + Seek>(
    base: u32,
    file: bool,
    operation: i32,
    narrow: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    if file {
        field(base, 0, 0, code);
        code.push(W::LocalSet(1));
        let url = linker.classes.load_builtin(Builtin::Url);
        field(
            linker.classes.load_builtin(Builtin::FileUrlConnection),
            FILE_ENTRY,
            0,
            code,
        );
        code.extend([
            W::LocalTee(3),
            W::I32Const(MISSING_FILE),
            W::I32Eq,
            W::If(BlockType::Empty),
            if narrow {
                W::I32Const(0)
            } else {
                W::I64Const(0)
            },
            W::Return,
            W::End,
            W::LocalGet(3),
            W::I32Const(0),
            W::I32GeS,
            W::If(BlockType::Result(ValType::I64)),
        ]);
        linker
            .resource_table()?
            .file_stat(3, operation == op::LAST_MODIFIED, code);
        code.push(W::Else);
        ordinary::source_chars(url, 1, linker, code)?;
        code.extend([
            W::I32Const(url::LOCAL_FILE),
            W::I32Const(i32::from(linker.classes.target_release())),
            W::Call(linker.import(Import::UrlText)),
            W::I32Const(operation),
            W::Call(linker.import(Import::FileUrlMetadata)),
            W::End,
        ]);
    } else {
        number(operation, W::I32Const(0), linker, code);
    }
    if narrow {
        code.extend([
            W::LocalTee(2),
            W::I64Const(i64::from(i32::MAX)),
            W::I64GtS,
            W::If(BlockType::Result(ValType::I32)),
            W::I32Const(-1),
            W::Else,
            W::LocalGet(2),
            W::I32WrapI64,
            W::End,
        ]);
    }
    Ok(vec![PAYLOAD, ValType::I64, ValType::I32])
}

fn http_stream<R: Read + Seek>(
    error: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let class = linker.classes.load_builtin(Builtin::LiveHttpUrlConnection);
    if !error {
        field(class, DO_INPUT, 0, code);
        code.extend([W::I32Eqz, W::If(BlockType::Empty)]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::ProtocolException),
            W::Call(concat::word(
                "Cannot read from URLConnection if doInput=false (call setDoInput(true))",
                linker,
            )),
            code,
        );
        code.push(W::End);
    }
    native(linker, code);
    code.extend([
        W::I32Const(i32::from(error)),
        W::Call(linker.import(Import::HttpUrlConnectionBody)),
        W::LocalSet(1),
        W::LocalSet(2),
    ]);
    if !error {
        output_retry(linker, code)?;
        code.extend([
            W::LocalGet(2),
            W::I32Const(400),
            W::I32GeS,
            W::If(BlockType::Empty),
        ]);
        let get_url = virtual_call(Builtin::UrlConnection, "getURL", "()Ljava/net/URL;", linker)?;
        code.extend([W::LocalGet(0), W::Call(get_url), W::LocalSet(3), W::End]);
        let url = linker.classes.load_builtin(Builtin::Url);
        ordinary::http_error(url, 3, 2, 4, linker, code)?;
    }
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::RefNull(NULL_REF),
        W::Return,
        W::End,
    ]);
    field(class, STREAM, 0, code);
    code.extend([
        W::LocalTee(4),
        W::RefIsNull,
        W::If(BlockType::Empty),
        W::LocalGet(1),
        W::StructNew(linker.builtin_instance(Builtin::Http(http::Class::IncomingStream))),
        W::LocalSet(4),
    ]);
    store(class, STREAM, W::LocalGet(4), code);
    code.extend([W::End, W::LocalGet(4)]);
    Ok(vec![
        ValType::Ref(RefType::EXTERNREF),
        ValType::I32,
        PAYLOAD,
        PAYLOAD,
        ValType::I32,
    ])
}

fn output_retry<R: Read + Seek>(linker: &mut Linker<R>, code: &mut Vec<W<'static>>) -> Result<()> {
    const STATUS: u32 = 2;
    const LOCATION: u32 = 3;
    const EXCEPTION: u32 = 4;
    const REASON: u32 = 5;
    code.extend([
        W::LocalGet(STATUS),
        W::I32Const(300),
        W::I32GeS,
        W::If(BlockType::Empty),
    ]);
    number(op::OUTPUT_RETRY, W::I32Const(0), linker, code);
    code.extend([W::I32WrapI64, W::LocalSet(REASON)]);
    for (kind, message) in [
        (
            url_output::RETRY_ORIGIN,
            "cannot retry due to server authentication, in streaming mode",
        ),
        (
            url_output::RETRY_PROXY,
            "cannot retry due to proxy authentication, in streaming mode",
        ),
        (
            url_output::RETRY_REDIRECT,
            "cannot retry due to redirection, in streaming mode",
        ),
    ] {
        code.extend([
            W::LocalGet(REASON),
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        let location = if kind == url_output::RETRY_REDIRECT {
            let header =
                virtual_call(Builtin::UrlConnection, "getHeaderField", STRING_KEY, linker)?;
            code.extend([
                W::LocalGet(0),
                W::Call(concat::word("Location", linker)),
                W::Call(header),
                W::LocalSet(LOCATION),
            ]);
            W::LocalGet(LOCATION)
        } else {
            W::RefNull(NULL_REF)
        };
        retry::throw(message, STATUS, location, EXCEPTION, linker, code);
        code.push(W::End);
    }
    code.push(W::End);
    Ok(())
}

fn nullable_chars<R: Read + Seek>(
    local: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::Ref(RefType::ARRAYREF))),
        W::RefNull(ARRAY_HEAP),
        W::Else,
        W::LocalGet(local),
    ]);
    code.extend(standard::backing(
        linker.runtime_string(),
        linker.classes.load("[C")?,
    ));
    code.push(W::End);
    Ok(())
}

fn indexed_header<R: Read + Seek>(
    key: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    native(linker, code);
    code.extend([
        W::LocalGet(1),
        W::I32Const(i32::from(key)),
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::Call(linker.import(Import::HttpUrlConnectionIndexedHeader)),
        W::LocalSet(2),
    ]);
    ordinary::optional_text(2, chars, string, code);
    Ok(vec![PAYLOAD])
}

fn text<R: Read + Seek>(
    operation: i32,
    params: u32,
    setter: bool,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<Vec<ValType>> {
    let value = params;
    let status = params + 1;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    if matches!(operation, op::SET_REQUEST_HEADER | op::ADD_REQUEST_HEADER) {
        nonnull(1, linker, code);
    }
    native(linker, code);
    code.push(W::I32Const(operation));
    if params > 1 {
        nullable_chars(1, linker, code)?;
    } else if operation == op::RESPONSE_HEADER {
        code.push(W::Call(concat::word("content-type", linker)));
        code.extend(standard::backing(string, chars));
    } else {
        code.push(W::RefNull(ARRAY_HEAP));
    }
    if params > 2 {
        nullable_chars(2, linker, code)?;
    } else {
        code.push(W::RefNull(ARRAY_HEAP));
    }
    code.extend([
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::Call(linker.import(Import::HttpUrlConnectionText)),
        W::LocalSet(value),
        W::LocalTee(status),
        W::I32Const(op::ALREADY_CONNECTED),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    let (kind, message) = if operation == op::SET_REQUEST_METHOD {
        (
            Builtin::ProtocolException,
            "Can't reset method: already connected",
        )
    } else {
        (Builtin::IllegalStateException, "Already connected")
    };
    exceptions::throw_new_with_message(
        linker.exception(kind),
        W::Call(concat::word(message, linker)),
        code,
    );
    code.extend([
        W::End,
        W::LocalGet(status),
        W::I32Const(op::BAD_HEADER),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    throw(Builtin::IllegalArgumentException, linker, code);
    code.push(W::End);
    if operation == op::SET_REQUEST_METHOD {
        code.extend([
            W::LocalGet(status),
            W::I32Const(op::BAD_METHOD),
            W::I32Eq,
            W::If(BlockType::Empty),
            W::Call(concat::word("Invalid HTTP method: ", linker)),
        ]);
        concat::object_string(1, linker, code)?;
        code.extend([W::Call(linker.concatenate_strings(2)), W::LocalSet(value)]);
        exceptions::throw_new_with_message(
            linker.exception(Builtin::ProtocolException),
            W::LocalGet(value),
            code,
        );
        code.push(W::End);
    }
    if !setter {
        ordinary::optional_text(value, chars, string, code);
    }
    Ok(vec![PAYLOAD, ValType::I32])
}
