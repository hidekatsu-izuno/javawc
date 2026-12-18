//! URL values built from Java strings, with file and HTTP input streams.

use super::*;
use crate::wasm::{
    archive_runtime::url as abi,
    bytecode::{arrays::ARRAY_HEAP, filesystem::path, standard},
};
use wasm_encoder::RefType;

pub(super) const ENTRY: i32 = i32::MIN;
const TEXT: u32 = 4;
const STATUS: u32 = 5;
pub(super) const LOCALS: [ValType; 4] = [
    PAYLOAD,
    ValType::I32,
    ValType::Ref(RefType::EXTERNREF),
    PAYLOAD,
];

// Consume a nested archive address (char[]) and leave its resource table
// index or -1. Never interpret a nested: path as a host file name.
pub(super) fn nested_index<R: Read + Seek>(
    url: u32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    // An indexed nested archive keeps its own nested: URL identity,
    // while streams read the entry from the virtualized outer archive.
    code.extend([
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::I32Const(abi::NESTED_ARCHIVE),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::UrlText)),
        W::LocalTee(scratch),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(-1),
        W::Else,
        W::LocalGet(scratch),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::Call(linker.resource_url_by_address()),
        W::LocalTee(scratch),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::I32)),
        W::I32Const(-1),
        W::Else,
    ]);
    field(url, 0, scratch, code);
    code.extend([W::End, W::End]);
    Ok(())
}

pub(super) fn construct<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    mut code: Vec<W<'static>>,
) -> Result<Body> {
    const TEXT: u32 = 2;
    const STATUS: u32 = 3;
    let chars = linker.classes.load("[C")?;
    let string = linker.runtime_string();
    let boot = linker.classes.separate_application_loader();
    code.extend([
        W::LocalGet(1),
        W::RefIsNull,
        W::If(BlockType::Result(ValType::Ref(RefType::ARRAYREF))),
        W::RefNull(ARRAY_HEAP),
        W::Else,
        W::LocalGet(1),
    ]);
    code.extend(standard::backing(string, chars));
    code.extend([
        W::End,
        W::ArrayNewFixed {
            array_type_index: chars,
            array_size: 0,
        },
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(if boot {
            Import::BootUrlParse
        } else {
            Import::UrlParse
        })),
        W::LocalSet(TEXT),
        W::LocalTee(STATUS),
        W::If(BlockType::Empty),
    ]);
    optional_text(TEXT, chars, string, &mut code);
    code.push(W::LocalSet(TEXT));
    let malformed = linker.exception(Builtin::MalformedURLException);
    let null_pointer = linker.exception(Builtin::NullPointerException);
    code.extend([
        W::LocalGet(STATUS),
        W::I32Const(2),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    code.extend(exceptions::new_throwable(
        null_pointer,
        W::RefNull(NULL_REF),
        W::LocalGet(TEXT),
        true,
    ));
    code.extend([W::Else, W::RefNull(NULL_REF), W::End]);
    code.push(W::LocalSet(4));
    code.extend(exceptions::new_throwable(
        malformed,
        W::LocalGet(4),
        W::LocalGet(TEXT),
        true,
    ));
    code.extend([W::Throw(TAG), W::End]);
    for (slot, value) in [(0, W::I32Const(ENTRY)), (3, W::LocalGet(1))] {
        code.extend([
            W::LocalGet(0),
            W::RefCastNonNull(HeapType::Concrete(class)),
            value,
            W::StructSet {
                struct_type_index: class,
                field_index: slot,
            },
        ]);
    }
    code.extend([
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
        W::LocalGet(TEXT),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::StructSet {
            struct_type_index: class,
            field_index: 1,
        },
        W::LocalGet(0),
        W::RefCastNonNull(HeapType::Concrete(class)),
    ]);
    component(class, abi::PROTOCOL, TEXT, linker, &mut code)?;
    code.extend([W::StructSet {
        struct_type_index: class,
        field_index: 2,
    }]);
    if boot {
        // Keep ordinary component access for unmatched URLs, including
        // references and queries. Only indexed archive URLs carry an id.
        protocol(class, "nested", linker, &mut code)?;
        code.push(W::If(BlockType::Empty));
        field(class, 1, 0, &mut code);
        code.extend(standard::backing(string, chars));
        nested_index(class, TEXT, linker, &mut code)?;
        let cast = W::RefCastNonNull(HeapType::Concrete(class));
        code.extend([
            W::LocalTee(STATUS),
            W::I32Const(0),
            W::I32GeS,
            W::If(BlockType::Empty),
            W::LocalGet(0),
            cast.clone(),
        ]);
        component(class, abi::PATH, TEXT, linker, &mut code)?;
        code.extend([
            W::StructSet {
                struct_type_index: class,
                field_index: 3,
            },
            W::LocalGet(0),
            cast,
            W::LocalGet(STATUS),
            W::StructSet {
                struct_type_index: class,
                field_index: 0,
            },
            W::End,
            W::End,
        ]);
    }
    code.push(W::End);
    Ok(Body::new([PAYLOAD, ValType::I32, PAYLOAD], code))
}

pub(super) fn branch<R: Read + Seek>(
    method: UrlMethod,
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<bool> {
    let component_kind = match method {
        UrlMethod::EntryPath => Some(abi::PATH),
        UrlMethod::FilePath => Some(abi::FILE),
        UrlMethod::Host => Some(abi::HOST),
        UrlMethod::AbsentString(kind) => Some(kind),
        _ => None,
    };
    if component_kind.is_none()
        && !matches!(
            method,
            UrlMethod::Port | UrlMethod::DefaultPort | UrlMethod::OpenStream
        )
    {
        return Ok(false);
    }
    field(class, 0, 0, code);
    code.extend([
        W::I32Const(super::parts::ENTRY),
        W::I32LeS,
        W::If(BlockType::Empty),
    ]);
    if let Some(kind) = component_kind {
        component(class, kind, TEXT, linker, code)?;
    } else if matches!(method, UrlMethod::OpenStream) {
        open_stream(class, linker, code)?;
    } else {
        source_chars(class, 0, linker, code)?;
        code.extend([
            W::I32Const(i32::from(matches!(method, UrlMethod::DefaultPort))),
            W::I32Const(i32::from(linker.classes.target_release())),
            W::Call(linker.import(Import::UrlPort)),
        ]);
    }
    code.extend([W::Return, W::End]);
    Ok(true)
}

pub(super) fn optional_text(local: u32, chars: u32, string: u32, code: &mut Vec<W<'static>>) {
    code.extend([
        W::LocalGet(local),
        W::RefIsNull,
        W::If(BlockType::Result(PAYLOAD)),
        W::RefNull(NULL_REF),
        W::Else,
        W::LocalGet(local),
        W::RefCastNonNull(HeapType::Concrete(chars)),
        W::StructNew(string),
        W::End,
    ]);
}

pub(super) fn source_chars<R: Read + Seek>(
    class: u32,
    receiver: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    source_string(class, receiver, code);
    code.extend(standard::backing(
        linker.runtime_string(),
        linker.classes.load("[C")?,
    ));
    Ok(())
}

pub(super) fn source_string(class: u32, receiver: u32, code: &mut Vec<W<'static>>) {
    field(class, 0, receiver, code);
    code.extend([
        W::I32Const(super::parts::ENTRY),
        W::I32Eq,
        W::If(BlockType::Result(PAYLOAD)),
    ]);
    field(class, 1, receiver, code);
    code.push(W::Else);
    field(class, 3, receiver, code);
    code.push(W::End);
}

fn component<R: Read + Seek>(
    class: u32,
    kind: i32,
    scratch: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    source_chars(class, 0, linker, code)?;
    code.extend([
        W::I32Const(kind),
        W::I32Const(i32::from(linker.classes.target_release())),
        W::Call(linker.import(Import::UrlText)),
        W::LocalSet(scratch),
    ]);
    optional_text(
        scratch,
        linker.classes.load("[C")?,
        linker.runtime_string(),
        code,
    );
    Ok(())
}

pub(super) fn protocol<R: Read + Seek>(
    class: u32,
    scheme: &str,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    let equal = virtual_call(Builtin::String, "equals", "(Ljava/lang/Object;)Z", linker)?;
    code.push(W::Call(concat::word(scheme, linker)));
    field(class, 2, 0, code);
    code.push(W::Call(equal));
    Ok(())
}

fn open_stream<R: Read + Seek>(
    class: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    protocol(class, "file", linker, code)?;
    code.push(W::If(BlockType::Empty));
    component(class, abi::LOCAL_FILE, TEXT, linker, code)?;
    code.extend([W::LocalTee(TEXT), W::RefIsNull, W::If(BlockType::Empty)]);
    field(class, 1, 0, code);
    code.push(W::LocalSet(TEXT));
    exceptions::throw_new_with_message(
        linker.exception(Builtin::FileNotFoundException),
        W::LocalGet(TEXT),
        code,
    );
    code.push(W::End);
    let input = Builtin::NioPath(path::Class::FileInput);
    let instance = linker.builtin_instance(input);
    let init = linker
        .construct(
            class,
            &MethodRef {
                class: input.name().into(),
                name: "<init>".into(),
                descriptor: "(Ljava/lang/String;)V".into(),
            },
            instance,
            instance,
        )?
        .expect("FileInputStream constructor");
    code.extend([
        W::StructNewDefault(instance),
        W::LocalTee(STATUS + 2),
        W::LocalGet(TEXT),
        W::Call(init),
        W::LocalGet(STATUS + 2),
    ]);
    super::super::buffered::wrap(
        linker.builtin_instance(Builtin::BufferedInputStream),
        linker.classes.load("[B")?,
        code,
    );
    code.extend([W::Return, W::End]);

    protocol(class, "http", linker, code)?;
    protocol(class, "https", linker, code)?;
    code.push(W::I32Or);
    protocol(class, "jar", linker, code)?;
    code.extend([
        W::I32Or,
        W::If(BlockType::Empty),
        W::LocalGet(0),
        W::Call(virtual_call(
            Builtin::Url,
            "openConnection",
            "()Ljava/net/URLConnection;",
            linker,
        )?),
        W::Call(virtual_call(
            Builtin::UrlConnection,
            "getInputStream",
            "()Ljava/io/InputStream;",
            linker,
        )?),
        W::Return,
        W::End,
    ]);
    field(class, 1, 0, code);
    let open = virtual_call(
        Builtin::Url,
        "openStream",
        "()Ljava/io/InputStream;",
        linker,
    )?;
    code.extend([
        W::Call(linker.resource_url_by_address()),
        W::LocalTee(TEXT),
        W::RefIsNull,
        W::I32Eqz,
        W::If(BlockType::Empty),
        W::LocalGet(TEXT),
        W::Call(open),
        W::Return,
        W::End,
    ]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IOException),
        W::Call(concat::word("URL protocol has no stream handler", linker)),
        code,
    );
    code.push(W::Unreachable);
    Ok(())
}

pub(super) fn http_error<R: Read + Seek>(
    url: u32,
    receiver: u32,
    status: u32,
    text: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    code.extend([
        W::LocalGet(status),
        W::I32Const(0),
        W::I32LtS,
        W::If(BlockType::Empty),
    ]);
    transport_error(status, linker, code)?;
    code.extend([
        W::End,
        W::LocalGet(status),
        W::I32Const(400),
        W::I32GeS,
        W::If(BlockType::Empty),
    ]);
    code.extend([
        W::LocalGet(status),
        W::I32Const(404),
        W::I32Eq,
        W::LocalGet(status),
        W::I32Const(410),
        W::I32Eq,
        W::I32Or,
        W::If(BlockType::Empty),
    ]);
    field(url, 1, receiver, code);
    code.push(W::LocalSet(text));
    exceptions::throw_new_with_message(
        linker.exception(Builtin::FileNotFoundException),
        W::LocalGet(text),
        code,
    );
    code.push(W::End);
    let integer = linker.call(
        0,
        &MethodRef {
            class: "java/lang/Integer".into(),
            name: "toString".into(),
            descriptor: "(I)Ljava/lang/String;".into(),
        },
        false,
    )?;
    code.extend([
        W::Call(concat::word("Server returned HTTP response code: ", linker)),
        W::LocalGet(status),
        W::Call(integer),
        W::Call(concat::word(" for URL: ", linker)),
    ]);
    field(url, 1, receiver, code);
    code.extend([W::Call(linker.concatenate_strings(4)), W::LocalSet(text)]);
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IOException),
        W::LocalGet(text),
        code,
    );
    code.push(W::End);
    Ok(())
}

pub(super) fn transport_error<R: Read + Seek>(
    status: u32,
    linker: &mut Linker<R>,
    code: &mut Vec<W<'static>>,
) -> Result<()> {
    use super::super::super::crypto::Class;
    use crate::wasm::archive_runtime::url_connection as connection;
    use crate::wasm::archive_runtime::url_output as output;
    let release = linker.classes.target_release();
    for (kind, protocol) in [
        (connection::MISSING_HTTP_HOST, "http"),
        (connection::MISSING_HTTPS_HOST, "https"),
    ] {
        code.extend([
            W::LocalGet(status),
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        let cause = concat::word(&format!("protocol = {protocol} host = null"), linker);
        code.extend(exceptions::new_throwable(
            linker.exception(Builtin::IllegalArgumentException),
            W::RefNull(NULL_REF),
            W::Call(cause),
            false,
        ));
        if release >= 17 {
            code.extend(exceptions::new_throwable(
                linker.exception(Builtin::IOException),
                W::Nop,
                W::Call(concat::word("Failed to select a proxy", linker)),
                true,
            ));
        }
        code.extend([W::Throw(TAG), W::End]);
    }
    for (kind, exception, detail) in [
        (
            connection::SOCKS4_UNRESOLVED,
            Builtin::Crypto(Class::UnknownHostException),
            "Unresolved SOCKS V4 destination",
        ),
        (
            connection::SOCKS_FAILURE,
            Builtin::Crypto(Class::SocketException),
            "SOCKS connection failed",
        ),
        (
            output::INCOMPLETE_STREAM,
            Builtin::IOException,
            "Incomplete output stream",
        ),
        (
            output::INSUFFICIENT_STREAM,
            Builtin::IOException,
            "insufficient data written",
        ),
        (
            output::RESPONSE_DISABLED,
            Builtin::ProtocolException,
            "cannot write to a URLConnection if doOutput=false - call setDoOutput(true)",
        ),
        (
            output::RESPONSE_TRACE,
            Builtin::ProtocolException,
            "HTTP method TRACE doesn't support output",
        ),
    ]
    .into_iter()
    .chain(
        connection::SOCKS_ERRORS
            .iter()
            .map(|&(status, message)| (status, Builtin::Crypto(Class::SocketException), message)),
    ) {
        code.extend([
            W::LocalGet(status),
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        let detail = concat::word(detail, linker);
        exceptions::throw_new_with_message(linker.exception(exception), W::Call(detail), code);
        code.push(W::End);
    }
    code.extend([
        W::LocalGet(status),
        W::I32Const(crate::wasm::archive_runtime::url_auth::TOO_MANY_ATTEMPTS),
        W::I32Eq,
        W::If(BlockType::Empty),
    ]);
    let prefix = if release >= 21 {
        "Server redirected too many times ("
    } else {
        "Server redirected too many  times ("
    };
    let integer = linker.call(
        0,
        &MethodRef {
            class: "java/lang/Integer".into(),
            name: "toString".into(),
            descriptor: "(I)Ljava/lang/String;".into(),
        },
        false,
    )?;
    exceptions::throw_new_with_detail(
        linker.exception(Builtin::ProtocolException),
        [
            W::Call(concat::word(prefix, linker)),
            W::Call(linker.import(Import::HttpUrlRedirectLimit)),
            W::Call(integer),
            W::Call(concat::word(")", linker)),
            W::Call(linker.concatenate_strings(3)),
        ],
        code,
    );
    code.push(W::End);
    let timeout = linker.exception(Builtin::Crypto(Class::SocketTimeout));
    if release == 8 {
        code.extend([
            W::LocalGet(status),
            W::I32Const(crate::wasm::archive_runtime::url_connection::TLS_HANDSHAKE_TIMEOUT),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        let detail = concat::word("Read timed out", linker);
        socket_timeout(timeout, detail, code);
        code.extend(exceptions::new_throwable(
            linker.exception(Builtin::Crypto(Class::SslException)),
            W::Nop,
            W::Call(detail),
            true,
        ));
        code.extend([W::Throw(TAG), W::End]);
    }
    let connect_message = if release < 17 {
        "connect timed out"
    } else {
        "Connect timed out"
    };
    for (kind, detail) in [
        (
            crate::wasm::archive_runtime::HTTP_CONNECT_TIMEOUT,
            connect_message,
        ),
        (crate::wasm::archive_runtime::HTTP_TIMEOUT, "Read timed out"),
    ] {
        code.extend([
            W::LocalGet(status),
            W::I32Const(kind),
            W::I32Eq,
            W::If(BlockType::Empty),
        ]);
        socket_timeout(timeout, concat::word(detail, linker), code);
        code.extend([W::Throw(TAG), W::End]);
    }
    exceptions::throw_new_with_message(
        linker.exception(Builtin::IOException),
        W::Call(concat::word("Failed to open URL", linker)),
        code,
    );
    Ok(())
}

// SocketTimeoutException inherits bytesTransferred from InterruptedIOException.
// The Java 8 TLS path uses the instance as a cause instead of throwing it directly.
fn socket_timeout(class: u32, message: u32, code: &mut Vec<W<'static>>) {
    let [cause, trace, detail, flags, suppressed, construct] =
        exceptions::new_throwable(class, W::RefNull(NULL_REF), W::Call(message), true);
    code.extend([
        cause,
        trace,
        detail,
        flags,
        suppressed,
        W::I32Const(0),
        construct,
    ]);
}
