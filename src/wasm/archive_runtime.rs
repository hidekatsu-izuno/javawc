//! Core imports used by the Rust runtime for compiled JVM archives.

pub mod tls_algorithms;

pub mod rmi {
    // Only used by RmiRegistryCall. The flag describes the bound reference,
    // independent of the connection used to send the registry update.
    pub const TLS_TARGET: i32 = 1 << 8;
}

pub mod bidi {
    pub const LENGTH: i32 = 0;
    pub const BASE: i32 = 1;
    pub const DIRECTION: i32 = 2;
    pub const LEVEL: i32 = 3;
    pub const RUNS: i32 = 4;
    pub const RUN_START: i32 = 5;
    pub const RUN_LIMIT: i32 = 6;
    pub const RUN_LEVEL: i32 = 7;
}
pub mod calendar;
pub mod charset_encoder;
pub use encoding_rs::java::{charset_decoder, charsets, double_byte, single_byte};
pub mod chrono;
pub mod class_file;
pub mod collation_cursor {
    pub const NEXT: i32 = 0;
    pub const PREVIOUS: i32 = 1;
    pub const RESET: i32 = 2;
    pub const GET: i32 = 3;
    pub const SET: i32 = 4;
    pub const MAX: i32 = 5;
}
pub mod filesystem;
/// Operations sharing the JndiLdap import with the distinguished-name codec.
pub mod ldap_control {
    pub const PAGE: i32 = 30;
    pub const PAGE_RESPONSE: i32 = 31;
    pub const SORT_KEY: i32 = 32;
    pub const SORT: i32 = 33;
    pub const SORT_RESPONSE: i32 = 34;
}
pub mod form_url;
pub(crate) mod gregorian;
// Internal BufferedImage storage codes. GRAY2 and GRAY4 expose TYPE_BYTE_BINARY.
pub mod image_storage {
    pub const GRAY2: i32 = 14;
    pub const GRAY4: i32 = 15;
    // TYPE_CUSTOM. The low half holds linear gray, the high half holds alpha.
    pub const GRAY_ALPHA8: i32 = 16;
    pub const GRAY_ALPHA16: i32 = 17;
    // TYPE_BYTE_INDEXED with the 256-entry sRGB gray ramp.
    pub const GRAY_INDEXED: i32 = 18;
    // TYPE_CUSTOM, packed K:C:M:Y. The high byte is black, not alpha.
    pub const CMYK8: i32 = 19;
    // Only for reads into an existing destination. Eight trailing row
    // masks select the pixels to update in the repeating Adam7 grid.
    pub const SPARSE_RGB:i32=256;
    pub const SPARSE_SAMPLE:i32=257;
    // The host updated the supplied destination array directly.
    pub const BANDS_WRITTEN: i32 = 258;
    pub const BAND_OPTIONS: usize = 28;
    // BMP readers advertising this marker in slot 14 can receive custom
    // byte offsets in the low three bytes of the result's format word.
    pub const BMP_LAYOUT_REQUEST: i32 = -2;
    pub const BMP_LAYOUT: i32 = 1 << 24;
    // Low byte contains the internal RGB, RGBA or associated RGBA kind.
    pub const TIFF_LAYOUT: i32 = 1 << 25;
    // Header words before the ARGB entries of a custom IndexColorModel.
    pub const PALETTE_TRANSPARENCY: i32 = 0;
    pub const PALETTE_TRANSPARENT: i32 = 1;
    pub const PALETTE_GRAY: i32 = 2;
    pub const PALETTE_START: i32 = 3;
}
pub mod input_stream_reader;
pub mod instant;
pub mod jar_manifest;
pub mod legacy_time_zone;
pub mod local_date;
pub mod locale_display {
    // Values 0 and 1 are also used by previously compiled archives.
    pub const LANGUAGE: i32 = 0;
    pub const COUNTRY: i32 = 1;
    pub const SCRIPT: i32 = 2;
    pub const VARIANT: i32 = 3;
    pub const NAME: i32 = 4;
}

pub mod locale_builder {
    pub const LANGUAGE: i32 = 1;
    pub const SCRIPT: i32 = 2;
    pub const REGION: i32 = 3;
    pub const VARIANT: i32 = 4;
    pub const TAG: i32 = 5;
    pub const LOCALE: i32 = 6;
    pub const EXTENSION: i32 = 7;
    pub const KEYWORD: i32 = 8;
    pub const ADD: i32 = 9;
    pub const REMOVE: i32 = 10;
    pub const CLEAR: i32 = 11;
    pub const CLEAR_EXTENSIONS: i32 = 12;
}
pub mod management;
pub mod math;
pub mod method_metadata;
pub mod module_access;
pub mod nio_socket;
pub mod resources;
pub mod rest_media;
pub mod stream_tokenizer;
pub mod symbol;
pub mod native_library {
    pub const LOAD_PATH: i32 = 0;
    pub const LOAD_NAME: i32 = 1;
    pub const MAP_NAME: i32 = 2;

    pub const MAPPED: i32 = 0;
    pub const BAD_NAME: i32 = 1;
    pub const UNBOUND: i32 = 2;
}
pub mod sql_date_time {
    pub const DATE: i32 = 0;
    pub const TIME: i32 = 1;
    pub const TIMESTAMP: i32 = 2;

    pub const BAD_FORMAT: i32 = 1;
    pub const BAD_NUMBER: i32 = 2;
}
mod servlet;
pub mod stack_trace;
pub mod uri;

pub mod url {
    pub const PROTOCOL: i32 = 0;
    pub const AUTHORITY: i32 = 1;
    pub const HOST: i32 = 2;
    pub const USER_INFO: i32 = 3;
    pub const PATH: i32 = 4;
    pub const FILE: i32 = 5;
    pub const QUERY: i32 = 6;
    pub const REF: i32 = 7;
    pub const LOCAL_FILE: i32 = 8;
    pub const MIME_NAME: i32 = 9;
    pub const MIME_PREFIX: i32 = 10;
    pub const DIRECTORY_ADDRESS: i32 = 11;
    pub const DIRECTORY_ROOT: i32 = 12;
    pub const LOADER_ROOT: i32 = 13;
    pub const WEB_LOADER_ROOT: i32 = 14;
    pub const NESTED_ARCHIVE: i32 = 15;
}

pub mod url_connection {
    pub const DISCONNECT: i32 = 0;
    pub const CONNECTED: i32 = 1;
    pub const CONNECT: i32 = 2;
    pub const RESPONSE_CODE: i32 = 3;
    pub const CONTENT_LENGTH: i32 = 4;
    pub const LAST_MODIFIED: i32 = 5;
    pub const SET_FOLLOW: i32 = 6;
    pub const GET_FOLLOW: i32 = 7;
    pub const SET_CONNECT_TIMEOUT: i32 = 8;
    pub const SET_READ_TIMEOUT: i32 = 9;
    pub const SET_DO_OUTPUT: i32 = 10;
    pub const OUTPUT_RETRY: i32 = 11;
    pub const AUTH_STARTED: i32 = 12;
    pub const USING_PROXY: i32 = 13;
    pub const AUTH_PROXY_PORT: i32 = 14;
    pub const CANCEL_SOCKS_AUTH: i32 = 15;

    pub const REQUEST_METHOD: i32 = 0;
    pub const SET_REQUEST_METHOD: i32 = 1;
    pub const GET_REQUEST_HEADER: i32 = 2;
    pub const SET_REQUEST_HEADER: i32 = 3;
    pub const ADD_REQUEST_HEADER: i32 = 4;
    pub const RESPONSE_HEADER: i32 = 5;
    pub const REDIRECT_LOCATION: i32 = 6;
    pub const RESPONSE_MESSAGE: i32 = 7;
    pub const AUTH_PROXY_HOST: i32 = 8;

    pub const ALREADY_CONNECTED: i32 = 1;
    pub const BAD_METHOD: i32 = 2;
    pub const BAD_HEADER: i32 = 3;
    pub const IGNORED_HEADER: i32 = 4;
    pub const TLS_HANDSHAKE_TIMEOUT: i32 = -11;
    pub const MISSING_HTTP_HOST: i32 = -17;
    pub const MISSING_HTTPS_HOST: i32 = -18;
    pub const SOCKS_FAILURE: i32 = -100;
    pub const SOCKS_NO_METHOD: i32 = -110;
    pub const SOCKS_AUTH_FAILED: i32 = -111;
    pub const SOCKS_BAD_REPLY: i32 = -112;
    pub const SOCKS_BAD_ADDRESS: i32 = -113;
    pub const SOCKS4_IPV4: i32 = -114;
    pub const SOCKS4_VERSION: i32 = -115;
    pub const SOCKS4_STATUS: i32 = -116;
    pub const SOCKS4_REJECTED: i32 = -117;
    pub const SOCKS4_UNREACHABLE: i32 = -118;
    pub const SOCKS4_AUTH_FAILED: i32 = -119;
    pub const SOCKS4_UNRESOLVED: i32 = -120;
    // RFC 1928 reply codes 1..8 map to SOCKS_FAILURE minus the wire value.
    pub const SOCKS_ERRORS: &[(i32, &str)] = &[
        (SOCKS_FAILURE - 1, "SOCKS server general failure"),
        (SOCKS_FAILURE - 2, "SOCKS: Connection not allowed by ruleset"),
        (SOCKS_FAILURE - 3, "SOCKS: Network unreachable"),
        (SOCKS_FAILURE - 4, "SOCKS: Host unreachable"),
        (SOCKS_FAILURE - 5, "SOCKS: Connection refused"),
        (SOCKS_FAILURE - 6, "SOCKS: TTL expired"),
        (SOCKS_FAILURE - 7, "SOCKS: Command not supported"),
        (SOCKS_FAILURE - 8, "SOCKS: address type not supported"),
        (SOCKS_NO_METHOD, "SOCKS : No acceptable methods"),
        (SOCKS_AUTH_FAILED, "SOCKS : authentication failed"),
        (SOCKS_BAD_REPLY, "Malformed reply from SOCKS server"),
        (SOCKS_BAD_ADDRESS, "Reply from SOCKS server contains wrong code"),
        (SOCKS4_IPV4, "SOCKS V4 requires IPv4 only addresses"),
        (SOCKS4_VERSION, "Reply from SOCKS server has bad version"),
        (SOCKS4_STATUS, "Reply from SOCKS server contains bad status"),
        (SOCKS4_REJECTED, "SOCKS request rejected"),
        (SOCKS4_UNREACHABLE, "SOCKS server couldn't reach destination"),
        (SOCKS4_AUTH_FAILED, "SOCKS authentication failed"),
    ];
    pub const SOCKS_PASSWORD: i32 = 2;
}

pub mod url_auth {
    pub const TOO_MANY_ATTEMPTS: i32 = -16;
}

pub mod url_output {
    pub const DISABLED: i32 = 1;
    pub const INPUT_STARTED: i32 = 2;
    pub const TRACE: i32 = 3;
    pub const CAPACITY: i32 = 4;
    pub const TOO_MANY_BYTES: i32 = 5;
    pub const INSUFFICIENT_BYTES: i32 = 6;
    pub const STREAM_CLOSED: i32 = 7;
    pub const WRITE_FAILED: i32 = 8;

    pub const INCOMPLETE_STREAM: i32 = -12;
    pub const INSUFFICIENT_STREAM: i32 = -13;
    pub const RESPONSE_DISABLED: i32 = -14;
    pub const RESPONSE_TRACE: i32 = -15;

    pub const FIXED_INT: i32 = 0;
    pub const FIXED_LONG: i32 = 1;
    pub const CHUNKED: i32 = 2;
    pub const RETRY_ORIGIN: i32 = 1;
    pub const RETRY_PROXY: i32 = 2;
    pub const RETRY_REDIRECT: i32 = 3;

    pub const FLUSH: i32 = 0;
    pub const CLOSE: i32 = 1;
    pub const IGNORE_WRITES: i32 = 2;
}
pub mod web;
pub mod zoned_date_time;

pub(crate) use servlet::matches_path as matches_servlet_path;
pub use servlet::{
    FilterMapping, FilterTarget, MultipartConfig, ServletAccess, ServletBasicConfig,
    ServletDescriptorSecurity, ServletMappings, ServletRoleConstraint, ServletRoleReferences,
    ServletSecurityPolicy, ServletTransportPolicy, SessionSettings, TomcatContext, valid_url_pattern,
};

pub mod zip_codec {
    pub const ADLER: i32 = 0;
    pub const RESET: i32 = 1;
    pub const END: i32 = 2;
}

pub mod zip_file {
    pub const RELEASE_STRING: i32 = 1;
    pub const RELEASE_INTEGER: i32 = 2;
    pub const RELEASE_INVALID: i32 = 3;
    pub const RELEASE_ARGUMENT: i32 = -1;
    pub const RELEASE_NUMBER: i32 = -2;
    pub const RELEASE_IO: i32 = -3;

    // Timed ZIP imports originally exchanged epoch milliseconds. New modules
    // retain local DOS fields until a caller requests an instant.
    pub const RAW_DOS: i32 = 2;
    pub const LEGACY: i32 = 1;

    pub const OPEN_READ: i32 = 1;
    pub const OPEN_DELETE: i32 = 4;
    pub const LOOKUP_ENCODED: i32 = 2;
    pub const LOOKUP_UNMAPPABLE: i32 = -2;

    pub const OPEN_MISSING: i32 = -1;
    pub const OPEN_DENIED: i32 = -2;
    pub const OPEN_DIRECTORY: i32 = -3;
    pub const OPEN_EMPTY: i32 = -4;
    pub const OPEN_BAD: i32 = -5;
    pub const OPEN_INVALID_PATH: i32 = -6;
    pub const OPEN_IO: i32 = -7;

    pub const AVAILABLE: i32 = 0;
    pub const SKIP: i32 = 1;
    pub const CLOSE: i32 = 2;

    pub const EOF: i32 = -1;
    pub const STREAM_CLOSED: i32 = -2;
    pub const ZIP_CLOSED: i32 = -3;
    pub const BAD_ENTRY: i32 = -4;
    pub const OFFSET: i32 = -5;
    pub const NEGATIVE_SKIP: i32 = -6;
    pub const INPUT_IO: i32 = -7;
    pub const SIGNED_METADATA: i32 = -8;
    pub const SIGNED_MANIFEST: i32 = -9;
    pub const SIGNED_ENTRY: i32 = -10;
}

/// Runtime counterpart of the classfile namespace mapping. Class resources
/// are looked up by internal name while reflection accepts binary names.
pub fn jakarta_alias(name: &str, resource: bool) -> Option<String> {
    let (base, separator, tail) = if resource {
        (name.strip_suffix(".class")?, '/', ".class")
    } else {
        (name, '.', "")
    };
    let suffix = crate::java::classfile::jakarta_suffix(base, separator)?;
    Some(format!("jakarta{separator}{suffix}{tail}"))
}

/// Return the array rank, primitive descriptor (zero for references), and
/// binary component name using the spelling accepted by Class.forName.
pub fn class_name_parts(name: &[u16]) -> Option<(u8, u8, &[u16])> {
    let rank = u8::try_from(name.iter().take_while(|&&c| c == u16::from(b'[')).count()).ok()?;
    match (rank, &name[usize::from(rank)..]) {
        (0, name) if valid_binary_class_name(name) => Some((0, 0, name)),
        (1.., [tag, leaf @ .., end])
            if *tag == u16::from(b'L')
                && *end == u16::from(b';')
                && valid_binary_class_name(leaf) =>
        {
            Some((rank, 0, leaf))
        }
        (1.., [unit]) => {
            let tag = u8::try_from(*unit).ok()?;
            b"BCDFIJSZ".contains(&tag).then_some((rank, tag, &[]))
        }
        _ => None,
    }
}

/// Test a binary name against the runtime SDK without linking class mirrors
/// or initializing classes in the requesting application.
pub fn platform_class_exists(name: &[u16], release: u16) -> bool {
    let Some((_, primitive, leaf)) = class_name_parts(name) else {
        return false;
    };
    primitive != 0
        || String::from_utf16(leaf).is_ok_and(|binary| {
            super::bytecode::declarations::platform_class_exists(release, &binary.replace('.', "/"))
        })
}

pub fn valid_binary_class_name(name: &[u16]) -> bool {
    !name.is_empty()
        && name[0] != u16::from(b'.')
        // Modified UTF-8 can represent embedded NULs. HotSpot rejects
        // a NUL immediately before a separator or the end of the name.
        && name.last() != Some(&0)
        && !name.windows(2).any(|pair| matches!(pair, [0 | 46, 46]))
        && !name.iter().any(|&unit| matches!(unit, 47 | 59 | 91))
}

pub mod compiler_files {
    pub const LIST: i32 = 0;
    pub const FIND_JAVA: i32 = 1;
    pub const FIND_RESOURCE: i32 = 2;
    pub const RECURSE: i32 = 1 << 4;
    pub const BAD_NAME: i32 = 1;
    pub const IO_ERROR: i32 = 2;
}

pub mod compiler_modules {
    pub const FIND_NAME: i32 = 0;
    pub const FIND_FILE: i32 = 1;
    pub const FIND_ARCHIVE: i32 = 2;
    pub const LIST: i32 = 3;
    pub const SET: i32 = 4;
    pub const FIND_SYSTEM_FILE: i32 = 5;
    pub const OUTPUT: i32 = 0;
    pub const BINARY_PATH: i32 = 1;
    pub const SOURCE_PATH: i32 = 2;
    pub const BAD_PATH: i32 = 1;
    pub const IO_ERROR: i32 = 2;
}

pub const MODULE: &str = "javawc:archive-runtime";
pub const STRIPPED_ASSERTIONS_SECTION: &str = "javawc-stripped-assertions";
pub const ASSERTION_OPTIONS_ENV: &str = "JAVAWC_ASSERTION_OPTIONS";
pub const BROWSER_SECTION: &str = "javawc-browser-v1";
pub const COMMAND_SECTION: &str = "javawc-archive-command";
pub const SERVLET_SECTION: &str = "javawc-archive-servlet";
pub const CLASS_BINDINGS_SECTION: &str = "javawc-class-bindings";
pub const SERVLET_START: &str = "javawc-servlet-start";
pub const SERVLET_HANDLE: &str = "javawc-servlet-handle";
pub const SERVLET_RELEASE_REQUEST_BEAN: &str = "javawc-servlet-release-request-bean";
pub const SERVLET_STOP: &str = "javawc-servlet-stop";
pub const SERVLET_ASYNC_RUN: &str = "javawc-servlet-async-run";
pub const SERVLET_ASYNC_DISPATCH: &str = "javawc-servlet-async-dispatch";
pub const SERVLET_ASYNC_FINISH: &str = "javawc-servlet-async-finish";
pub const SERVLET_ASYNC_READ: &str = "javawc-servlet-async-read";
pub const SERVLET_ASYNC_WRITE: &str = "javawc-servlet-async-write";
pub const SERVLET_ASYNC_NOTIFY: &str = "javawc-servlet-async-notify";
pub const SERVLET_ASYNC_ERROR: &str = "javawc-servlet-async-error";
pub const SERVLET_ASYNC_ERROR_CAUSE: &str = "javawc-servlet-async-error-cause";
pub const SERVLET_UPGRADE_INIT: &str = "javawc-servlet-upgrade-init";
pub const SERVLET_UPGRADE_DESTROY: &str = "javawc-servlet-upgrade-destroy";
pub const SERVLET_EXPIRE_SESSION: &str = "javawc-servlet-expire-session";
pub const SERVLET_CONSUME_SESSION: &str = "javawc-servlet-consume-session";
pub const FUTURE_POLL: &str = "javawc-future-poll";
pub const WEB_SOCKET_EVENT: &str = "javawc-web-socket-event";
pub const FUTURE_HTTP_EXECUTOR: &str = "javawc-future-http-executor";
pub const FUTURE_WATCH: &str = "javawc-future-watch";
pub const FUTURE_TIMER: &str = "javawc-future-timer";
pub const FUTURE_ACTION: &str = "javawc-future-action";
pub const FUTURE_WRAP: &str = "javawc-future-wrap";
pub const FUTURE_CANCEL: &str = "javawc-future-cancel";
pub const FUTURE_TICK: &str = "javawc-future-tick";
pub const HTTP_UPLOAD_OPEN: &str = "javawc-http-upload-open";
pub const HTTP_UPLOAD_READ: &str = "javawc-http-upload-read";
pub const HTTP_UPLOAD_CLOSE: &str = "javawc-http-upload-close";
pub const HTTP_UPLOAD_WRAP: &str = "javawc-http-upload-wrap";
pub const HTTP_UPLOAD_KIND: &str = "javawc-http-upload-kind";
pub const HTTP_TLS_ENGINE: &str = "javawc-http-tls-engine";
pub const HTTP_TLS_CONSTRAINTS: &str = "javawc-http-tls-constraints";
pub const HTTP_TLS_TASK: &str = "javawc-http-tls-task";
pub const HTTP_PUSH_CALLBACK: &str = "javawc-http-push";
pub const HTTP_COOKIE_CALLBACK: &str = "javawc-http-cookies";
pub const HTTP_URL_COOKIE_CALLBACK: &str = "javawc-http-url-cookie-callback";
pub const HTTP_URL_COOKIE_IO_ERROR: &str = "javawc-http-url-cookie-io-error";
pub const HTTP_PROXY_CALLBACK: &str = "javawc-http-proxy";
pub const HTTP_AUTH_CALLBACK: &str = "javawc-http-authenticator";
pub const HTTP_PROXY_AUTH_CALLBACK: &str = "javawc-http-proxy-authenticator";
pub const HTTP_FLOW_TEMPLATE: &str = "javawc-http-flow-template";
pub const HTTP_FLOW_LENGTH: &str = "javawc-http-flow-length";
pub const HTTP_FLOW_SUBSCRIBE: &str = "javawc-http-flow-subscribe";
pub const HTTP_FLOW_REQUEST: &str = "javawc-http-flow-request";
pub const HTTP_FLOW_CANCEL: &str = "javawc-http-flow-cancel";
pub const HTTP_RESPONSE_SUBSCRIBED: &str = "javawc-http-response-subscribed";
pub const HTTP_RESPONSE_NEXT: &str = "javawc-http-response-next";
pub const HTTP_RESPONSE_END: &str = "javawc-http-response-end";
pub const HTTP_RESPONSE_ERROR: &str = "javawc-http-response-error";
pub const HTTP_RESPONSE_BODY_EOF: &str = "javawc-http-response-body-eof";
pub const HTTP_RESPONSE_CHUNK_CONTROL: &str = "javawc-http-response-chunk-control";
pub const HTTP_RESPONSE_FAIL: &str = "javawc-http-response-fail";
pub const HTTP_RESPONSE_INVALID_REQUEST: &str = "javawc-http-response-invalid-request";

pub mod transform {
    pub const NUMBER_BOUNDS: i32 = 2;
    pub const NUMBER_VERIFY: i32 = 3;

    // Bit positions for explicitly declared xsl:output properties.
    pub const OUTPUT_KEYS: [&str; 10] = [
        "method", "encoding", "version", "indent", "standalone", "omit-xml-declaration",
        "media-type", "doctype-public", "doctype-system", "cdata-section-elements",
    ];
    pub const TEXT_DEFAULTS: i32 = 1 << 10;

    pub const VERSION: i32 = 0;
    pub const ENCODING: i32 = 1;
    pub const INPUT_ENCODING: i32 = 2;
    pub const URI: i32 = 3;
    pub const STANDALONE: i32 = 4;

    pub const OK: i32 = 0;
    pub const INVALID: i32 = 1;
}

pub mod document {
    pub const RANGE_CLONE: i32 = 0;
    pub const RANGE_DELETE: i32 = 1;
    pub const RANGE_EXTRACT: i32 = 2;
    pub const RANGE_INSERT: i32 = 3;
    pub const RANGE_SURROUND: i32 = 4;
    pub const JSON: i32 = 0;
    pub const XML: i32 = 1;
    pub const XML_NAMESPACE_AWARE: i32 = 2;

    // XmlParseInput flags. The builder snapshots them at newDocumentBuilder().
    pub const PARSE_NAMESPACES: i32 = 1;
    pub const PARSE_COALESCE: i32 = 2;
    pub const PARSE_SKIP_COMMENTS: i32 = 4;
    pub const PARSE_LS: i32 = 8;
    pub const PARSE_LS_FILTERED: i32 = 16;
    pub const PARSE_SCHEMA_LOCATIONS: i32 = 32;
    pub const PARSE_VALIDATING: i32 = 64;
    pub const PARSE_SKIP_ELEMENT_SPACE: i32 = 128;
    // Private XSLT stream input, never exposed as a DOM NamedNodeMap.
    pub const PARSE_XSLT_STREAM: i32 = 256;
    pub const WRITE_LS_NEWLINE: i32 = 4;
    pub const WRITE_LS: i32 = 8;
    pub const WRITE_VALIDATOR: i32 = 16;

    pub const OBJECT: i32 = 1;
    pub const ARRAY: i32 = 2;
    pub const STRING: i32 = 3;
    pub const NUMBER: i32 = 4;
    pub const TRUE: i32 = 5;
    pub const FALSE: i32 = 6;
    pub const NULL: i32 = 7;
    pub const DOCUMENT: i32 = 8;
    pub const ELEMENT: i32 = 9;
    pub const NODE: i32 = 10;
    pub const NODE_LIST: i32 = 11;
    pub const XML_TEXT_NODE: i32 = 12;
    pub const XML_CDATA: i32 = 13;
    pub const XML_COMMENT: i32 = 14;
    pub const XML_INSTRUCTION: i32 = 15;
    pub const XML_FRAGMENT: i32 = 16;
    pub const XML_ATTRIBUTE: i32 = 18;
    pub const XML_DOCTYPE: i32 = 80;
    pub const XML_ENTITY: i32 = 81;
    pub const XML_NOTATION: i32 = 82;
    pub const XML_ENTITY_REFERENCE: i32 = 83;
    pub const DTD_PUBLIC: i32 = 84;
    pub const DTD_SYSTEM: i32 = 85;
    pub const DTD_SUBSET: i32 = 86;
    pub const DTD_NOTATION: i32 = 87;
    pub const DTD_ATTACHED: i32 = 88;
    pub const DTD_ENCODING: i32 = 89;
    pub const DTD_VERSION: i32 = 90;
    pub const DTD_INPUT: i32 = 91;

    pub const DOM_HANDLE_FIELD: usize = 0;
    pub const DOM_OWNER_FIELD: usize = 1;
    pub const DOM_CACHE_FIELD: usize = 2;
    pub const DOM_COPY_OWNERS_FIELD: usize = 11;

    pub const MEMBER: i32 = 0;
    pub const ITEM: i32 = 1;
    pub const ROOT: i32 = 2;
    pub const CHILDREN: i32 = 3;
    pub const FIRST_CHILD: i32 = 4;
    pub const LAST_CHILD: i32 = 5;
    pub const PARENT: i32 = 6;
    pub const ELEMENTS: i32 = 7;
    pub const PREVIOUS_SIBLING: i32 = 8;
    pub const NEXT_SIBLING: i32 = 9;
    pub const ELEMENTS_NS: i32 = 10;
    pub const ATTRIBUTE_NODE: i32 = 11;
    pub const ATTRIBUTE_NODE_NS: i32 = 12;
    pub const ATTRIBUTE_ITEM: i32 = 13;
    pub const ATTRIBUTE_OWNER: i32 = 14;
    pub const ELEMENT_BY_ID: i32 = 15;
    pub const ATTRIBUTE_CHILD_ITEM: i32 = 16;
    pub const FIRST_ELEMENT_CHILD: i32 = 17;
    pub const LAST_ELEMENT_CHILD: i32 = 18;
    pub const PREVIOUS_ELEMENT_SIBLING: i32 = 19;
    pub const NEXT_ELEMENT_SIBLING: i32 = 20;
    pub const LS_FILTER_BEGIN: i32 = 21;
    pub const LS_FILTER_NEXT: i32 = 22;
    // LS_FILTER_NEXT returns this instead of a node kind at the first XML error.
    pub const LS_FILTER_ERROR: i32 = -1;

    pub const STRING_VALUE: i32 = 0;
    pub const SERIALIZE: i32 = 1;
    pub const NAME: i32 = 2;
    pub const LOCAL_NAME: i32 = 3;
    pub const PREFIX: i32 = 4;
    pub const NAMESPACE: i32 = 5;
    pub const ATTRIBUTE: i32 = 6;
    pub const TEXT: i32 = 7;
    pub const NODE_VALUE: i32 = 8;
    pub const ATTRIBUTE_NS: i32 = 9;
    pub const WHOLE_TEXT: i32 = 10;
    pub const LOOKUP_NAMESPACE: i32 = 11;
    pub const LOOKUP_PREFIX: i32 = 12;
    pub const DOM_INPUT_ENCODING: i32 = 80;
    pub const DOM_XML_ENCODING: i32 = 81;
    pub const DOM_VERSION: i32 = 82;
    pub const DOM_URI: i32 = 83;
    pub const DOM_STANDALONE: i32 = 84;
    pub const DOM_STANDALONE_ON: i32 = 85;
    pub const DOM_STANDALONE_OFF: i32 = 86;
    pub const DOM_RENAME: i32 = 87;
    pub const DOM_NORMALIZE_DOCUMENT: i32 = 88;
    pub const DOM_BASE_URI: i32 = 92;
    pub const DOM_TYPE_NAME: i32 = 93;
    pub const DOM_TYPE_NAMESPACE: i32 = 94;

    pub const SIZE: i32 = 0;
    pub const INT_VALUE: i32 = 1;
    pub const NODE_TYPE: i32 = 2;
    pub const INTEGRAL: i32 = 3;
    pub const HAS_CHILDREN: i32 = 4;
    pub const CHARACTER_LENGTH: i32 = 5;
    pub const HAS_ATTRIBUTES: i32 = 6;
    pub const ATTRIBUTE_COUNT: i32 = 7;
    pub const ATTRIBUTE_SPECIFIED: i32 = 8;
    pub const ATTRIBUTE_IS_ID: i32 = 9;
    pub const ATTRIBUTE_CHILD_COUNT: i32 = 10;
    pub const ATTRIBUTE_MAP_ALLOCATED: i32 = 11;
    pub const CHILD_ELEMENT_COUNT: i32 = 12;
    pub const STRICT_ERROR_CHECKING: i32 = 13;
    pub const COPY_OWNER_SLOT: i32 = 14;
    pub const ELEMENT_CONTENT_WHITESPACE: i32 = 15;

    pub const DOM_APPEND: i32 = 0;
    pub const DOM_INSERT: i32 = 1;
    pub const DOM_REPLACE: i32 = 2;
    pub const DOM_REMOVE: i32 = 3;
    // First phase of replaceChild when Java listeners can observe both nodes.
    pub const DOM_REPLACE_INSERT: i32 = 4;
    // Check a child edit before guest callbacks without changing the tree.
    pub const DOM_CHECK_ONLY: i32 = 0x100;

    pub const DOM_CREATE_ELEMENT_NS: i32 = 17;
    pub const DOM_CREATE_ATTRIBUTE_NS: i32 = 19;
    pub const DOM_SET_TEXT: i32 = 0;
    pub const DOM_SET_NODE_VALUE: i32 = 1;
    pub const DOM_SET_ATTRIBUTE: i32 = 2;
    pub const DOM_REMOVE_ATTRIBUTE: i32 = 3;
    pub const DOM_SET_ATTRIBUTE_NS: i32 = 4;
    pub const DOM_REMOVE_ATTRIBUTE_NS: i32 = 5;
    pub const DOM_HAS_ATTRIBUTE: i32 = 6;
    pub const DOM_HAS_ATTRIBUTE_NS: i32 = 7;
    pub const DOM_NORMALIZE: i32 = 8;
    pub const DOM_SET_PREFIX: i32 = 9;
    pub const DOM_IS_DEFAULT_NAMESPACE: i32 = 10;
    pub const DOM_STRICT_ON: i32 = 11;
    pub const DOM_STRICT_OFF: i32 = 12;
    pub const DOM_REPLACE_WHOLE: i32 = 13;
    pub const DOM_COPY_HANDLER: i32 = 14;

    pub const DOM_ATTACH_ATTRIBUTE: i32 = 0;
    pub const DOM_ATTACH_ATTRIBUTE_NS: i32 = 1;
    pub const DOM_DETACH_ATTRIBUTE: i32 = 2;
    pub const DOM_REMOVE_NAMED_ITEM: i32 = 3;
    pub const DOM_REMOVE_NAMED_ITEM_NS: i32 = 4;
    pub const DOM_MARK_ID: i32 = 5;
    pub const DOM_MARK_ID_NS: i32 = 6;
    pub const DOM_MARK_ID_NODE: i32 = 7;

    pub const DOM_SUBSTRING: i32 = 0;
    pub const DOM_APPEND_DATA: i32 = 1;
    pub const DOM_INSERT_DATA: i32 = 2;
    pub const DOM_DELETE_DATA: i32 = 3;
    pub const DOM_REPLACE_DATA: i32 = 4;
    pub const DOM_SPLIT_TEXT: i32 = 5;

    pub const DOM_INDEX_SIZE_ERR: i32 = 1;
    pub const DOM_HIERARCHY_ERR: i32 = 3;
    pub const DOM_WRONG_DOCUMENT_ERR: i32 = 4;
    pub const DOM_INVALID_CHARACTER_ERR: i32 = 5;
    pub const DOM_NOT_FOUND_ERR: i32 = 8;
    pub const DOM_NOT_SUPPORTED_ERR: i32 = 9;
    pub const DOM_INUSE_ATTRIBUTE_ERR: i32 = 10;
    pub const DOM_NAMESPACE_ERR: i32 = 14;

    pub const LONG_VALUE: i32 = 0;
    pub const LONG_EXACT: i32 = 1;
    pub const INT_EXACT: i32 = 2;
    pub const DOUBLE_VALUE: i32 = 3;

    pub const JSON_REFERENCE: i32 = 0;
    pub const JSON_INTEGER: i32 = 1;
    pub const JSON_DOUBLE: i32 = 2;
    pub const JSON_BOOLEAN: i32 = 3;
    pub const JSON_STRING: i32 = 4;
    pub const JSON_NULL: i32 = 5;
    pub const JSON_EMPTY_OBJECT: i32 = 6;
    pub const JSON_EMPTY_ARRAY: i32 = 7;
    pub const JSON_LEGACY_DOUBLE: i32 = 8;
    pub const JSON_ARBITRARY_PRECISION: i32 = 9;
    pub const JSON_RETAINED: i32 = 10;

    pub const JSON_ADD: i32 = 0;
    pub const JSON_INSERT: i32 = 1;
    pub const JSON_SET: i32 = 2;
    pub const JSON_REMOVE: i32 = 3;
    pub const JSON_MERGE: i32 = 4;

    pub const JSON_BAD_INDEX: i32 = 1;
    pub const JSON_BAD_NUMBER: i32 = 2;
    pub const JSON_DUPLICATE_KEY: i32 = 3;
    pub const BUILDER_STRATEGY_SHIFT: i32 = 8;
}

pub mod json_pointer {
    pub const GET: i32 = 0;
    pub const CONTAINS: i32 = 1;
    pub const ADD: i32 = 2;
    pub const REPLACE: i32 = 3;
    pub const REMOVE: i32 = 4;

    pub const ERROR: i32 = -1;
    pub const TARGET: i32 = -2;
    pub const REPLACEMENT: i32 = -3;
}

pub mod json_patch {
    pub const UNCHANGED: i32 = 0;
    pub const INVALID: i32 = -1;
    pub const WRONG_MEMBER_TYPE: i32 = -2;
}

pub mod json_generator {
    pub const START_OBJECT: i32 = 0;
    pub const START_ARRAY: i32 = 1;
    pub const KEY: i32 = 2;
    pub const VALUE: i32 = 3;
    pub const END: i32 = 4;
    pub const CHECK_CLOSE: i32 = 5;
    pub const DID_CLOSE: i32 = 6;
    pub const CHECK_WRITER_CLOSE: i32 = 7;

    pub const OK: i32 = 0;
    pub const INVALID: i32 = 1;
    pub const BAD_NUMBER: i32 = 2;
    pub const INCOMPLETE: i32 = 3;
    pub const CLOSED: i32 = 4;
}

pub mod json_parser {
    pub const NONE: i32 = 0;
    pub const READY: i32 = 1;
    pub const NEED_INPUT: i32 = -1;
    pub const BAD_JSON: i32 = -2;
    pub const WRONG_STATE: i32 = -3;
    pub const BAD_NUMBER: i32 = -4;
    pub const ANY_VALUE: i32 = 0;

    pub const START_ARRAY: i32 = 1;
    pub const START_OBJECT: i32 = 2;
    pub const KEY_NAME: i32 = 3;
    pub const VALUE_STRING: i32 = 4;
    pub const VALUE_NUMBER: i32 = 5;
    pub const VALUE_TRUE: i32 = 6;
    pub const VALUE_FALSE: i32 = 7;
    pub const VALUE_NULL: i32 = 8;
    pub const END_OBJECT: i32 = 9;
    pub const END_ARRAY: i32 = 10;

    pub const HAS_NEXT: i32 = 0;
    pub const NEXT: i32 = 1;
    pub const CURRENT: i32 = 2;
    pub const SKIP_ARRAY: i32 = 3;
    pub const SKIP_OBJECT: i32 = 4;
    pub const CLOSE: i32 = 5;
    pub const NEXT_ROOT: i32 = 6;
    pub const LAST_LOCATION: i32 = 2;
    pub const ERROR_TEXT: i32 = 2;
    pub const KEY_LAST: i32 = 0;
    pub const KEY_FIRST: i32 = 1;
    pub const KEY_NONE: i32 = 2;
}

pub mod jmx_name {
    pub const TEXT: i32 = 0;
    pub const CANONICAL: i32 = 1;
    pub const DOMAIN: i32 = 2;
    pub const KEYS: i32 = 3;
    pub const CANONICAL_KEYS: i32 = 4;
    pub const PROPERTY: i32 = 5;
    pub const KEY: i32 = 6;
    pub const VALUE: i32 = 7;
    pub const QUOTE: i32 = 8;
    pub const UNQUOTE: i32 = 9;

    pub const FLAGS: i32 = 0;
    pub const MEMBER_PATTERN: i32 = 1;
    pub const SIZE: i32 = 2;
    pub const HASH: i32 = 3;
    pub const EQUALS: i32 = 4;
    pub const COMPARE: i32 = 5;
    pub const APPLY: i32 = 6;

    pub const DOMAIN_PATTERN: i32 = 1;
    pub const LIST_PATTERN: i32 = 2;
    pub const VALUE_PATTERN: i32 = 4;
}

pub mod string_tokenizer {
    pub const HAS_NEXT: i32 = 0;
    pub const NEXT: i32 = 1;
    pub const COUNT: i32 = 2;

    pub const EXHAUSTED: i64 = -1;
    pub const NULL_DELIMITERS: i64 = -2;
}

pub mod base64 {
    pub const BASIC: i32 = 0;
    pub const URL: i32 = 1;
    pub const MIME: i32 = 2;
    pub const TOO_SMALL: i32 = -1;
    pub const OUT_OF_MEMORY: i32 = -2;
    pub const INVALID: i32 = -3;

    pub mod stream {
        pub const SOURCE: u32 = 0;
        pub const WRITE: i32 = 0;
        pub const FINISH: i32 = 1;
        pub const EOF: i32 = -1;
        pub const NULL: i32 = -2;
        pub const BOUNDS: i32 = -3;
        pub const IO: i32 = -4;

        pub mod input {
            pub const DIALECT: u32 = 1;
            pub const RELEASE: u32 = 2;
            pub const CLOSED: u32 = 3;
            pub const EOF: u32 = 4;
            pub const BITS: u32 = 5;
            pub const DIGITS: u32 = 6;
            pub const PENDING: u32 = 7;
            pub const SINGLE_BYTE: u32 = 8;
        }

        pub mod output {
            pub const DIALECT: u32 = 1;
            pub const PADDING: u32 = 2;
            pub const WIDTH: u32 = 3;
            pub const NEWLINE: u32 = 4;
            pub const RELEASE: u32 = 5;
            pub const CLOSED: u32 = 6;
            pub const COLUMN: u32 = 7;
            pub const TAIL: u32 = 8;
            pub const BUFFER: u32 = 9;
            pub const DEFAULT_BUFFER: i32 = 8124;
        }
    }
}

pub mod uuid {
    pub const INVALID: i32 = 1;
    pub const INVALID_NUMBER: i32 = 2;
}

pub mod big_integer {
    pub const RANDOM_WORD: i32 = -1;
    pub const TWOS_COMPLEMENT: i32 = 2;

    pub const ADD: i32 = 0;
    pub const SUBTRACT: i32 = 1;
    pub const MULTIPLY: i32 = 2;
    pub const DIVIDE: i32 = 3;
    pub const REMAINDER: i32 = 4;
    pub const MOD: i32 = 5;
    pub const GCD: i32 = 6;
    pub const MOD_INVERSE: i32 = 7;
    pub const MIN: i32 = 8;
    pub const MAX: i32 = 9;
    pub const AND: i32 = 10;
    pub const OR: i32 = 11;
    pub const XOR: i32 = 12;
    pub const AND_NOT: i32 = 13;

    pub const NEGATE: i32 = 0;
    pub const ABS: i32 = 1;
    pub const POW: i32 = 2;
    pub const SHIFT_LEFT: i32 = 3;
    pub const SHIFT_RIGHT: i32 = 4;
    pub const NOT: i32 = 5;
    pub const SET_BIT: i32 = 6;
    pub const CLEAR_BIT: i32 = 7;
    pub const FLIP_BIT: i32 = 8;
    pub const SQRT: i32 = 9;

    pub const SIGN: i32 = 0;
    pub const BIT_LENGTH: i32 = 1;
    pub const BIT_COUNT: i32 = 2;
    pub const LOWEST_BIT: i32 = 3;
    pub const LONG: i32 = 4;
    pub const FLOAT_BITS: i32 = 5;
    pub const DOUBLE_BITS: i32 = 6;
    pub const HASH: i32 = 7;
    pub const TEST_BIT: i32 = 8;
}

pub mod big_decimal {
    pub const ADD: i32 = 0;
    pub const SUBTRACT: i32 = 1;
    pub const MULTIPLY: i32 = 2;
    pub const DIVIDE_EXACT: i32 = 3;
    pub const DIVIDE_INTEGRAL: i32 = 4;
    pub const NEGATE: i32 = 0;
    pub const ABS: i32 = 1;
    pub const SET_SCALE: i32 = 2;
    pub const MOVE_LEFT: i32 = 3;
    pub const MOVE_RIGHT: i32 = 4;
    pub const SCALE_BY_POWER: i32 = 5;
    pub const STRIP_ZEROES: i32 = 6;
    pub const INTEGER: i32 = 7;
    pub const INTEGER_EXACT: i32 = 8;
    pub const SET_SCALE_WITH_ROUNDING: i32 = 9;
    pub const SET_SCALE_LAST: i32 = SET_SCALE_WITH_ROUNDING + Rounding::Unnecessary as i32;
    pub const ROUND_CONTEXT: i32 = SET_SCALE_LAST + 1;
    pub const ROUND_CONTEXT_LAST: i32 = ROUND_CONTEXT + Rounding::Unnecessary as i32;
    pub const POW: i32 = ROUND_CONTEXT_LAST + 1;
    pub const PRECISION: i32 = 0;
    pub const TO_LONG: i32 = 1;
    pub const EXACT_LONG: i32 = 2;
    pub const FLOAT_BITS: i32 = 3;
    pub const DOUBLE_BITS: i32 = 4;
    pub const SCIENTIFIC: i32 = 0;
    pub const PLAIN: i32 = 1;
    pub const ENGINEERING: i32 = 2;
    pub const OK: i32 = 0;
    pub const ROUNDING: i32 = 1;
    pub const OVERFLOW: i32 = 2;
    pub const UNDERFLOW: i32 = 3;
    pub const RANGE: i32 = 4;
    pub const DIVIDE_BY_ZERO: i32 = 5;
    pub const BIG_DIVIDE_BY_ZERO: i32 = 6;
    pub const EXACT_DIVIDE_BY_ZERO: i32 = 7;
    pub const UNDEFINED_DIVISION: i32 = 8;
    pub const NON_TERMINATING_DIVISION: i32 = 9;
    pub const INVALID_OPERATION: i32 = 10;
    pub const DIVISION_IMPOSSIBLE: i32 = 11;
    pub const NEGATIVE_SQRT: i32 = 12;
    pub const INEXACT_SQRT: i32 = 13;
    pub const POWER: i32 = 5;
    pub const SQRT: i32 = 6;

    #[derive(Clone, Copy)]
    #[repr(i32)]
    pub enum Rounding {
        Up,
        Down,
        Ceiling,
        Floor,
        HalfUp,
        HalfDown,
        HalfEven,
        Unnecessary,
    }

    impl Rounding {
        pub const VALUES: [Self; 8] = [
            Self::Up,
            Self::Down,
            Self::Ceiling,
            Self::Floor,
            Self::HalfUp,
            Self::HalfDown,
            Self::HalfEven,
            Self::Unnecessary,
        ];
        pub const NAMES: [&'static str; 8] = [
            "UP",
            "DOWN",
            "CEILING",
            "FLOOR",
            "HALF_UP",
            "HALF_DOWN",
            "HALF_EVEN",
            "UNNECESSARY",
        ];
    }
}

pub mod xml_signature {
    pub const CANONICAL_BYTES: i32 = 100;
    pub const DIGEST_BYTES: i32 = 101;

    pub const OK: i32 = 0;
    pub const UNSUPPORTED: i32 = 1;
    pub const INVALID: i32 = 2;
    pub const FAILED: i32 = 3;

    pub const SIGNATURE_ALGORITHM: i32 = 0;
    pub const CANONICAL_ALGORITHM: i32 = 1;
    pub const TRANSFORM_ALGORITHM: i32 = 2;

    pub const ID: i32 = 0;
    pub const URI: i32 = 1;
    pub const TYPE: i32 = 2;
    pub const SIGNATURE_VALUE_ID: i32 = 3;
    pub const CANONICAL_URI: i32 = 4;
    pub const SIGNATURE_URI: i32 = 5;
    pub const DIGEST_URI: i32 = 6;

    pub const REFERENCES: i32 = 0;
    pub const TRANSFORMS: i32 = 1;
    pub const SIGNED_INFO: i32 = 2;
    pub const SIGNATURE_VALUE: i32 = 3;
    pub const EXPECTED_DIGEST: i32 = 4;
    pub const CALCULATED_DIGEST: i32 = 5;

    pub const SIGN: i32 = 0;
    pub const VERIFY: i32 = 1;
    pub const VERIFY_VALUE: i32 = 2;
    pub const VERIFY_REFERENCE: i32 = 3;
    pub const KEY_INFO: i32 = 6;
    pub const KEY_VALUES: i32 = 7;
    pub const X509_ENTRIES: i32 = 8;
    pub const ISSUER_SERIAL_NUMBER: i32 = 9;

    pub const KEY_VALUE_ITEM: i32 = 0;
    pub const NAME_ITEM: i32 = 1;
    pub const X509_DATA_ITEM: i32 = 2;
    pub const CERTIFICATE_ITEM: i32 = 3;
    pub const CRL_ITEM: i32 = 4;
    pub const ISSUER_SERIAL_ITEM: i32 = 5;
    pub const SKI_ITEM: i32 = 6;
    pub const SUBJECT_ITEM: i32 = 7;
}

pub mod crypto {
    pub const DES_FACTORY: i32 = 8;
    pub const DESEDE_FACTORY: i32 = 9;
    pub const PBE_FACTORY: i32 = 16;
    pub const DES_COPY: i32 = 0;
    pub const DES_ADJUST: i32 = 1;
    pub const DES_PARITY: i32 = 2;
    pub const DES_WEAK: i32 = 3;
    pub mod path_validation {
        pub const OK: i32 = 0;
        pub const UNSPECIFIED: i32 = 1;
        pub const EXPIRED: i32 = 2;
        pub const NOT_YET_VALID: i32 = 3;
        pub const INVALID_SIGNATURE: i32 = 4;
        pub const ALGORITHM_CONSTRAINED: i32 = 5;
        pub const NAME_CHAINING: i32 = 6;
        pub const NO_TRUST_ANCHOR: i32 = 7;
        pub const NOT_CA: i32 = 8;
        pub const PATH_TOO_LONG: i32 = 9;
        pub const INVALID_KEY_USAGE: i32 = 10;
        pub const UNRECOGNIZED_CRITICAL: i32 = 11;
        pub const INVALID_NAME: i32 = 12;
        pub const REVOKED: i32 = 13;
        pub const REVOCATION_UNKNOWN: i32 = 14;
        pub const INVALID_POLICY: i32 = 15;
        pub const INVALID_POLICY_QUALIFIER: i32 = 16;
        pub const POLICY_EXPLICIT: i32 = 1;
        pub const POLICY_INHIBIT_MAPPING: i32 = 2;
        pub const POLICY_INHIBIT_ANY: i32 = 4;
        pub const POLICY_REJECT_QUALIFIERS: i32 = 8;
    }

    pub mod certificate_verify {
        pub const OK: i32 = 0;
        pub const KEY: i32 = 1;
        pub const MISMATCH: i32 = 2;
        pub const ALGORITHM: i32 = 3;
    }

    pub mod certificate_block {
        pub const BUFFER_SIZE: i32 = 16 * 1024;
        pub const EMPTY: i32 = -1;
        pub const MISSING_TAG: i32 = -2;
        pub const MISSING_LENGTH: i32 = -3;
        pub const INCOMPLETE_LENGTH: i32 = -4;
        pub const INCOMPLETE_CONTENT: i32 = -5;
        pub const LENGTH_TOO_LARGE: i32 = -6;
        pub const MULTI_OCTET_TAG: i32 = -7;
        pub const INDEFINITE_PRIMITIVE: i32 = -8;
        pub const PEM: i32 = -9;
    }

    pub mod signature {
        pub const DH: i32 = 10;
        pub const OK: i32 = 0;
        pub const ALGORITHM: i32 = 1;
        pub const NO_PROVIDER: i32 = 2;
        pub const KEY: i32 = 3;
        pub const STATE: i32 = 4;
        pub const FAILED: i32 = 5;
        pub const PARAMETERS: i32 = 6;
        pub const SIGN: i32 = 1;
        pub const VERIFY: i32 = 2;
        pub const PRIVATE: i32 = 1;
        pub const PUBLIC: i32 = 2;
    }

    pub mod cipher {
        pub const OK: i32 = 0;
        pub const ALGORITHM: i32 = 1;
        pub const PADDING: i32 = 2;
        pub const KEY: i32 = 3;
        pub const PARAMETERS: i32 = 4;
        pub const STATE: i32 = 5;
        pub const BUFFER: i32 = 6;
        pub const BLOCK: i32 = 7;
        pub const BAD_PADDING: i32 = 8;
        pub const BAD_TAG: i32 = 9;
        pub const PROVIDER: i32 = 10;
        pub const NO_PROVIDER: i32 = 11;

        pub const UPDATE: i32 = 0;
        pub const FINAL: i32 = 1;
        pub const AAD: i32 = 2;
        pub const WRAP: i32 = 3;
        pub const UNWRAP: i32 = 4;

        pub const BLOCK_SIZE: i32 = -1;
        pub const DEFAULT_IV_SIZE: i32 = -2;
        pub const READY: i32 = -3;
        pub const CLEAR: i32 = -4;

        pub const KEY_ONLY: i32 = 0;
        pub const SPEC_NULL: i32 = 1;
        pub const SPEC_IV: i32 = 2;
        pub const SPEC_GCM: i32 = 3;
        pub const PARAM_AES: i32 = 0;
        pub const PARAM_CERT_PSS: i32 = -1;
        pub const PARAM_GCM: i32 = 1;
    }

    pub const BIND_GET: i32 = 0;
    pub const BIND_PUT: i32 = 1;
    pub const BIND_REMOVE: i32 = 2;
    pub const SNI_EQUALS: i32 = 0;
    pub const SNI_HASH: i32 = 1;
    pub const SNI_TEXT: i32 = 2;
    pub const SNI_HOST: i32 = -1;
    pub const SNI_REJECT: i32 = 0;
    pub const SNI_ACCEPT: i32 = 1;
    pub const SNI_FAILED: i32 = 2;
    pub const SESSION_CREATION: i32 = 0;
    pub const SESSION_VALID: i32 = 1;
    pub const SESSION_INVALIDATE: i32 = 2;
    pub const SESSION_LAST_ACCESS: i32 = 3;
    pub const EXPORT_LABEL: i32 = 1;
    pub const EXPORT_CONTEXT: i32 = 2;
    pub const EXPORT_LENGTH: i32 = 3;
    pub const EXPORT_MISSING: i32 = 4;
    pub const EXPORT_UNSUPPORTED: i32 = 5;
    pub const EXPORT_EXTENDED_MASTER_REQUIRED: i32 = 6;
    pub const EXPORT_RESERVED_LABEL: i32 = 7;
    pub const EXPORT_FAILED: i32 = 8;
    pub const EXPORT_MEMORY: i32 = 9;
    pub const CACHE_GET_SIZE: i32 = 0;
    pub const CACHE_SET_SIZE: i32 = 1;
    pub const CACHE_GET_TIMEOUT: i32 = 2;
    pub const CACHE_SET_TIMEOUT: i32 = 3;
    pub const HASH: i32 = 0;
    pub const HMAC: i32 = 1;
    pub const XML_DIGEST: i32 = 2;

    pub const OK: i32 = 0;
    pub const UNINITIALIZED: i32 = 1;
    pub const INVALID_KEY: i32 = 2;
    pub const FAILED: i32 = 3;
    pub const UNSUPPORTED: i32 = 4;

    pub const TLS_1_2: i32 = 1;
    pub const TLS_1_3: i32 = 2;

    pub const PARAMETERS_PROTOCOLS: usize = 0;
    pub const PARAMETERS_ENDPOINT: usize = 1;
    pub const PARAMETERS_CIPHERS: usize = 2;
    pub const PARAMETERS_APPLICATION_PROTOCOLS: usize = 3;
    pub const PARAMETERS_CLIENT_AUTH: usize = 4;
    pub const PARAMETERS_SERVER_NAMES: usize = 5;
    pub const PARAMETERS_SNI_MATCHERS: usize = 6;
    pub const PARAMETERS_CIPHER_ORDER: usize = 7;
    pub const PARAMETERS_PACKET_SIZE: usize = 8;
    pub const PARAMETERS_RETRANSMISSIONS: usize = 9;
    pub const PARAMETERS_CONSTRAINTS: usize = 10;
    pub const PARAMETERS_SCHEMES: usize = 11;
    pub const PARAMETERS_GROUPS: usize = 12;
    pub const CIPHERS_CONTEXT_DEFAULT: i32 = 0;
    pub const CIPHERS_CONTEXT_SUPPORTED: i32 = 1;
    pub const CIPHERS_ENGINE_ENABLED: i32 = 2;
    pub const CIPHERS_ENGINE_SUPPORTED: i32 = 3;
    pub const PKCS12_KEYSTORE: i32 = 0;
    pub const JKS_STORE_PASSWORD: i32 = 5;
    pub const JKS_KEY_PASSWORD: i32 = 6;
    pub const JKS_NULL_PASSWORD: i32 = 7;
    pub const JKS_FORMAT: i32 = 8;
    pub const KEYSTORE_JKS: i32 = 1;
    pub const KEYSTORE_COMPATIBLE: i32 = 2;
    pub const KEYSTORE_CASE_EXACT: i32 = 4;
    pub const ATTRIBUTE_TRUNCATED: i32 = 2;
    pub const X509_CERTIFICATES: i32 = 1;
    pub const X509_TRUST_MANAGER: i32 = 2;
    pub const X509_KEY_MANAGER: i32 = 3;
    pub const TRUST_REJECT: i32 = 0;
    pub const TRUST_ACCEPT: i32 = 1;
    pub const TRUST_ACCEPT_VERIFIED: i32 = 2;
    pub const STORE_TRUSTED_CERTIFICATE: i32 = 1;
    pub const STORE_PRIVATE_KEY: i32 = 2;

    pub const ENGINE_BEGIN: i32 = 0;
    pub const ENGINE_HANDSHAKE: i32 = 1;
    pub const ENGINE_GET_MODE: i32 = 2;
    pub const ENGINE_SET_SERVER: i32 = 3;
    pub const ENGINE_SET_CLIENT: i32 = 4;
    pub const ENGINE_CLOSE_INBOUND: i32 = 5;
    pub const ENGINE_CLOSE_OUTBOUND: i32 = 6;
    pub const ENGINE_INBOUND_DONE: i32 = 7;
    pub const ENGINE_OUTBOUND_DONE: i32 = 8;
    pub const ENGINE_PROTOCOLS: i32 = 9;
    pub const ENGINE_SESSION_READY: i32 = 10;
    pub const ENGINE_CLIENT_AUTH: i32 = 11;
    pub const ENGINE_SET_CLIENT_AUTH: i32 = 12;
    pub const ENGINE_SET_ALPN_SELECTOR: i32 = 15;
    pub const ENGINE_CLEAR_ALPN_SELECTOR: i32 = 16;
    pub const ENGINE_CIPHER_ORDER: i32 = 17;
    pub const ENGINE_SET_SESSION_CREATION: i32 = 18;
    pub const ENGINE_CONSTRAINT_PROTOCOLS: i32 = 20;
    pub const ENGINE_CHECK_PEER_KEY: i32 = 21;
    pub const ENGINE_REJECT_PEER_KEY: i32 = 22;
    pub const ENGINE_ACCEPT_PEER_KEY: i32 = 23;
    pub const ENGINE_PENDING_PEER_KEY: i32 = 24;
    pub const ENGINE_HAS_PEER_KEY: i32 = 25;
    pub const ENGINE_DECLINE_SHARE: i32 = 26;
    pub const OPTIONS_CONSTRAINED: i32 = 2;
    pub const TLS_KEY_TRY: i32 = 0;
    pub const TLS_KEY_EMPTY: i32 = 1;
    pub const TLS_KEY_ERROR: i32 = 2;
    pub const SSL_CONTEXT_KEYS: u32 = 4;
    pub const SSL_CONTEXT_TRUST: u32 = 5;
    pub const CLIENT_AUTH_NONE: i32 = 0;
    pub const CLIENT_AUTH_WANT: i32 = 1;
    pub const CLIENT_AUTH_NEED: i32 = 2;

    pub const TLS_STATE_ERROR: i32 = -1;
    pub const TLS_FAILURE: i32 = -2;
    pub const TLS_HANDSHAKE_FAILURE: i32 = -3;
    pub const TLS_MODE_LOCKED: i32 = -4;

    pub const UNDERFLOW: i32 = 0;
    pub const OVERFLOW: i32 = 1;
    pub const ENGINE_OK: i32 = 2;
    pub const CLOSED: i32 = 3;
    pub const NOT_HANDSHAKING: i32 = 0;
    pub const FINISHED: i32 = 1;
    pub const SESSION_PENDING: i32 = 1;
    pub const SESSION_ESTABLISHED: i32 = 2;
    pub const NEED_TASK: i32 = 2;
    pub const NEED_WRAP: i32 = 3;
    pub const NEED_UNWRAP: i32 = 4;
    pub const APPLICATION_SIZE: i32 = 16 * 1024;
    pub const PACKET_SIZE: i32 = 5 + APPLICATION_SIZE + 2048;
}

pub mod socket {
    pub const IO: i32 = -2;
    pub const TIMEOUT: i32 = -3;
    pub const CLOSED: i32 = -4;
    pub const UNCONNECTED: i32 = -5;
    pub const CONNECT: i32 = -6;
    pub const BAD_HOST: i32 = -7;
    pub const HANDSHAKE: i32 = -8;
    pub const ARGUMENT: i32 = -9;
    pub const BIND: i32 = -10;
    pub const TLS: i32 = -11;
    pub const TLS_CONTEXT: i32 = -12;
    pub const LAYER_BUSY: i32 = -13;
    pub const SHUTDOWN: i32 = -14;
    pub const PEER_KEY_TASK: i32 = -16;
    pub const HANDSHAKE_TASK: i32 = -15;
    pub const CLIENT_HELLO_TASK: i32 = HANDSHAKE_TASK;
    pub const MATCH_SNI: i32 = HANDSHAKE_TASK;

    pub const CLOSE: i32 = 0;
    pub const IS_CLOSED: i32 = 1;
    pub const IS_CONNECTED: i32 = 2;
    pub const IS_BOUND: i32 = 3;
    pub const LOCAL_PORT: i32 = 4;
    pub const PEER_PORT: i32 = 5;
    pub const GET_TIMEOUT: i32 = 6;
    pub const SET_TIMEOUT: i32 = 7;
    pub const STREAM: i32 = 8;
    pub const HANDSHAKE_START: i32 = 9;
    pub const GET_CLIENT_MODE: i32 = 10;
    pub const SET_CLIENT_MODE: i32 = 11;
    pub const GET_PROTOCOLS: i32 = 12;
    pub const GET_CLIENT_AUTH: i32 = 13;
    pub const SET_CLIENT_AUTH: i32 = 14;
    pub const SHUTDOWN_INPUT: i32 = 15;
    pub const SHUTDOWN_OUTPUT: i32 = 16;
    pub const IS_INPUT_SHUTDOWN: i32 = 17;
    pub const IS_OUTPUT_SHUTDOWN: i32 = 18;
    pub const SET_ALPN_SELECTOR: i32 = 19;
    pub const GET_CIPHER_ORDER: i32 = 20;
    pub const SET_SESSION_CREATION: i32 = 21;
    pub const CONSTRAINT_PROTOCOLS: i32 = 22;
    pub const CHECK_PEER_KEY: i32 = 23;
    pub const ACCEPT_PEER_KEY: i32 = 24;
    pub const REJECT_PEER_KEY: i32 = 25;
    pub const DECLINE_SHARE: i32 = 26;
    pub const SEND_URGENT: i32 = 27;
    pub const AVAILABLE: i32 = 28;

    const TCP_OPTIONS: i32 = 32;
    pub const RECEIVE_BUFFER: usize = 0;
    pub const SEND_BUFFER: usize = 1;
    pub const KEEP_ALIVE: usize = 2;
    pub const REUSE_ADDRESS: usize = 3;
    pub const NO_DELAY: usize = 4;
    pub const OOB_INLINE: usize = 5;
    pub const LINGER: usize = 6;
    pub const TRAFFIC_CLASS: usize = 7;
    pub const REUSE_PORT: usize = 8;
    pub const QUICK_ACK: usize = 9;
    pub const OPTION_COUNT: usize = 10;

    pub const fn option_control(key: usize, set: bool) -> i32 {
        TCP_OPTIONS + key as i32 * 2 + set as i32
    }

    pub const fn is_tcp_option(operation: i32) -> bool {
        TCP_OPTIONS <= operation && operation <= option_control(OPTION_COUNT - 1, true)
    }

    pub const fn tcp_option(operation: i32) -> (usize, bool) {
        let key = operation - TCP_OPTIONS;
        ((key / 2) as usize, key & 1 != 0)
    }

    pub const ENDPOINT_FIELD: u32 = 3;
    pub const ALPN_FIELD: u32 = 4;
    pub const SESSION_FIELD: u32 = 5;
    pub const SERVER_NAMES_FIELD: u32 = 6;
    pub const SNI_MATCHERS_FIELD: u32 = 7;
    pub const HANDSHAKE_MATCHERS_FIELD: u32 = 8;
    pub const ALPN_SELECTOR_FIELD: u32 = 9;
    pub const HANDSHAKE_SELECTOR_FIELD: u32 = 10;
    pub const KEY_MANAGER_FIELD: u32 = 11;
    pub const HANDSHAKE_SESSION_FIELD: u32 = 12;
    pub const TRUST_MANAGER_FIELD: u32 = 13;
    pub const SERVER_ENDPOINT_FIELD: u32 = 1;
    pub const SERVER_ALPN_FIELD: u32 = 2;
    pub const LISTENER_SERVER_NAMES_FIELD: u32 = 3;
    pub const LISTENER_SNI_MATCHERS_FIELD: u32 = 4;
    pub const LISTENER_KEYS_FIELD: u32 = 5;
    pub const LISTENER_TRUST_FIELD: u32 = 6;
}

pub mod command_line {
    pub const FILE_OK: i32 = 0;
    pub const FILE_MISSING: i32 = 1;
    pub const FILE_DENIED: i32 = 2;
    pub const FILE_IO: i32 = 3;
    pub const FILE_DIRECTORY: i32 = 4;

    pub const START: i32 = 0;
    pub const READ: i32 = 0;
    pub const APPEND: i32 = 1;
    pub const END_TOKEN: i32 = 2;
    pub const END_INPUT: i32 = 3;
    pub use super::text_decoder::NEED_BYTES;
}

pub mod text_writer {
    pub const PRINT: i32 = 3;
    pub const PRINTLN: i32 = 4;
}

pub mod text_decoder {
    pub const NEED_BYTES: i32 = -2;
}

pub mod formatter {
    pub mod pattern;

    pub const END: i32 = -1;
    pub const MISSING: i32 = -2;
    pub const NO_ARGUMENT: i32 = -3;

    pub const TEXT: i32 = 1;
    pub const HASH: i32 = 2;
    pub const RAW: i32 = 3;
    pub const INTEGER: i32 = 4;

    pub const NULL: i32 = 0;
    pub const OBJECT: i32 = 1;
    pub const BOOLEAN: i32 = 2;
    pub const BYTE: i32 = 3;
    pub const SHORT: i32 = 4;
    pub const CHAR: i32 = 5;
    pub const INT: i32 = 6;
    pub const LONG: i32 = 7;
    pub const FLOAT: i32 = 8;
    pub const DOUBLE: i32 = 9;
    pub const BIG_INTEGER: i32 = 10;

    #[derive(Clone, Copy, Eq, PartialEq)]
    #[repr(i32)]
    pub enum Error {
        Format = 1,
        UnknownConversion,
        DuplicateFlags,
        IllegalFlags,
        MissingWidth,
        IllegalWidth,
        IllegalPrecision,
        MissingArgument,
        IllegalConversion,
        IllegalCodePoint,
        FlagMismatch,
        ArgumentIndex,
        UnknownFlags,
    }

    impl Error {
        pub const ALL: [Self; 13] = [
            Self::Format,
            Self::UnknownConversion,
            Self::DuplicateFlags,
            Self::IllegalFlags,
            Self::MissingWidth,
            Self::IllegalWidth,
            Self::IllegalPrecision,
            Self::MissingArgument,
            Self::IllegalConversion,
            Self::IllegalCodePoint,
            Self::FlagMismatch,
            Self::ArgumentIndex,
            Self::UnknownFlags,
        ];

        pub const NULL_POINTER: i32 = -1;
        pub const OUT_OF_MEMORY: i32 = -2;
        pub const UNSUPPORTED: i32 = -3;

        pub fn name(self) -> &'static str {
            match self {
                Self::Format => "java/util/IllegalFormatException",
                Self::UnknownConversion => "java/util/UnknownFormatConversionException",
                Self::DuplicateFlags => "java/util/DuplicateFormatFlagsException",
                Self::IllegalFlags => "java/util/IllegalFormatFlagsException",
                Self::MissingWidth => "java/util/MissingFormatWidthException",
                Self::IllegalWidth => "java/util/IllegalFormatWidthException",
                Self::IllegalPrecision => "java/util/IllegalFormatPrecisionException",
                Self::MissingArgument => "java/util/MissingFormatArgumentException",
                Self::IllegalConversion => "java/util/IllegalFormatConversionException",
                Self::IllegalCodePoint => "java/util/IllegalFormatCodePointException",
                Self::FlagMismatch => "java/util/FormatFlagsConversionMismatchException",
                Self::UnknownFlags => "java/util/UnknownFormatFlagsException",
                Self::ArgumentIndex => "java/util/IllegalFormatArgumentIndexException",
            }
        }
    }
}

pub mod message_format {
    // Field ids follow SimpleDateFormat's FieldPosition numbering.
    pub const DATE_FIELDS: &[&str] = &[
        "ERA", "YEAR", "MONTH", "DAY_OF_MONTH", "HOUR_OF_DAY1", "HOUR_OF_DAY0",
        "MINUTE", "SECOND", "MILLISECOND", "DAY_OF_WEEK", "DAY_OF_YEAR",
        "DAY_OF_WEEK_IN_MONTH", "WEEK_OF_YEAR", "WEEK_OF_MONTH", "AM_PM",
        "HOUR1", "HOUR0", "TIME_ZONE",
    ];
    pub const DATE_BASE: usize = 1 + super::decimal_format::FIELDS.len();
    pub const CALENDAR_FIELDS: [i32; 18] = [
        0, 1, 2, 5, -1, 11, 12, 13, 14, 7, 6, 8, 3, 4, 9, -1, 10, -1,
    ];
    pub const END: i32 = -2;
    pub const LITERAL: i32 = -1;
    pub const PLAIN: i32 = 0;
    pub const NUMBER: i32 = 1;
    pub const CHOICE: i32 = 2;
    pub const DATE: i32 = 3;
    pub const TEMPORAL: i32 = 4;
    pub const LIST: i32 = 5;
    pub const INSTANT_ONLY: i32 = 128;
    pub const UNSUPPORTED: i32 = 1;
    pub const NULL_LOCALE: i32 = 2;
}

pub mod decimal_format {
    // The first two ordinals also match NumberFormat.INTEGER_FIELD and FRACTION_FIELD.
    #[repr(i32)]
    #[derive(Clone, Copy)]
    pub enum Field {
        Integer,
        Fraction,
        Exponent,
        DecimalSeparator,
        Sign,
        GroupingSeparator,
        ExponentSymbol,
        Percent,
        Permille,
        Currency,
        ExponentSign,
        Prefix,
        Suffix,
    }

    pub const FIELDS: &[&str] = &[
        "INTEGER",
        "FRACTION",
        "EXPONENT",
        "DECIMAL_SEPARATOR",
        "SIGN",
        "GROUPING_SEPARATOR",
        "EXPONENT_SYMBOL",
        "PERCENT",
        "PERMILLE",
        "CURRENCY",
        "EXPONENT_SIGN",
        "PREFIX",
        "SUFFIX",
    ];

    // Zero selects the caller's pattern. The remaining styles select locale data.
    pub const NUMBER: i32 = 1;
    pub const INTEGER: i32 = 2;
    pub const CURRENCY: i32 = 3;
    pub const PERCENT_STYLE: i32 = 4;
    pub const COMPACT_SHORT: i32 = 5;
    pub const COMPACT_LONG: i32 = 6;

    pub const MIN_FRACTION: i32 = 0;
    pub const MAX_FRACTION: i32 = 1;
    pub const MIN_INTEGER: i32 = 2;
    pub const MAX_INTEGER: i32 = 3;
    pub const GROUPING_USED: i32 = 4;
    pub const GROUPING_SIZE: i32 = 5;
    pub const ALWAYS_DECIMAL: i32 = 6;
    pub const ROUNDING: i32 = 7;

    pub const ZERO_DIGIT: i32 = 0;
    pub const GROUPING_SEPARATOR: i32 = 1;
    pub const DECIMAL_SEPARATOR: i32 = 2;
    pub const PER_MILL: i32 = 3;
    pub const PERCENT: i32 = 4;
    pub const DIGIT: i32 = 5;
    pub const PATTERN_SEPARATOR: i32 = 6;
    pub const MINUS_SIGN: i32 = 7;
    pub const MONETARY_DECIMAL_SEPARATOR: i32 = 8;
    pub const MONETARY_GROUPING_SEPARATOR: i32 = 9;

    pub const INFINITY: i32 = 0;
    pub const NAN: i32 = 1;
    pub const CURRENCY_SYMBOL: i32 = 2;
    pub const INTERNATIONAL_CURRENCY: i32 = 3;
    pub const EXPONENT_SEPARATOR: i32 = 4;
}

pub mod string_case {
    pub const LOWER: i32 = 0;
    pub const UPPER: i32 = 1;
    pub const TITLE: i32 = 2;
    pub const IS_LOWER: i32 = 3;
    pub const IS_UPPER: i32 = 4;
    pub const IS_TITLE: i32 = 5;

    pub const COMPARE: i32 = 0;
    pub const EQUALS: i32 = 1;
    pub const REGION_FOLD: i32 = 2;
    pub const REGION_EXACT: i32 = 3;
}

pub mod assertions {
    pub const DEFAULT: i32 = 0;
    pub const CLASS: i32 = 1;
    pub const PACKAGE: i32 = 2;
    pub const CLEAR: i32 = 3;
}

pub mod regex {
    pub mod compact;
    pub mod dfa;
    // ScannerScan accepts flags in its original legacy-mode argument.
    pub const SCANNER_LEGACY: i32 = 1;
    pub const SCANNER_OPEN: i32 = 2;
    pub const SCANNER_PRESENCE: i32 = 4;
    pub const SCANNER_NEED_INPUT: i32 = -3;
    // The third ScannerScan result is a refill hint only on NEED_INPUT.
    // Non-negative values from older runtimes mean one read at a time.
    pub const REFILL_LINE: i32 = -1;
    pub const REFILL_LEADING: i32 = -2;
    pub const REFILL_TOKEN: i32 = -3;
    pub const REFILL_PRESENCE: i32 = -4;
    // Low byte of the lazy numeric match descriptor. The upper bits
    // preserve the decimal separator in effect at the time of scanning.
    pub const SCANNER_INTEGER: i32 = 3;
    pub const SCANNER_DECIMAL: i32 = 4;
    pub const SCANNER_FLOAT: i32 = 5;

    pub const UNIX_LINES: i32 = 1;
    pub const CASE_INSENSITIVE: i32 = 2;
    pub const COMMENTS: i32 = 4;
    pub const MULTILINE: i32 = 8;
    pub const LITERAL: i32 = 16;
    pub const DOTALL: i32 = 32;
    pub const UNICODE_CASE: i32 = 64;
    pub const CANON_EQ: i32 = 128;
    pub const UNICODE_CHARACTER_CLASS: i32 = 256;
    pub const ALL_FLAGS: i32 = 511;

    pub const FIND: i32 = 0;
    pub const FIND_AT: i32 = 1;
    pub const MATCHES: i32 = 2;
    pub const LOOKING_AT: i32 = 3;
    // RegexStep only. Older images pass the unflagged operation.
    pub const STRING_INPUT: i32 = 4;

    pub const RESET: i32 = 0;
    pub const REGION: i32 = 1;
    pub const USE_PATTERN: i32 = 2;
    pub const SET_ANCHORING: i32 = 3;
    pub const SET_TRANSPARENT: i32 = 4;
    pub const COMMIT_APPEND: i32 = 5;

    pub const REGION_START: i32 = 0;
    pub const REGION_END: i32 = 1;
    pub const ANCHORING: i32 = 2;
    pub const TRANSPARENT: i32 = 3;
    pub const HIT_END: i32 = 4;
    pub const REQUIRE_END: i32 = 5;
    pub const HAS_MATCH: i32 = 6;
    pub const GROUP_COUNT: i32 = 7;

    pub const GROUP: i32 = 0;
    pub const WHOLE_MATCH: i32 = 1;
    pub const NAME: i32 = 2;

    pub const REPLACE_FIRST: i32 = 0;
    pub const REPLACE_ALL: i32 = 1;
    pub const APPEND_REPLACEMENT: i32 = 2;
    pub const APPEND_TAIL: i32 = 3;
    pub const QUOTE: i32 = 0;
    pub const QUOTE_REPLACEMENT: i32 = 1;

    pub const UNMATCHED: i32 = -2;
    pub const BAD_INDEX: i32 = -3;
    pub const BAD_NAME: i32 = -4;
    pub const BAD_REPLACEMENT: i32 = -5;
    pub const NULL_REPLACEMENT: i32 = -6;
}

pub mod break_iterator {
    pub const CHARACTER: i32 = 0;
    pub const WORD: i32 = 1;
    pub const LINE: i32 = 2;
    pub const SENTENCE: i32 = 3;

    pub const FIRST: i32 = 0;
    pub const LAST: i32 = 1;
    pub const STEP: i32 = 2;
    pub const FOLLOWING: i32 = 3;
    pub const PRECEDING: i32 = 4;
    pub const BOUNDARY: i32 = 5;
    pub const RANK: i32 = 6;
    pub const DONE: i32 = -1;
    pub const INVALID: i32 = -2;
}

pub mod process {
    pub const STDIN: i32 = 0;
    pub const STDOUT: i32 = 1;
    pub const STDERR: i32 = 2;
    pub const DESTROY: i32 = 3;
    pub const DESTROY_FORCIBLY: i32 = 4;
    pub const ABORT_STAGE: i32 = 5;

    pub const DONE: i32 = 0;
    pub const EOF: i32 = -1;
    pub const PENDING: i32 = -2;
    pub const IO: i32 = -3;
}

pub mod system_properties {
    pub const CURRENT: i32 = 0;
    pub const INSTALL: i32 = 1;
    pub const REPLACE: i32 = 2;
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub enum Import {
    BrowserExchange,
    ProcessEnvironment,
    ProcessStart,
    ProcessStartWithDirectory,
    ProcessStartRedirected,
    ProcessStartStage,
    ProcessIdentity,
    ProcessFind,
    ProcessArgument,
    ProcessStatus,
    ProcessAction,
    ProcessAvailable,
    ProcessRead,
    ProcessWrite,
    DirectoryOpen,
    DirectoryNext,
    DirectoryClose,
    ReadSymbolicLink,
    PathLink,
    PathMove,
    PathCopy,
    NioTemporaryDirectory,
    NioTemporaryName,
    FileTemporaryCreate,
    NioCreateEntry,
    StringIndent,
    BidiCreate,
    BidiLine,
    BidiQuery,
    BidiText,
    BidiRequires,
    BidiReorder,
    Idn,
    NormalizeString,
    StringEscapes,
    StringTranslateEscapes,
    StringJavaLiteral,
    StringLines,
    StringOffset,
    StringIntern,
    SystemInputRead,
    SystemOutputClose,
    SystemInputClose,
    ArrayListStep,
    CharacterLoop,
    WeakQueue,
    WeakReference,
    SoftReference,
    PhantomReference,
    WeakGet,
    WeakClear,
    WeakTake,
    ReachabilityFence,
    CollectGarbage,
    FinalizerOwner,
    FinalizerRegister,
    FinalizerPoll,
    ArgumentCount,
    ArgumentLength,
    ReadArgument,
    DesiredAssertionStatus,
    UpdateAssertionStatus,
    RegexCompile,
    RegexDiagnosticPattern,
    RegexCompactMatch,
    RegexDfaMatch,
    RegexState,
    RegexSnapshot,
    RegexStep,
    RegexControl,
    RegexProperty,
    RegexOffsets,
    RegexNames,
    RegexReplace,
    RegexQuote,
    RegexSplit,
    PrintText,
    PrintBytes,
    PrintError,
    PrintInt,
    PrintLong,
    FormatFloating,
    FormatLegacyFloating,
    FormatHexFloating,
    ConvertHalf,
    ParseFloating,
    ParseSignedInteger,
    ParseUnsignedInteger,
    PackageVersionCompatible,
    TemplateFormatCheck,
    FormatterStart,
    FormatterNext,
    FormatterCallback,
    FormatterCaseLocale,
    FormatterWrite,
    FormatterFinish,
    DateStyle,
    DatePattern,
    DateRender,
    DateRenderZone,
    DateCentury,
    LegacyDateParse,
    DateDescribe,
    ZoneDisplayName,
    TimeDisplayName,
    DateSymbolsLoad,
    SqlDateTimeCompose,
    SqlDateTimeParts,
    SqlDateTimeText,
    SqlDateTimeParse,
    JakartaAlias,
    ClassNameParts,
    ClassLookupParts,
    PlatformClassExists,
    PrepareDefinedClass,
    BeginDefinedClass,
    CheckDefinedSupertype,
    EndDefinedClass,
    VerifyDefinedOverrides,
    PreparedClassKind,
    PreparedHiddenClassName,
    PreparedClassModifiers,
    PreparedClassInterface,
    PreparedClassSamePackage,
    PublishDefinedClass,
    ReadHiddenClassDataElement,
    RecordDefinedSupertype,
    ReadDefinedClassMirror,
    ReadArchiveDefinition,
    RegisterArchiveClass,
    RecordLoaderInitiation,
    ImposeLoadingConstraint,
    EnsureClassPrepared,
    ReadArchiveClassId,
    TransferArchiveStaticReference,
    DefinedVirtualReceiver,
    DefinedClassSimpleName,
    DefinedClassEnclosingName,
    DefinedEnclosingExecutable,
    LookupDefinedExecutable,
    DefinedClassAnnotations,
    DefinedClassInterface,
    DefinedClassPermits,
    RegisterNest,
    GetNestHost,
    GetNestMembers,
    DefinedClassAllowsSubtype,
    LookupDefinedMethod,
    LookupDefinedTypedMethod,
    LookupDefinedInstanceMember,
    ReadDefinedConstructors,
    ReadDefinedMethods,
    QueryDefinedMethods,
    ReadDefinedFields,
    ReadDefinedFieldMetadata,
    QueryDefinedFields,
    AccessDefinedField,
    InitializeDefinedStaticField,
    CheckModulePackageAccess,
    ModuleCanUse,
    ModuleUsesClass,
    UpdateModule,
    ReadModuleNativeAccess,
    ReadProxyModule,
    ReadProxyModuleDescriptor,
    RegisterOriginModuleDescriptor,
    ReadOriginModuleDescriptor,
    RegisterLoaderPackageName,
    ReadLoaderPackageNames,
    CheckProxyModulePackage,
    CheckProxyInterfacesAccess,
    ResolveArchiveClassName,
    ConfigureProxyModule,
    ReadDefinedInterfaces,
    ResolveClassConstant,
    AllocateResolvedObject,
    ReadDeclaredMemberClasses,
    ReadPublicMemberClasses,
    ReadDefinedParameters,
    ReadDefinedExecutableMetadata,
    ReadDefinedClassMetadata,
    ReadDefinedClassAnnotation,
    MergeDefinedClassAnnotations,
    ReadDefinedRecordComponentMetadata,
    ReadDefinedRecordComponentAnnotations,
    ReadDefinedRecordAccessor,
    CallDefinedMethod,
    CallDefinedTypedMethod,
    CallDefinedInstance,
    CallDefinedSpecial,
    RegisterArrayClass,
    ReadArrayClass,
    ArrayIdentityHash,
    AbstractMapView,
    RegisterDefinedObjectClass,
    ReadDefinedObjectClass,
    DefinedObjectSize,
    ReadTransferredObjectClass,
    PublishSharedObject,
    PublishStandardStream,
    RegisterClassHierarchy,
    InternProxyClass,
    RegisterProxyExecutables,
    ReadProxyExecutables,
    RegisterProxyExecutable,
    CreateRuntimeProxy,
    ReadLocalProxyIndex,
    ReadProxyInterfaces,
    RegisterSyntheticMethod,
    RegisterReflectionObject,
    RegisterProxyMethod,
    InvokeProxyDefault,
    CallProxyMethod,
    RegisterLinkedMethod,
    RegisterLinkedMethodMetadata,
    RegisterReflectionMetadata,
    ResolveLinkedMethod,
    ResolveMethodInvocation,
    ResolveConstructorInvocation,
    InvokeLinkedBuiltinMethod,
    ResolveLinkedField,
    ResolveFieldStorage,
    RegisterLinkedField,
    AccessLinkedBuiltinField,
    ReadLinkedMethodMetadata,
    RegisteredClassAssignable,
    TransferredObjectAssignable,
    InternPrimitiveClass,
    InternBuiltinClass,
    CalendarBuilderNew,
    CalendarBuilderSet,
    CalendarBuilderApply,
    CalendarNew,
    CalendarNewZone,
    CalendarCopyZone,
    CalendarSetZone,
    CalendarCopy,
    LegacyZoneIds,
    SimpleZoneNew,
    SimpleZoneRule,
    ZoneInfoText,
    CalendarText,
    ScannerText,
    SimpleZoneText,
    LegacyZoneNew,
    LegacyZoneCopy,
    LegacyZoneSetDefault,
    LegacyZoneOp,
    LegacyZoneId,
    LegacyZoneCompare,
    LegacyZoneLocalOffset,
    LegacyZoneDisplayName,
    LegacyZoneOffsetName,
    CalendarCompare,
    SymbolicDescriptor,
    ComposeDescriptor,
    ClassFileParse,
    ClassFileNumber,
    ClassFileText,
    CalendarNames,
    CalendarNameEntry,
    CalendarSync,
    CalendarOp,
    LocalDateOp,
    DatesUntil,
    PeriodBetween,
    LocalDateMessage,
    MonthDayParse,
    MonthDayFormat,
    StrictYearParse,
    YearParse,
    YearFormat,
    YearMonthParse,
    YearMonthFormat,
    LocalDateParse,
    LocalDateFormat,
    ZonedParse,
    ZonedFormat,
    ZonedLocalized,
    ZonedLocalizedPattern,
    ZonedResumeParse,
    ZonedPatternDecimal,
    ZonedPatternLocale,
    ZonedPatternCompile,
    ZonedPatternPreset,
    ZonedPatternLayout,
    ZonedBuilderNew,
    ZonedBuilderOptional,
    ZonedBuilderCase,
    ZonedBuilderAppend,
    ZonedBuilderCompose,
    ZonedLookupNew,
    ZonedLookupPut,
    ZonedBuilderLookup,
    ZonedBuilderNumber,
    ZonedBuilderInstant,
    ZonedParsedInfo,
    ZonedBuilderOffset,
    ZonedBuilderFinish,
    ZonedPatternFormat,
    ZonedPatternParse,
    ZonedTemporalParse,
    ZonedTemporalField,
    ZonedTemporalFieldValue,
    ZonedTemporalParts,
    ZonedField,
    ZonedZone,
    ZonedOffsetAt,
    ZonedSeasonOffsets,
    ZonedLocalOffsets,
    ZonedTransition,
    ZonedRulesFixed,
    LocalZoneOffset,
    ChronoOp,
    CharacterCase,
    ChangeStringCase,
    StringTokenizerNew,
    ScannerSource,
    ScannerScan,
    ScannerNumber,
    StringTokenizerDelimiters,
    StringTokenizerScan,
    UuidGenerate,
    UuidParse,
    UuidRender,
    ReplaceSequence,
    CompareStringCase,
    BreakScan,
    BreakMove,
    BreakWindow,
    BreakChecksum,
    BreakDescription,
    BreakEqual,
    JstlFormattingLocale,
    TextFormatLocales,
    TextSpiEnabled,
    TextSpiCandidates,
    TextSpiMerge,
    AvailableLocales,
    BreakLocales,
    ResourceIndex,
    ResourceBytes,
    ResourceCopy,
    ResourceWindow,
    ResourceZipOpen,
    ResourceZipOpenNested,
    DirectoryListing,
    CollationCursor,
    CollationMove,
    CollatorProfile,
    CollatorCompare,
    CollatorRules,
    CollatorHash,
    CollationKey,
    CollationKeyBytes,
    CollatorLocales,
    MessageCompile8,
    MessageCompile,
    DecimalSymbolsNew,
    DecimalSymbolsClone,
    DecimalSymbolsChar,
    DecimalSymbolsText,
    CompactFormatCompile,
    DecimalFormatCompile,
    DecimalFormatRender,
    DecimalFormatChecked,
    DecimalFormatExact,
    DecimalFormatPosition,
    DecimalFormatParse,
    DecimalFormatSetting,
    MessageCounts,
    MessageSlot,
    MessageDateState,
    MessageDefault,
    MessagePatternSlots,
    DecimalPattern,
    ChoiceFromArrays,
    ChoiceCount,
    ChoiceLimit,
    ChoiceLabel,
    ChoiceEqual,
    ChoiceHash,
    ChoiceCompile,
    ChoiceRender,
    ChoiceParse,
    ChoicePattern,
    FormatRuns,
    FormatArgument,
    FormatRange,
    MessageRenderAttributed,
    FormatMerge,
    DecimalFields,
    DateFields,
    MessageStep,
    MessagePattern,
    ListCustom,
    ListCreate,
    ListPattern,
    MessageList,
    MessageTemporal,
    MessageRender,
    MessageParseRange,
    MessageParse,
    ServiceProviderNameError,
    IdentifierFlags,
    CharacterProperty,
    CharacterName,
    CharacterCodePoint,
    UnicodeBlockName,
    UnicodeScriptName,
    MathSin,
    MathCos,
    MathPow,
    MathAtan2,
    MathHypot,
    MathScaleDouble,
    MathScaleFloat,
    MathRemainder,
    StrictUnary,
    StrictSin,
    StrictCos,
    StrictAtan2,
    StrictHypot,
    StrictPow,
    MathUnary,
    MathFmaDouble,
    MathFmaFloat,
    FloatRemainder,
    DoubleRemainder,
    RandomInitialSeed,
    RandomGrid,
    RandomSample,
    RandomGaussianScale,
    FormatIntegerRadix,
    SourceNameCheck,
    ParseRuntimeVersion,
    CompareRuntimeVersions,
    ReadModuleDescriptor,
    ModuleDescriptorText,
    ModuleDescriptorNames,
    ModuleDescriptorDirectives,
    IsModuleVersion,
    CompareModuleVersions,
    AccessFlagQuery,
    SplitString,
    CommandLineTokens,
    ReadCommandArguments,
    CommandLineTokenStep,
    JavaCompilerOption,
    RunJavaCompiler,
    ValidateJavaCompilationTask,
    CompileJavaTask,
    CompileJavaTaskWithLocations,
    CompileJavaTaskWithModulePath,
    JavaCompilationOutput,
    ReadJavaCompilerFile,
    SearchJavaCompilerFiles,
    SearchJavaCompilerFilesInModule,
    JavaCompilerFileAt,
    ReadJavaCompilerArchiveMember,
    InferJavaCompilerBinaryName,
    NewJavaCompilerArchiveCache,
    JavaCompilationTaskTarget,
    NewJavaCompilerModuleTable,
    ResetJavaCompilerModules,
    ResolveJavaCompilerModules,
    Utf8DecoderNew,
    Utf8DecoderPush,
    Utf8DecoderRead,
    TextDecoderNew,
    CharsetKindFor,
    TextEncodeFor,
    StreamWriterFor,
    CharsetContains,
    CharsetEntry,
    CharsetAliases,
    CharsetDecoderKind,
    CharsetDecoderDecode,
    CharsetDecoderStep,
    CharsetEncoderStep,
    CharsetEncoderLegalReplacement,
    CharsetEncoderCanEncode,
    InputReaderOpen,
    InputReaderPrepare,
    InputReaderFeed,
    InputReaderRead,
    InputReaderBuffered,
    FormUrlDecode,
    FormUrlEncode,
    JstlUrl,
    StreamTokenizerNew,
    StreamTokenizerSet,
    StreamTokenizerNext,
    StreamTokenizerInfo,
    TextDecoderLine,
    TextDecoderDiscardLine,
    FilePathText,
    CompareFilePaths,
    CredentialPermissionOpen,
    CredentialPermissionPart,
    CredentialPermissionImplies,
    DocFlavorText,
    JndiLdap,
    IppPrinter,
    IppSubmit,
    MidiHeader,
    MidiTrack,
    MidiPacket,
    SampledInspect,
    SampledEncode,
    SampledConvert,
    SampledResample,
    JndiName,
    UrlPermissionOpen,
    SocketPermissionOpen,
    UrlPermissionImplies,
    SocketPermissionImplies,
    PropertyPermissionActions,
    FilePermissionActions,
    FilePermissionPath,
    FilePermissionContains,
    FileAttribute,
    FileMutation,
    RegisterFileDeletion,
    DeleteFilesOnExit,
    FileList,
    NioPathNew,
    NioPathText,
    NioFileTest,
    NioCheckAccess,
    DirectoryCreate,
    PathDelete,
    PathReal,
    FileTimeConvert,
    FileTimeInstant,
    FileTimeCompare,
    FileTimeString,
    FileBasicOpen,
    FileBasicNumber,
    FileBasicTime,
    FileBasicPrincipal,
    FileGroupSet,
    FileBasicSetTimes,
    FileOwnerGet,
    FileOwnerSet,
    FilePrincipalSet,
    FilePrincipalLookup,
    FileStoreOpen,
    FileStoreNext,
    FileStoreText,
    FileStoreValue,
    FileStoreSpace,
    FileAttributeValue,
    WatchCreate,
    WatchRegister,
    WatchAction,
    WatchNext,
    FileUserOpen,
    FileUserNext,
    FileUserWrite,
    FileUserValue,
    NioOutputOpen,
    NioChannelTransfer,
    NioChannelTransferBuffer,
    NioChannelTransferRange,
    NioChannelState,
    DatagramOpen,
    DatagramControl,
    DatagramEndpoint,
    DatagramLocal,
    DatagramTransfer,
    NioSocketOpen,
    NioSocketInherited,
    NioSocketOpenForOptions,
    NioSocketOption,
    NioSocketOpenFamily,
    NioSocketAddress,
    NioSocketControl,
    NioSocketTransfer,
    NioSocketEndpoint,
    NioSocketPeer,
    NioSelectorReady,
    NioStandardChannel,
    NioChannelEmpty,
    NioChannelLock,
    NioChannelLockState,
    NioChannelMap,
    NioMappedBits,
    NioMappedCopy,
    NioMappedControl,
    NioAsyncFileSubmit,
    NioAsyncFilePoll,
    NioAsyncFileSubmitBuffer,
    NioAsyncFilePollBuffer,
    NioAsyncFileCancel,
    NioAsyncLockSubmit,
    NioOutputWrite,
    NioOutputClose,
    NioPathNumber,
    NioSchemeLowercase,
    NioMatcherCreate,
    NioMatcherMatches,
    RmiName,
    RmiEndpoint,
    RmiRegistryList,
    RmiListenWritable,
    RmiChange,
    RmiMutate,
    RmiListen,
    RmiStop,
    RmiPublish,
    RmiRegistryCall,
    RmiRegistryBind,
    RmiLookup,
    RmiInvoke,
    RmiInvokeTracked,
    RmiDgcAck,
    RmiRegistryAck,
    RmiDgcRegister,
    RmiDgcTls,
    RmiDgcStream,
    RmiDgcActive,
    RmiRefParts,
    RmiRefToken,
    UriCheck,
    UriCheckVersioned,
    UriCheckServer,
    UriAuthorityParts,
    UriServerParts,
    UriSpecificParts,
    UriComponent,
    UriPort,
    UriValue,
    UriTransform,
    UriRelativize,
    UriCompare,
    UriDerivedComponent,
    UriDerivedPort,
    UriDerivedValue,
    UriHttpAddress,
    FileUriPath,
    SystemProperty,
    StartupProperty,
    NativeLibrary,
    SystemLineSeparator,
    SetSystemProperty,
    SystemPropertiesMap,
    SystemPropertiesSnapshot,
    SystemEnvironment,
    SystemEnvironmentPresent,
    SystemEnvironmentSnapshot,
    LocaleInitialize,
    LocaleText,
    LocaleLanguageTag,
    LocaleParseLanguageTag,
    LocaleCaseFold,
    LocaleBuilderNew,
    LocaleBuilderUpdate,
    LocaleBuilderBuild,
    LocaleExtensionValue,
    LocaleExtensionKeys,
    LocaleUnicodeNames,
    LocaleRangeNew,
    LocaleRangeParse,
    LocaleRangeKeys,
    LocaleMatch,
    LocaleIsoCodes,
    LocaleIsoThree,
    LocaleDisplayNamePart,
    CurrencyCodeInfo,
    CurrencyRegion,
    LocaleWeek,
    WeekYearDays,
    WeekProviderOp,
    WeekFieldOp,
    CurrencyText,
    CurrencyCodes,
    LocaleHash,
    BundleName,
    AlternateBundleName,
    BundleCandidates8,
    BundleCandidates,
    InitializePropertyBundle,
    PropertyBundleEntries,
    PackedBundleEntries,
    StartupSerialFilter,
    ParseSerialFilter,
    CheckSerialFilter,
    PropertyLookup,
    PropertyLoadChunk,
    PropertyStoreText,
    PreferencesEpoch,
    PreferencesRead,
    PreferencesChange,
    PreferencesXmlLoad,
    PreferencesXmlStore,
    RowSetXmlStore,
    RowSetXmlLoad,
    PropertyXmlLoad,
    PropertyXmlStore,
    PropertyStoreComment,
    CaptureStackTrace,
    ValidateHttpUri,
    IncludeHttpExceptionDetails,
    ValidateHttpMethod,
    HttpMethodError,
    InetAddressReachable,
    InetAddressCreate,
    InetAddressLookupAll,
    InetResolverPolicy,
    InetResolverLookup,
    InetResolverReverse,
    InetAddressLookupEntry,
    InetAddressText,
    InetAddressLocalHostName,
    InetAddressReverseName,
    NetworkInterfaceSnapshot,
    NetworkInterfaceProperty,
    HttpDefaultProxy,
    AddHttpHeader,
    InitializeHttpHeaders,
    WriteHttpRequestHeader,
    HttpCookieOperation,
    NewHttpCookieStore,
    HttpCookieStoreOperation,
    EncodeUtf8,
    SendHttp,
    SendHttpWithPolicy,
    SendHttpWithClient,
    ReadHttpBody,
    ReadHttpBodyArray,
    SkipHttpBody,
    HttpBodyControl,
    HttpBodyFailure,
    HttpFlowSignal,
    HttpFlowBytes,
    HttpFlowBuffer,
    SubscribeHttpResponse,
    RequestHttpResponse,
    CancelHttpResponse,
    SubscribeManagedHttpResponse,
    AbortHttpResponse,
    StartHttp,
    PrepareHttp,
    PrepareHttpPush,
    AcceptHttpPush,
    ActivateHttp,
    PollHttp,
    StartWebSocket,
    PollWebSocket,
    StartWebSocketWithClient,
    StartWebSocketWithCookies,
    PollWebSocketWithClient,
    CancelWebSocket,
    StopWebSocketOpening,
    AbortWebSocket,
    ActivateWebSocketFrames,
    RequestWebSocketFrames,
    WebSocketFrameState,
    StartWebSocketWrite,
    PollWebSocketWrite,
    ReplyWebSocketClose,
    ReleaseHttp,
    HttpReceiving,
    InterruptHttp,
    HttpTaskAborted,
    HttpClientTasks,
    FutureSchedule,
    FutureDrive,
    FutureHttpExecutor,
    FutureAttach,
    FutureResume,
    FutureNotify,
    FutureWatch,
    FutureEvents,
    FutureCancelSource,
    FirstHttpHeader,
    IntSetScan,
    MaxIntFrequency,
    SortLongArray,
    SortPrimitiveArray,
    ParallelSortPrimitiveArray,
    EncodeObjectArrayBlock,
    DecodeObjectArrayBlock,
    HttpHeaderFirstValue,
    HttpHeaderCanonicalName,
    HttpHeaderValues,
    HttpHeaderEntries,
    HttpHeadersEqual,
    HttpHeadersHash,
    HttpHeadersText,
    NewHttpHeaders,
    AddHttpHeaderValues,
    FinishHttpHeaders,
    CheckHttpDownloadDirectory,
    HttpDownloadFilename,
    HttpFileLength,
    HttpBufferSize,
    ReadHttpFileInto,
    OpenHttpFile,
    RequestHttpFile,
    ReadHttpFile,
    CloseHttpFile,
    HttpResponseCharset,
    HttpResponseCharsetForRelease,
    TextCharsetName,
    JavaCharsetName,
    ProcessCharset,
    TextDefaultCharset,
    ConfigureConsole,
    ConsoleCharset,
    TextDecodeKnown,
    TextDecode,
    TextEncode,
    TextEncodeKnown,
    StreamWriterOpen,
    StreamWriterOpenStrict,
    StreamWriterEncoding,
    StreamWriterEncode,
    StreamWriterEncodeChecked,
    StreamBufferWrite,
    StreamBufferLength,
    StreamBufferClear,
    StreamBufferBytes,
    StreamBufferText,
    XmlFilterOmit,
    XmlStylesheetInstance,
    XmlStylesheetPrepare,
    XmlStylesheetRequest,
    XmlStylesheetSupply,
    XmlStylesheetFinish,
    XmlStylesheetCompile,
    XmlStylesheetApply,
    XmlStylesheetEvaluate,
    XmlStylesheetApplyLocalized,
    XmlStylesheetOptions,
    XmlStylesheetOutputMask,
    XmlStylesheetParameter,
    XmlStylesheetClear,
    XmlOptionsNew,
    XmlOptionsSet,
    XmlOptionsGet,
    XmlWrite,
    XmlSchemaStep,
    XmlSchemaFlag,
    XmlSchemaItem,
    XmlSchemaDerived,
    XmlSchemaMark,
    XmlSchemaDiagnosticId,
    XmlSchemaSystemId,
    XmlSchemaText,
    XmlSchemaStage,
    XmlSchemaRequest,
    XmlSchemaCompile,
    XmlSchemaSources,
    XmlSchemaValidate,
    XmlSchemaApply,
    XmlSchemaEvent,
    XmlSchemaCheck,
    XmlSchemaDiagnostic,
    XmlSchemaLocation,
    XmlParseInput,
    XmlDtdIds,
    XmlParseResolved,
    XmlParseResolver,
    SaxNamespaceNew,
    SaxNamespaceEdit,
    SaxNamespaceQuery,
    SaxParse,
    SaxParseResolved,
    StaxOpen,
    StaxAdvance,
    StaxInt,
    StaxText,
    StaxCopyText,
    StaxSnapshot,
    StaxLocation,
    StaxPrefixes,
    StaxOutput,
    StaxWrite,
    StaxClose,
    XmlCopy,
    XmlSchemaCopy,
    XmlMetadataGet,
    XmlMetadataSet,
    XmlStandalone,
    DocumentBuffer,
    DocumentAppend,
    InputBufferTake,
    DocumentParse,
    DocumentNode,
    DocumentText,
    DocumentInt,
    DocumentSerialize,
    DocumentNumber,
    DomIteratorNew,
    DomIteratorPosition,
    DomIteratorAccept,
    DomRangeText,
    DomRangeCompare,
    DomRangeMutate,
    DomRangeBulk,
    DomRangeAdjust,
    DomRangeEdit,
    DomRangeEditTracked,
    DomFeatures,
    DomLsParse,
    DomNew,
    DomCreate,
    DomDocumentType,
    DomSelect,
    DomHandle,
    DomCompare,
    DomMutate,
    DomDerived,
    DomSet,
    DomAttribute,
    DomCopy,
    DomCopyStart,
    DomCopyNext,
    DomAdopt,
    DomText,
    DomCharacters,
    JsonValueNew,
    JsonBuilderNew,
    JsonBuilderUpdate,
    JsonBuilderBuild,
    JsonRetainedGet,
    JsonRetainedProject,
    JsonRetainedResolve,
    JsonPointerNew,
    JsonPointerApply,
    JsonPointerRetainedApply,
    JsonMerge,
    JsonMergeRetained,
    JsonPatchApply,
    JsonPatchRetainedApply,
    JsonPatchDiff,
    JsonPatchDiffRetained,
    JsonQuote,
    JsonGeneratorNew,
    JsonGeneratorPretty,
    JsonGeneratorStep,
    JsonGeneratorDrain,
    JsonParserOpen,
    JsonParserModel,
    JsonParserModelNext,
    JsonParserFeed,
    JsonParserStep,
    JsonParserText,
    JsonParserNumber,
    JsonParserLocation,
    JsonParserValue,
    JsonParserContext,
    JsonParserKeyStrategy,
    Base64Encode,
    Base64Decode,
    Base64Separator,
    Base64StreamRead,
    Base64StreamWrite,
    BigIntegerRandom,
    BigIntegerPrime,
    BigIntegerParse,
    BigIntegerFromLong,
    BigIntegerFromBytes,
    BigIntegerRender,
    BigIntegerToBytes,
    BigIntegerRead,
    BigIntegerUnary,
    BigIntegerBinary,
    BigIntegerPair,
    BigIntegerCompare,
    BigIntegerModPow,
    BigDecimalParse,
    MathContextParse,
    BigDecimalExactDouble,
    BigDecimalContext,
    BigDecimalBinary,
    BigDecimalDivide,
    BigDecimalUnary,
    BigDecimalRead,
    BigDecimalCompare,
    BigDecimalRender,
    CrlRead,
    CrlEncode,
    CrlRevoked,
    CrlIssuer,
    X500Aliases,
    X500ParseMapped,
    X500NameMapped,
    X500Parse,
    XmlDsigKeyName,
    XmlDsigX509Data,
    XmlDsigIssuerSerial,
    XmlDsigKeyItem,
    XmlDsigReadKeyInfo,
    CertificateSerial,
    XmlDsigKeyValue,
    XmlDsigKeyInfo,
    XmlDsigPublicKey,
    XmlDsigAlgorithm,
    XmlDsigReference,
    XmlDsigInfo,
    XmlDsigNew,
    XmlDsigRead,
    XmlDsigRun,
    XmlDsigText,
    XmlDsigValue,
    XmlDsigPart,
    XmlDsigCount,
    XmlDsigId,
    SignatureOpen,
    SignatureInit,
    SignatureParams,
    SignatureState,
    SignatureUpdate,
    SignatureFinish,
    TextLayout,
    TextMeasure,
    TextLevel,
    GraphicsTransform,
    GraphicsClipPath,
    GraphicsContains,
    GraphicsPath,
    GraphicsClip,
    GraphicsClipBounds,
    GraphicsPreciseBounds,
    GraphicsPathIterator,
    GraphicsReadSegment,
    GraphicsBeginPath,
    GraphicsAddSegment,
    GraphicsFinishPath,
    GraphicsRectanglePath,
    GraphicsClipSpan,
    GraphicsBounds,
    GraphicsPolygon,
    GraphicsCurve,
    GraphicsShape,
    GraphicsGlyphs,
    GraphicsSpan,
    GraphicsImage,
    GraphicsImageSpan,
    Affine,
    AffineInfo,
    FontRegisterHint,
    FontOpen,
    FontLoad,
    FontName,
    FontGlyph,
    FontShape,
    GlyphInfo,
    GlyphPosition,
    ImageSniff,
    ImageReaderOpen,
    ImageReaderFrame,
    ImageReaderRead,
    ImageJpegOptions,
    ImageDecode,
    ImageCmyk,
    ImageEncode,
    ImagePngSamples,
    CatalogOpen,
    CatalogQuery,
    XmlDatatype,
    GssOid,
    XPathCompile,
    XPathEvaluate,
    SaslExchange,
    XPathFrame,
    XPathBound,
    XPathArgument,
    XPathReturn,
    XPathNamespace,
    KerberosText,
    KerberosDerive,
    KerberosTab,
    SecurityKeyKind,
    SecurityKeyComponent,
    SecurityKeyBytes,
    DhConfigure,
    DhGenerate,
    DhLength,
    DhComponent,
    DhImport,
    PbkdfOpen,
    PbkdfDerive,
    SecretKeyName,
    PbePassword,
    PbeRecover,
    DesMaterial,
    AsymmetricOpen,
    AsymmetricParams,
    AsymmetricGenerate,
    AsymmetricDecode,
    PublicKeyAlgorithm,
    PublicKeyEncode,
    CertificatePublicKey,
    CertificateCanVerify,
    DigestOpen,
    DigestInit,
    DigestUpdate,
    DigestFinish,
    DigestReset,
    CipherOpen,
    CipherInit,
    CipherSize,
    CipherIv,
    CipherParametersName,
    CertificatePssSpec,
    CipherParametersDer,
    CipherTransfer,
    CryptoRandomBytes,
    SecureRandomSha1,
    SecureRandomBytes,
    SecureRandomSeed,
    TlsOpen,
    TlsOpenWithCipherOrder,
    TlsOpenWithPeerTrust,
    TlsInit,
    TlsProtocols,
    TlsEngine,
    TlsEngineWithPeer,
    TlsEngineControl,
    TlsEnginePeerKey,
    TlsEngineTransfer,
    TlsEngineSession,
    TlsEngineSessionCertificates,
    TlsEngineConfigure,
    TlsEngineOptions,
    TlsEngineParameters,
    TlsEngineDefaultName,
    TlsEngineSniTask,
    TlsEngineAlpnTask,
    SocketAlpnTask,
    AlpnDecision,
    TlsCipherSuites,
    TlsEngineAlpn,
    KeyStoreOpen,
    KeyStoreOpenJks,
    KeyStoreOpenCompatible,
    KeyStoreDomainOpen,
    KeyStoreDomainPlan,
    KeyStoreDomainMember,
    KeyStoreDomainFinish,
    KeyStoreLoad,
    KeyStoreStore,
    KeyStoreSetPrivateKey,
    KeyStoreSize,
    KeyStoreAliases,
    KeyStoreCertificate,
    KeyStoreSetCertificate,
    CertificateRead,
    CertificateBlockStart,
    CertificateBlockFeed,
    CertificateBlockDecode,
    CertificateBlockPkcs7,
    CertificateBlockPkcs7Crls,
    CertificatePathEncode,
    CertificatePathDecode,
    CertificateEncode,
    CertificateCompare,
    TlsTrustManager,
    TlsTrustIssuers,
    TlsTrustCheck,
    TlsTrustPath,
    TlsTrustPurpose,
    TlsTrustEndpoint,
    TlsInitTrust,
    TrustAlgorithm,
    CertificateHash,
    CertificateBasicConstraints,
    CertificateVersion,
    CertificateDate,
    CertificateBinary,
    CertificateVerify,
    CertificateAlgorithm,
    CertificateParameters,
    CertificateExtensionValue,
    CertificateAltNames,
    CertificateAltName,
    CertificateAnchorConstraints,
    CertificatePathSearch,
    CertificatePathNext,
    CertificatePathBuild,
    CertificatePathValidate,
    CertificatePathValidateAnchors,
    CertificatePathCheckCrls,
    CertificateInvalidityDate,
    CertificateKeyUsage,
    CertificatePolicyTree,
    CertificatePolicyTreeOptions,
    CertificatePolicyNode,
    CertificatePolicyText,
    CertificatePolicyExpected,
    CertificatePolicyQualifier,
    KeyStoreEntryType,
    KeyStoreCreationDate,
    KeyStoreUnqualifyAlias,
    KeyStoreReadAttributes,
    Pkcs12AttributeEncode,
    Pkcs12AttributeDecode,
    KeyStorePrivateKey,
    KeyManagerOpen,
    KeyManagerPrivateKey,
    KeyCertificateChain,
    PrivateKeyAlgorithm,
    PrivateKeyEncode,
    TlsInitManagers,
    TlsInitJavaKeys,
    TlsInitJavaTrust,
    TlsInitJavaPeerTrust,
    TlsEngineTrustTask,
    SocketTrustTask,
    TlsTrustDecision,
    TlsTrustSetIssuers,
    TlsEngineKeyTask,
    SocketKeyTask,
    TlsKeyDecision,
    TlsKeyCertificate,
    SocketHandshakeAlpn,
    KeyManagerAliases,
    SocketOpen,
    SocketOpenDatagram,
    SocketSetProxy,
    SocketLayer,
    SocketConnect,
    SocketBindAddress,
    SocketConnectAddress,
    SocketPeerAddress,
    SocketAccept,
    SocketPeerKey,
    SocketControl,
    SocketGenericOption,
    SocketAddressInfo,
    UrlParse,
    BootUrlParse,
    JarUrlResolve,
    MountedDirectoryResource,
    MountedJarResource,
    JarLoaderResource,
    DirectoryLoaderResource,
    DirectoryLookupName,
    UrlHandlerStart,
    UrlHandlerParse,
    UrlConstructParts,
    UrlConstructPartsWithHandler,
    UrlMimeInit,
    UrlText,
    UrlPort,
    HttpUrlRedirectLimit,
    OpenHttpUrl,
    NewHttpUrlConnection,
    HttpUrlProxy,
    HttpUrlAuthenticatedProxy,
    HttpUrlSocksProxy,
    HttpUrlConnectionNumber,
    HttpUrlIfModifiedSince,
    HttpUrlConnectionText,
    HttpUrlConnectionBody,
    HttpUrlConnectionIndexedHeader,
    NewHttpUrlAuthCache,
    PrepareHttpUrlAuth,
    HttpUrlAuthChallenge,
    HttpUrlTunnelChallenge,
    HttpUrlAuthWithCookies,
    HttpUrlAuthWithCookieStreaming,
    HttpUrlAuthRetry,
    OpenHttpUrlOutput,
    OpenHttpUrlCookieOutput,
    WriteHttpUrlOutput,
    HttpUrlOutputControl,
    ConfigureHttpUrlOutput,
    FileUrlMetadata,
    SocketRead,
    SocketWrite,
    SocketOptions,
    SocketTlsParameters,
    SocketDefaultTlsName,
    SocketSniTask,
    SocketCiphers,
    SocketSession,
    SocketSessionCertificates,
    TlsSessionChain,
    TlsSessionPrincipal,
    TlsSessionState,
    TlsSessionId,
    TlsSessionContext,
    TlsSessionEqual,
    TlsSessionHash,
    TlsSessionView,
    TlsEngineHandshakeSession,
    SocketHandshakeSession,
    TlsUpdateHandshakeView,
    TlsExportKeyingMaterial,
    TlsSignatureSchemes,
    TlsSessionServerNames,
    TlsSessionStatuses,
    SniHostName,
    SniNameValue,
    SniDecision,
    SniRegexCompile,
    SniRegexCompileVersioned,
    SniRegexMatches,
    TlsBindingValue,
    TlsBindingNames,
    TlsContextFor,
    TlsCacheControl,
    TlsCacheLookup,
    TlsCacheIds,
    CertificatePrincipal,
    X500Read,
    X500Name,
    X500Encode,
    X500Equal,
    X500Hash,
    SocketAlpn,
    ServletText,
    RestResponseMedia,
    RestResourceIndex,
    ServletRequestHeaders,
    ServletRequestLocales,
    ServletRequestLocalePreferences,
    ServletContentLength,
    ServletParseHeaderDate,
    ServletRequestPort,
    ServletRequestIdentity,
    ServletStatic,
    ServletStaticPrepare,
    ServletStaticPlan,
    ServletStaticResponse,
    ServletStaticRedispatch,
    ServletStaticHeader,
    ServletStaticPart,
    ServletStaticText,
    ServletStaticTextChunk,
    ServletResource,
    ServletResourceRange,
    ServletResourceText,
    ServletResourcePaths,
    ServletStatus,
    ServletSendError,
    ServletErrorBegin,
    ServletErrorEnd,
    ServletIsCommitted,
    ServletHeader,
    ServletContainsHeader,
    ServletResponseHeaders,
    ServletDateHeader,
    ServletRedirect,
    ServletWrite,
    ServletWriteChars,
    ServletWriteBytes,
    ServletWriteBuffer,
    ServletResponseOutput,
    ServletMethod,
    ServletReadBody,
    ServletReadAll,
    ServletBodyState,
    ServletRequestTrailers,
    ServletGetResponseTrailers,
    ServletSetResponseTrailers,
    ServletResponseTrailerEntry,
    ServletRequestCookies,
    ServletAddCookie,
    ServletCookieName,
    ServletCookieAttribute,
    ServletCookieSetAttribute,
    ServletCookieEquals,
    ServletCookieHash,
    ServletCookieAttributeKeysEqual,
    ServletParameters,
    ServletParameterMap,
    ServletSetRequestEncoding,
    ServletSetContextRequestEncoding,
    ServletSetContextResponseEncoding,
    ServletContextConfigure,
    ServletDeclareRole,
    ServletRegister,
    ServletRegistrationMappings,
    ServletFilterMappingAdd,
    ServletStartupOrder,
    ServletRequireSecurity,
    ServletRequireDescriptorSecurity,
    ServletRequireDenyUncovered,
    ServletRequireRoleReferences,
    ServletRequireProtectedTransport,
    ServletAuthentication,
    ServletCredentials,
    ServletSetResponseText,
    ServletGetResponseLocale,
    ServletSetResponseLocale,
    ServletSetMultipartConfig,
    ServletGetParts,
    ServletPartText,
    ServletPartAction,
    ServletPartRead,
    ServletFilterAt,
    ServletDispatcherTarget,
    ServletDispatchBegin,
    ServletDispatchEnd,
    ServletDispatchType,
    ServletDispatchAttributeNames,
    CdiScannedAdd,
    CdiMessage,
    CdiEnhanceNext,
    CdiRegisterNext,
    CdiSynthetic,
    CdiSyntheticWide,
    CdiTargetName,
    CdiTargetInfo,
    CdiParameter,
    CdiMetaRegister,
    CdiMetaAdd,
    ServletConversationStatus,
    ServletConversationBegin,
    ServletConversationId,
    ServletConversationState,
    ServletConversationBean,
    ServletSessionBean,
    ServletCurrentToken,
    ServletRequestBean,
    ServletRequestActive,
    ServletRequestControl,
    ServletContextualRequestBean,
    ServletAsync,
    ServletAsyncDispatch,
    ServletAsyncListen,
    ServletUpgrade,
    ServletGetSession,
    ServletNewSession,
    ServletSessionText,
    ServletSessionState,
    ServletSessionCookieConfigure,
    ServletAccessSession,
    ServletEncodeSessionUrl,
    ServletCloseSessions,
    SystemTime,
    AvailableProcessors,
    HeapTotalMemory,
    HeapFreeMemory,
    HeapMaxMemory,
    MemoryUsageSample,
    MemoryManagementControl,
    OperatingSystemMemory,
    OperatingSystemLoad,
    ThreadCpuMetric,
    ThreadCpuSchedule,
    ClassLoadingMetric,
    GarbageCollectorMetric,
    RuntimeManagementMetric,
    RuntimeManagementName,
    RuntimeInputArguments,
    JmxPermission,
    JmxServiceUrl,
    JmxNameParse,
    JmxNameText,
    JmxNameInt,
    FindDeadlockedThreads,
    FindLegacyDeadlockedThreads,
    TrackSynchronizer,
    OwnedSynchronizers,
    ZipDecodeText,
    ZipEncodeText,
    ZipLocalHeader,
    ZipLocalTime,
    ZipPackTime,
    ZipUnpackTime,
    ZipExtraTimes,
    ZipOutputEntryTimed,
    JarUrlParts,
    JarUrlLookup,
    JarUrlCacheGet,
    JarUrlCachePut,
    BootJarCacheClear,
    ZipFileOpen,
    ZipFileOpenCharset,
    ZipFileOpenBytes,
    ZipFileArchiveSize,
    ZipFsRelease,
    ZipFsAliases,
    ZipFsUriPath,
    ZipFsPermissions,
    ZipFileLookup,
    JarFileInfo,
    JarFileInfoModern,
    JarFileLookup,
    JarNames,
    JarNextName,
    ZipFileEntry,
    ZipFileEntryTimed,
    ZipFileComment,
    ZipFileStream,
    JarFileVerifiedStream,
    JarFileSignerChains,
    JarInputSigningStart,
    JarInputSigningEntry,
    JarInputSigningUpdate,
    JarInputSignerChains,
    ZipFileClose,
    JarManifestRead,
    JarManifestPush,
    JarManifestNext,
    JarManifestFold,
    ZipFileRead,
    ZipFileStreamState,
    ZipOutputOpen,
    ZipOutputEntry,
    ZipOutputEndEntry,
    ZipOutputFinishEntry,
    ZipOutputFinish,
    ZipLocalSizes,
    ZipEntryCrc,
    ZipAdler32,
    ZipCrc32c,
    ZipInflateOpen,
    ZipInflateStep,
    ZipInflateClose,
    ZipDataDescriptor,
    ZipCodecOpen,
    ZipCodecControl,
    ZipCodecDictionary,
    ZipCodecStep,
    ZipCodecError,
    InstantNow,
    InstantMath,
    InstantUntil,
    InstantEpochMilli,
    InstantParse,
    InstantFormat,
    PeriodParse,
    DurationScale,
    DurationParse,
    DurationParseDetailed,
    DurationArithmetic,
    DurationFormat,
    ThreadPark,
    Exit,
    FullFence,
    AcquireFence,
    ReleaseFence,
    ScannerNumberMatch,
    ScannerAdvance,
    ScriptCompile,
    ScriptBinding,
    ScriptExecute,
    ScriptResult,
    RmiMethodHash,
    RmiIdentity,
    RmiIdentityText,
    TraceHeader,
    TraceState,
    BaggageEncode,
    BaggageDecode,
    DateParse,
    DateCompose,
    DateComponent,
    DateUpdate,
    DateGmt,
    ZonedStartFields,
    ZonedStartFieldsFrom,
    ZonedPatternFormatFrom,
    ZonedBuilderCustomFraction,
    ZonedStepFields,
    ZonedCustomValue,
    ZonedTemporalAttach,
    ZonedRemainingFields,
    ZonedResolveChanges,
    ShiftedDateFormat,
}

impl Import {
    // Java 8 and 11 share UTF-16 behavior, but disagree on the
    // x-eucJP-Open mapping and JISAutoDetect overflow behavior.
    pub fn java8_decode_name(self) -> Option<&'static str> {
        Some(match self {
            Self::ImageReaderOpen => "image-reader-open-java8",
            Self::TextDecode => "text-decode-java8",
            Self::CharsetDecoderStep => "charset-decoder-step-java8",
            Self::StreamBufferText => "stream-buffer-text-java8",
            Self::InputReaderOpen => "input-reader-open-java8",
            _ => return None,
        })
    }

    pub fn named_decode_bindings(self) -> [(&'static str, u16); 3] {
        [
            (self.name(), 25),
            (self.legacy_utf16_name().expect("UTF-16 decoder import"), 11),
            (self.java8_decode_name().expect("Java 8 decoder import"), 8),
        ]
    }

    /// OpenJDK 8 and 11 treat the reversed UTF-16 mark as malformed.
    /// Select the decoder at link time without changing existing signatures.
    pub fn legacy_utf16_name(self) -> Option<&'static str> {
        Some(match self {
            Self::TextDecodeKnown => "text-decode-known-legacy-utf16",
            Self::TextDecode => "text-decode-legacy-utf16",
            Self::StreamBufferText => "stream-buffer-text-legacy-utf16",
            Self::CharsetDecoderDecode => "charset-decoder-decode-legacy-utf16",
            Self::CharsetDecoderStep => "charset-decoder-step-legacy-utf16",
            Self::CharsetEncoderLegalReplacement => {
                "charset-encoder-legal-replacement-legacy-utf16"
            }
            Self::InputReaderOpen => "input-reader-open-legacy-utf16",
            Self::TextDecoderNew => "text-decoder-new-legacy-utf16",
            _ => return None,
        })
    }

    pub fn utf16_bindings(self) -> [(&'static str, bool); 2] {
        [
            (self.name(), false),
            (
                self.legacy_utf16_name().expect("UTF-16 decoder import"),
                true,
            ),
        ]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::ProcessEnvironment => "process-environment",
            Self::ProcessStart => "process-start",
            Self::ProcessStartRedirected => "process-start-redirected",
            Self::ProcessStartStage => "process-start-stage",
            Self::ProcessStartWithDirectory => "process-start-with-directory",
            Self::ProcessIdentity => "process-identity",
            Self::ProcessFind => "process-find",
            Self::ProcessArgument => "process-argument",
            Self::ProcessStatus => "process-status",
            Self::ProcessAction => "process-action",
            Self::ProcessAvailable => "process-available",
            Self::ProcessRead => "process-read",
            Self::ProcessWrite => "process-write",
            Self::ArrayListStep => "array-list-step",
            Self::CharacterLoop => "character-loop",
            Self::WeakQueue => "weak-queue",
            Self::WeakReference => "weak-reference",
            Self::SoftReference => "soft-reference",
            Self::PhantomReference => "phantom-reference",
            Self::WeakGet => "weak-get",
            Self::WeakClear => "weak-clear",
            Self::WeakTake => "weak-take",
            Self::ReachabilityFence => "reachability-fence",
            Self::CollectGarbage => "collect-garbage",
            Self::FinalizerOwner => "finalizer-owner",
            Self::FinalizerRegister => "finalizer-register",
            Self::FinalizerPoll => "finalizer-poll",
            Self::ArgumentCount => "argument-count",
            Self::ArgumentLength => "argument-length",
            Self::BrowserExchange => "browser-exchange",
            Self::ReadArgument => "read-argument",
            Self::DesiredAssertionStatus => "desired-assertion-status",
            Self::UpdateAssertionStatus => "update-assertion-status",
            Self::RegexCompile => "regex-compile",
            Self::RegexDiagnosticPattern => "regex-diagnostic-pattern",
            Self::RegexCompactMatch => "regex-compact-match",
            Self::RegexDfaMatch => "regex-dfa-match-v1",
            Self::RegexState => "regex-state",
            Self::RegexSnapshot => "regex-snapshot",
            Self::RegexStep => "regex-step",
            Self::RegexControl => "regex-control",
            Self::RegexProperty => "regex-property",
            Self::RegexOffsets => "regex-offsets",
            Self::RegexNames => "regex-names",
            Self::RegexReplace => "regex-replace",
            Self::RegexQuote => "regex-quote",
            Self::RegexSplit => "regex-split",
            Self::PrintText => "print-text",
            Self::PrintBytes => "print-bytes",
            Self::PrintError => "print-error",
            Self::PrintInt => "print-int",
            Self::PrintLong => "print-long",
            Self::ConvertHalf => "convert-half",
            Self::FormatHexFloating => "format-hex-floating",
            Self::FormatFloating => "format-floating",
            Self::FormatLegacyFloating => "format-legacy-floating",
            Self::ParseFloating => "parse-floating",
            Self::ParseSignedInteger => "parse-signed-integer",
            Self::ParseUnsignedInteger => "parse-unsigned-integer",
            Self::PackageVersionCompatible => "package-version-compatible",
            Self::TemplateFormatCheck => "template-format-check",
            Self::FormatterStart => "formatter-start",
            Self::FormatterNext => "formatter-next",
            Self::FormatterCallback => "formatter-callback",
            Self::FormatterCaseLocale => "formatter-case-locale",
            Self::FormatterWrite => "formatter-write",
            Self::FormatterFinish => "formatter-finish",
            Self::DateStyle => "date-style",
            Self::DatePattern => "date-pattern",
            Self::DateRender => "date-render",
            Self::DateRenderZone => "date-render-zone",
            Self::DateCentury => "date-century",
            Self::LegacyDateParse => "legacy-date-parse",
            Self::DateDescribe => "date-describe",
            Self::DateParse => "date-parse",
            Self::DateCompose => "date-compose",
            Self::DateComponent => "date-component",
            Self::DateUpdate => "date-update",
            Self::DateGmt => "date-gmt",
            Self::ZoneDisplayName => "zone-display-name",
            Self::TimeDisplayName => "time-display-name",
            Self::DateSymbolsLoad => "date-symbols-load",
            Self::SqlDateTimeCompose => "sql-date-time-compose",
            Self::SqlDateTimeParts => "sql-date-time-parts",
            Self::SqlDateTimeText => "sql-date-time-text",
            Self::SqlDateTimeParse => "sql-date-time-parse",
            Self::JakartaAlias => "jakarta-alias",
            Self::ClassNameParts => "class-name-parts",
            Self::ClassLookupParts => "class-lookup-parts",
            Self::PlatformClassExists => "platform-class-exists",
            Self::PrepareDefinedClass => "prepare-defined-class",
            Self::BeginDefinedClass => "begin-defined-class",
            Self::CheckDefinedSupertype => "check-defined-supertype",
            Self::EndDefinedClass => "end-defined-class",
            Self::VerifyDefinedOverrides => "verify-defined-overrides",
            Self::PreparedClassKind => "prepared-class-kind",
            Self::PreparedHiddenClassName => "prepared-hidden-class-name",
            Self::PreparedClassModifiers => "prepared-class-modifiers",
            Self::PreparedClassInterface => "prepared-class-interface",
            Self::PreparedClassSamePackage => "prepared-class-same-package",
            Self::PublishDefinedClass => "publish-defined-class",
            Self::ReadHiddenClassDataElement => "read-hidden-class-data-element",
            Self::RecordDefinedSupertype => "record-defined-supertype",
            Self::ReadDefinedClassMirror => "read-defined-class-mirror",
            Self::ReadArchiveDefinition => "read-archive-definition",
            Self::RegisterArchiveClass => "register-archive-class",
            Self::RecordLoaderInitiation => "record-loader-initiation",
            Self::ImposeLoadingConstraint => "impose-loading-constraint",
            Self::EnsureClassPrepared => "ensure-class-prepared",
            Self::ReadArchiveClassId => "read-archive-class-id",
            Self::TransferArchiveStaticReference => "transfer-archive-static-reference",
            Self::DefinedVirtualReceiver => "defined-virtual-receiver",
            Self::DefinedClassSimpleName => "defined-class-simple-name",
            Self::DefinedClassEnclosingName => "defined-class-enclosing-name",
            Self::DefinedEnclosingExecutable => "defined-enclosing-executable",
            Self::LookupDefinedExecutable => "lookup-defined-executable",
            Self::DefinedClassAnnotations => "defined-class-annotations",
            Self::DefinedClassInterface => "defined-class-interface",
            Self::DefinedClassPermits => "defined-class-permits",
            Self::RegisterNest => "register-nest",
            Self::GetNestHost => "get-nest-host",
            Self::GetNestMembers => "get-nest-members",
            Self::DefinedClassAllowsSubtype => "defined-class-allows-subtype",
            Self::LookupDefinedMethod => "lookup-defined-method",
            Self::LookupDefinedTypedMethod => "lookup-defined-typed-method",
            Self::LookupDefinedInstanceMember => "lookup-defined-instance-member",
            Self::ReadDefinedConstructors => "read-defined-constructors",
            Self::ReadDefinedMethods => "read-defined-methods",
            Self::QueryDefinedMethods => "query-defined-methods",
            Self::ReadDefinedFields => "read-defined-fields",
            Self::ReadDefinedFieldMetadata => "read-defined-field-metadata",
            Self::QueryDefinedFields => "query-defined-fields",
            Self::AccessDefinedField => "access-defined-field",
            Self::InitializeDefinedStaticField => "initialize-defined-static-field",
            Self::CheckModulePackageAccess => "check-module-package-access",
            Self::ModuleCanUse => "module-can-use",
            Self::ModuleUsesClass => "module-uses-class",
            Self::UpdateModule => "update-module",
            Self::ReadModuleNativeAccess => "read-module-native-access",
            Self::ReadProxyModule => "read-proxy-module",
            Self::ReadProxyModuleDescriptor => "read-proxy-module-descriptor",
            Self::RegisterOriginModuleDescriptor => "register-origin-module-descriptor",
            Self::ReadOriginModuleDescriptor => "read-origin-module-descriptor",
            Self::RegisterLoaderPackageName => "register-loader-package-name",
            Self::ReadLoaderPackageNames => "read-loader-package-names",
            Self::CheckProxyModulePackage => "check-proxy-module-package",
            Self::CheckProxyInterfacesAccess => "check-proxy-interfaces-access",
            Self::ResolveArchiveClassName => "resolve-archive-class-name",
            Self::ConfigureProxyModule => "configure-proxy-module",
            Self::ReadDefinedInterfaces => "read-defined-interfaces",
            Self::ResolveClassConstant => "resolve-class-constant",
            Self::AllocateResolvedObject => "allocate-resolved-object",
            Self::ReadDeclaredMemberClasses => "read-declared-member-classes",
            Self::ReadPublicMemberClasses => "read-public-member-classes",
            Self::ReadDefinedParameters => "read-defined-parameters",
            Self::ReadDefinedExecutableMetadata => "read-defined-executable-metadata",
            Self::ReadDefinedClassMetadata => "read-defined-class-metadata",
            Self::ReadDefinedClassAnnotation => "read-defined-class-annotation",
            Self::MergeDefinedClassAnnotations => "merge-defined-class-annotations",
            Self::ReadDefinedRecordComponentMetadata => "read-defined-record-component-metadata",
            Self::ReadDefinedRecordComponentAnnotations => {
                "read-defined-record-component-annotations"
            }
            Self::ReadDefinedRecordAccessor => "read-defined-record-accessor",
            Self::CallDefinedMethod => "call-defined-method",
            Self::CallDefinedTypedMethod => "call-defined-typed-method",
            Self::CallDefinedInstance => "call-defined-instance",
            Self::CallDefinedSpecial => "call-defined-special",
            Self::RegisterArrayClass => "register-array-class",
            Self::ReadArrayClass => "read-array-class",
            Self::ArrayIdentityHash => "array-identity-hash",
            Self::AbstractMapView => "abstract-map-view",
            Self::RegisterDefinedObjectClass => "register-defined-object-class",
            Self::ReadDefinedObjectClass => "read-defined-object-class",
            Self::DefinedObjectSize => "defined-object-size",
            Self::ReadTransferredObjectClass => "read-transferred-object-class",
            Self::PublishSharedObject => "publish-shared-object",
            Self::PublishStandardStream => "publish-standard-stream",
            Self::RegisterClassHierarchy => "register-class-hierarchy",
            Self::InternProxyClass => "intern-proxy-class",
            Self::RegisterProxyExecutables => "register-proxy-executables",
            Self::ReadProxyExecutables => "read-proxy-executables",
            Self::RegisterProxyExecutable => "register-proxy-executable",
            Self::CreateRuntimeProxy => "create-runtime-proxy",
            Self::ReadLocalProxyIndex => "read-local-proxy-index",
            Self::ReadProxyInterfaces => "read-proxy-interfaces",
            Self::RegisterSyntheticMethod => "register-synthetic-method",
            Self::RegisterReflectionObject => "register-reflection-object",
            Self::RegisterProxyMethod => "register-proxy-method",
            Self::InvokeProxyDefault => "invoke-proxy-default",
            Self::CallProxyMethod => "call-proxy-method",
            Self::RegisterLinkedMethod => "register-linked-method",
            Self::RegisterLinkedMethodMetadata => "register-linked-method-metadata",
            Self::RegisterReflectionMetadata => "register-reflection-metadata",
            Self::ResolveLinkedMethod => "resolve-linked-method",
            Self::ResolveConstructorInvocation => "resolve-constructor-invocation",
            Self::ResolveMethodInvocation => "resolve-method-invocation",
            Self::InvokeLinkedBuiltinMethod => "invoke-linked-builtin-method",
            Self::ResolveLinkedField => "resolve-linked-field",
            Self::ResolveFieldStorage => "resolve-field-storage",
            Self::RegisterLinkedField => "register-linked-field",
            Self::AccessLinkedBuiltinField => "access-linked-builtin-field",
            Self::ReadLinkedMethodMetadata => "read-linked-method-metadata",
            Self::RegisteredClassAssignable => "registered-class-assignable",
            Self::TransferredObjectAssignable => "transferred-object-assignable",
            Self::InternPrimitiveClass => "intern-primitive-class",
            Self::InternBuiltinClass => "intern-builtin-class",
            Self::CalendarBuilderNew => "calendar-builder-new",
            Self::CalendarBuilderSet => "calendar-builder-set",
            Self::CalendarBuilderApply => "calendar-builder-apply",
            Self::CalendarNew => "calendar-new",
            Self::CalendarNewZone => "calendar-new-zone",
            Self::CalendarCopyZone => "calendar-copy-zone",
            Self::CalendarSetZone => "calendar-set-zone",
            Self::CalendarCopy => "calendar-copy",
            Self::LegacyZoneIds => "legacy-zone-ids",
            Self::SimpleZoneNew => "simple-zone-new",
            Self::SimpleZoneRule => "simple-zone-rule",
            Self::ZoneInfoText => "zone-info-text",
            Self::CalendarText => "calendar-text",
            Self::ScannerText => "scanner-text",
            Self::SimpleZoneText => "simple-zone-text",
            Self::LegacyZoneNew => "legacy-zone-new",
            Self::LegacyZoneCopy => "legacy-zone-copy",
            Self::LegacyZoneSetDefault => "legacy-zone-set-default",
            Self::LegacyZoneOp => "legacy-zone-op",
            Self::LegacyZoneId => "legacy-zone-id",
            Self::LegacyZoneCompare => "legacy-zone-compare",
            Self::LegacyZoneLocalOffset => "legacy-zone-local-offset",
            Self::LegacyZoneDisplayName => "legacy-zone-display-name",
            Self::LegacyZoneOffsetName => "legacy-zone-offset-name",
            Self::CalendarCompare => "calendar-compare",
            Self::SymbolicDescriptor => "symbolic-descriptor",
            Self::ComposeDescriptor => "compose-descriptor",
            Self::ClassFileParse => "class-file-parse",
            Self::ClassFileNumber => "class-file-number",
            Self::ClassFileText => "class-file-text",
            Self::CalendarNames => "calendar-names",
            Self::CalendarNameEntry => "calendar-name-entry",
            Self::CalendarSync => "calendar-sync",
            Self::CalendarOp => "calendar-op",
            Self::LocalDateOp => "local-date-op",
            Self::DatesUntil => "dates-until",
            Self::PeriodBetween => "period-between",
            Self::LocalDateMessage => "local-date-message",
            Self::StrictYearParse => "strict-year-parse",
            Self::YearParse => "year-parse",
            Self::YearFormat => "year-format",
            Self::MonthDayParse => "month-day-parse",
            Self::MonthDayFormat => "month-day-format",
            Self::YearMonthParse => "year-month-parse",
            Self::YearMonthFormat => "year-month-format",
            Self::LocalDateParse => "local-date-parse",
            Self::LocalDateFormat => "local-date-format",
            Self::ZonedParse => "zoned-parse",
            Self::ZonedFormat => "zoned-format",
            Self::ZonedLocalized => "zoned-localized",
            Self::ZonedLocalizedPattern => "zoned-localized-pattern",
            Self::ZonedResumeParse => "zoned-resume-parse",
            Self::ZonedPatternDecimal => "zoned-pattern-decimal",
            Self::ZonedPatternLocale => "zoned-pattern-locale",
            Self::ZonedPatternCompile => "zoned-pattern-compile",
            Self::ZonedPatternPreset => "zoned-pattern-preset",
            Self::ZonedPatternLayout => "zoned-pattern-layout-v1",
            Self::ZonedBuilderNew => "zoned-builder-new",
            Self::ZonedBuilderOptional => "zoned-builder-optional",
            Self::ZonedBuilderCase => "zoned-builder-case",
            Self::ZonedBuilderAppend => "zoned-builder-append",
            Self::ZonedBuilderCompose => "zoned-builder-compose",
            Self::ZonedLookupNew => "zoned-lookup-new",
            Self::ZonedLookupPut => "zoned-lookup-put",
            Self::ZonedBuilderLookup => "zoned-builder-lookup",
            Self::ZonedBuilderNumber => "zoned-builder-number",
            Self::ZonedBuilderInstant => "zoned-builder-instant",
            Self::ZonedParsedInfo => "zoned-parsed-info",
            Self::ZonedBuilderOffset => "zoned-builder-offset",
            Self::ZonedBuilderFinish => "zoned-builder-finish",
            Self::ZonedPatternFormat => "zoned-pattern-format",
            Self::ZonedStartFields => "zoned-start-fields",
            Self::ZonedStartFieldsFrom => "zoned-start-fields-from",
            Self::ZonedPatternFormatFrom => "zoned-pattern-format-from",
            Self::ZonedBuilderCustomFraction => "zoned-builder-custom-fraction",
            Self::ZonedStepFields => "zoned-step-fields",
            Self::ZonedCustomValue => "zoned-custom-value",
            Self::ZonedTemporalAttach => "zoned-temporal-attach",
            Self::ZonedRemainingFields => "zoned-remaining-fields",
            Self::ZonedResolveChanges => "zoned-resolve-changes",
            Self::ShiftedDateFormat => "shifted-date-format",
            Self::ZonedPatternParse => "zoned-pattern-parse",
            Self::ZonedTemporalParse => "zoned-temporal-parse",
            Self::ZonedTemporalField => "zoned-temporal-field",
            Self::ZonedTemporalFieldValue => "zoned-temporal-field-value",
            Self::ZonedTemporalParts => "zoned-temporal-parts",
            Self::ZonedField => "zoned-field",
            Self::ZonedZone => "zoned-zone",
            Self::ZonedOffsetAt => "zoned-offset-at",
            Self::ZonedSeasonOffsets => "zoned-season-offsets",
            Self::ZonedLocalOffsets => "zoned-local-offsets",
            Self::ZonedTransition => "zoned-transition",
            Self::ZonedRulesFixed => "zoned-rules-fixed",
            Self::LocalZoneOffset => "local-zone-offset",
            Self::ChronoOp => "chrono-op",
            Self::CharacterCase => "character-case",
            Self::ChangeStringCase => "change-string-case",
            Self::StringTokenizerNew => "string-tokenizer-new",
            Self::ScannerSource => "scanner-source",
            Self::ScannerScan => "scanner-scan",
            Self::ScannerNumber => "scanner-number",
            Self::ScannerNumberMatch => "scanner-number-match",
            Self::ScannerAdvance => "scanner-advance",
            Self::ScriptCompile => "script-compile",
            Self::ScriptBinding => "script-binding",
            Self::ScriptExecute => "script-execute",
            Self::ScriptResult => "script-result",
            Self::RmiMethodHash => "rmi-method-hash",
            Self::RmiIdentity => "rmi-identity",
            Self::RmiIdentityText => "rmi-identity-text",
            Self::TraceHeader => "trace-header",
            Self::TraceState => "trace-state",
            Self::BaggageEncode => "baggage-encode",
            Self::BaggageDecode => "baggage-decode",
            Self::StringTokenizerDelimiters => "string-tokenizer-delimiters",
            Self::StringTokenizerScan => "string-tokenizer-scan",
            Self::UuidGenerate => "uuid-generate",
            Self::UuidParse => "uuid-parse",
            Self::UuidRender => "uuid-render",
            Self::ReplaceSequence => "replace-sequence",
            Self::CompareStringCase => "compare-string-case",
            Self::BreakScan => "break-scan",
            Self::BreakMove => "break-move",
            Self::BreakWindow => "break-window",
            Self::BreakChecksum => "break-checksum",
            Self::BreakDescription => "break-description",
            Self::BreakEqual => "break-equal",
            Self::JstlFormattingLocale => "jstl-formatting-locale",
            Self::TextFormatLocales => "text-format-locales",
            Self::TextSpiEnabled => "text-spi-enabled",
            Self::TextSpiCandidates => "text-spi-candidates",
            Self::TextSpiMerge => "text-spi-merge",
            Self::AvailableLocales => "available-locales",
            Self::BreakLocales => "break-locales",
            Self::ResourceIndex => "resource-index",
            Self::ResourceBytes => "resource-bytes",
            Self::ResourceCopy => "resource-copy",
            Self::ResourceWindow => "resource-window",
            Self::ResourceZipOpen => "resource-zip-open",
            Self::ResourceZipOpenNested => "resource-zip-open-nested",
            Self::DirectoryListing => "directory-listing",
            Self::CollationCursor => "collation-cursor",
            Self::CollationMove => "collation-move",
            Self::CollatorProfile => "collator-profile",
            Self::CollatorCompare => "collator-compare",
            Self::CollatorRules => "collator-rules",
            Self::CollatorHash => "collator-hash",
            Self::CollationKey => "collation-key",
            Self::CollationKeyBytes => "collation-key-bytes",
            Self::CollatorLocales => "collator-locales",
            Self::MessageCompile8 => "message-compile-8",
            Self::MessageCompile => "message-compile",
            Self::DecimalSymbolsNew => "decimal-symbols-new",
            Self::DecimalSymbolsClone => "decimal-symbols-clone",
            Self::DecimalSymbolsChar => "decimal-symbols-char",
            Self::DecimalSymbolsText => "decimal-symbols-text",
            Self::CompactFormatCompile => "compact-format-compile",
            Self::DecimalFormatCompile => "decimal-format-compile",
            Self::DecimalFormatRender => "decimal-format-render",
            Self::DecimalFormatPosition => "decimal-format-position",
            Self::DecimalFormatExact => "decimal-format-exact",
            Self::DecimalFormatChecked => "decimal-format-checked",
            Self::DecimalFormatParse => "decimal-format-parse",
            Self::DecimalFormatSetting => "decimal-format-setting",
            Self::MessageCounts => "message-counts",
            Self::MessageSlot => "message-slot",
            Self::MessageDateState => "message-date-state",
            Self::MessageDefault => "message-default",
            Self::MessagePatternSlots => "message-pattern-slots",
            Self::DecimalPattern => "decimal-pattern",
            Self::ChoiceFromArrays => "choice-from-arrays",
            Self::ChoiceCount => "choice-count",
            Self::ChoiceLimit => "choice-limit",
            Self::ChoiceLabel => "choice-label",
            Self::ChoiceEqual => "choice-equal",
            Self::ChoiceHash => "choice-hash",
            Self::ChoiceCompile => "choice-compile",
            Self::ChoiceRender => "choice-render",
            Self::ChoiceParse => "choice-parse",
            Self::ChoicePattern => "choice-pattern",
            Self::FormatRuns => "format-runs",
            Self::FormatArgument => "format-argument",
            Self::FormatRange => "format-range",
            Self::MessageRenderAttributed => "message-render-attributed",
            Self::FormatMerge => "format-merge",
            Self::DecimalFields => "decimal-fields",
            Self::DateFields => "date-fields",
            Self::MessageStep => "message-step",
            Self::MessagePattern => "message-pattern",
            Self::ListCustom => "list-custom",
            Self::ListCreate => "list-create",
            Self::ListPattern => "list-pattern",
            Self::MessageList => "message-list",
            Self::MessageTemporal => "message-temporal",
            Self::MessageRender => "message-render",
            Self::MessageParseRange => "message-parse-range",
            Self::MessageParse => "message-parse",
            Self::ServiceProviderNameError => "service-provider-name-error",
            Self::IdentifierFlags => "identifier-flags",
            Self::CharacterProperty => "character-property",
            Self::CharacterName => "character-name",
            Self::CharacterCodePoint => "character-code-point",
            Self::UnicodeBlockName => "unicode-block-name",
            Self::UnicodeScriptName => "unicode-script-name",
            Self::MathSin => "math-sin",
            Self::MathCos => "math-cos",
            Self::MathPow => "math-pow",
            Self::MathAtan2 => "math-atan2",
            Self::MathHypot => "math-hypot",
            Self::MathScaleDouble => "math-scale-double",
            Self::MathScaleFloat => "math-scale-float",
            Self::MathRemainder => "math-remainder",
            Self::StrictUnary => "strict-unary",
            Self::StrictSin => "strict-sin",
            Self::StrictCos => "strict-cos",
            Self::StrictAtan2 => "strict-atan2",
            Self::StrictHypot => "strict-hypot",
            Self::StrictPow => "strict-pow",
            Self::MathUnary => "math-unary",
            Self::MathFmaDouble => "math-fma-double",
            Self::MathFmaFloat => "math-fma-float",
            Self::FloatRemainder => "float-remainder",
            Self::DoubleRemainder => "double-remainder",
            Self::RandomInitialSeed => "random-initial-seed",
            Self::RandomGrid => "random-grid",
            Self::RandomSample => "random-sample",
            Self::RandomGaussianScale => "random-gaussian-scale",
            Self::FormatIntegerRadix => "format-integer-radix",
            Self::SourceNameCheck => "source-name-check",
            Self::ParseRuntimeVersion => "parse-runtime-version",
            Self::CompareRuntimeVersions => "compare-runtime-versions",
            Self::ReadModuleDescriptor => "read-module-descriptor",
            Self::ModuleDescriptorText => "module-descriptor-text",
            Self::ModuleDescriptorNames => "module-descriptor-names",
            Self::ModuleDescriptorDirectives => "module-descriptor-directives",
            Self::IsModuleVersion => "is-module-version",
            Self::CompareModuleVersions => "compare-module-versions",
            Self::AccessFlagQuery => "access-flag-query",
            Self::SplitString => "split-string",
            Self::CommandLineTokens => "command-line-tokens",
            Self::ReadCommandArguments => "read-command-arguments",
            Self::CommandLineTokenStep => "command-line-token-step",
            Self::JavaCompilerOption => "java-compiler-option",
            Self::RunJavaCompiler => "run-java-compiler",
            Self::ValidateJavaCompilationTask => "validate-java-compilation-task",
            Self::CompileJavaTask => "compile-java-task",
            Self::CompileJavaTaskWithLocations => "compile-java-task-with-locations",
            Self::CompileJavaTaskWithModulePath => "compile-java-task-with-module-path",
            Self::JavaCompilationOutput => "java-compilation-output",
            Self::ReadJavaCompilerFile => "read-java-compiler-file",
            Self::SearchJavaCompilerFiles => "search-java-compiler-files",
            Self::SearchJavaCompilerFilesInModule => "search-java-compiler-files-in-module",
            Self::JavaCompilerFileAt => "java-compiler-file-at",
            Self::ReadJavaCompilerArchiveMember => "read-java-compiler-archive-member",
            Self::InferJavaCompilerBinaryName => "infer-java-compiler-binary-name",
            Self::NewJavaCompilerArchiveCache => "new-java-compiler-archive-cache",
            Self::JavaCompilationTaskTarget => "java-compilation-task-target",
            Self::NewJavaCompilerModuleTable => "new-java-compiler-module-table",
            Self::ResetJavaCompilerModules => "reset-java-compiler-modules",
            Self::ResolveJavaCompilerModules => "resolve-java-compiler-modules",
            Self::Utf8DecoderNew => "utf8-decoder-new",
            Self::Utf8DecoderPush => "utf8-decoder-push",
            Self::Utf8DecoderRead => "utf8-decoder-read",
            Self::TextDecoderNew => "text-decoder-new",
            Self::CharsetKindFor => "charset-kind-for",
            Self::TextEncodeFor => "text-encode-for",
            Self::StreamWriterFor => "stream-writer-for",
            Self::CharsetContains => "charset-contains",
            Self::CharsetEntry => "charset-entry",
            Self::CharsetAliases => "charset-aliases",
            Self::CharsetDecoderKind => "charset-decoder-kind",
            Self::CharsetDecoderDecode => "charset-decoder-decode",
            Self::CharsetDecoderStep => "charset-decoder-step",
            Self::CharsetEncoderStep => "charset-encoder-step",
            Self::CharsetEncoderLegalReplacement => "charset-encoder-legal-replacement",
            Self::CharsetEncoderCanEncode => "charset-encoder-can-encode",
            Self::InputReaderOpen => "input-reader-open",
            Self::InputReaderPrepare => "input-reader-prepare",
            Self::InputReaderFeed => "input-reader-feed",
            Self::InputReaderRead => "input-reader-read-chars",
            Self::InputReaderBuffered => "input-reader-buffered",
            Self::FormUrlDecode => "form-url-decode",
            Self::FormUrlEncode => "form-url-encode",
            Self::JstlUrl => "jstl-url",
            Self::StreamTokenizerNew => "stream-tokenizer-new",
            Self::StreamTokenizerSet => "stream-tokenizer-set",
            Self::StreamTokenizerNext => "stream-tokenizer-next",
            Self::StreamTokenizerInfo => "stream-tokenizer-info",
            Self::TextDecoderLine => "text-decoder-line",
            Self::TextDecoderDiscardLine => "text-decoder-discard-line",
            Self::FilePathText => "file-path-text",
            Self::CompareFilePaths => "compare-file-paths",
            Self::CredentialPermissionOpen => "credential-permission-open",
            Self::CredentialPermissionPart => "credential-permission-part",
            Self::CredentialPermissionImplies => "credential-permission-implies",
            Self::DocFlavorText => "doc-flavor-text",
            Self::JndiLdap => "jndi-ldap",
            Self::IppPrinter => "ipp-printer",
            Self::IppSubmit => "ipp-submit",
            Self::MidiHeader => "midi-header",
            Self::MidiTrack => "midi-track",
            Self::MidiPacket => "midi-packet",
            Self::SampledInspect => "sampled-inspect",
            Self::SampledEncode => "sampled-encode",
            Self::SampledConvert => "sampled-convert",
            Self::SampledResample => "sampled-resample",
            Self::JndiName => "jndi-name",
            Self::UrlPermissionOpen => "url-permission-open",
            Self::SocketPermissionOpen => "socket-permission-open",
            Self::UrlPermissionImplies => "url-permission-implies",
            Self::SocketPermissionImplies => "socket-permission-implies",
            Self::PropertyPermissionActions => "property-permission-actions",
            Self::FilePermissionActions => "file-permission-actions",
            Self::FilePermissionPath => "file-permission-path",
            Self::FilePermissionContains => "file-permission-contains",
            Self::FileAttribute => "file-attribute",
            Self::FileMutation => "file-mutation",
            Self::RegisterFileDeletion => "register-file-deletion",
            Self::DeleteFilesOnExit => "delete-files-on-exit",
            Self::FileList => "file-list",
            Self::NioPathNew => "nio-path-new",
            Self::DirectoryOpen => "directory-open",
            Self::DirectoryNext => "directory-next",
            Self::DirectoryClose => "directory-close",
            Self::ReadSymbolicLink => "read-symbolic-link",
            Self::PathLink => "path-link",
            Self::PathMove => "path-move",
            Self::PathCopy => "path-copy",
            Self::NioTemporaryDirectory => "nio-temporary-directory",
            Self::NioTemporaryName => "nio-temporary-name",
            Self::FileTemporaryCreate => "file-temporary-create",
            Self::NioCreateEntry => "nio-create-entry",
            Self::NioPathText => "nio-path-text",
            Self::NioFileTest => "nio-file-test",
            Self::NioCheckAccess => "nio-check-access",
            Self::DirectoryCreate => "directory-create",
            Self::PathDelete => "path-delete",
            Self::PathReal => "path-real",
            Self::FileTimeConvert => "file-time-convert",
            Self::FileTimeInstant => "file-time-instant",
            Self::FileTimeCompare => "file-time-compare",
            Self::FileTimeString => "file-time-string",
            Self::FileBasicOpen => "file-basic-open",
            Self::FileBasicNumber => "file-basic-number",
            Self::FileBasicPrincipal => "file-basic-principal",
            Self::FileGroupSet => "file-group-set",
            Self::FileBasicTime => "file-basic-time",
            Self::FileBasicSetTimes => "file-basic-set-times",
            Self::FileOwnerGet => "file-owner-get",
            Self::FileOwnerSet => "file-owner-set",
            Self::FilePrincipalSet => "file-principal-set",
            Self::FilePrincipalLookup => "file-principal-lookup",
            Self::FileStoreOpen => "file-store-open",
            Self::FileStoreNext => "file-store-next",
            Self::FileStoreText => "file-store-text",
            Self::FileStoreValue => "file-store-value",
            Self::FileStoreSpace => "file-store-space",
            Self::FileAttributeValue => "file-attribute-value",
            Self::WatchCreate => "watch-create",
            Self::WatchRegister => "watch-register",
            Self::WatchAction => "watch-action",
            Self::WatchNext => "watch-next",
            Self::FileUserOpen => "file-user-open",
            Self::FileUserNext => "file-user-next",
            Self::FileUserWrite => "file-user-write",
            Self::FileUserValue => "file-user-value",
            Self::NioOutputOpen => "nio-output-open",
            Self::NioChannelTransfer => "nio-channel-transfer",
            Self::NioChannelTransferBuffer => "nio-channel-transfer-buffer",
            Self::NioChannelTransferRange => "nio-channel-transfer-range",
            Self::NioChannelState => "nio-channel-state",
            Self::DatagramOpen => "datagram-open",
            Self::DatagramControl => "datagram-control",
            Self::DatagramEndpoint => "datagram-endpoint",
            Self::DatagramLocal => "datagram-local",
            Self::DatagramTransfer => "datagram-transfer",
            Self::NioSocketOpen => "nio-socket-open",
            Self::NioSocketInherited => "nio-socket-inherited",
            Self::NioSocketOpenForOptions => "nio-socket-open-for-options",
            Self::NioSocketOption => "nio-socket-option",
            Self::NioSocketOpenFamily => "nio-socket-open-family",
            Self::NioSocketAddress => "nio-socket-address",
            Self::NioSocketControl => "nio-socket-control",
            Self::NioSocketTransfer => "nio-socket-transfer",
            Self::NioSocketEndpoint => "nio-socket-endpoint",
            Self::NioSocketPeer => "nio-socket-peer",
            Self::NioSelectorReady => "nio-selector-ready",
            Self::NioStandardChannel => "nio-standard-channel",
            Self::NioChannelEmpty => "nio-channel-empty",
            Self::NioChannelLock => "nio-channel-lock",
            Self::NioChannelLockState => "nio-channel-lock-state",
            Self::NioChannelMap => "nio-channel-map",
            Self::NioMappedBits => "nio-mapped-bits",
            Self::NioMappedCopy => "nio-mapped-copy",
            Self::NioMappedControl => "nio-mapped-control",
            Self::NioAsyncFileSubmit => "nio-async-file-submit",
            Self::NioAsyncFilePoll => "nio-async-file-poll",
            Self::NioAsyncFileSubmitBuffer => "nio-async-file-submit-buffer",
            Self::NioAsyncFilePollBuffer => "nio-async-file-poll-buffer",
            Self::NioAsyncFileCancel => "nio-async-file-cancel",
            Self::NioAsyncLockSubmit => "nio-async-lock-submit",
            Self::NioOutputWrite => "nio-output-write",
            Self::NioOutputClose => "nio-output-close",
            Self::NioPathNumber => "nio-path-number",
            Self::NioSchemeLowercase => "nio-scheme-lowercase",
            Self::NioMatcherCreate => "nio-matcher-create",
            Self::NioMatcherMatches => "nio-matcher-matches",
            Self::RmiName => "rmi-name",
            Self::RmiEndpoint => "rmi-endpoint",
            Self::RmiRegistryList => "rmi-registry-list",
            Self::RmiListenWritable => "rmi-listen-writable",
            Self::RmiChange => "rmi-change",
            Self::RmiMutate => "rmi-mutate",
            Self::RmiListen => "rmi-listen",
            Self::RmiStop => "rmi-stop",
            Self::RmiPublish => "rmi-publish",
            Self::RmiRegistryCall => "rmi-registry-call",
            Self::RmiRegistryBind => "rmi-registry-bind",
            Self::RmiLookup => "rmi-lookup",
            Self::RmiInvoke => "rmi-invoke",
            Self::RmiInvokeTracked => "rmi-invoke-tracked",
            Self::RmiDgcAck => "rmi-dgc-ack",
            Self::RmiRegistryAck => "rmi-registry-ack",
            Self::RmiDgcRegister => "rmi-dgc-register",
            Self::RmiDgcTls => "rmi-dgc-tls",
            Self::RmiDgcStream => "rmi-dgc-stream",
            Self::RmiDgcActive => "rmi-dgc-active",
            Self::RmiRefParts => "rmi-ref-parts",
            Self::RmiRefToken => "rmi-ref-token",
            Self::UriCheck => "uri-check",
            Self::UriCheckVersioned => "uri-check-versioned",
            Self::UriCheckServer => "uri-check-server",
            Self::UriAuthorityParts => "uri-authority-parts",
            Self::UriServerParts => "uri-server-parts",
            Self::UriSpecificParts => "uri-specific-parts",
            Self::UriComponent => "uri-component",
            Self::UriPort => "uri-port",
            Self::UriValue => "uri-value",
            Self::UriTransform => "uri-transform",
            Self::UriRelativize => "uri-relativize",
            Self::UriCompare => "uri-compare",
            Self::UriDerivedComponent => "uri-derived-component",
            Self::UriDerivedPort => "uri-derived-port",
            Self::UriDerivedValue => "uri-derived-value",
            Self::UriHttpAddress => "uri-http-address",
            Self::FileUriPath => "file-uri-path",
            Self::SystemProperty => "system-property",
            Self::StartupProperty => "startup-property",
            Self::NativeLibrary => "native-library",
            Self::SystemLineSeparator => "system-line-separator",
            Self::SetSystemProperty => "set-system-property",
            Self::SystemPropertiesMap => "system-properties-map",
            Self::SystemPropertiesSnapshot => "system-properties-snapshot",
            Self::SystemEnvironment => "system-environment",
            Self::SystemEnvironmentPresent => "system-environment-present",
            Self::SystemEnvironmentSnapshot => "system-environment-snapshot",
            Self::LocaleInitialize => "locale-initialize",
            Self::LocaleText => "locale-text",
            Self::LocaleLanguageTag => "locale-language-tag",
            Self::LocaleParseLanguageTag => "locale-parse-language-tag",
            Self::LocaleCaseFold => "locale-case-fold",
            Self::LocaleBuilderNew => "locale-builder-new",
            Self::LocaleBuilderUpdate => "locale-builder-update",
            Self::LocaleBuilderBuild => "locale-builder-build",
            Self::LocaleExtensionValue => "locale-extension-value",
            Self::LocaleExtensionKeys => "locale-extension-keys",
            Self::LocaleUnicodeNames => "locale-unicode-names",
            Self::LocaleRangeNew => "locale-range-new",
            Self::LocaleMatch => "locale-match",
            Self::LocaleRangeKeys => "locale-range-keys",
            Self::LocaleRangeParse => "locale-range-parse",
            Self::LocaleIsoCodes => "locale-iso-codes",
            Self::LocaleIsoThree => "locale-iso-three",
            Self::LocaleDisplayNamePart => "locale-display-name-part",
            Self::CurrencyCodeInfo => "currency-code-info",
            Self::CurrencyRegion => "currency-region",
            Self::LocaleWeek => "locale-week",
            Self::WeekYearDays => "week-year-days",
            Self::WeekProviderOp => "week-provider-op",
            Self::WeekFieldOp => "week-field-op",
            Self::CurrencyText => "currency-text",
            Self::CurrencyCodes => "currency-codes",
            Self::LocaleHash => "locale-hash",
            Self::BundleName => "bundle-name",
            Self::AlternateBundleName => "alternate-bundle-name",
            Self::BundleCandidates8 => "bundle-candidates-8",
            Self::BundleCandidates => "bundle-candidates",
            Self::InitializePropertyBundle => "initialize-property-bundle",
            Self::StartupSerialFilter => "startup-serial-filter",
            Self::ParseSerialFilter => "parse-serial-filter",
            Self::CheckSerialFilter => "check-serial-filter",
            Self::PropertyLookup => "property-lookup",
            Self::PackedBundleEntries => "packed-bundle-entries",
            Self::PropertyBundleEntries => "property-bundle-entries",
            Self::PropertyLoadChunk => "property-load-chunk",
            Self::PropertyStoreText => "property-store-text",
            Self::PreferencesEpoch => "preferences-epoch",
            Self::PreferencesRead => "preferences-read",
            Self::PreferencesChange => "preferences-change",
            Self::PreferencesXmlLoad => "preferences-xml-load",
            Self::PreferencesXmlStore => "preferences-xml-store",
            Self::RowSetXmlStore => "rowset-xml-store",
            Self::RowSetXmlLoad => "rowset-xml-load",
            Self::PropertyXmlLoad => "property-xml-load",
            Self::PropertyXmlStore => "property-xml-store",
            Self::PropertyStoreComment => "property-store-comment",
            Self::CaptureStackTrace => "capture-stack-trace",
            Self::ValidateHttpUri => "validate-http-uri",
            Self::IncludeHttpExceptionDetails => "include-http-exception-details",
            Self::ValidateHttpMethod => "validate-http-method",
            Self::HttpMethodError => "http-method-error",
            Self::InetAddressReachable => "inet-address-reachable",
            Self::InetAddressCreate => "inet-address-create",
            Self::InetAddressLookupAll => "inet-address-lookup-all",
            Self::InetResolverPolicy => "inet-resolver-policy",
            Self::InetResolverLookup => "inet-resolver-lookup",
            Self::InetResolverReverse => "inet-resolver-reverse",
            Self::InetAddressLookupEntry => "inet-address-lookup-entry",
            Self::InetAddressText => "inet-address-text",
            Self::InetAddressLocalHostName => "inet-address-local-host-name",
            Self::InetAddressReverseName => "inet-address-reverse-name",
            Self::NetworkInterfaceSnapshot => "network-interface-snapshot",
            Self::NetworkInterfaceProperty => "network-interface-property",
            Self::HttpDefaultProxy => "http-default-proxy",
            Self::AddHttpHeader => "add-http-header",
            Self::InitializeHttpHeaders => "initialize-http-headers",
            Self::WriteHttpRequestHeader => "write-http-request-header",
            Self::HttpCookieOperation => "http-cookie-operation",
            Self::NewHttpCookieStore => "new-http-cookie-store",
            Self::HttpCookieStoreOperation => "http-cookie-store-operation",
            Self::EncodeUtf8 => "encode-utf8",
            Self::SendHttp => "send-http",
            Self::SendHttpWithPolicy => "send-http-with-policy",
            Self::SendHttpWithClient => "send-http-with-client",
            Self::ReadHttpBody => "read-http-body",
            Self::ReadHttpBodyArray => "read-http-body-array",
            Self::SkipHttpBody => "skip-http-body",
            Self::HttpBodyControl => "http-body-control",
            Self::HttpBodyFailure => "http-body-failure",
            Self::HttpFlowSignal => "http-flow-signal",
            Self::HttpFlowBytes => "http-flow-bytes",
            Self::HttpFlowBuffer => "http-flow-buffer",
            Self::SubscribeHttpResponse => "subscribe-http-response",
            Self::RequestHttpResponse => "request-http-response",
            Self::CancelHttpResponse => "cancel-http-response",
            Self::SubscribeManagedHttpResponse => "subscribe-managed-http-response",
            Self::AbortHttpResponse => "abort-http-response",
            Self::StartHttp => "start-http",
            Self::PrepareHttp => "prepare-http",
            Self::PrepareHttpPush => "prepare-http-push",
            Self::AcceptHttpPush => "accept-http-push",
            Self::ActivateHttp => "activate-http",
            Self::PollHttp => "poll-http",
            Self::StartWebSocket => "start-web-socket",
            Self::PollWebSocket => "poll-web-socket",
            Self::StartWebSocketWithClient => "start-web-socket-with-client",
            Self::StartWebSocketWithCookies => "start-web-socket-with-cookies",
            Self::PollWebSocketWithClient => "poll-web-socket-with-client",
            Self::CancelWebSocket => "cancel-web-socket",
            Self::StopWebSocketOpening => "stop-web-socket-opening",
            Self::AbortWebSocket => "abort-web-socket",
            Self::ActivateWebSocketFrames => "activate-web-socket-frames",
            Self::RequestWebSocketFrames => "request-web-socket-frames",
            Self::WebSocketFrameState => "web-socket-frame-state",
            Self::StartWebSocketWrite => "start-web-socket-write",
            Self::PollWebSocketWrite => "poll-web-socket-write",
            Self::ReplyWebSocketClose => "reply-web-socket-close",
            Self::ReleaseHttp => "release-http",
            Self::HttpReceiving => "http-receiving",
            Self::InterruptHttp => "interrupt-http",
            Self::HttpTaskAborted => "http-task-aborted",
            Self::HttpClientTasks => "http-client-tasks",
            Self::FutureSchedule => "future-schedule",
            Self::FutureDrive => "future-drive",
            Self::FutureHttpExecutor => "future-http-executor",
            Self::FutureResume => "future-resume",
            Self::FutureAttach => "future-attach",
            Self::FutureNotify => "future-notify",
            Self::FutureWatch => "future-watch",
            Self::FutureEvents => "future-events",
            Self::FutureCancelSource => "future-cancel-source",
            Self::FirstHttpHeader => "first-http-header",
            Self::IntSetScan => "int-set-scan",
            Self::MaxIntFrequency => "max-int-frequency",
            Self::SortLongArray => "sort-long-array",
            Self::SortPrimitiveArray => "sort-primitive-array",
            Self::ParallelSortPrimitiveArray => "parallel-sort-primitive-array",
            Self::EncodeObjectArrayBlock => "encode-object-array-block",
            Self::DecodeObjectArrayBlock => "decode-object-array-block",
            Self::HttpHeaderFirstValue => "http-header-first-value",
            Self::HttpHeaderCanonicalName => "http-header-canonical-name",
            Self::HttpHeaderValues => "http-header-values",
            Self::HttpHeaderEntries => "http-header-entries",
            Self::HttpHeadersEqual => "http-headers-equal",
            Self::HttpHeadersHash => "http-headers-hash",
            Self::HttpHeadersText => "http-headers-text",
            Self::NewHttpHeaders => "new-http-headers",
            Self::AddHttpHeaderValues => "add-http-header-values",
            Self::FinishHttpHeaders => "finish-http-headers",
            Self::CheckHttpDownloadDirectory => "check-http-download-directory",
            Self::HttpDownloadFilename => "http-download-filename",
            Self::HttpFileLength => "http-file-length",
            Self::HttpBufferSize => "http-buffer-size",
            Self::ReadHttpFileInto => "read-http-file-into",
            Self::OpenHttpFile => "open-http-file",
            Self::RequestHttpFile => "request-http-file",
            Self::ReadHttpFile => "read-http-file",
            Self::CloseHttpFile => "close-http-file",
            Self::HttpResponseCharset => "http-response-charset",
            Self::HttpResponseCharsetForRelease => "http-response-charset-for-release",
            Self::TextCharsetName => "text-charset-name",
            Self::JavaCharsetName => "java-charset-name",
            Self::ProcessCharset => "process-charset",
            Self::TextDefaultCharset => "text-default-charset",
            Self::ConfigureConsole => "configure-console",
            Self::ConsoleCharset => "console-charset",
            Self::TextDecodeKnown => "text-decode-known",
            Self::TextDecode => "text-decode",
            Self::TextEncode => "text-encode",
            Self::TextEncodeKnown => "text-encode-known",
            Self::StringIndent => "string-indent",
            Self::BidiCreate => "bidi-create",
            Self::BidiLine => "bidi-line",
            Self::BidiQuery => "bidi-query",
            Self::BidiText => "bidi-text",
            Self::BidiRequires => "bidi-requires",
            Self::BidiReorder => "bidi-reorder",
            Self::Idn => "idn",
            Self::NormalizeString => "normalize-string",
            Self::StringEscapes => "string-escapes",
            Self::StringTranslateEscapes => "string-translate-escapes",
            Self::StringJavaLiteral => "string-java-literal",
            Self::StringLines => "string-lines",
            Self::StringOffset => "string-offset",
            Self::StringIntern => "string-intern",
            Self::SystemInputRead => "system-input-read",
            Self::SystemOutputClose => "system-output-close",
            Self::SystemInputClose => "system-input-close",
            Self::StreamWriterOpen => "stream-writer-open",
            Self::StreamWriterOpenStrict => "stream-writer-open-strict",
            Self::StreamWriterEncoding => "stream-writer-encoding",
            Self::StreamWriterEncode => "stream-writer-encode",
            Self::StreamWriterEncodeChecked => "stream-writer-encode-checked",
            Self::StreamBufferWrite => "stream-buffer-write",
            Self::StreamBufferLength => "stream-buffer-length",
            Self::StreamBufferClear => "stream-buffer-clear",
            Self::StreamBufferBytes => "stream-buffer-bytes",
            Self::StreamBufferText => "stream-buffer-text",
            Self::XmlFilterOmit => "xml-filter-omit",
            Self::XmlStylesheetInstance => "xml-stylesheet-instance",
            Self::XmlStylesheetPrepare => "xml-stylesheet-prepare",
            Self::XmlStylesheetRequest => "xml-stylesheet-request",
            Self::XmlStylesheetSupply => "xml-stylesheet-supply",
            Self::XmlStylesheetFinish => "xml-stylesheet-finish",
            Self::XmlStylesheetCompile => "xml-stylesheet-compile",
            Self::XmlStylesheetApply => "xml-stylesheet-apply",
            Self::XmlStylesheetEvaluate => "xml-stylesheet-evaluate",
            Self::XmlStylesheetApplyLocalized => "xml-stylesheet-apply-localized",
            Self::XmlStylesheetOptions => "xml-stylesheet-options",
            Self::XmlStylesheetOutputMask => "xml-stylesheet-output-mask",
            Self::XmlStylesheetParameter => "xml-stylesheet-parameter",
            Self::XmlStylesheetClear => "xml-stylesheet-clear",
            Self::XmlOptionsNew => "xml-options-new",
            Self::XmlOptionsSet => "xml-options-set",
            Self::XmlOptionsGet => "xml-options-get",
            Self::XmlWrite => "xml-write",
            Self::XmlSchemaStep => "xml-schema-step",
            Self::XmlSchemaFlag => "xml-schema-flag",
            Self::XmlSchemaItem => "xml-schema-item",
            Self::XmlSchemaDerived => "xml-schema-derived",
            Self::XmlSchemaMark => "xml-schema-mark",
            Self::XmlSchemaDiagnosticId => "xml-schema-diagnostic-id",
            Self::XmlSchemaSystemId => "xml-schema-system-id",
            Self::XmlSchemaText => "xml-schema-text",
            Self::XmlSchemaStage => "xml-schema-stage",
            Self::XmlSchemaRequest => "xml-schema-request",
            Self::XmlSchemaCompile => "xml-schema-compile",
            Self::XmlSchemaSources => "xml-schema-sources",
            Self::XmlSchemaValidate => "xml-schema-validate",
            Self::XmlSchemaApply => "xml-schema-apply",
            Self::XmlSchemaEvent => "xml-schema-event",
            Self::XmlSchemaCheck => "xml-schema-check",
            Self::XmlSchemaDiagnostic => "xml-schema-diagnostic",
            Self::XmlSchemaLocation => "xml-schema-location",
            Self::XmlParseInput => "xml-parse-input",
            Self::XmlDtdIds => "xml-dtd-ids",
            Self::XmlParseResolved => "xml-parse-resolved",
            Self::XmlParseResolver => "xml-parse-resolver",
            Self::SaxNamespaceNew => "sax-namespace-new",
            Self::SaxNamespaceEdit => "sax-namespace-edit",
            Self::SaxNamespaceQuery => "sax-namespace-query",
            Self::SaxParse => "sax-parse",
            Self::SaxParseResolved => "sax-parse-resolved",
            Self::StaxOpen => "stax-open",
            Self::StaxAdvance => "stax-advance",
            Self::StaxInt => "stax-int",
            Self::StaxText => "stax-text",
            Self::StaxCopyText => "stax-copy-text",
            Self::StaxSnapshot => "stax-snapshot",
            Self::StaxLocation => "stax-location",
            Self::StaxPrefixes => "stax-prefixes",
            Self::StaxOutput => "stax-output",
            Self::StaxWrite => "stax-write",
            Self::StaxClose => "stax-close",
            Self::XmlCopy => "xml-copy",
            Self::XmlSchemaCopy => "xml-schema-copy",
            Self::XmlMetadataGet => "xml-metadata-get",
            Self::XmlMetadataSet => "xml-metadata-set",
            Self::XmlStandalone => "xml-standalone",
            Self::DocumentBuffer => "document-buffer",
            Self::DocumentAppend => "document-append",
            Self::InputBufferTake => "input-buffer-take",
            Self::DocumentParse => "document-parse",
            Self::DocumentNode => "document-node",
            Self::DocumentText => "document-text",
            Self::DocumentInt => "document-int",
            Self::DocumentSerialize => "document-serialize",
            Self::DocumentNumber => "document-number",
            Self::DomIteratorNew => "dom-iterator-new",
            Self::DomIteratorPosition => "dom-iterator-position",
            Self::DomIteratorAccept => "dom-iterator-accept",
            Self::DomRangeText => "dom-range-text",
            Self::DomRangeCompare => "dom-range-compare",
            Self::DomRangeMutate => "dom-range-mutate",
            Self::DomRangeBulk => "dom-range-bulk",
            Self::DomRangeAdjust => "dom-range-adjust",
            Self::DomRangeEdit => "dom-range-edit",
            Self::DomRangeEditTracked => "dom-range-edit-tracked",
            Self::DomFeatures => "dom-features",
            Self::DomLsParse => "dom-ls-parse",
            Self::DomNew => "dom-new",
            Self::DomCreate => "dom-create",
            Self::DomDocumentType => "dom-document-type",
            Self::DomSelect => "dom-select",
            Self::DomHandle => "dom-handle",
            Self::DomCompare => "dom-compare",
            Self::DomMutate => "dom-mutate",
            Self::DomDerived => "dom-derived",
            Self::DomSet => "dom-set",
            Self::DomAttribute => "dom-attribute",
            Self::DomCopy => "dom-copy",
            Self::DomCopyStart => "dom-copy-start",
            Self::DomCopyNext => "dom-copy-next",
            Self::DomAdopt => "dom-adopt",
            Self::DomText => "dom-text",
            Self::DomCharacters => "dom-characters",
            Self::JsonValueNew => "json-value-new",
            Self::JsonBuilderNew => "json-builder-new",
            Self::JsonBuilderUpdate => "json-builder-update",
            Self::JsonBuilderBuild => "json-builder-build",
            Self::JsonRetainedGet => "json-retained-get",
            Self::JsonRetainedProject => "json-retained-project",
            Self::JsonRetainedResolve => "json-retained-resolve",
            Self::JsonPointerNew => "json-pointer-new",
            Self::JsonPointerApply => "json-pointer-apply",
            Self::JsonPointerRetainedApply => "json-pointer-retained-apply",
            Self::JsonMerge => "json-merge",
            Self::JsonMergeRetained => "json-merge-retained",
            Self::JsonPatchApply => "json-patch-apply",
            Self::JsonPatchRetainedApply => "json-patch-retained-apply",
            Self::JsonPatchDiff => "json-patch-diff",
            Self::JsonPatchDiffRetained => "json-patch-diff-retained",
            Self::JsonQuote => "json-quote",
            Self::JsonGeneratorNew => "json-generator-new",
            Self::JsonGeneratorPretty => "json-generator-pretty",
            Self::JsonGeneratorStep => "json-generator-step",
            Self::JsonGeneratorDrain => "json-generator-drain",
            Self::JsonParserOpen => "json-parser-open",
            Self::JsonParserModel => "json-parser-model",
            Self::JsonParserModelNext => "json-parser-model-next",
            Self::JsonParserFeed => "json-parser-feed",
            Self::JsonParserStep => "json-parser-step",
            Self::JsonParserText => "json-parser-text",
            Self::JsonParserNumber => "json-parser-number",
            Self::JsonParserLocation => "json-parser-location",
            Self::JsonParserValue => "json-parser-value",
            Self::JsonParserContext => "json-parser-context",
            Self::JsonParserKeyStrategy => "json-parser-key-strategy",
            Self::Base64Encode => "base64-encode",
            Self::Base64Decode => "base64-decode",
            Self::Base64Separator => "base64-separator",
            Self::Base64StreamRead => "base64-stream-read",
            Self::Base64StreamWrite => "base64-stream-write",
            Self::BigIntegerRandom => "big-integer-random",
            Self::BigIntegerPrime => "big-integer-prime",
            Self::BigIntegerParse => "big-integer-parse",
            Self::BigIntegerFromLong => "big-integer-from-long",
            Self::BigIntegerFromBytes => "big-integer-from-bytes",
            Self::BigIntegerRender => "big-integer-render",
            Self::BigIntegerToBytes => "big-integer-to-bytes",
            Self::BigIntegerRead => "big-integer-read",
            Self::BigIntegerUnary => "big-integer-unary",
            Self::BigIntegerBinary => "big-integer-binary",
            Self::BigIntegerPair => "big-integer-pair",
            Self::BigIntegerCompare => "big-integer-compare",
            Self::BigIntegerModPow => "big-integer-mod-pow",
            Self::BigDecimalParse => "big-decimal-parse",
            Self::MathContextParse => "math-context-parse",
            Self::BigDecimalExactDouble => "big-decimal-exact-double",
            Self::BigDecimalContext => "big-decimal-context",
            Self::BigDecimalBinary => "big-decimal-binary",
            Self::BigDecimalDivide => "big-decimal-divide",
            Self::BigDecimalUnary => "big-decimal-unary",
            Self::BigDecimalRead => "big-decimal-read",
            Self::BigDecimalCompare => "big-decimal-compare",
            Self::BigDecimalRender => "big-decimal-render",
            Self::CrlRead => "crl-read",
            Self::CrlEncode => "crl-encode",
            Self::CrlRevoked => "crl-revoked",
            Self::CrlIssuer => "crl-issuer",
            Self::X500Aliases => "x500-aliases",
            Self::X500ParseMapped => "x500-parse-mapped",
            Self::X500NameMapped => "x500-name-mapped",
            Self::X500Parse => "x500-parse",
            Self::XmlDsigKeyName => "xml-dsig-key-name",
            Self::XmlDsigX509Data => "xml-dsig-x509-data",
            Self::XmlDsigIssuerSerial => "xml-dsig-issuer-serial",
            Self::XmlDsigKeyItem => "xml-dsig-key-item",
            Self::XmlDsigReadKeyInfo => "xml-dsig-read-key-info",
            Self::CertificateSerial => "certificate-serial",
            Self::XmlDsigKeyValue => "xml-dsig-key-value",
            Self::XmlDsigKeyInfo => "xml-dsig-key-info",
            Self::XmlDsigPublicKey => "xml-dsig-public-key",
            Self::XmlDsigAlgorithm => "xml-dsig-algorithm",
            Self::XmlDsigReference => "xml-dsig-reference",
            Self::XmlDsigInfo => "xml-dsig-info",
            Self::XmlDsigNew => "xml-dsig-new",
            Self::XmlDsigRead => "xml-dsig-read",
            Self::XmlDsigRun => "xml-dsig-run",
            Self::XmlDsigText => "xml-dsig-text",
            Self::XmlDsigValue => "xml-dsig-value",
            Self::XmlDsigPart => "xml-dsig-part",
            Self::XmlDsigCount => "xml-dsig-count",
            Self::XmlDsigId => "xml-dsig-id",
            Self::SignatureOpen => "signature-open",
            Self::SignatureInit => "signature-init",
            Self::SignatureParams => "signature-params",
            Self::SignatureState => "signature-state",
            Self::SignatureUpdate => "signature-update",
            Self::SignatureFinish => "signature-finish",
            Self::TextLayout => "text-layout",
            Self::TextMeasure => "text-measure",
            Self::TextLevel => "text-level",
            Self::GraphicsTransform => "graphics-transform",
            Self::GraphicsClipPath => "graphics-clip-path",
            Self::GraphicsContains => "graphics-contains",
            Self::GraphicsPath => "graphics-path",
            Self::GraphicsClip => "graphics-clip",
            Self::GraphicsClipBounds => "graphics-clip-bounds",
            Self::GraphicsPreciseBounds => "graphics-precise-bounds",
            Self::GraphicsPathIterator => "graphics-path-iterator",
            Self::GraphicsReadSegment => "graphics-read-segment",
            Self::GraphicsBeginPath => "graphics-begin-path",
            Self::GraphicsAddSegment => "graphics-add-segment",
            Self::GraphicsFinishPath => "graphics-finish-path",
            Self::GraphicsRectanglePath => "graphics-rectangle-path",
            Self::GraphicsClipSpan => "graphics-clip-span",
            Self::GraphicsBounds => "graphics-bounds",
            Self::GraphicsPolygon => "graphics-polygon",
            Self::GraphicsCurve => "graphics-curve",
            Self::GraphicsShape => "graphics-shape",
            Self::GraphicsGlyphs => "graphics-glyphs",
            Self::GraphicsSpan => "graphics-span",
            Self::GraphicsImage => "graphics-image",
            Self::GraphicsImageSpan => "graphics-image-span",
            Self::Affine => "affine",
            Self::AffineInfo => "affine-info",
            Self::FontRegisterHint => "font-register-hint",
            Self::FontOpen => "font-open",
            Self::FontLoad => "font-load",
            Self::FontName => "font-name",
            Self::FontGlyph => "font-glyph",
            Self::FontShape => "font-shape",
            Self::GlyphInfo => "glyph-info",
            Self::GlyphPosition => "glyph-position",
            Self::ImageSniff => "image-sniff",
            Self::ImageReaderOpen => "image-reader-open",
            Self::ImageReaderFrame => "image-reader-frame",
            Self::ImageReaderRead => "image-reader-read-layout",
            Self::ImageJpegOptions => "image-jpeg-options",
            Self::ImageDecode => "image-decode-layout",
            Self::ImageCmyk => "image-cmyk",
            Self::ImageEncode => "image-encode-palette",
            Self::ImagePngSamples => "image-png-samples-palette",
            Self::CatalogOpen => "catalog-open",
            Self::CatalogQuery => "catalog-query",
            Self::XmlDatatype => "xml-datatype",
            Self::GssOid => "gss-oid",
            Self::XPathCompile => "xpath-compile",
            Self::XPathEvaluate => "xpath-evaluate",
            Self::SaslExchange => "sasl-exchange",
            Self::XPathFrame => "xpath-frame",
            Self::XPathBound => "xpath-bound",
            Self::XPathArgument => "xpath-argument",
            Self::XPathReturn => "xpath-return",
            Self::XPathNamespace => "xpath-namespace",
            Self::KerberosText => "kerberos-text",
            Self::KerberosDerive => "kerberos-derive",
            Self::KerberosTab => "kerberos-tab",
            Self::SecurityKeyKind => "security-key-kind",
            Self::SecurityKeyComponent => "security-key-component",
            Self::SecurityKeyBytes => "security-key-bytes",
            Self::DhConfigure => "dh-configure",
            Self::DhGenerate => "dh-generate",
            Self::DhLength => "dh-length",
            Self::DhComponent => "dh-component",
            Self::DhImport => "dh-import",
            Self::PbkdfOpen => "pbkdf-open",
            Self::PbkdfDerive => "pbkdf-derive",
            Self::SecretKeyName => "secret-key-name",
            Self::PbePassword => "pbe-password",
            Self::PbeRecover => "pbe-recover",
            Self::DesMaterial => "des-material",
            Self::AsymmetricOpen => "asymmetric-open",
            Self::AsymmetricParams => "asymmetric-params",
            Self::AsymmetricGenerate => "asymmetric-generate",
            Self::AsymmetricDecode => "asymmetric-decode",
            Self::PublicKeyAlgorithm => "public-key-algorithm",
            Self::PublicKeyEncode => "public-key-encode",
            Self::CertificatePublicKey => "certificate-public-key",
            Self::CertificateCanVerify => "certificate-can-verify",
            Self::DigestOpen => "digest-open",
            Self::DigestInit => "digest-init",
            Self::DigestUpdate => "digest-update",
            Self::DigestFinish => "digest-finish",
            Self::DigestReset => "digest-reset",
            Self::CipherOpen => "cipher-open",
            Self::CipherInit => "cipher-init",
            Self::CipherSize => "cipher-size",
            Self::CipherIv => "cipher-iv",
            Self::CipherParametersName => "cipher-parameters-name",
            Self::CertificatePssSpec => "certificate-pss-spec",
            Self::CipherParametersDer => "cipher-parameters-der",
            Self::CipherTransfer => "cipher-transfer",
            Self::CryptoRandomBytes => "crypto-random-bytes",
            Self::SecureRandomSha1 => "secure-random-sha1",
            Self::SecureRandomBytes => "secure-random-bytes",
            Self::SecureRandomSeed => "secure-random-seed",
            Self::TlsOpen => "tls-open",
            Self::TlsOpenWithCipherOrder => "tls-open-with-cipher-order",
            Self::TlsOpenWithPeerTrust => "tls-open-with-peer-trust",
            Self::TlsInit => "tls-init",
            Self::TlsProtocols => "tls-protocols",
            Self::TlsEngine => "tls-engine",
            Self::TlsEngineWithPeer => "tls-engine-with-peer",
            Self::TlsEngineControl => "tls-engine-control",
            Self::TlsEnginePeerKey => "tls-engine-peer-key",
            Self::TlsEngineTransfer => "tls-engine-transfer",
            Self::TlsEngineSession => "tls-engine-session",
            Self::TlsEngineSessionCertificates => "tls-engine-session-certificates",
            Self::TlsEngineConfigure => "tls-engine-configure",
            Self::TlsEngineOptions => "tls-engine-options",
            Self::TlsEngineParameters => "tls-engine-parameters",
            Self::TlsEngineDefaultName => "tls-engine-default-name",
            Self::TlsEngineSniTask => "tls-engine-sni-task",
            Self::TlsEngineAlpnTask => "tls-engine-alpn-task",
            Self::SocketAlpnTask => "socket-alpn-task",
            Self::AlpnDecision => "alpn-decision",
            Self::TlsCipherSuites => "tls-cipher-suites",
            Self::TlsEngineAlpn => "tls-engine-alpn",
            Self::KeyStoreOpen => "key-store-open",
            Self::KeyStoreOpenJks => "key-store-open-jks",
            Self::KeyStoreOpenCompatible => "key-store-open-compatible",
            Self::KeyStoreDomainOpen => "key-store-domain-open",
            Self::KeyStoreDomainPlan => "key-store-domain-plan",
            Self::KeyStoreDomainMember => "key-store-domain-member",
            Self::KeyStoreDomainFinish => "key-store-domain-finish",
            Self::KeyStoreLoad => "key-store-load",
            Self::KeyStoreStore => "key-store-store",
            Self::KeyStoreSetPrivateKey => "key-store-set-private-key",
            Self::KeyStoreSize => "key-store-size",
            Self::KeyStoreAliases => "key-store-aliases",
            Self::KeyStoreCertificate => "key-store-certificate",
            Self::KeyStoreSetCertificate => "key-store-set-certificate",
            Self::CertificateRead => "certificate-read",
            Self::CertificateBlockStart => "certificate-block-start",
            Self::CertificateBlockFeed => "certificate-block-feed",
            Self::CertificateBlockDecode => "certificate-block-decode",
            Self::CertificateBlockPkcs7 => "certificate-block-pkcs7",
            Self::CertificateBlockPkcs7Crls => "certificate-block-pkcs7-crls",
            Self::CertificatePathEncode => "certificate-path-encode",
            Self::CertificatePathDecode => "certificate-path-decode",
            Self::CertificateEncode => "certificate-encode",
            Self::CertificateCompare => "certificate-compare",
            Self::TlsTrustManager => "tls-trust-manager",
            Self::TlsTrustIssuers => "tls-trust-issuers",
            Self::TlsTrustCheck => "tls-trust-check",
            Self::TlsTrustPath => "tls-trust-path",
            Self::TlsTrustPurpose => "tls-trust-purpose",
            Self::TlsTrustEndpoint => "tls-trust-endpoint",
            Self::TlsInitTrust => "tls-init-trust",
            Self::TrustAlgorithm => "trust-algorithm",
            Self::CertificateHash => "certificate-hash",
            Self::CertificateBasicConstraints => "certificate-basic-constraints",
            Self::CertificateVersion => "certificate-version",
            Self::CertificateDate => "certificate-date",
            Self::CertificateBinary => "certificate-binary",
            Self::CertificateVerify => "certificate-verify",
            Self::CertificateAlgorithm => "certificate-algorithm",
            Self::CertificateParameters => "certificate-parameters",
            Self::CertificateExtensionValue => "certificate-extension-value",
            Self::CertificateAltNames => "certificate-alt-names",
            Self::CertificateAltName => "certificate-alt-name",
            Self::CertificateAnchorConstraints => "certificate-anchor-constraints",
            Self::CertificatePathSearch => "certificate-path-search",
            Self::CertificatePathNext => "certificate-path-next",
            Self::CertificatePathBuild => "certificate-path-build",
            Self::CertificatePathValidate => "certificate-path-validate",
            Self::CertificatePathValidateAnchors => "certificate-path-validate-anchors",
            Self::CertificatePathCheckCrls => "certificate-path-check-crls",
            Self::CertificateInvalidityDate => "certificate-invalidity-date",
            Self::CertificateKeyUsage => "certificate-key-usage",
            Self::CertificatePolicyTree => "certificate-policy-tree",
            Self::CertificatePolicyTreeOptions => "certificate-policy-tree-options",
            Self::CertificatePolicyNode => "certificate-policy-node",
            Self::CertificatePolicyText => "certificate-policy-text",
            Self::CertificatePolicyExpected => "certificate-policy-expected",
            Self::CertificatePolicyQualifier => "certificate-policy-qualifier",
            Self::KeyStoreEntryType => "key-store-entry-type",
            Self::KeyStoreCreationDate => "key-store-creation-date",
            Self::KeyStoreUnqualifyAlias => "key-store-unqualify-alias",
            Self::KeyStoreReadAttributes => "key-store-read-attributes",
            Self::Pkcs12AttributeEncode => "pkcs12-attribute-encode",
            Self::Pkcs12AttributeDecode => "pkcs12-attribute-decode",
            Self::KeyStorePrivateKey => "key-store-private-key",
            Self::KeyManagerOpen => "key-manager-open",
            Self::KeyManagerPrivateKey => "key-manager-private-key",
            Self::KeyCertificateChain => "key-certificate-chain",
            Self::PrivateKeyAlgorithm => "private-key-algorithm",
            Self::PrivateKeyEncode => "private-key-encode",
            Self::TlsInitManagers => "tls-init-managers",
            Self::TlsInitJavaKeys => "tls-init-java-keys",
            Self::TlsInitJavaTrust => "tls-init-java-trust",
            Self::TlsInitJavaPeerTrust => "tls-init-java-peer-trust",
            Self::TlsEngineTrustTask => "tls-engine-trust-task",
            Self::SocketTrustTask => "socket-trust-task",
            Self::TlsTrustDecision => "tls-trust-decision",
            Self::TlsTrustSetIssuers => "tls-trust-set-issuers",
            Self::TlsEngineKeyTask => "tls-engine-key-task",
            Self::SocketKeyTask => "socket-key-task",
            Self::TlsKeyDecision => "tls-key-decision",
            Self::TlsKeyCertificate => "tls-key-certificate",
            Self::SocketHandshakeAlpn => "socket-handshake-alpn",
            Self::KeyManagerAliases => "key-manager-aliases",
            Self::SocketOpen => "socket-open",
            Self::SocketOpenDatagram => "socket-open-datagram",
            Self::SocketSetProxy => "socket-set-proxy",
            Self::SocketLayer => "socket-layer",
            Self::SocketConnect => "socket-connect",
            Self::SocketBindAddress => "socket-bind-address",
            Self::SocketConnectAddress => "socket-connect-address",
            Self::SocketPeerAddress => "socket-peer-address",
            Self::SocketAccept => "socket-accept",
            Self::SocketPeerKey => "socket-peer-key",
            Self::SocketControl => "socket-control",
            Self::SocketGenericOption => "socket-generic-option",
            Self::SocketAddressInfo => "socket-address-info",
            Self::UrlParse => "url-parse",
            Self::BootUrlParse => "boot-url-parse",
            Self::JarUrlResolve => "jar-url-resolve",
            Self::MountedDirectoryResource => "mounted-directory-resource",
            Self::MountedJarResource => "mounted-jar-resource",
            Self::JarLoaderResource => "jar-loader-resource",
            Self::DirectoryLoaderResource => "directory-loader-resource",
            Self::DirectoryLookupName => "directory-lookup-name",
            Self::UrlHandlerStart => "url-handler-start",
            Self::UrlHandlerParse => "url-handler-parse",
            Self::UrlConstructParts => "url-construct-parts",
            Self::UrlConstructPartsWithHandler => "url-construct-parts-with-handler",
            Self::UrlMimeInit => "url-mime-init",
            Self::UrlText => "url-text",
            Self::UrlPort => "url-port",
            Self::HttpUrlRedirectLimit => "http-url-redirect-limit",
            Self::OpenHttpUrl => "open-http-url",
            Self::NewHttpUrlConnection => "new-http-url-connection",
            Self::HttpUrlProxy => "http-url-proxy",
            Self::HttpUrlSocksProxy => "http-url-socks-proxy",
            Self::HttpUrlAuthenticatedProxy => "http-url-authenticated-proxy",
            Self::HttpUrlConnectionNumber => "http-url-connection-number",
            Self::HttpUrlIfModifiedSince => "http-url-if-modified-since",
            Self::HttpUrlConnectionText => "http-url-connection-text",
            Self::HttpUrlConnectionBody => "http-url-connection-body",
            Self::HttpUrlConnectionIndexedHeader => "http-url-connection-indexed-header",
            Self::NewHttpUrlAuthCache => "new-http-url-auth-cache",
            Self::PrepareHttpUrlAuth => "prepare-http-url-auth",
            Self::HttpUrlTunnelChallenge => "http-url-tunnel-challenge",
            Self::HttpUrlAuthChallenge => "http-url-auth-challenge",
            Self::HttpUrlAuthWithCookies => "http-url-auth-with-cookies",
            Self::HttpUrlAuthWithCookieStreaming => "http-url-auth-with-cookie-streaming",
            Self::HttpUrlAuthRetry => "http-url-auth-retry",
            Self::OpenHttpUrlOutput => "open-http-url-output",
            Self::OpenHttpUrlCookieOutput => "open-http-url-cookie-output",
            Self::WriteHttpUrlOutput => "write-http-url-output",
            Self::HttpUrlOutputControl => "http-url-output-control",
            Self::ConfigureHttpUrlOutput => "configure-http-url-output",
            Self::FileUrlMetadata => "file-url-metadata",
            Self::SocketRead => "socket-read",
            Self::SocketWrite => "socket-write",
            Self::SocketOptions => "socket-options",
            Self::SocketTlsParameters => "socket-tls-parameters",
            Self::SocketDefaultTlsName => "socket-default-tls-name",
            Self::SocketSniTask => "socket-sni-task",
            Self::SocketCiphers => "socket-ciphers",
            Self::SocketSession => "socket-session",
            Self::SocketSessionCertificates => "socket-session-certificates",
            Self::TlsSessionChain => "tls-session-chain",
            Self::TlsSessionPrincipal => "tls-session-principal",
            Self::TlsSessionState => "tls-session-state",
            Self::TlsSessionId => "tls-session-id",
            Self::TlsSessionContext => "tls-session-context",
            Self::TlsSessionEqual => "tls-session-equal",
            Self::TlsSessionHash => "tls-session-hash",
            Self::TlsSessionView => "tls-session-view",
            Self::TlsEngineHandshakeSession => "tls-engine-handshake-session",
            Self::SocketHandshakeSession => "socket-handshake-session",
            Self::TlsUpdateHandshakeView => "tls-update-handshake-view",
            Self::TlsExportKeyingMaterial => "tls-export-keying-material",
            Self::TlsSignatureSchemes => "tls-signature-schemes",
            Self::TlsSessionServerNames => "tls-session-server-names",
            Self::TlsSessionStatuses => "tls-session-statuses",
            Self::SniHostName => "sni-host-name",
            Self::SniNameValue => "sni-name-value",
            Self::SniDecision => "sni-decision",
            Self::SniRegexCompile => "sni-regex-compile",
            Self::SniRegexCompileVersioned => "sni-regex-compile-v2",
            Self::SniRegexMatches => "sni-regex-matches",
            Self::TlsBindingValue => "tls-binding-value",
            Self::TlsBindingNames => "tls-binding-names",
            Self::TlsContextFor => "tls-context-for",
            Self::TlsCacheControl => "tls-cache-control",
            Self::TlsCacheLookup => "tls-cache-lookup",
            Self::TlsCacheIds => "tls-cache-ids",
            Self::CertificatePrincipal => "certificate-principal",
            Self::X500Read => "x500-read",
            Self::X500Name => "x500-name",
            Self::X500Encode => "x500-encode",
            Self::X500Equal => "x500-equal",
            Self::X500Hash => "x500-hash",
            Self::SocketAlpn => "socket-alpn",
            Self::ServletText => "servlet-text",
            Self::RestResponseMedia => "rest-response-media",
            Self::RestResourceIndex => "rest-resource-index",
            Self::ServletRequestHeaders => "servlet-request-headers",
            Self::ServletRequestLocales => "servlet-request-locales",
            Self::ServletRequestLocalePreferences => "servlet-request-locale-preferences",
            Self::ServletContentLength => "servlet-content-length",
            Self::ServletParseHeaderDate => "servlet-parse-header-date",
            Self::ServletRequestPort => "servlet-request-port",
            Self::ServletRequestIdentity => "servlet-request-identity",
            Self::ServletStatic => "servlet-static",
            Self::ServletStaticPrepare => "servlet-static-prepare",
            Self::ServletStaticPlan => "servlet-static-plan",
            Self::ServletStaticResponse => "servlet-static-response",
            Self::ServletStaticRedispatch => "servlet-static-redispatch",
            Self::ServletStaticHeader => "servlet-static-header",
            Self::ServletStaticPart => "servlet-static-part",
            Self::ServletStaticText => "servlet-static-text",
            Self::ServletStaticTextChunk => "servlet-static-text-chunk",
            Self::ServletResource => "servlet-resource",
            Self::ServletResourceRange => "servlet-resource-range",
            Self::ServletResourceText => "servlet-resource-text",
            Self::ServletResourcePaths => "servlet-resource-paths",
            Self::ServletStatus => "servlet-status",
            Self::ServletSendError => "servlet-send-error",
            Self::ServletErrorBegin => "servlet-error-begin",
            Self::ServletErrorEnd => "servlet-error-end",
            Self::ServletIsCommitted => "servlet-is-committed",
            Self::ServletHeader => "servlet-header",
            Self::ServletContainsHeader => "servlet-contains-header",
            Self::ServletResponseHeaders => "servlet-response-headers",
            Self::ServletDateHeader => "servlet-date-header",
            Self::ServletRedirect => "servlet-redirect",
            Self::ServletWrite => "servlet-write",
            Self::ServletWriteChars => "servlet-write-chars",
            Self::ServletWriteBytes => "servlet-write-bytes",
            Self::ServletWriteBuffer => "servlet-write-buffer",
            Self::ServletResponseOutput => "servlet-response-output",
            Self::ServletMethod => "servlet-method",
            Self::ServletReadBody => "servlet-read-body",
            Self::ServletReadAll => "servlet-read-all",
            Self::ServletBodyState => "servlet-body-state",
            Self::ServletRequestTrailers => "servlet-request-trailers",
            Self::ServletGetResponseTrailers => "servlet-get-response-trailers",
            Self::ServletSetResponseTrailers => "servlet-set-response-trailers",
            Self::ServletResponseTrailerEntry => "servlet-response-trailer-entry",
            Self::ServletRequestCookies => "servlet-request-cookies",
            Self::ServletAddCookie => "servlet-add-cookie",
            Self::ServletCookieName => "servlet-cookie-name",
            Self::ServletCookieAttribute => "servlet-cookie-attribute",
            Self::ServletCookieSetAttribute => "servlet-cookie-set-attribute",
            Self::ServletCookieEquals => "servlet-cookie-equals",
            Self::ServletCookieHash => "servlet-cookie-hash",
            Self::ServletCookieAttributeKeysEqual => "servlet-cookie-attribute-keys-equal",
            Self::ServletParameters => "servlet-parameters",
            Self::ServletParameterMap => "servlet-parameter-map",
            Self::ServletSetRequestEncoding => "servlet-set-request-encoding",
            Self::ServletSetContextRequestEncoding => "servlet-set-context-request-encoding",
            Self::ServletSetContextResponseEncoding => "servlet-set-context-response-encoding",
            Self::ServletContextConfigure => "servlet-context-configure",
            Self::ServletDeclareRole => "servlet-declare-role",
            Self::ServletRegister => "servlet-register",
            Self::ServletRegistrationMappings => "servlet-registration-mappings",
            Self::ServletFilterMappingAdd => "servlet-filter-mapping-add",
            Self::ServletStartupOrder => "servlet-startup-order",
            Self::ServletRequireSecurity => "servlet-require-security",
            Self::ServletRequireDescriptorSecurity => "servlet-require-descriptor-security",
            Self::ServletRequireDenyUncovered => "servlet-require-deny-uncovered",
            Self::ServletRequireRoleReferences => "servlet-require-role-references",
            Self::ServletRequireProtectedTransport => "servlet-require-protected-transport",
            Self::ServletAuthentication => "servlet-authentication",
            Self::ServletCredentials => "servlet-credentials",
            Self::ServletSetResponseText => "servlet-set-response-text",
            Self::ServletGetResponseLocale => "servlet-get-response-locale",
            Self::ServletSetResponseLocale => "servlet-set-response-locale",
            Self::ServletSetMultipartConfig => "servlet-set-multipart-config",
            Self::ServletGetParts => "servlet-get-parts",
            Self::ServletPartText => "servlet-part-text",
            Self::ServletPartAction => "servlet-part-action",
            Self::ServletPartRead => "servlet-part-read",
            Self::ServletFilterAt => "servlet-filter-at",
            Self::ServletDispatcherTarget => "servlet-dispatcher-target",
            Self::ServletDispatchBegin => "servlet-dispatch-begin",
            Self::ServletDispatchEnd => "servlet-dispatch-end",
            Self::ServletDispatchType => "servlet-dispatch-type",
            Self::ServletDispatchAttributeNames => "servlet-dispatch-attribute-names",
            Self::CdiMessage => "cdi-message",
            Self::CdiTargetName => "cdi-target-name",
            Self::CdiParameter => "cdi-parameter",
            Self::CdiTargetInfo => "cdi-target-info",
            Self::CdiEnhanceNext => "cdi-enhance-next",
            Self::CdiRegisterNext => "cdi-register-next",
            Self::CdiSynthetic => "cdi-synthetic",
            Self::CdiSyntheticWide => "cdi-synthetic-wide",
            Self::CdiMetaRegister => "cdi-meta-register",
            Self::CdiMetaAdd => "cdi-meta-add",
            Self::CdiScannedAdd => "cdi-scanned-add",
            Self::ServletConversationStatus => "servlet-conversation-status",
            Self::ServletConversationBegin => "servlet-conversation-begin",
            Self::ServletConversationId => "servlet-conversation-id",
            Self::ServletConversationState => "servlet-conversation-state",
            Self::ServletConversationBean => "servlet-conversation-bean",
            Self::ServletSessionBean => "servlet-session-bean",
            Self::ServletCurrentToken => "servlet-current-token",
            Self::ServletRequestBean => "servlet-request-bean",
            Self::ServletRequestActive => "servlet-request-active",
            Self::ServletRequestControl => "servlet-request-control",
            Self::ServletContextualRequestBean => "servlet-contextual-request-bean",
            Self::ServletAsync => "servlet-async",
            Self::ServletAsyncDispatch => "servlet-async-dispatch-path",
            Self::ServletAsyncListen => "servlet-async-listen",
            Self::ServletUpgrade => "servlet-upgrade",
            Self::ServletGetSession => "servlet-get-session",
            Self::ServletNewSession => "servlet-new-session",
            Self::ServletSessionText => "servlet-session-text",
            Self::ServletSessionState => "servlet-session-state",
            Self::ServletSessionCookieConfigure => "servlet-session-cookie-configure",
            Self::ServletAccessSession => "servlet-access-session",
            Self::ServletEncodeSessionUrl => "servlet-encode-session-url",
            Self::ServletCloseSessions => "servlet-close-sessions",
            Self::SystemTime => "system-time",
            Self::AvailableProcessors => "available-processors",
            Self::HeapTotalMemory => "heap-total-memory",
            Self::HeapFreeMemory => "heap-free-memory",
            Self::HeapMaxMemory => "heap-max-memory",
            Self::MemoryUsageSample => "memory-usage-sample",
            Self::MemoryManagementControl => "memory-management-control",
            Self::OperatingSystemMemory => "operating-system-memory",
            Self::OperatingSystemLoad => "operating-system-load",
            Self::ThreadCpuMetric => "thread-cpu-metric",
            Self::ThreadCpuSchedule => "thread-cpu-schedule",
            Self::ClassLoadingMetric => "class-loading-metric",
            Self::GarbageCollectorMetric => "garbage-collector-metric",
            Self::RuntimeManagementMetric => "runtime-management-metric",
            Self::RuntimeManagementName => "runtime-management-name",
            Self::RuntimeInputArguments => "runtime-input-arguments",
            Self::JmxPermission => "jmx-permission",
            Self::JmxServiceUrl => "jmx-service-url",
            Self::JmxNameParse => "jmx-name-parse",
            Self::JmxNameText => "jmx-name-text",
            Self::JmxNameInt => "jmx-name-int",
            Self::FindDeadlockedThreads => "find-deadlocked-threads",
            Self::FindLegacyDeadlockedThreads => "find-legacy-deadlocked-threads",
            Self::TrackSynchronizer => "track-synchronizer",
            Self::OwnedSynchronizers => "owned-synchronizers",
            Self::ZipDecodeText => "zip-decode-text",
            Self::ZipEncodeText => "zip-encode-text",
            Self::ZipLocalHeader => "zip-local-header",
            Self::ZipLocalTime => "zip-local-time",
            Self::ZipPackTime => "zip-pack-time",
            Self::ZipUnpackTime => "zip-unpack-time",
            Self::ZipExtraTimes => "zip-extra-times",
            Self::ZipOutputEntryTimed => "zip-output-entry-timed",
            Self::JarUrlLookup => "jar-url-lookup",
            Self::JarUrlCacheGet => "jar-url-cache-get",
            Self::JarUrlCachePut => "jar-url-cache-put",
            Self::BootJarCacheClear => "boot-jar-cache-clear",
            Self::JarUrlParts => "jar-url-parts",
            Self::ZipFileOpen => "zip-file-open",
            Self::ZipFileOpenCharset => "zip-file-open-charset",
            Self::ZipFileOpenBytes => "zip-file-open-bytes",
            Self::ZipFileArchiveSize => "zip-file-archive-size",
            Self::ZipFsRelease => "zip-fs-release",
            Self::ZipFsAliases => "zip-fs-aliases",
            Self::ZipFsUriPath => "zip-fs-uri-path",
            Self::ZipFsPermissions => "zip-fs-permissions",
            Self::ZipFileLookup => "zip-file-lookup",
            Self::JarFileInfo => "jar-file-info",
            Self::JarFileInfoModern => "jar-file-info-modern",
            Self::JarFileLookup => "jar-file-lookup",
            Self::JarNames => "jar-names",
            Self::JarNextName => "jar-next-name",
            Self::ZipFileEntry => "zip-file-entry",
            Self::ZipFileEntryTimed => "zip-file-entry-timed",
            Self::ZipFileComment => "zip-file-comment",
            Self::ZipFileStream => "zip-file-stream",
            Self::JarFileVerifiedStream => "jar-file-verified-stream",
            Self::JarFileSignerChains => "jar-file-signer-chains",
            Self::JarInputSigningStart => "jar-input-signing-start",
            Self::JarInputSigningEntry => "jar-input-signing-entry",
            Self::JarInputSigningUpdate => "jar-input-signing-update",
            Self::JarInputSignerChains => "jar-input-signer-chains",
            Self::ZipFileClose => "zip-file-close",
            Self::JarManifestRead => "jar-manifest-read",
            Self::JarManifestPush => "jar-manifest-push",
            Self::JarManifestNext => "jar-manifest-next",
            Self::JarManifestFold => "jar-manifest-fold",
            Self::ZipFileRead => "zip-file-read",
            Self::ZipFileStreamState => "zip-file-stream-state",
            Self::ZipOutputOpen => "zip-output-open",
            Self::ZipOutputEntry => "zip-output-entry",
            Self::ZipOutputEndEntry => "zip-output-end-entry",
            Self::ZipOutputFinishEntry => "zip-output-finish-entry",
            Self::ZipOutputFinish => "zip-output-finish",
            Self::ZipLocalSizes => "zip-local-sizes",
            Self::ZipEntryCrc => "zip-entry-crc",
            Self::ZipAdler32 => "zip-adler32",
            Self::ZipCrc32c => "zip-crc32c",
            Self::ZipInflateOpen => "zip-inflate-open",
            Self::ZipInflateStep => "zip-inflate-step",
            Self::ZipInflateClose => "zip-inflate-close",
            Self::ZipDataDescriptor => "zip-data-descriptor",
            Self::ZipCodecOpen => "zip-codec-open",
            Self::ZipCodecControl => "zip-codec-control",
            Self::ZipCodecDictionary => "zip-codec-dictionary",
            Self::ZipCodecStep => "zip-codec-step",
            Self::ZipCodecError => "zip-codec-error",
            Self::InstantNow => "instant-now",
            Self::InstantMath => "instant-math",
            Self::InstantUntil => "instant-until",
            Self::InstantEpochMilli => "instant-epoch-milli",
            Self::InstantParse => "instant-parse",
            Self::InstantFormat => "instant-format",
            Self::PeriodParse => "period-parse",
            Self::DurationScale => "duration-scale",
            Self::DurationParse => "duration-parse",
            Self::DurationParseDetailed => "duration-parse-detailed",
            Self::DurationArithmetic => "duration-arithmetic",
            Self::DurationFormat => "duration-format",
            Self::FullFence => "full-fence",
            Self::AcquireFence => "acquire-fence",
            Self::ReleaseFence => "release-fence",
            Self::ThreadPark => "thread-park",
            Self::Exit => "exit",
        }
    }

    pub fn signature(
        self,
    ) -> (
        &'static [wasm_encoder::ValType],
        &'static [wasm_encoder::ValType],
    ) {
        use wasm_encoder::ValType::{F32, F64, I32, I64, Ref};
        use wasm_encoder::{AbstractHeapType, HeapType, RefType};
        const ARRAY: HeapType = HeapType::Abstract {
            shared: false,
            ty: AbstractHeapType::Array,
        };
        const ARRAY_REF: wasm_encoder::ValType = Ref(RefType {
            nullable: false,
            heap_type: ARRAY,
        });
        const NULLABLE_ARRAY: wasm_encoder::ValType = Ref(RefType {
            nullable: true,
            heap_type: ARRAY,
        });
        const STRUCT: HeapType = HeapType::Abstract {
            shared: false,
            ty: AbstractHeapType::Struct,
        };
        const STRUCT_REF: wasm_encoder::ValType = Ref(RefType {
            nullable: false,
            heap_type: STRUCT,
        });
        const NULLABLE_STRUCT: wasm_encoder::ValType = Ref(RefType {
            nullable: true,
            heap_type: STRUCT,
        });
        const EXTERN: wasm_encoder::ValType = Ref(RefType::EXTERNREF);
        const EQ: wasm_encoder::ValType = Ref(RefType {
            nullable: true,
            heap_type: HeapType::Abstract {
                shared: false,
                ty: AbstractHeapType::Eq,
            },
        });
        const EXTERN_REF: wasm_encoder::ValType = Ref(RefType {
            nullable: false,
            heap_type: RefType::EXTERNREF.heap_type,
        });
        match self {
            Self::ArrayListStep => (&[EQ], &[EQ, I32]),
            Self::CharacterLoop => (&[I32, I32], &[I32]),
            Self::WeakQueue => (&[], &[EXTERN_REF]),
            Self::ProcessEnvironment => (&[ARRAY_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::ProcessStart => (
                &[ARRAY_REF, NULLABLE_ARRAY, ARRAY_REF],
                &[EXTERN, NULLABLE_ARRAY],
            ),
            Self::ProcessStartStage => (
                &[ARRAY_REF, NULLABLE_ARRAY, NULLABLE_ARRAY, ARRAY_REF, I32, I32, NULLABLE_ARRAY, I32, NULLABLE_ARRAY, I32, NULLABLE_ARRAY, I32, EXTERN, I32],
                &[EXTERN, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::ProcessStartRedirected => (
                &[ARRAY_REF, NULLABLE_ARRAY, NULLABLE_ARRAY, ARRAY_REF, I32, I32, NULLABLE_ARRAY, I32, NULLABLE_ARRAY, I32, NULLABLE_ARRAY, I32],
                &[EXTERN, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::ProcessStartWithDirectory => (
                &[ARRAY_REF, NULLABLE_ARRAY, NULLABLE_ARRAY, ARRAY_REF, I32],
                &[EXTERN, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::ProcessIdentity => (&[EXTERN, I32], &[I64]),
            Self::ProcessFind => (&[I64, I32], &[EXTERN]),
            Self::ProcessArgument => (&[EXTERN_REF, I32, ARRAY_REF], &[ARRAY_REF]),
            Self::ProcessStatus => (&[EXTERN_REF], &[I32, I32]),
            Self::ProcessAction => (&[EXTERN_REF, I32], &[]),
            Self::ProcessAvailable => (&[EXTERN_REF, I32], &[I32]),
            Self::ProcessRead => (&[EXTERN_REF, I32, NULLABLE_ARRAY, I32, I32], &[I32]),
            Self::ProcessWrite => (&[EXTERN_REF, NULLABLE_ARRAY, I32, I32], &[I32]),
            Self::WeakReference | Self::SoftReference | Self::PhantomReference => {
                (&[EQ, EQ, EXTERN], &[EXTERN])
            }
            Self::WeakGet => (&[EXTERN], &[EQ]),
            Self::WeakClear => (&[EXTERN], &[]),
            Self::WeakTake => (&[EXTERN_REF], &[EQ]),
            Self::ReachabilityFence => (&[EQ], &[]),
            Self::CollectGarbage => (&[], &[]),
            Self::FinalizerOwner => (&[], &[I64]),
            Self::FinalizerRegister => (
                &[
                    I64,
                    Ref(RefType {
                        nullable: false,
                        heap_type: RefType::EQREF.heap_type,
                    }),
                ],
                &[],
            ),
            Self::FinalizerPoll => (&[I64], &[Ref(RefType::EQREF)]),
            Self::ArgumentCount => (&[], &[I32]),
            Self::ArgumentLength => (&[I32], &[I32]),
            Self::BrowserExchange => (&[NULLABLE_ARRAY, NULLABLE_ARRAY, NULLABLE_ARRAY], &[I32]),
            Self::ReadArgument => (&[I32, ARRAY_REF], &[]),
            Self::DesiredAssertionStatus => (&[EXTERN, ARRAY_REF, I32], &[I32]),
            Self::UpdateAssertionStatus => (&[EXTERN, NULLABLE_ARRAY, I32, I32], &[EXTERN_REF]),
            Self::RegexCompactMatch => (&[ARRAY_REF, I64, I64, I64], &[I32]),
            Self::RegexDfaMatch => (&[ARRAY_REF, ARRAY_REF, I32], &[I32]),
            Self::RegexDiagnosticPattern => (&[ARRAY_REF, I32], &[ARRAY_REF]),
            Self::RegexCompile => (&[ARRAY_REF, I32, I32], &[EXTERN, NULLABLE_ARRAY, I32, I32]),
            Self::RegexState => (&[I32], &[EXTERN_REF]),
            Self::RegexSnapshot => (&[EXTERN_REF], &[EXTERN_REF]),
            Self::RegexStep => (&[EXTERN_REF, EXTERN_REF, ARRAY_REF, I32, I32], &[I32]),
            Self::RegexControl => (&[EXTERN_REF, I32, I32, I32, I32], &[I32]),
            Self::RegexProperty => (&[EXTERN_REF, EXTERN_REF, I32], &[I32]),
            Self::RegexNames => (
                &[EXTERN_REF, ARRAY_REF, ARRAY_REF, STRUCT_REF],
                &[ARRAY_REF],
            ),
            Self::RegexOffsets => (
                &[EXTERN_REF, EXTERN_REF, NULLABLE_ARRAY, I32, I32],
                &[I32, I32],
            ),
            Self::RegexReplace => (
                &[EXTERN_REF, EXTERN_REF, ARRAY_REF, NULLABLE_ARRAY, I32],
                &[NULLABLE_ARRAY, I32],
            ),
            Self::RegexQuote => (&[ARRAY_REF, I32], &[ARRAY_REF]),
            Self::RegexSplit => (
                &[EXTERN_REF, ARRAY_REF, I32, I32, ARRAY_REF, STRUCT_REF],
                &[ARRAY_REF],
            ),
            Self::PrintText => (&[I32, NULLABLE_ARRAY, I32], &[]),
            Self::PrintBytes => (&[I32, NULLABLE_ARRAY, I32, I32], &[]),
            Self::PrintError => (&[I32], &[I32]),
            Self::PrintInt => (&[I32, I32, I32, I32], &[]),
            Self::PrintLong => (&[I32, I64, I32], &[]),
            Self::ConvertHalf => (&[I32, I32], &[I32]),
            Self::FormatFloating | Self::FormatLegacyFloating | Self::FormatHexFloating => {
                (&[ARRAY_REF, I64, I32], &[ARRAY_REF])
            }
            Self::ParseFloating => (&[ARRAY_REF, I32, I32], &[I64, NULLABLE_ARRAY]),
            Self::ParseSignedInteger | Self::ParseUnsignedInteger => {
                (&[ARRAY_REF, I32, I32, I32], &[I64, NULLABLE_ARRAY])
            }
            Self::PackageVersionCompatible => {
                (&[ARRAY_REF, NULLABLE_ARRAY, I32], &[I32, NULLABLE_ARRAY])
            }
            Self::TemplateFormatCheck => (
                &[ARRAY_REF, I32],
                &[NULLABLE_ARRAY, NULLABLE_ARRAY, I32, I32],
            ),
            Self::FormatterStart => (
                &[ARRAY_REF, NULLABLE_STRUCT, I32, I32],
                &[EXTERN, NULLABLE_ARRAY, NULLABLE_ARRAY, I32, I32],
            ),
            Self::FormatterNext => (&[EXTERN_REF, I32], &[I32, I32]),
            Self::FormatterCallback => (&[EXTERN_REF], &[I32, I32, I32]),
            Self::FormatterCaseLocale => (&[EXTERN_REF, STRUCT_REF], &[]),
            Self::FormatterWrite => (
                &[EXTERN_REF, ARRAY_REF, I32, I32, I64, NULLABLE_ARRAY],
                &[NULLABLE_ARRAY, NULLABLE_ARRAY, I32, I32],
            ),
            Self::FormatterFinish => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::DateStyle => (&[ARRAY_REF, STRUCT_REF, I32, I32], &[ARRAY_REF]),
            Self::DatePattern => (
                &[ARRAY_REF, NULLABLE_STRUCT, EXTERN, I32, I32],
                &[EXTERN, NULLABLE_ARRAY, ARRAY_REF],
            ),
            Self::DateRender => (&[EXTERN_REF, ARRAY_REF, I64, I32], &[ARRAY_REF, I32, I32]),
            Self::DateRenderZone => (
                &[EXTERN_REF, ARRAY_REF, I64, I32, EXTERN_REF],
                &[ARRAY_REF, I32, I32],
            ),
            Self::DateCentury => (&[EXTERN_REF, EXTERN, I64], &[I64, I32]),
            Self::LegacyDateParse => (
                &[EXTERN_REF, ARRAY_REF, EXTERN_REF, I32, I64, I32],
                &[I64, I32, I32, NULLABLE_ARRAY],
            ),
            Self::DateDescribe => (&[ARRAY_REF, I64, I32], &[ARRAY_REF]),
            Self::DateParse => (&[ARRAY_REF], &[I64, I32]),
            Self::DateCompose => (&[I32; 7], &[I64]),
            Self::DateComponent => (&[I64, I32], &[I32]),
            Self::DateUpdate => (&[I64, EXTERN, I32, I32], &[I64, EXTERN_REF]),
            Self::DateGmt => (&[ARRAY_REF, I64], &[ARRAY_REF]),
            Self::ZoneDisplayName | Self::LegacyZoneDisplayName => {
                (&[STRUCT_REF, ARRAY_REF, I32, I32], &[ARRAY_REF])
            }
            Self::LegacyZoneOffsetName => (&[ARRAY_REF, I32], &[ARRAY_REF]),
            Self::TimeDisplayName => (&[STRUCT_REF, ARRAY_REF, I32, I32, I32, I32], &[ARRAY_REF]),
            Self::DateSymbolsLoad => (
                &[
                    STRUCT_REF, STRUCT_REF, STRUCT_REF, ARRAY_REF, ARRAY_REF, I32,
                ],
                &[],
            ),
            Self::SqlDateTimeCompose => (&[I32, I32, I32, I32, I32, I32], &[I64]),
            Self::SqlDateTimeParts => (&[I64], &[I32, I32, I32, I32, I32, I32]),
            Self::SqlDateTimeText => (&[ARRAY_REF, I64, I32, I32], &[ARRAY_REF]),
            Self::SqlDateTimeParse => (&[ARRAY_REF, I32, I32], &[I64, I32, I32, NULLABLE_ARRAY]),
            Self::JakartaAlias => (&[ARRAY_REF, I32], &[NULLABLE_ARRAY]),
            Self::ClassNameParts => (&[ARRAY_REF], &[I32, I32, NULLABLE_ARRAY]),
            Self::ClassLookupParts => (&[ARRAY_REF, I32], &[I32, I32, NULLABLE_ARRAY]),
            Self::PlatformClassExists => (&[ARRAY_REF, I32], &[I32]),
            Self::PrepareDefinedClass => (
                &[
                    NULLABLE_ARRAY,
                    ARRAY_REF,
                    I32,
                    I32,
                    ARRAY_REF,
                    I32,
                    I32,
                    I32,
                ],
                &[EXTERN, I32, I32, NULLABLE_ARRAY, NULLABLE_ARRAY, I32],
            ),
            Self::BeginDefinedClass => {
                (&[EXTERN_REF, STRUCT_REF, I64, ARRAY_REF], &[NULLABLE_ARRAY])
            }
            Self::CheckDefinedSupertype => (
                &[EXTERN_REF, I32, STRUCT_REF, I64, ARRAY_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::EndDefinedClass => (&[EXTERN_REF], &[]),
            Self::VerifyDefinedOverrides => (
                &[EXTERN_REF, STRUCT_REF, STRUCT_REF, ARRAY_REF, ARRAY_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::PreparedClassKind | Self::PreparedClassModifiers => (&[EXTERN_REF], &[I32]),
            Self::PreparedHiddenClassName => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::PreparedClassInterface => (&[EXTERN_REF, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::PreparedClassSamePackage => (&[EXTERN_REF, ARRAY_REF], &[I32]),
            Self::PublishDefinedClass => (&[EXTERN_REF, STRUCT_REF], &[]),
            Self::ReadHiddenClassDataElement => (&[I32, EQ, I32], &[EQ]),
            Self::RecordDefinedSupertype => (&[EXTERN_REF, STRUCT_REF], &[]),
            Self::ReadDefinedClassMirror => (&[I32], &[STRUCT_REF]),
            Self::ReadArchiveDefinition => (&[ARRAY_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::RegisterArchiveClass => (
                &[STRUCT_REF, STRUCT_REF, ARRAY_REF, ARRAY_REF, I32, I32, I32],
                &[],
            ),
            Self::ReadArchiveClassId => (&[STRUCT_REF], &[I32]),
            Self::TransferArchiveStaticReference => (&[EQ, I32], &[EQ]),
            Self::RecordLoaderInitiation => (&[STRUCT_REF, STRUCT_REF, ARRAY_REF], &[I32]),
            Self::ImposeLoadingConstraint => (&[I32, I32, ARRAY_REF], &[I32]),
            Self::EnsureClassPrepared => (&[I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::DefinedVirtualReceiver => (&[STRUCT_REF, I32], &[I32]),
            Self::DefinedClassSimpleName => (&[I32, ARRAY_REF], &[ARRAY_REF]),
            Self::DefinedClassEnclosingName => (&[I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::DefinedEnclosingExecutable => {
                (&[I32, I32, ARRAY_REF], &[NULLABLE_ARRAY, NULLABLE_ARRAY])
            }
            Self::LookupDefinedExecutable => (
                &[I32, ARRAY_REF, ARRAY_REF, ARRAY_REF],
                &[I32, I32, I32, NULLABLE_ARRAY],
            ),
            Self::DefinedClassAnnotations => (&[I32, NULLABLE_ARRAY], &[I32]),
            Self::DefinedClassInterface => (&[I32, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::DefinedClassPermits => (&[I32, I32, ARRAY_REF], &[I32, NULLABLE_ARRAY]),
            Self::RegisterNest => (
                &[STRUCT_REF, NULLABLE_STRUCT, NULLABLE_ARRAY, ARRAY_REF],
                &[],
            ),
            Self::GetNestHost => (
                &[STRUCT_REF, Ref(RefType::FUNCREF), ARRAY_REF],
                &[STRUCT_REF],
            ),
            Self::GetNestMembers => (
                &[STRUCT_REF, Ref(RefType::FUNCREF), ARRAY_REF, ARRAY_REF, I32],
                &[NULLABLE_ARRAY],
            ),
            Self::DefinedClassAllowsSubtype => (&[I32, ARRAY_REF], &[I32]),
            Self::LookupDefinedMethod => (&[I32, ARRAY_REF, NULLABLE_ARRAY, I32], &[I32, I32, I32]),
            Self::LookupDefinedTypedMethod | Self::LookupDefinedInstanceMember => (
                &[I32, ARRAY_REF, NULLABLE_ARRAY, I32],
                &[I32, I32, I32, NULLABLE_ARRAY],
            ),
            Self::ReadDefinedConstructors | Self::ReadDefinedMethods | Self::ReadDefinedFields => (
                &[I32, I32, ARRAY_REF, ARRAY_REF, ARRAY_REF],
                &[ARRAY_REF, ARRAY_REF],
            ),
            Self::ReadDefinedInterfaces => (&[I32, ARRAY_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::ResolveClassConstant => (
                &[
                    STRUCT_REF,
                    I32,
                    ARRAY_REF,
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                ],
                &[STRUCT_REF],
            ),
            Self::AllocateResolvedObject => (&[STRUCT_REF], &[STRUCT_REF]),
            Self::ReadDeclaredMemberClasses => (
                &[
                    STRUCT_REF,
                    ARRAY_REF,
                    ARRAY_REF,
                    ARRAY_REF,
                    NULLABLE_STRUCT,
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                ],
                &[ARRAY_REF],
            ),
            Self::ReadPublicMemberClasses => (
                &[STRUCT_REF, ARRAY_REF, Ref(RefType::FUNCREF)],
                &[ARRAY_REF],
            ),
            Self::ReadDefinedFieldMetadata => (&[I32, I32, EQ], &[EQ]),
            Self::QueryDefinedFields => (
                &[
                    STRUCT_REF,
                    NULLABLE_ARRAY,
                    I32,
                    ARRAY_REF,
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                ],
                &[NULLABLE_ARRAY, NULLABLE_STRUCT],
            ),
            Self::AccessDefinedField => (
                &[I32, Ref(RefType::EQREF), I32, I64, Ref(RefType::EQREF)],
                &[I64, Ref(RefType::EQREF)],
            ),
            Self::InitializeDefinedStaticField => (&[I32], &[]),
            Self::CheckModulePackageAccess => (&[STRUCT_REF, STRUCT_REF, STRUCT_REF, I32], &[I32]),
            Self::ReadModuleNativeAccess => (&[STRUCT_REF], &[I32]),
            Self::UpdateModule => (
                &[
                    STRUCT_REF,
                    NULLABLE_STRUCT,
                    STRUCT_REF,
                    NULLABLE_STRUCT,
                    I32,
                ],
                &[I32],
            ),
            Self::ReadProxyModule | Self::ModuleCanUse | Self::ModuleUsesClass => {
                (&[STRUCT_REF, STRUCT_REF], &[I32])
            }
            Self::ReadProxyModuleDescriptor => (&[STRUCT_REF, STRUCT_REF], &[STRUCT_REF]),
            Self::RegisterOriginModuleDescriptor => (&[STRUCT_REF, Ref(RefType::FUNCREF)], &[]),
            Self::ReadOriginModuleDescriptor => (&[STRUCT_REF], &[NULLABLE_STRUCT]),
            Self::RegisterLoaderPackageName => (&[EQ, STRUCT_REF, I32], &[]),
            Self::ReadLoaderPackageNames => (&[EQ, I32, ARRAY_REF], &[ARRAY_REF]),
            Self::CheckProxyModulePackage => {
                (&[STRUCT_REF, NULLABLE_STRUCT, STRUCT_REF, I32], &[I32])
            }
            Self::CheckProxyInterfacesAccess => (&[STRUCT_REF, ARRAY_REF, I32], &[I32]),
            Self::ResolveArchiveClassName => (&[STRUCT_REF, I32], &[NULLABLE_STRUCT]),
            Self::ConfigureProxyModule => (
                &[
                    STRUCT_REF,
                    STRUCT_REF,
                    ARRAY_REF,
                    STRUCT_REF,
                    NULLABLE_STRUCT,
                    I32,
                ],
                &[],
            ),
            Self::QueryDefinedMethods => (
                &[
                    STRUCT_REF,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    I32,
                    ARRAY_REF,
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                ],
                &[NULLABLE_ARRAY, NULLABLE_STRUCT],
            ),
            Self::ReadDefinedParameters => (
                &[I32, ARRAY_REF, ARRAY_REF, ARRAY_REF],
                &[NULLABLE_ARRAY, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::ReadDefinedExecutableMetadata => (&[I32, I32, I32, EQ, EQ], &[EQ]),
            Self::ReadDefinedClassMetadata => (&[I32, I32], &[EQ]),
            Self::ReadDefinedClassAnnotation => (&[I32, I32, EQ], &[EQ]),
            Self::MergeDefinedClassAnnotations => (
                &[
                    STRUCT_REF,
                    ARRAY_REF,
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                ],
                &[ARRAY_REF],
            ),
            Self::ReadDefinedRecordComponentMetadata => (&[I32, I32, I32], &[EQ]),
            Self::ReadDefinedRecordComponentAnnotations => (&[I32, I32, I32, EQ], &[EQ]),
            Self::ReadDefinedRecordAccessor => (&[I32, I32], &[I32, I32]),
            Self::CallDefinedMethod => (
                &[I32, NULLABLE_ARRAY, ARRAY_REF],
                &[I64, I32, I32, NULLABLE_ARRAY],
            ),
            Self::CallDefinedTypedMethod => (
                &[I32, NULLABLE_ARRAY, ARRAY_REF],
                &[I64, I32, I32, NULLABLE_ARRAY, Ref(RefType::EQREF)],
            ),
            Self::CallDefinedInstance | Self::CallDefinedSpecial => (
                &[I32, Ref(RefType::EQREF), NULLABLE_ARRAY, ARRAY_REF],
                &[I64, I32, I32, NULLABLE_ARRAY, Ref(RefType::EQREF)],
            ),
            Self::RegisterArrayClass => (&[ARRAY_REF, STRUCT_REF], &[]),
            Self::ReadArrayClass => (&[ARRAY_REF], &[STRUCT_REF]),
            Self::ArrayIdentityHash => (&[ARRAY_REF], &[I32]),
            Self::AbstractMapView => (&[STRUCT_REF, I32, NULLABLE_STRUCT], &[NULLABLE_STRUCT]),
            Self::RegisterDefinedObjectClass => (&[STRUCT_REF, I32], &[]),
            Self::ReadDefinedObjectClass => (&[STRUCT_REF], &[NULLABLE_STRUCT]),
            Self::DefinedObjectSize => (&[STRUCT_REF], &[I64]),
            Self::ReadTransferredObjectClass => (&[EQ], &[NULLABLE_STRUCT]),
            Self::PublishSharedObject | Self::PublishStandardStream => (&[EQ], &[]),
            Self::RegisterClassHierarchy => (&[STRUCT_REF, ARRAY_REF, I32], &[]),
            Self::InternProxyClass => (&[STRUCT_REF, EQ, I32], &[STRUCT_REF]),
            Self::RegisterProxyExecutables => (
                &[STRUCT_REF, Ref(RefType::FUNCREF), Ref(RefType::FUNCREF)],
                &[],
            ),
            Self::ReadProxyExecutables => (&[STRUCT_REF, I32, I32], &[NULLABLE_ARRAY]),
            Self::RegisterProxyExecutable => (
                &[
                    STRUCT_REF,
                    STRUCT_REF,
                    I64,
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                ],
                &[STRUCT_REF],
            ),
            Self::CreateRuntimeProxy => (
                &[
                    EQ,
                    ARRAY_REF,
                    EQ,
                    I32,
                    I32,
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                ],
                &[STRUCT_REF],
            ),
            Self::ReadLocalProxyIndex => (&[I32], &[I32]),
            Self::ReadProxyInterfaces => (&[STRUCT_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::RegisterSyntheticMethod => (&[STRUCT_REF, EQ, Ref(RefType::FUNCREF)], &[]),
            Self::RegisterReflectionObject => (&[STRUCT_REF, STRUCT_REF], &[STRUCT_REF]),
            Self::RegisterProxyMethod => (&[STRUCT_REF, Ref(RefType::FUNCREF)], &[]),
            Self::InvokeProxyDefault => (
                &[
                    STRUCT_REF,
                    STRUCT_REF,
                    STRUCT_REF,
                    STRUCT_REF,
                    ARRAY_REF,
                    NULLABLE_ARRAY,
                    I32,
                    Ref(RefType::FUNCREF),
                ],
                &[EQ, I32],
            ),
            Self::RegisterLinkedMethod | Self::RegisterLinkedMethodMetadata => {
                (&[STRUCT_REF, STRUCT_REF, Ref(RefType::FUNCREF)], &[])
            }
            Self::RegisterReflectionMetadata => (
                &[STRUCT_REF, STRUCT_REF, I64, Ref(RefType::FUNCREF)],
                &[STRUCT_REF],
            ),
            Self::ResolveLinkedMethod
            | Self::ResolveMethodInvocation
            | Self::ResolveConstructorInvocation
            | Self::ResolveLinkedField
            | Self::ResolveFieldStorage => (&[STRUCT_REF, STRUCT_REF], &[EQ]),
            Self::InvokeLinkedBuiltinMethod => {
                (&[STRUCT_REF, STRUCT_REF, EQ, NULLABLE_ARRAY, I32], &[EQ])
            }
            Self::RegisterLinkedField => (
                &[
                    STRUCT_REF,
                    STRUCT_REF,
                    I64,
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                ],
                &[STRUCT_REF],
            ),
            Self::AccessLinkedBuiltinField => (&[STRUCT_REF, EQ, I32, EQ], &[EQ]),
            Self::ReadLinkedMethodMetadata => (&[STRUCT_REF, STRUCT_REF, I32, EQ], &[I32, I32, EQ]),
            Self::CallProxyMethod => (
                &[
                    STRUCT_REF,
                    EQ,
                    NULLABLE_ARRAY,
                    STRUCT_REF,
                    Ref(RefType::FUNCREF),
                ],
                &[I32, EQ],
            ),
            Self::RegisteredClassAssignable => (&[STRUCT_REF, STRUCT_REF], &[I32]),
            Self::TransferredObjectAssignable => (&[EQ, STRUCT_REF], &[I32]),
            Self::InternPrimitiveClass => (&[STRUCT_REF], &[STRUCT_REF]),
            Self::InternBuiltinClass => (&[STRUCT_REF], &[STRUCT_REF]),
            Self::CalendarBuilderNew => (&[], &[EXTERN_REF]),
            Self::CalendarBuilderSet => (&[EXTERN_REF, I32, I64, NULLABLE_ARRAY], &[I32]),
            Self::CalendarBuilderApply => (&[EXTERN_REF, EXTERN_REF, STRUCT_REF], &[I32]),
            Self::CalendarNew => (&[NULLABLE_STRUCT, I32, I32, I64], &[EXTERN_REF]),
            Self::CalendarNewZone => (&[NULLABLE_STRUCT, EXTERN_REF, I32, I32, I64], &[EXTERN_REF]),
            Self::CalendarCopyZone => (&[EXTERN_REF, EXTERN_REF], &[EXTERN_REF]),
            Self::CalendarSetZone => (&[EXTERN_REF, EXTERN_REF], &[]),
            Self::CalendarCopy => (&[EXTERN_REF], &[EXTERN_REF]),
            Self::LegacyZoneIds => (
                &[I32, I32, I32, ARRAY_REF, ARRAY_REF, STRUCT_REF],
                &[ARRAY_REF],
            ),
            Self::SimpleZoneNew => (&[ARRAY_REF, I32], &[EXTERN_REF]),
            Self::SimpleZoneRule => (&[EXTERN_REF, I32, ARRAY_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::ZoneInfoText => (&[EXTERN_REF, I32, ARRAY_REF], &[ARRAY_REF]),
            Self::CalendarText => (&[EXTERN_REF, ARRAY_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::ScannerText => (&[ARRAY_REF, I32, I32, I32, STRUCT_REF, I32], &[ARRAY_REF]),
            Self::SimpleZoneText => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::LegacyZoneNew => (&[ARRAY_REF, I32], &[ARRAY_REF, EXTERN_REF]),
            Self::LegacyZoneCopy => (&[EXTERN_REF], &[EXTERN_REF]),
            Self::LegacyZoneSetDefault => (&[EXTERN, I32], &[]),
            Self::LegacyZoneOp => (&[EXTERN_REF, I32, I64], &[I32]),
            Self::LegacyZoneId => (&[EXTERN_REF, ARRAY_REF, I32], &[ARRAY_REF]),
            Self::LegacyZoneCompare => (&[EXTERN_REF, EXTERN_REF, I32], &[I32]),
            Self::LegacyZoneLocalOffset => {
                (&[EXTERN_REF, I32, I32, I32, I32, I32, I32], &[I32, I32])
            }
            Self::CalendarCompare => (&[EXTERN_REF, EXTERN_REF, I32], &[I32, I32]),
            Self::ComposeDescriptor => (
                &[ARRAY_REF, NULLABLE_ARRAY, NULLABLE_ARRAY, I32, I32, I32],
                &[I32, NULLABLE_ARRAY],
            ),
            Self::SymbolicDescriptor => (&[ARRAY_REF, I32, I32, I32], &[I32, NULLABLE_ARRAY]),
            Self::ClassFileParse => (&[ARRAY_REF, ARRAY_REF], &[EXTERN, NULLABLE_ARRAY]),
            Self::ClassFileNumber => (&[EXTERN_REF, I32, I32, I32], &[I32]),
            Self::ClassFileText => (&[EXTERN_REF, I32, I32, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::CalendarNames => (&[EXTERN_REF, I32, I32, STRUCT_REF, I32, I32], &[EXTERN, I32]),
            Self::CalendarNameEntry => (&[EXTERN_REF, I32, ARRAY_REF], &[NULLABLE_ARRAY, I32]),
            Self::CalendarSync => (&[STRUCT_REF, EXTERN_REF, I32], &[]),
            Self::CalendarOp => (&[EXTERN_REF, I32, I32, I64], &[I64, I32]),
            Self::LocalDateOp => (&[I32, I32, I64, I64, I64], &[I64, I32]),
            Self::DatesUntil => (&[I64, I64, I64, I64, ARRAY_REF], &[I64, NULLABLE_ARRAY]),
            Self::PeriodBetween => (&[I64, I64], &[I32, I32, I32]),
            Self::LocalDateMessage => (&[I32, I32, I64, I64, I64, ARRAY_REF], &[ARRAY_REF]),
            Self::StrictYearParse
            | Self::YearParse
            | Self::MonthDayParse
            | Self::YearMonthParse
            | Self::LocalDateParse => (&[ARRAY_REF], &[I64, I32, NULLABLE_ARRAY, NULLABLE_ARRAY]),
            Self::YearFormat
            | Self::MonthDayFormat
            | Self::YearMonthFormat
            | Self::LocalDateFormat => (&[I64, ARRAY_REF], &[ARRAY_REF]),
            Self::ZonedParse => (
                &[ARRAY_REF, I32, I32],
                &[
                    I64,
                    I32,
                    I32,
                    I32,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                ],
            ),
            Self::ZonedFormat => (
                &[ARRAY_REF, I32, I64, I32, I32, NULLABLE_ARRAY],
                &[ARRAY_REF, I32],
            ),
            Self::ZonedLocalized => (&[STRUCT_REF, I32, I32], &[EXTERN_REF]),
            Self::ZonedLocalizedPattern => (&[ARRAY_REF, STRUCT_REF, I32, I32], &[ARRAY_REF]),
            Self::ZonedResumeParse => (
                &[ARRAY_REF, EXTERN_REF, EXTERN_REF, I32],
                &[EXTERN, NULLABLE_ARRAY, I32, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::ZonedPatternDecimal => (&[EXTERN, I32, STRUCT_REF, I32, I32, I32, I32, I32], &[EXTERN_REF]),
            Self::ZonedPatternLocale => (&[EXTERN, STRUCT_REF], &[EXTERN]),
            Self::ZonedPatternPreset => (&[I32, STRUCT_REF, I32], &[EXTERN_REF]),
            Self::ZonedPatternLayout => (&[I64, I64, I64, STRUCT_REF, I32], &[EXTERN_REF]),
            Self::ZonedPatternCompile => (&[ARRAY_REF, STRUCT_REF, I32], &[EXTERN, NULLABLE_ARRAY]),
            Self::ZonedBuilderNew => (&[], &[EXTERN_REF]),
            Self::ZonedBuilderOptional => (&[EXTERN_REF, I32], &[I32]),
            Self::ZonedBuilderCase => (&[EXTERN_REF, I32], &[]),
            Self::ZonedBuilderAppend => (&[EXTERN_REF, ARRAY_REF, I32], &[NULLABLE_ARRAY]),
            Self::ZonedBuilderCompose => (&[EXTERN_REF, EXTERN, I32], &[]),
            Self::ZonedLookupNew => (&[], &[EXTERN_REF]),
            Self::ZonedLookupPut => (&[EXTERN_REF, I32, I64, NULLABLE_ARRAY], &[]),
            Self::ZonedBuilderLookup => (&[EXTERN_REF, I32, EXTERN_REF], &[I32]),
            Self::ZonedBuilderNumber => (
                &[EXTERN_REF, I32, I32, I32, I32, I32, ARRAY_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::ZonedBuilderInstant => (&[EXTERN_REF, I32, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::ZonedParsedInfo => (&[EXTERN_REF, I32], &[I32]),
            Self::ZonedBuilderOffset => (&[EXTERN_REF], &[]),
            Self::ZonedBuilderFinish => (&[EXTERN_REF, STRUCT_REF, I32], &[EXTERN_REF]),
            Self::ZonedStepFields => (
                &[ARRAY_REF, EXTERN_REF, EXTERN_REF, I32, I64],
                &[NULLABLE_ARRAY, NULLABLE_ARRAY, I32, I32],
            ),
            Self::ZonedCustomValue => (&[EXTERN_REF, I32], &[I64, I32]),
            Self::ZonedTemporalAttach => (&[EXTERN_REF, I64, I64, NULLABLE_ARRAY, I32], &[EXTERN]),
            Self::ZonedRemainingFields => (&[EXTERN_REF, ARRAY_REF], &[]),
            Self::ZonedResolveChanges => (&[EXTERN_REF, ARRAY_REF, I32, I32], &[EXTERN]),
            Self::ShiftedDateFormat => (&[I32, I64, ARRAY_REF], &[ARRAY_REF]),
            Self::ZonedBuilderCustomFraction => (
                &[EXTERN_REF, I32, I32, I32, I64, I64, ARRAY_REF], &[NULLABLE_ARRAY],
            ),
            Self::ZonedStartFieldsFrom => (
                &[I64, I32, I32, NULLABLE_ARRAY, I32, EXTERN],
                &[EXTERN_REF],
            ),
            Self::ZonedPatternFormatFrom => (
                &[ARRAY_REF, I32, EXTERN, I64, I32, I32, NULLABLE_ARRAY, I32, EXTERN],
                &[ARRAY_REF, I32],
            ),
            Self::ZonedStartFields => (
                &[I64, I32, I32, NULLABLE_ARRAY, I32],
                &[EXTERN_REF],
            ),
            Self::ZonedPatternFormat => (
                &[ARRAY_REF, I32, EXTERN, I64, I32, I32, NULLABLE_ARRAY, I32],
                &[ARRAY_REF, I32],
            ),
            Self::ZonedPatternParse => (
                &[ARRAY_REF, I32, EXTERN, I32, NULLABLE_ARRAY, I32],
                &[
                    I64,
                    I32,
                    I32,
                    I32,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                ],
            ),
            Self::ZonedTemporalParse => (
                &[ARRAY_REF, I32, EXTERN, I32, NULLABLE_ARRAY, I32],
                &[EXTERN, NULLABLE_ARRAY, I32, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::ZonedTemporalField => (&[EXTERN_REF, I32, I32], &[I64]),
            Self::ZonedTemporalFieldValue => (&[EXTERN_REF, I32, I32], &[I64, I32]),
            Self::ZonedTemporalParts => (&[EXTERN_REF], &[I64, I32, I32, I32]),
            Self::ZonedField => (&[I32, I64, I32, I32], &[I64]),
            Self::ZonedZone => (&[ARRAY_REF, I32], &[I32, I32, ARRAY_REF]),
            Self::ZonedOffsetAt => (&[ARRAY_REF, I64], &[I32]),
            Self::ZonedSeasonOffsets => (&[ARRAY_REF, I64], &[I32, I32]),
            Self::ZonedLocalOffsets => (&[ARRAY_REF, I64], &[I32, I32, I32]),
            Self::ZonedTransition => (&[ARRAY_REF, I64, I32, I32], &[I32, I64, I32, I32]),
            Self::ZonedRulesFixed => (&[ARRAY_REF], &[I32]),
            Self::LocalZoneOffset => (&[I64], &[I32]),
            Self::ChronoOp => (
                &[I32, I32, I32, I64, I64, I64, I64, ARRAY_REF],
                &[I64, I64, I64, I64, I32, NULLABLE_ARRAY],
            ),
            Self::CharacterCase => (&[I32, I32, I32], &[I32]),
            Self::ChangeStringCase => (&[ARRAY_REF, STRUCT_REF, I32, I32], &[NULLABLE_ARRAY]),
            Self::StringTokenizerNew => (&[ARRAY_REF, NULLABLE_ARRAY, I32], &[EXTERN_REF]),
            Self::ScannerSource => (&[ARRAY_REF], &[EXTERN_REF]),
            Self::ScannerScan => (&[EXTERN_REF, EXTERN, I32, I32], &[I32, I32, I32]),
            Self::ScannerNumber => (&[ARRAY_REF, I32, I32, I32], &[NULLABLE_ARRAY]),
            Self::ScannerNumberMatch => (&[EXTERN_REF, I32, I32, I32, I32], &[EXTERN_REF, EXTERN_REF]),
            Self::ScannerAdvance => (&[ARRAY_REF, I32, I32, I32], &[I32]),
            Self::ScriptCompile => (&[ARRAY_REF, I32, ARRAY_REF], &[EXTERN, I32, NULLABLE_ARRAY]),
            Self::ScriptBinding => (&[EXTERN, I32, ARRAY_REF], &[ARRAY_REF]),
            Self::ScriptExecute => (&[EXTERN, NULLABLE_ARRAY, ARRAY_REF, ARRAY_REF], &[EXTERN, I32, NULLABLE_ARRAY]),
            Self::ScriptResult => (&[EXTERN, I32], &[I32, I64]),
            Self::RmiMethodHash => (&[ARRAY_REF], &[I64]),
            Self::RmiIdentity => (&[I32], &[I32, I64, I32, I64]),
            Self::RmiIdentityText => (&[I32, I64, I32, I64, I32, ARRAY_REF], &[ARRAY_REF]),
            Self::BaggageEncode => (&[ARRAY_REF, ARRAY_REF, ARRAY_REF, I32], &[NULLABLE_ARRAY]),
            Self::BaggageDecode => (&[ARRAY_REF, ARRAY_REF, I32], &[ARRAY_REF]),
            Self::TraceHeader => (&[ARRAY_REF, I32], &[I32]),
            Self::TraceState => (&[NULLABLE_ARRAY, NULLABLE_ARRAY, NULLABLE_ARRAY, I32], &[NULLABLE_ARRAY, I32]),
            Self::StringTokenizerDelimiters => (&[EXTERN_REF, NULLABLE_ARRAY], &[]),
            Self::StringTokenizerScan => (&[EXTERN_REF, I32], &[I64]),
            Self::UuidGenerate => (&[NULLABLE_ARRAY], &[I64, I64]),
            Self::UuidParse => (&[ARRAY_REF, I32], &[I64, I64, I32, NULLABLE_ARRAY]),
            Self::UuidRender => (&[I64, I64, ARRAY_REF], &[ARRAY_REF]),
            Self::ReplaceSequence => (
                &[ARRAY_REF, ARRAY_REF, ARRAY_REF, I32],
                &[NULLABLE_ARRAY, I32],
            ),
            Self::CompareStringCase => (&[ARRAY_REF, ARRAY_REF, I32, I32, I32, I32, I32], &[I32]),
            Self::BreakScan => (
                &[ARRAY_REF, STRUCT_REF, I32, I32, I32, I32, I32],
                &[EXTERN_REF],
            ),
            Self::BreakWindow => (
                &[ARRAY_REF, STRUCT_REF, I32, I32, I32, I32, I32, I32, I32, I32],
                &[I32, I32, I32, I32],
            ),
            Self::BreakMove => (&[EXTERN_REF, I32, I32, I32], &[I32, I32]),
            Self::BreakChecksum => (&[EXTERN_REF], &[I64]),
            Self::BreakDescription => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::BreakEqual => (&[EXTERN_REF, EXTERN_REF], &[I32]),
            Self::JstlFormattingLocale => (
                &[STRUCT_REF, STRUCT_REF, ARRAY_REF, NULLABLE_ARRAY, I32],
                &[NULLABLE_STRUCT],
            ),
            Self::TextSpiEnabled => (&[], &[I32]),
            Self::TextSpiCandidates => (
                &[STRUCT_REF, STRUCT_REF, ARRAY_REF, ARRAY_REF, I32, I32],
                &[ARRAY_REF],
            ),
            Self::TextSpiMerge => (
                &[ARRAY_REF, ARRAY_REF, STRUCT_REF, STRUCT_REF, ARRAY_REF],
                &[ARRAY_REF],
            ),
            Self::AvailableLocales | Self::TextFormatLocales | Self::BreakLocales => (
                &[STRUCT_REF, STRUCT_REF, ARRAY_REF, ARRAY_REF, I32],
                &[ARRAY_REF],
            ),
            Self::ResourceBytes | Self::ResourceIndex => {
                (&[I32, I32, I64, ARRAY_REF], &[ARRAY_REF])
            }
            Self::ResourceCopy => (&[ARRAY_REF, I32, I32, I32, I64], &[]),
            Self::ResourceWindow => (&[ARRAY_REF, I32, I32, I64], &[I32]),
            Self::ResourceZipOpen | Self::ResourceZipOpenNested => (&[I64], &[EXTERN, I32]),
            Self::DirectoryLookupName => (&[ARRAY_REF, I32], &[NULLABLE_ARRAY]),
            Self::DirectoryListing => (&[ARRAY_REF, STRUCT_REF, I32], &[ARRAY_REF]),
            Self::CollationCursor => (&[ARRAY_REF, I32, I32, I32, I32], &[EXTERN_REF]),
            Self::CollationMove => (&[EXTERN_REF, I32, I32, I32, I32], &[I32]),
            Self::CollatorProfile => (&[STRUCT_REF, I32], &[I32, I32, I32]),
            Self::CollatorCompare => (&[ARRAY_REF, ARRAY_REF, I32, I32, I32, I32], &[I32]),
            Self::CollatorRules => (&[ARRAY_REF, I32, I32], &[ARRAY_REF]),
            Self::CollatorHash => (&[I32, I32], &[I32]),
            Self::CollationKey => (&[ARRAY_REF, I32, I32, I32, I32], &[ARRAY_REF]),
            Self::CollationKeyBytes => (&[ARRAY_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::CollatorLocales => (
                &[STRUCT_REF, STRUCT_REF, ARRAY_REF, ARRAY_REF, I32],
                &[ARRAY_REF],
            ),
            Self::MessageCompile8 => (&[ARRAY_REF, NULLABLE_STRUCT, EXTERN], &[EXTERN, NULLABLE_ARRAY, I32]),
            Self::MessageCompile => (&[ARRAY_REF, I32, NULLABLE_STRUCT], &[EXTERN, NULLABLE_ARRAY, I32]),
            Self::DecimalSymbolsNew => (&[STRUCT_REF, I32], &[EXTERN_REF]),
            Self::DecimalSymbolsClone => (&[EXTERN_REF], &[EXTERN_REF]),
            Self::CompactFormatCompile => (
                &[ARRAY_REF, ARRAY_REF, NULLABLE_ARRAY, I32],
                &[EXTERN, NULLABLE_ARRAY],
            ),
            Self::DecimalFormatCompile => {
                (&[ARRAY_REF, EXTERN_REF, I32], &[EXTERN, NULLABLE_ARRAY])
            }
            Self::DecimalFormatSetting => (&[EXTERN, I32, I32, I32], &[EXTERN_REF, I32]),
            Self::DecimalFormatParse => (
                &[EXTERN_REF, EXTERN_REF, ARRAY_REF, I32, I32, I32, I32],
                &[I64, I32, I32, EXTERN],
            ),
            Self::DecimalFormatPosition => (
                &[EXTERN_REF, EXTERN_REF, ARRAY_REF, EXTERN, I64, I32, I32],
                &[NULLABLE_ARRAY, I32, I32],
            ),
            Self::DecimalFormatExact => (
                &[EXTERN_REF, EXTERN_REF, ARRAY_REF, EXTERN_REF, I32],
                &[NULLABLE_ARRAY],
            ),
            Self::DecimalFormatChecked => (
                &[EXTERN_REF, EXTERN_REF, ARRAY_REF, I64, I32],
                &[NULLABLE_ARRAY],
            ),
            Self::DecimalFormatRender => {
                (&[EXTERN_REF, EXTERN_REF, ARRAY_REF, I64, I32], &[ARRAY_REF])
            }
            Self::DecimalSymbolsChar => (&[EXTERN_REF, I32, I32], &[I32]),
            Self::DecimalSymbolsText => (
                &[EXTERN_REF, I32, I32, NULLABLE_ARRAY, ARRAY_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::MessageCounts => (&[EXTERN_REF], &[I32, I32, I32, I32]),
            Self::MessageSlot => (&[EXTERN_REF, I32], &[I32]),
            Self::MessageDateState => (&[EXTERN_REF, I32, ARRAY_REF], &[EXTERN_REF, ARRAY_REF, EXTERN_REF]),
            Self::MessageDefault => (&[EXTERN_REF, I32, ARRAY_REF, NULLABLE_STRUCT, I32], &[I32, EXTERN, NULLABLE_ARRAY]),
            Self::MessagePatternSlots => (&[EXTERN_REF, ARRAY_REF, NULLABLE_ARRAY, NULLABLE_STRUCT, I32], &[ARRAY_REF]),
            Self::DecimalPattern => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::ChoiceFromArrays => (&[ARRAY_REF, ARRAY_REF, I32], &[EXTERN_REF]),
            Self::ChoiceCount => (&[EXTERN_REF], &[I32]),
            Self::ChoiceLimit => (&[EXTERN_REF, I32], &[F64]),
            Self::ChoiceLabel => (&[EXTERN_REF, I32, ARRAY_REF], &[ARRAY_REF]),
            Self::ChoiceEqual => (&[EXTERN_REF, EXTERN_REF], &[I32]),
            Self::ChoiceHash => (&[EXTERN_REF], &[I32]),
            Self::ChoiceCompile => (&[ARRAY_REF, I32], &[EXTERN, NULLABLE_ARRAY]),
            Self::ChoiceRender => (&[EXTERN_REF, ARRAY_REF, F64], &[NULLABLE_ARRAY]),
            Self::ChoiceParse => (&[EXTERN_REF, ARRAY_REF, I32], &[F64, I32]),
            Self::ChoicePattern => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::FormatRuns => (&[], &[EXTERN_REF]),
            Self::FormatArgument => (&[EXTERN_REF, I32, I32, I32], &[]),
            Self::FormatRange => (&[EXTERN_REF, I32, I32, I64], &[I32, I32, I64, I32]),
            Self::MessageRenderAttributed => (&[EXTERN_REF, ARRAY_REF, I32, I32, I64, NULLABLE_STRUCT, I32, EXTERN_REF, I32], &[NULLABLE_ARRAY]),
            Self::FormatMerge => (&[EXTERN_REF, EXTERN_REF, I32], &[]),
            Self::DecimalFields => (&[EXTERN_REF, EXTERN_REF, ARRAY_REF, EXTERN, I64, I32, I32, EXTERN], &[NULLABLE_ARRAY, I32, I32]),
            Self::DateFields => (&[EXTERN_REF, ARRAY_REF, I64, I32, EXTERN_REF, EXTERN], &[ARRAY_REF, I32, I32]),
            Self::MessageStep => (&[EXTERN_REF, ARRAY_REF, I32], &[I32, I32, NULLABLE_ARRAY]),
            Self::MessagePattern => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::ListCustom => (&[ARRAY_REF], &[EXTERN]),
            Self::ListCreate => (&[STRUCT_REF, I32, I32], &[EXTERN_REF]),
            Self::ListPattern => (&[EXTERN_REF, ARRAY_REF, I32], &[ARRAY_REF]),
            Self::MessageList => (&[EXTERN_REF, ARRAY_REF, I32, I32], &[ARRAY_REF]),
            Self::MessageTemporal => (
                &[EXTERN_REF, ARRAY_REF, I32, I64, I32, I32, NULLABLE_ARRAY, I32],
                &[ARRAY_REF, I32],
            ),
            Self::MessageRender => (
                &[EXTERN_REF, ARRAY_REF, I32, I32, I64, NULLABLE_STRUCT, I32],
                &[NULLABLE_ARRAY],
            ),
            Self::MessageParseRange => (
                &[
                    EXTERN_REF,
                    NULLABLE_ARRAY,
                    I32,
                    STRUCT_REF,
                    ARRAY_REF,
                    STRUCT_REF,
                    STRUCT_REF,
                    STRUCT_REF,
                    ARRAY_REF,
                    NULLABLE_STRUCT,
                    I32,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    I32,
                ],
                &[NULLABLE_ARRAY, I32, I32, I32],
            ),
            Self::MessageParse => (
                &[
                    EXTERN_REF,
                    NULLABLE_ARRAY,
                    I32,
                    STRUCT_REF,
                    ARRAY_REF,
                    STRUCT_REF,
                    STRUCT_REF,
                    STRUCT_REF,
                    ARRAY_REF,
                    NULLABLE_STRUCT,
                    I32,
                ],
                &[NULLABLE_ARRAY, I32, I32],
            ),
            Self::ServiceProviderNameError => (&[ARRAY_REF, I32], &[NULLABLE_ARRAY]),
            Self::IdentifierFlags => (&[I32, I32], &[I32]),
            Self::CharacterName => (&[I32, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::CharacterCodePoint | Self::UnicodeBlockName => (&[ARRAY_REF, I32], &[I32]),
            Self::UnicodeScriptName => (&[ARRAY_REF, I32], &[I32]),
            Self::CharacterProperty => (&[I32, I32, I32, I32], &[I32]),
            Self::StrictSin | Self::StrictCos | Self::MathSin | Self::MathCos => (&[F64], &[F64]),
            Self::StrictPow | Self::StrictAtan2 | Self::StrictHypot | Self::MathRemainder
            | Self::MathPow | Self::MathAtan2 | Self::MathHypot => (&[F64, F64], &[F64]),
            Self::MathUnary | Self::StrictUnary | Self::MathScaleDouble => (&[F64, I32], &[F64]),
            Self::MathScaleFloat => (&[F32, I32], &[F32]),
            Self::MathFmaDouble => (&[F64, F64, F64], &[F64]),
            Self::MathFmaFloat => (&[F32, F32, F32], &[F32]),
            Self::FloatRemainder => (&[F32, F32], &[F32]),
            Self::DoubleRemainder => (&[F64, F64], &[F64]),
            Self::RandomInitialSeed => (&[I64], &[I64]),
            Self::RandomGrid => (&[F64, F64, I32, I32], &[I32, I64, I64]),
            Self::RandomSample => (&[I32, I64, I64, F64, I64], &[I32, I64, I64, F64]),
            Self::RandomGaussianScale => (&[F64], &[F64]),
            Self::FormatIntegerRadix => (&[I64, I32, I32, ARRAY_REF], &[ARRAY_REF]),
            Self::SourceNameCheck => (&[ARRAY_REF, I32, I32, I32], &[I32]),
            Self::CompareRuntimeVersions => (&[ARRAY_REF, ARRAY_REF, I32], &[I32]),
            Self::ParseRuntimeVersion => (&[ARRAY_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::ReadModuleDescriptor => (
                &[ARRAY_REF, ARRAY_REF, I32, I32],
                &[EXTERN, I32, I32, ARRAY_REF],
            ),
            Self::ModuleDescriptorText => (&[EXTERN_REF, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::ModuleDescriptorNames => (
                &[EXTERN_REF, I32, ARRAY_REF, STRUCT_REF, ARRAY_REF],
                &[ARRAY_REF],
            ),
            Self::ModuleDescriptorDirectives => (
                &[
                    EXTERN_REF, I32, ARRAY_REF, STRUCT_REF, ARRAY_REF, STRUCT_REF,
                ],
                &[ARRAY_REF],
            ),
            Self::IsModuleVersion => (&[ARRAY_REF], &[I32]),
            Self::CompareModuleVersions => (&[NULLABLE_ARRAY, NULLABLE_ARRAY], &[I32]),
            Self::AccessFlagQuery => (&[I32, I32, I32, I32, I32], &[I32]),
            Self::SystemProperty => (&[ARRAY_REF, I32], &[NULLABLE_ARRAY]),
            Self::StartupProperty => (&[ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::NativeLibrary => (&[ARRAY_REF, I32, I32], &[I32, ARRAY_REF]),
            Self::SystemLineSeparator => (&[ARRAY_REF], &[ARRAY_REF]),
            Self::SetSystemProperty => (&[ARRAY_REF, NULLABLE_ARRAY, I32], &[NULLABLE_ARRAY]),
            Self::SystemPropertiesMap => (&[I32, EQ], &[EQ]),
            Self::SystemPropertiesSnapshot => {
                (&[ARRAY_REF, ARRAY_REF, STRUCT_REF, I32], &[ARRAY_REF])
            }
            Self::SystemEnvironment | Self::SystemEnvironmentPresent => {
                (&[ARRAY_REF], &[NULLABLE_ARRAY])
            }
            Self::SystemEnvironmentSnapshot => (&[ARRAY_REF, ARRAY_REF, STRUCT_REF], &[ARRAY_REF]),
            Self::LocaleInitialize => (
                &[
                    STRUCT_REF,
                    STRUCT_REF,
                    ARRAY_REF,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    I32,
                    I32,
                ],
                &[],
            ),
            Self::LocaleText | Self::LocaleLanguageTag => (&[STRUCT_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::LocaleParseLanguageTag => (&[STRUCT_REF, STRUCT_REF, ARRAY_REF, I32], &[]),
            Self::LocaleCaseFold => (&[ARRAY_REF], &[ARRAY_REF, I32]),
            Self::LocaleBuilderNew => (&[], &[EXTERN_REF]),
            Self::LocaleBuilderUpdate => (
                &[EXTERN_REF, I32, I32, NULLABLE_STRUCT, NULLABLE_STRUCT, ARRAY_REF],
                &[NULLABLE_ARRAY, I32],
            ),
            Self::LocaleBuilderBuild => (
                &[EXTERN_REF, STRUCT_REF, STRUCT_REF, ARRAY_REF, I32],
                &[],
            ),
            Self::LocaleExtensionValue => (&[STRUCT_REF, ARRAY_REF, I32], &[NULLABLE_ARRAY, I32]),
            Self::LocaleExtensionKeys => (&[STRUCT_REF], &[I32]),
            Self::LocaleUnicodeNames => (
                &[STRUCT_REF, I32, ARRAY_REF, ARRAY_REF, STRUCT_REF],
                &[ARRAY_REF],
            ),
            Self::LocaleRangeNew => (&[ARRAY_REF, F64, I32], &[ARRAY_REF, I32]),
            Self::LocaleMatch => (
                &[ARRAY_REF, ARRAY_REF, I32, I32, NULLABLE_STRUCT, STRUCT_REF, ARRAY_REF, ARRAY_REF],
                &[ARRAY_REF, NULLABLE_ARRAY],
            ),
            Self::LocaleRangeKeys => (&[ARRAY_REF, ARRAY_REF, ARRAY_REF], &[]),
            Self::LocaleRangeParse => (
                &[ARRAY_REF, STRUCT_REF, STRUCT_REF, ARRAY_REF, I32],
                &[ARRAY_REF, NULLABLE_ARRAY],
            ),
            Self::LocaleIsoCodes => (&[I32, I32, ARRAY_REF, ARRAY_REF, STRUCT_REF], &[ARRAY_REF]),
            Self::LocaleIsoThree => (&[ARRAY_REF, I32, I32], &[NULLABLE_ARRAY]),
            Self::LocaleDisplayNamePart => {
                (&[STRUCT_REF, STRUCT_REF, ARRAY_REF, I32, I32], &[ARRAY_REF])
            }
            Self::CurrencyCodeInfo => (&[ARRAY_REF, I32], &[I32, I32, NULLABLE_ARRAY]),
            Self::CurrencyRegion => (&[STRUCT_REF, ARRAY_REF, I32], &[I32, NULLABLE_ARRAY]),
            Self::LocaleWeek => (&[STRUCT_REF, I32], &[I32, I32]),
            Self::WeekYearDays => (&[I32; 6], &[I64]),
            Self::WeekProviderOp => (&[I32; 9], &[I64, I64, I32]),
            Self::WeekFieldOp => (&[I32, I32, I64, I32, I32, I64], &[I64, I64]),
            Self::CurrencyText => (&[ARRAY_REF, STRUCT_REF, I32, I32], &[ARRAY_REF]),
            Self::CurrencyCodes => (&[ARRAY_REF, I32], &[ARRAY_REF]),
            Self::LocaleHash => (&[STRUCT_REF, I32], &[I32]),
            Self::BundleName => (&[ARRAY_REF, STRUCT_REF], &[ARRAY_REF]),
            Self::AlternateBundleName => (&[ARRAY_REF, ARRAY_REF, STRUCT_REF], &[NULLABLE_ARRAY]),
            Self::BundleCandidates8 | Self::BundleCandidates => (
                &[ARRAY_REF, STRUCT_REF, STRUCT_REF, ARRAY_REF],
                &[ARRAY_REF],
            ),
            Self::InitializePropertyBundle => (&[], &[]),
            Self::StartupSerialFilter => (&[STRUCT_REF, I32], &[NULLABLE_STRUCT, EXTERN]),
            Self::ParseSerialFilter => (&[STRUCT_REF, I32], &[EXTERN, NULLABLE_STRUCT, I32]),
            Self::CheckSerialFilter => (
                &[
                    EXTERN_REF,
                    NULLABLE_STRUCT,
                    NULLABLE_STRUCT,
                    I64,
                    I64,
                    I64,
                    I64,
                ],
                &[I32],
            ),
            Self::PropertyLookup => (&[ARRAY_REF, STRUCT_REF], &[NULLABLE_STRUCT]),
            Self::PackedBundleEntries => {
                (&[ARRAY_REF, ARRAY_REF, STRUCT_REF, ARRAY_REF], &[ARRAY_REF])
            }
            Self::PropertyBundleEntries => (
                &[EXTERN_REF, ARRAY_REF, STRUCT_REF, ARRAY_REF, I32, I32],
                &[I32, NULLABLE_ARRAY],
            ),
            Self::PropertyLoadChunk => (
                &[
                    EXTERN, ARRAY_REF, I32, ARRAY_REF, STRUCT_REF, ARRAY_REF, I32, I32,
                ],
                &[EXTERN_REF, ARRAY_REF, I32],
            ),
            Self::PropertyStoreText => (&[ARRAY_REF, ARRAY_REF, I32, I32], &[ARRAY_REF]),
            Self::PreferencesEpoch => (&[], &[I32]),
            Self::PreferencesRead => (
                &[STRUCT_REF, I32, I32, STRUCT_REF, ARRAY_REF, ARRAY_REF],
                &[ARRAY_REF, I32],
            ),
            Self::PreferencesChange => (&[STRUCT_REF, I32, NULLABLE_STRUCT, NULLABLE_STRUCT], &[I32]),
            Self::RowSetXmlStore => (&[ARRAY_REF, I32, ARRAY_REF, I32], &[NULLABLE_ARRAY]),
            Self::RowSetXmlLoad => (&[EXTERN_REF, I32, ARRAY_REF, STRUCT_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::PreferencesXmlStore => (&[ARRAY_REF, I32, ARRAY_REF], &[ARRAY_REF]),
            Self::PreferencesXmlLoad | Self::PropertyXmlLoad => (
                &[
                    STRUCT_REF,
                    Ref(RefType::FUNCREF),
                    ARRAY_REF,
                    STRUCT_REF,
                    ARRAY_REF,
                    ARRAY_REF,
                    I32,
                ],
                &[ARRAY_REF, EQ, NULLABLE_ARRAY, I32],
            ),
            Self::PropertyXmlStore => (
                &[ARRAY_REF, NULLABLE_ARRAY, NULLABLE_ARRAY, ARRAY_REF, I32],
                &[NULLABLE_ARRAY],
            ),
            Self::PropertyStoreComment => (&[ARRAY_REF], &[ARRAY_REF]),
            Self::SplitString => (
                &[ARRAY_REF, ARRAY_REF, I32, ARRAY_REF, STRUCT_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::CommandLineTokens => (&[ARRAY_REF, ARRAY_REF, STRUCT_REF], &[NULLABLE_ARRAY]),
            Self::ReadCommandArguments => (
                &[ARRAY_REF, I32, ARRAY_REF, STRUCT_REF],
                &[I32, NULLABLE_ARRAY],
            ),
            Self::CommandLineTokenStep => (&[I32, I32], &[I32, I32, I32]),
            Self::JavaCompilerOption => (&[ARRAY_REF, I32], &[I32]),
            Self::RunJavaCompiler => (&[ARRAY_REF, I32, ARRAY_REF], &[I32, NULLABLE_ARRAY]),
            Self::ValidateJavaCompilationTask => (&[ARRAY_REF, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::CompileJavaTask => (
                &[ARRAY_REF, ARRAY_REF, I32, I32, ARRAY_REF],
                &[I32, I64, I64, I64, I64, NULLABLE_ARRAY, EXTERN],
            ),
            Self::CompileJavaTaskWithLocations => (
                &[
                    ARRAY_REF,
                    ARRAY_REF,
                    I32,
                    I32,
                    ARRAY_REF,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                ],
                &[I32, I64, I64, I64, I64, NULLABLE_ARRAY, EXTERN],
            ),
            Self::CompileJavaTaskWithModulePath => (
                &[
                    ARRAY_REF,
                    ARRAY_REF,
                    I32,
                    I32,
                    ARRAY_REF,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                ],
                &[I32, I64, I64, I64, I64, NULLABLE_ARRAY, EXTERN],
            ),
            Self::JavaCompilationOutput => (
                &[EXTERN_REF, I32, ARRAY_REF, ARRAY_REF],
                &[I32, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::ReadJavaCompilerFile => (&[ARRAY_REF, I32, ARRAY_REF], &[I32, NULLABLE_ARRAY]),
            Self::SearchJavaCompilerFiles => (
                &[
                    NULLABLE_ARRAY,
                    ARRAY_REF,
                    NULLABLE_ARRAY,
                    I32,
                    I32,
                    I32,
                    I32,
                    EXTERN_REF,
                ],
                &[I32, NULLABLE_ARRAY, EXTERN],
            ),
            Self::SearchJavaCompilerFilesInModule => (
                &[
                    NULLABLE_ARRAY,
                    ARRAY_REF,
                    NULLABLE_ARRAY,
                    I32,
                    I32,
                    I32,
                    I32,
                    EXTERN_REF,
                    NULLABLE_ARRAY,
                ],
                &[I32, NULLABLE_ARRAY, EXTERN],
            ),
            Self::JavaCompilerFileAt => (
                &[EXTERN_REF, I32, ARRAY_REF],
                &[
                    I32,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    EXTERN,
                ],
            ),
            Self::ReadJavaCompilerArchiveMember => (&[EXTERN_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::InferJavaCompilerBinaryName => (
                &[NULLABLE_ARRAY, ARRAY_REF, NULLABLE_ARRAY],
                &[NULLABLE_ARRAY],
            ),
            Self::NewJavaCompilerArchiveCache => (&[], &[EXTERN_REF]),
            Self::JavaCompilationTaskTarget => (&[ARRAY_REF, I32], &[I32]),
            Self::NewJavaCompilerModuleTable => (&[], &[EXTERN_REF]),
            Self::ResetJavaCompilerModules => (&[EXTERN_REF, ARRAY_REF], &[]),
            Self::ResolveJavaCompilerModules => (
                &[
                    EXTERN_REF,
                    ARRAY_REF,
                    I32,
                    NULLABLE_ARRAY,
                    I32,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    I32,
                    ARRAY_REF,
                    STRUCT_REF,
                    STRUCT_REF,
                ],
                &[I32, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::Utf8DecoderNew => (&[], &[EXTERN_REF]),
            Self::Utf8DecoderPush => (&[EXTERN_REF, ARRAY_REF, I32], &[]),
            Self::Utf8DecoderRead => (&[EXTERN_REF], &[I32]),
            Self::TextDecoderNew => (&[NULLABLE_ARRAY], &[EXTERN_REF]),
            Self::CharsetKindFor => (&[ARRAY_REF, I32], &[I32]),
            Self::TextEncodeFor => (&[ARRAY_REF, NULLABLE_ARRAY, ARRAY_REF, I32], &[NULLABLE_ARRAY]),
            Self::StreamWriterFor => (&[NULLABLE_ARRAY, I32, I32], &[EXTERN]),
            Self::CharsetContains => (&[ARRAY_REF, NULLABLE_ARRAY, I32, I32], &[I32]),
            Self::CharsetEntry => (&[ARRAY_REF, I32, I32], &[NULLABLE_ARRAY, I32, I32, I32]),
            Self::CharsetAliases => (&[ARRAY_REF, I32, ARRAY_REF, STRUCT_REF], &[ARRAY_REF]),
            Self::CharsetDecoderKind => (&[ARRAY_REF], &[I32]),
            Self::CharsetEncoderStep => (
                &[ARRAY_REF, I32, I32, I32, I32, I32, ARRAY_REF, I32, I32],
                &[ARRAY_REF, I32, I32, I32, I32],
            ),
            Self::CharsetEncoderLegalReplacement => (&[I32, ARRAY_REF], &[I32]),
            Self::CharsetEncoderCanEncode => (&[I32, ARRAY_REF, I32, I32], &[I32]),
            Self::CharsetDecoderDecode => (
                &[ARRAY_REF, I32, I32, I32, ARRAY_REF, I32, I32],
                &[NULLABLE_ARRAY, I32, I32, I32],
            ),
            Self::CharsetDecoderStep => (
                &[ARRAY_REF, I32, I32, I32, I32, I32, ARRAY_REF, I32, I32],
                &[NULLABLE_ARRAY, I32, I32, I32, I32],
            ),
            Self::InputReaderOpen => (&[NULLABLE_ARRAY, ARRAY_REF], &[EXTERN, NULLABLE_ARRAY]),
            Self::InputReaderPrepare => (&[EXTERN_REF, ARRAY_REF], &[I32]),
            Self::InputReaderFeed => (&[EXTERN_REF, ARRAY_REF, I32], &[]),
            Self::InputReaderRead => (
                &[EXTERN_REF, ARRAY_REF, I32, I32, I32, I32, NULLABLE_ARRAY, I32],
                &[I32, I32],
            ),
            Self::InputReaderBuffered => (&[EXTERN_REF], &[I32]),
            Self::StreamTokenizerNew => (&[], &[EXTERN_REF]),
            Self::StreamTokenizerSet => (&[EXTERN_REF, I32, I32, I32], &[]),
            Self::StreamTokenizerNext => (
                &[EXTERN_REF, I32, I32, I32, ARRAY_REF],
                &[I32, I32, F64, NULLABLE_ARRAY],
            ),
            Self::StreamTokenizerInfo => (&[EXTERN_REF, I32], &[I32, I32]),
            Self::JstlUrl => (
                &[NULLABLE_ARRAY, NULLABLE_ARRAY, NULLABLE_ARRAY, I32],
                &[I32, NULLABLE_ARRAY],
            ),
            Self::FormUrlDecode | Self::FormUrlEncode => (
                &[NULLABLE_ARRAY, NULLABLE_ARRAY, I32, I32, ARRAY_REF],
                &[I32, NULLABLE_ARRAY],
            ),
            Self::TextDecoderLine => (&[EXTERN_REF, ARRAY_REF], &[I32, NULLABLE_ARRAY]),
            Self::TextDecoderDiscardLine => (&[EXTERN_REF], &[]),
            Self::FilePathText => (&[ARRAY_REF, NULLABLE_ARRAY, I32], &[NULLABLE_ARRAY]),
            Self::CompareFilePaths => (&[ARRAY_REF, ARRAY_REF], &[I32]),
            Self::CredentialPermissionOpen => (&[ARRAY_REF], &[EXTERN, I32]),
            Self::CredentialPermissionPart => (&[EXTERN_REF, I32, ARRAY_REF], &[ARRAY_REF]),
            Self::CredentialPermissionImplies => (&[EXTERN_REF, EXTERN_REF, I32], &[I32]),
            Self::DocFlavorText => (&[ARRAY_REF, ARRAY_REF, I32], &[NULLABLE_ARRAY]),
            Self::JndiLdap => (&[EXTERN, EXTERN, I32, I32, ARRAY_REF, ARRAY_REF, ARRAY_REF], &[EXTERN, I32, ARRAY_REF]),
            Self::IppPrinter => (&[ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::IppSubmit => (&[ARRAY_REF,ARRAY_REF,ARRAY_REF,I32], &[I32]),
            Self::MidiHeader => (&[ARRAY_REF], &[I32,I32,I32,I32,I32]),
            Self::MidiTrack => (&[ARRAY_REF,I32], &[I32,I32]),
            Self::MidiPacket => (&[ARRAY_REF,I32,I32,I32], &[I32,I32,I32,I32,NULLABLE_ARRAY]),
            Self::SampledInspect => (&[ARRAY_REF], &[I32,I32,I32,I32,I32,I32,I32,I32]),
            Self::SampledResample => (&[ARRAY_REF,I32,I32,I32,I32,F32,F32,I32,ARRAY_REF,I32,I32], &[I32,F32]),
            Self::SampledConvert => (&[ARRAY_REF,I32,I32,I32,I32,I32,ARRAY_REF,I32,I32], &[I32]),
            Self::SampledEncode => (&[ARRAY_REF,I32,I32,I32,I32,I32,I32], &[NULLABLE_ARRAY]),
            Self::JndiName => (&[EXTERN, EXTERN, I32, I32, ARRAY_REF, ARRAY_REF], &[EXTERN, I32, ARRAY_REF]),
            Self::UrlPermissionOpen => (&[ARRAY_REF, ARRAY_REF], &[EXTERN, ARRAY_REF, ARRAY_REF, I32]),
            Self::SocketPermissionOpen => (&[ARRAY_REF, ARRAY_REF], &[EXTERN, ARRAY_REF, ARRAY_REF, I32]),
            Self::UrlPermissionImplies => (&[EXTERN_REF, EXTERN_REF, I32], &[I32]),
            Self::SocketPermissionImplies => (&[EXTERN_REF, EXTERN_REF, I32], &[I32]),
            Self::PropertyPermissionActions => (&[ARRAY_REF], &[I32]),
            Self::FilePermissionActions => (&[ARRAY_REF, I32], &[I32]),
            Self::FilePermissionPath => (&[ARRAY_REF, I32], &[I32, I32, ARRAY_REF]),
            Self::FilePermissionContains => (&[ARRAY_REF, I32, ARRAY_REF, I32], &[I32]),
            Self::FileAttribute => (&[ARRAY_REF, I32, I32], &[I64]),
            Self::NioFileTest => (&[ARRAY_REF, I32, I32], &[I32]),
            Self::NioCheckAccess => (&[ARRAY_REF, I32], &[I32]),
            Self::DirectoryCreate => (&[ARRAY_REF, I32], &[I32]),
            Self::PathDelete => (&[ARRAY_REF], &[I32]),
            Self::PathReal => (&[ARRAY_REF, I32, I32], &[I32, ARRAY_REF]),
            Self::FileTimeConvert => (&[I64, I32, I32, I32], &[I64]),
            Self::FileTimeInstant => (&[I64, I32, I32], &[I64, I32]),
            Self::FileTimeCompare => (&[I64, I32, I32, I64, I32, I32], &[I32]),
            Self::FileTimeString => (&[ARRAY_REF, I64, I32, I32, I32], &[ARRAY_REF]),
            Self::FileBasicOpen => (&[ARRAY_REF, I32, I32], &[EXTERN, I32]),
            Self::FileBasicNumber => (&[EXTERN_REF, I32], &[I64]),
            Self::FileBasicPrincipal => (&[EXTERN_REF, ARRAY_REF, I32, I32], &[ARRAY_REF, I32]),
            Self::FileGroupSet => (&[ARRAY_REF, I32, I32], &[I32]),
            Self::FileBasicTime => (&[EXTERN_REF, I32], &[I64, I32, I32]),
            Self::FileBasicSetTimes => (&[ARRAY_REF, I32, I32, I32, I64, I64], &[I32]),
            Self::FileOwnerGet => (&[ARRAY_REF, I32, I32], &[ARRAY_REF, I32, I32]),
            Self::FileOwnerSet => (&[ARRAY_REF, I32, I32], &[I32]),
            Self::FilePrincipalSet => (&[ARRAY_REF, I32, I32, I32], &[I32]),
            Self::FilePrincipalLookup => (&[ARRAY_REF, I32, I32], &[I32, I32]),
            Self::FileStoreOpen => (&[ARRAY_REF, I32], &[EXTERN, I32]),
            Self::FileStoreNext => (&[ARRAY_REF, I32, I32], &[EXTERN, NULLABLE_ARRAY, I32]),
            Self::FileStoreText => (&[EXTERN_REF, ARRAY_REF, I32], &[ARRAY_REF]),
            Self::FileStoreValue => (&[EXTERN_REF, I32], &[I64]),
            Self::FileStoreSpace => (&[EXTERN_REF, I32], &[I64, I32]),
            Self::FileAttributeValue => (&[ARRAY_REF, I32, I32, I32], &[I32]),
            Self::WatchCreate => (&[], &[EXTERN]),
            Self::WatchRegister => (&[EXTERN_REF, ARRAY_REF, I32], &[I32]),
            Self::WatchAction => (&[EXTERN_REF, I32, I32], &[I32]),
            Self::WatchNext => (&[EXTERN_REF, I32, ARRAY_REF], &[I32, I32, NULLABLE_ARRAY]),
            Self::FileUserOpen => (&[ARRAY_REF, ARRAY_REF, I32], &[EXTERN, I32]),
            Self::FileUserNext => (
                &[EXTERN_REF, ARRAY_REF, NULLABLE_ARRAY],
                &[NULLABLE_ARRAY, NULLABLE_ARRAY, I32],
            ),
            Self::FileUserWrite => (&[ARRAY_REF, ARRAY_REF, I32, ARRAY_REF], &[I32]),
            Self::FileUserValue => (
                &[ARRAY_REF, ARRAY_REF, I32, I32, ARRAY_REF],
                &[NULLABLE_ARRAY, I32, I32],
            ),
            Self::NioOutputOpen => (&[ARRAY_REF, I32], &[EXTERN, I32, NULLABLE_ARRAY]),
            Self::NioChannelTransfer => (&[EXTERN_REF, ARRAY_REF, I32, I32, I64, I32], &[I32]),
            Self::NioChannelTransferBuffer => (&[EXTERN_REF, EQ, I32, I32, I64, I32], &[I32]),
            Self::NioChannelTransferRange => (&[EXTERN_REF, EXTERN_REF, I64, I64, I32], &[I64]),
            Self::NioChannelState => (&[EXTERN_REF, I32, I64], &[I64]),
            Self::DatagramOpen => (&[I32], &[I32]),
            Self::DatagramControl => (&[I32, I32, I32, I32], &[I32]),
            Self::DatagramEndpoint => (&[I32, I32, NULLABLE_ARRAY, I32], &[I32]),
            Self::DatagramLocal => (&[I32, ARRAY_REF], &[ARRAY_REF, I32]),
            Self::DatagramTransfer => (&[I32, ARRAY_REF, I32, I32, NULLABLE_ARRAY, I32, I32], &[I32, NULLABLE_ARRAY, I32]),
            Self::NioSocketOpen => (&[], &[I32]),
            Self::NioSocketInherited => (&[], &[I32, I32]),
            Self::NioSocketOpenForOptions => (&[I32], &[I32]),
            Self::NioSocketOption => (&[I32, I32, I32, I32], &[I64]),
            Self::NioSocketOpenFamily => (&[I32], &[I32]),
            Self::NioSocketAddress => (&[I32, I32, NULLABLE_ARRAY, I32], &[I32]),
            Self::NioSocketControl => (&[I32, I32, I32], &[I32]),
            Self::NioSocketTransfer => (&[I32, EQ, I32, I32, I32], &[I32]),
            Self::NioSocketEndpoint | Self::NioSocketPeer => {
                (&[I32, ARRAY_REF], &[I32, NULLABLE_ARRAY])
            }
            Self::NioSelectorReady => (&[I32, I32], &[I32]),
            Self::NioStandardChannel => (&[I32], &[EXTERN_REF]),
            Self::NioChannelEmpty => (&[], &[EXTERN_REF]),
            Self::NioChannelLock => (&[EXTERN_REF, I64, I64, I32], &[I64]),
            Self::NioChannelLockState => (&[EXTERN_REF, I64, I32], &[I32]),
            Self::NioChannelMap => (&[EXTERN_REF, I32, I64, I64], &[EXTERN, I32, I32]),
            Self::NioMappedBits => (&[EXTERN_REF, I32, I32, I32, I32, I64], &[I64, I32]),
            Self::NioMappedCopy => (&[EQ, I32, EQ, I32, I32], &[I32]),
            Self::NioMappedControl => (&[EXTERN_REF, I32, I32, I32], &[I32]),
            Self::NioAsyncFileSubmit => (
                &[EXTERN_REF, ARRAY_REF, I32, I32, I64, I32, I32],
                &[EXTERN_REF],
            ),
            Self::NioAsyncFilePoll => (&[EXTERN_REF, NULLABLE_ARRAY, I32], &[I32, I32]),
            Self::NioAsyncFileSubmitBuffer => {
                (&[EXTERN_REF, EQ, I32, I32, I64, I32, I32], &[EXTERN_REF])
            }
            Self::NioAsyncFilePollBuffer => (&[EXTERN_REF, EQ, I32], &[I32, I32]),
            Self::NioAsyncFileCancel => (&[EXTERN_REF], &[I32]),
            Self::NioAsyncLockSubmit => (&[EXTERN_REF, I64], &[EXTERN_REF]),
            Self::NioOutputWrite => (&[EXTERN_REF, NULLABLE_ARRAY, I32, I32], &[I32]),
            Self::NioOutputClose => (&[EXTERN_REF], &[]),
            Self::FileMutation => (&[ARRAY_REF, NULLABLE_ARRAY, I64, I32, I32], &[I32]),
            Self::RegisterFileDeletion => (&[ARRAY_REF, I32], &[I32]),
            Self::DeleteFilesOnExit => (&[], &[]),
            Self::FileList => (&[ARRAY_REF, I32, ARRAY_REF, STRUCT_REF], &[NULLABLE_ARRAY]),
            Self::NioPathNew => (&[ARRAY_REF, NULLABLE_ARRAY], &[I32, ARRAY_REF]),
            Self::DirectoryOpen => (&[ARRAY_REF], &[EXTERN, I32]),
            Self::DirectoryNext => (&[EXTERN_REF, ARRAY_REF], &[I32, NULLABLE_ARRAY]),
            Self::DirectoryClose => (&[EXTERN_REF], &[]),
            Self::ReadSymbolicLink => (&[ARRAY_REF], &[I32, NULLABLE_ARRAY]),
            Self::PathLink => (&[ARRAY_REF, ARRAY_REF, I32], &[I32, NULLABLE_ARRAY]),
            Self::PathMove | Self::PathCopy => {
                (&[ARRAY_REF, ARRAY_REF, I32], &[I32, I32, NULLABLE_ARRAY])
            }
            Self::NioTemporaryDirectory => (&[ARRAY_REF, I32], &[NULLABLE_ARRAY]),
            Self::NioTemporaryName => (&[ARRAY_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::FileTemporaryCreate => (
                &[ARRAY_REF, ARRAY_REF, ARRAY_REF, I32],
                &[I32, NULLABLE_ARRAY],
            ),
            Self::NioCreateEntry => (&[ARRAY_REF, I32, I32], &[I32]),
            Self::NioPathText => (
                &[ARRAY_REF, NULLABLE_ARRAY, I32, I32, I32],
                &[NULLABLE_ARRAY],
            ),
            Self::NioPathNumber => (&[ARRAY_REF, NULLABLE_ARRAY, I32], &[I32]),
            Self::NioSchemeLowercase => (&[ARRAY_REF], &[ARRAY_REF]),
            Self::NioMatcherCreate => (
                &[ARRAY_REF, I32],
                &[I32, EXTERN, NULLABLE_ARRAY, NULLABLE_ARRAY, I32],
            ),
            Self::NioMatcherMatches => (&[EXTERN_REF, ARRAY_REF], &[I32]),
            Self::UriCheckVersioned => (&[ARRAY_REF, I32], &[I32, NULLABLE_ARRAY]),
            Self::RmiName => (&[ARRAY_REF], &[I32, NULLABLE_ARRAY, NULLABLE_ARRAY]),
            Self::RmiEndpoint => (&[ARRAY_REF], &[I32, I32, NULLABLE_ARRAY, NULLABLE_ARRAY, NULLABLE_ARRAY]),
            Self::RmiLookup => (
                &[ARRAY_REF, I32, EXTERN, ARRAY_REF, ARRAY_REF, STRUCT_REF, ARRAY_REF],
                &[I32, NULLABLE_ARRAY, I32, NULLABLE_ARRAY, NULLABLE_ARRAY, I32],
            ),
            Self::RmiRefParts => (&[ARRAY_REF, ARRAY_REF], &[ARRAY_REF, I32]),
            Self::RmiRefToken => (&[ARRAY_REF, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::RmiDgcRegister => (&[ARRAY_REF], &[EXTERN]),
            Self::RmiDgcTls => (&[ARRAY_REF, EXTERN], &[EXTERN]),
            Self::RmiDgcStream => (&[ARRAY_REF, EXTERN], &[EXTERN]),
            Self::RmiDgcActive => (&[EXTERN], &[I32]),
            Self::RmiInvokeTracked => (&[ARRAY_REF, I64, EXTERN, ARRAY_REF], &[I32, NULLABLE_ARRAY, NULLABLE_ARRAY]),
            Self::RmiDgcAck => (&[ARRAY_REF, EXTERN, ARRAY_REF], &[]),
            Self::RmiRegistryAck => (&[ARRAY_REF, I32, EXTERN, ARRAY_REF], &[]),
            Self::RmiInvoke => (&[ARRAY_REF, I64, EXTERN, ARRAY_REF], &[I32, NULLABLE_ARRAY]),
            Self::RmiRegistryBind => (&[ARRAY_REF, I32, EXTERN, I32, ARRAY_REF], &[I32]),
            Self::RmiChange => (&[I32, ARRAY_REF], &[NULLABLE_ARRAY, NULLABLE_ARRAY, I32, I32]),
            Self::RmiMutate => (&[I32, ARRAY_REF, NULLABLE_ARRAY, I32, I32, I32], &[I32]),
            Self::RmiListenWritable | Self::RmiListen => (&[I32], &[I32]),
            Self::RmiStop => (&[I32], &[]),
            Self::RmiPublish => (&[I32, ARRAY_REF, NULLABLE_ARRAY, I32, I32], &[]),
            Self::RmiRegistryCall => (
                &[ARRAY_REF, I32, EXTERN, I32, ARRAY_REF, NULLABLE_ARRAY, I32],
                &[I32, NULLABLE_ARRAY, I32],
            ),
            Self::RmiRegistryList => (&[ARRAY_REF, I32, EXTERN, ARRAY_REF, STRUCT_REF], &[I32, NULLABLE_ARRAY]),
            Self::UriCheck | Self::UriCheckServer => (&[ARRAY_REF], &[I32, NULLABLE_ARRAY]),
            Self::UriAuthorityParts => (
                &[
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    I32,
                    ARRAY_REF,
                ],
                &[ARRAY_REF, I32, NULLABLE_ARRAY],
            ),
            Self::UriServerParts => (
                &[
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    I32,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    I32,
                    ARRAY_REF,
                ],
                &[ARRAY_REF, I32, NULLABLE_ARRAY],
            ),
            Self::UriSpecificParts => (
                &[
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    I32,
                    ARRAY_REF,
                ],
                &[ARRAY_REF, I32, NULLABLE_ARRAY],
            ),
            Self::UriComponent => (&[ARRAY_REF, I32, I32], &[NULLABLE_ARRAY]),
            Self::UriPort => (&[ARRAY_REF], &[I32]),
            Self::UriValue => (&[ARRAY_REF, NULLABLE_ARRAY], &[I32]),
            Self::UriCompare => (
                &[ARRAY_REF, NULLABLE_ARRAY, ARRAY_REF, NULLABLE_ARRAY, I32],
                &[I32],
            ),
            Self::UriTransform | Self::UriRelativize => (
                &[
                    ARRAY_REF,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    I32,
                    ARRAY_REF,
                ],
                &[I32, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::UriDerivedComponent => (&[ARRAY_REF, I32, I32], &[NULLABLE_ARRAY]),
            Self::UriDerivedPort => (&[ARRAY_REF], &[I32]),
            Self::UriDerivedValue => (
                &[ARRAY_REF, NULLABLE_ARRAY, NULLABLE_ARRAY, NULLABLE_ARRAY],
                &[I32],
            ),
            Self::UriHttpAddress => (&[ARRAY_REF, NULLABLE_ARRAY], &[ARRAY_REF]),
            Self::FileUriPath => (&[ARRAY_REF, I32], &[I32, ARRAY_REF]),
            Self::CaptureStackTrace => (
                &[ARRAY_REF, STRUCT_REF, STRUCT_REF, ARRAY_REF],
                &[ARRAY_REF],
            ),
            Self::HttpMethodError => (&[ARRAY_REF, I32], &[NULLABLE_ARRAY]),
            Self::ValidateHttpUri | Self::ValidateHttpMethod => (&[ARRAY_REF], &[I32]),
            Self::IncludeHttpExceptionDetails => (&[], &[I32]),
            Self::InetAddressReachable => (&[STRUCT_REF, NULLABLE_STRUCT, I32, I32], &[I32]),
            Self::InetAddressCreate => (
                &[I32, NULLABLE_ARRAY, ARRAY_REF],
                &[NULLABLE_ARRAY, I32, I32],
            ),
            Self::InetResolverPolicy => (&[NULLABLE_ARRAY], &[I32]),
            Self::InetResolverLookup => (&[ARRAY_REF, I32], &[EXTERN, I32, I32]),
            Self::InetResolverReverse => (&[ARRAY_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::InetAddressLookupAll => (&[NULLABLE_ARRAY], &[EXTERN, I32, I32]),
            Self::InetAddressLookupEntry => (&[EXTERN_REF, I32, ARRAY_REF], &[ARRAY_REF, I32]),
            Self::InetAddressText => (
                &[ARRAY_REF, NULLABLE_ARRAY, I32, I32, ARRAY_REF],
                &[ARRAY_REF],
            ),
            Self::InetAddressLocalHostName => (&[ARRAY_REF], &[ARRAY_REF]),
            Self::InetAddressReverseName => (&[ARRAY_REF, I32, ARRAY_REF], &[ARRAY_REF]),
            Self::NetworkInterfaceSnapshot => (
                &[
                    I32,
                    I32,
                    NULLABLE_ARRAY,
                    ARRAY_REF,
                    ARRAY_REF,
                    ARRAY_REF,
                    ARRAY_REF,
                    ARRAY_REF,
                    STRUCT_REF,
                    STRUCT_REF,
                    STRUCT_REF,
                    STRUCT_REF,
                    STRUCT_REF,
                ],
                &[NULLABLE_ARRAY],
            ),
            Self::NetworkInterfaceProperty => {
                (&[ARRAY_REF, I32, I32, ARRAY_REF], &[I32, NULLABLE_ARRAY])
            }
            Self::HttpDefaultProxy => (&[ARRAY_REF, I32], &[I32, I32, NULLABLE_ARRAY]),
            Self::AddHttpHeader => (&[ARRAY_REF, ARRAY_REF, ARRAY_REF, I32], &[NULLABLE_ARRAY]),
            Self::InitializeHttpHeaders => (&[], &[]),
            Self::WriteHttpRequestHeader => (
                &[ARRAY_REF, ARRAY_REF, ARRAY_REF, I32],
                &[NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::HttpCookieOperation => (
                &[I32, NULLABLE_STRUCT, NULLABLE_STRUCT, NULLABLE_ARRAY],
                &[I32, NULLABLE_ARRAY, NULLABLE_STRUCT],
            ),
            Self::NewHttpCookieStore => (&[], &[EXTERN_REF]),
            Self::HttpCookieStoreOperation => (
                &[
                    I32,
                    EXTERN,
                    NULLABLE_STRUCT,
                    NULLABLE_STRUCT,
                    NULLABLE_ARRAY,
                    NULLABLE_STRUCT,
                ],
                &[I32, NULLABLE_ARRAY],
            ),
            Self::EncodeUtf8 => (&[ARRAY_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::SendHttp => (
                &[
                    ARRAY_REF,
                    ARRAY_REF,
                    ARRAY_REF,
                    NULLABLE_ARRAY,
                    I32,
                    I32,
                    I32,
                    I64,
                    I64,
                    ARRAY_REF,
                ],
                &[I32, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::SendHttpWithPolicy => (
                &[STRUCT_REF, STRUCT_REF, I32, I64, I64, I32, ARRAY_REF],
                &[I32, NULLABLE_STRUCT],
            ),
            Self::SendHttpWithClient => (
                &[
                    STRUCT_REF, STRUCT_REF, I32, I64, I64, I32, ARRAY_REF, STRUCT_REF,
                ],
                &[I32, NULLABLE_STRUCT],
            ),
            Self::ReadHttpBody => (&[EXTERN, NULLABLE_ARRAY, I32, I32, I32], &[I32]),
            Self::ReadHttpBodyArray => (&[EXTERN, ARRAY_REF, I32], &[I32, NULLABLE_ARRAY]),
            Self::SkipHttpBody => (&[EXTERN, I64], &[I64]),
            Self::HttpBodyControl => (&[EXTERN, I32], &[I32]),
            Self::HttpBodyFailure => (&[EXTERN], &[EQ]),
            Self::HttpFlowSignal => (&[EXTERN, I32, Ref(RefType::EQREF)], &[]),
            Self::HttpFlowBytes => (&[EXTERN, ARRAY_REF, I32, I32], &[]),
            Self::HttpFlowBuffer => (&[EXTERN, EQ, I32, I32], &[I32]),
            Self::SubscribeHttpResponse => {
                (&[EXTERN, Ref(RefType::EQREF), STRUCT_REF, ARRAY_REF], &[])
            }
            Self::RequestHttpResponse => (&[EXTERN, I64], &[]),
            Self::CancelHttpResponse => (&[EXTERN], &[]),
            Self::SubscribeManagedHttpResponse => (
                &[
                    EXTERN,
                    Ref(RefType::EQREF),
                    STRUCT_REF,
                    ARRAY_REF,
                    STRUCT_REF,
                ],
                &[Ref(RefType::EQREF)],
            ),
            Self::AbortHttpResponse => (&[EXTERN], &[]),
            Self::StartHttp => (&[STRUCT_REF, STRUCT_REF, I32, I64, I64, I32], &[EXTERN_REF]),
            Self::PrepareHttp => (
                &[STRUCT_REF, STRUCT_REF, I32, I64, I64, I32, I32],
                &[EXTERN_REF],
            ),
            Self::PrepareHttpPush => (
                &[
                    STRUCT_REF, STRUCT_REF, I32, I64, I64, I32, I32, EQ, STRUCT_REF,
                ],
                &[EXTERN_REF],
            ),
            Self::AcceptHttpPush => (&[EXTERN_REF, I32], &[EXTERN]),
            Self::ActivateHttp => (&[EXTERN_REF], &[]),
            Self::PollHttp => (
                &[
                    EXTERN,
                    NULLABLE_STRUCT,
                    NULLABLE_STRUCT,
                    NULLABLE_ARRAY,
                    I64,
                ],
                &[I32, NULLABLE_STRUCT],
            ),
            Self::StartWebSocket => (
                &[ARRAY_REF, ARRAY_REF, ARRAY_REF, I64, I32, I32],
                &[EXTERN_REF],
            ),
            Self::PollWebSocket => (
                &[EXTERN_REF, ARRAY_REF, ARRAY_REF],
                &[
                    I32,
                    I32,
                    EXTERN,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                ],
            ),
            Self::StartWebSocketWithCookies => (
                &[
                    ARRAY_REF, ARRAY_REF, ARRAY_REF, I64, I64, I32, I32, STRUCT_REF, ARRAY_REF,
                ],
                &[EXTERN_REF],
            ),
            Self::StartWebSocketWithClient => (
                &[
                    ARRAY_REF, ARRAY_REF, ARRAY_REF, I64, I64, I32, I32, STRUCT_REF,
                ],
                &[EXTERN_REF],
            ),
            Self::PollWebSocketWithClient => (
                &[EXTERN_REF, ARRAY_REF, ARRAY_REF, STRUCT_REF, STRUCT_REF],
                &[
                    I32,
                    I32,
                    EXTERN,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_STRUCT,
                ],
            ),
            Self::CancelWebSocket | Self::AbortWebSocket => (&[EXTERN_REF], &[]),
            Self::StopWebSocketOpening => (&[EXTERN_REF, I32], &[I32]),
            Self::ActivateWebSocketFrames => (&[EXTERN_REF, STRUCT_REF, ARRAY_REF, ARRAY_REF], &[]),
            Self::RequestWebSocketFrames => (&[EXTERN_REF, I64], &[]),
            Self::WebSocketFrameState => (&[EXTERN_REF, I32], &[I32]),
            Self::StartWebSocketWrite => (&[EXTERN_REF, ARRAY_REF, I32, I32], &[EXTERN_REF]),
            Self::PollWebSocketWrite => (&[EXTERN_REF, ARRAY_REF], &[I32, NULLABLE_ARRAY]),
            Self::ReplyWebSocketClose => (&[EXTERN_REF, I32], &[]),
            Self::ReleaseHttp => (&[EXTERN, I32], &[]),
            Self::InterruptHttp => (&[EXTERN], &[]),
            Self::HttpReceiving | Self::HttpTaskAborted => (&[EXTERN], &[I32]),
            Self::HttpClientTasks => (&[STRUCT_REF, I32, I64], &[I32]),
            Self::FutureSchedule => (&[STRUCT_REF, Ref(RefType::EQREF), I64, I32], &[]),
            Self::FutureDrive => (&[STRUCT_REF, I64], &[]),
            Self::FutureHttpExecutor => (&[STRUCT_REF], &[Ref(RefType::EQREF)]),
            Self::FutureAttach
            | Self::FutureResume
            | Self::FutureNotify
            | Self::FutureCancelSource => (&[STRUCT_REF], &[]),
            Self::FutureWatch => (&[STRUCT_REF, EXTERN, I32], &[]),
            Self::FutureEvents => (&[I64], &[I32]),
            Self::FirstHttpHeader => (&[ARRAY_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::IntSetScan => (&[ARRAY_REF, I32], &[I32]),
            Self::MaxIntFrequency => (&[ARRAY_REF], &[I32]),
            Self::SortLongArray => (&[ARRAY_REF], &[]),
            Self::SortPrimitiveArray | Self::ParallelSortPrimitiveArray => (&[ARRAY_REF, I32, I32, I32], &[]),
            Self::EncodeObjectArrayBlock | Self::DecodeObjectArrayBlock => {
                (&[ARRAY_REF, I32, I32, ARRAY_REF], &[])
            }
            Self::HttpHeaderFirstValue => (&[ARRAY_REF, ARRAY_REF, I32], &[NULLABLE_ARRAY]),
            Self::HttpHeaderCanonicalName => (&[ARRAY_REF, ARRAY_REF, I32], &[NULLABLE_ARRAY]),
            Self::HttpHeaderValues => (&[ARRAY_REF, ARRAY_REF, STRUCT_REF, I32], &[ARRAY_REF]),
            Self::HttpHeaderEntries => (
                &[ARRAY_REF, ARRAY_REF, ARRAY_REF, STRUCT_REF, STRUCT_REF, I32],
                &[ARRAY_REF],
            ),
            Self::HttpHeadersEqual => (&[ARRAY_REF, ARRAY_REF, I32], &[I32]),
            Self::HttpHeadersHash => (&[ARRAY_REF, I32], &[I32]),
            Self::HttpHeadersText => (&[ARRAY_REF, ARRAY_REF, I32], &[ARRAY_REF]),
            Self::NewHttpHeaders => (&[I32], &[EXTERN_REF]),
            Self::AddHttpHeaderValues => (&[EXTERN_REF, ARRAY_REF, ARRAY_REF], &[I32]),
            Self::FinishHttpHeaders => (&[EXTERN_REF, ARRAY_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::CheckHttpDownloadDirectory => (&[ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::HttpDownloadFilename => (
                &[ARRAY_REF, ARRAY_REF, I32, I32],
                &[NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::HttpFileLength => (&[ARRAY_REF], &[I64]),
            Self::HttpBufferSize => (&[I32], &[I32]),
            Self::ReadHttpFileInto => (&[EXTERN_REF, ARRAY_REF], &[I32, I32]),
            Self::OpenHttpFile => (&[ARRAY_REF], &[EXTERN_REF, I32]),
            Self::RequestHttpFile => (&[EXTERN_REF, I64, I32], &[I32]),
            Self::ReadHttpFile => (&[EXTERN_REF, ARRAY_REF], &[I32, NULLABLE_ARRAY]),
            Self::CloseHttpFile => (&[EXTERN_REF], &[]),
            Self::HttpResponseCharset => (&[NULLABLE_ARRAY, ARRAY_REF], &[ARRAY_REF]),
            Self::HttpResponseCharsetForRelease => {
                (&[NULLABLE_ARRAY, ARRAY_REF, I32], &[ARRAY_REF])
            }
            Self::TextCharsetName => (&[ARRAY_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::JavaCharsetName => (&[ARRAY_REF, I32], &[NULLABLE_ARRAY]),
            Self::ConfigureConsole => (&[I32], &[]),
            Self::ConsoleCharset => (&[I32, ARRAY_REF], &[ARRAY_REF]),
            Self::ProcessCharset | Self::TextDefaultCharset => (&[ARRAY_REF], &[ARRAY_REF]),
            Self::TextDecodeKnown => (&[ARRAY_REF, I32, I32, I32, ARRAY_REF], &[ARRAY_REF]),
            Self::TextDecode => (
                &[ARRAY_REF, I32, I32, NULLABLE_ARRAY, ARRAY_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::TextEncode => (&[ARRAY_REF, NULLABLE_ARRAY, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::TextEncodeKnown => (&[ARRAY_REF, I32, ARRAY_REF], &[ARRAY_REF]),
            Self::StringIndent => (&[ARRAY_REF, I32, I32], &[NULLABLE_ARRAY]),
            Self::BidiCreate => (&[ARRAY_REF, I32, NULLABLE_ARRAY, I32, I32, I32], &[EXTERN]),
            Self::BidiLine => (&[EXTERN_REF, I32, I32], &[EXTERN]),
            Self::BidiQuery => (&[EXTERN_REF, I32, I32], &[I32]),
            Self::BidiText => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::BidiRequires => (&[ARRAY_REF, I32, I32], &[I32]),
            Self::BidiReorder => (&[ARRAY_REF, I32, ARRAY_REF, I32, I32], &[I32]),
            Self::Idn => (&[ARRAY_REF, I32, I32], &[NULLABLE_ARRAY]),
            Self::NormalizeString => (&[ARRAY_REF, I32, I32, I32], &[NULLABLE_ARRAY]),
            Self::StringEscapes => (&[ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::StringTranslateEscapes => (&[ARRAY_REF], &[I32, ARRAY_REF]),
            Self::StringJavaLiteral => (&[ARRAY_REF], &[ARRAY_REF]),
            Self::StringLines => (&[ARRAY_REF, ARRAY_REF, STRUCT_REF], &[ARRAY_REF]),
            Self::StringOffset => (&[ARRAY_REF, I32, I32], &[I32]),
            Self::StringIntern => (&[STRUCT_REF, ARRAY_REF], &[STRUCT_REF]),
            Self::SystemInputRead => (&[NULLABLE_ARRAY, I32, I32], &[I32]),
            Self::SystemOutputClose => (&[I32], &[]),
            Self::SystemInputClose => (&[], &[]),
            Self::StreamWriterOpen | Self::StreamWriterOpenStrict => (&[NULLABLE_ARRAY], &[EXTERN]),
            Self::StreamWriterEncoding => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::StreamWriterEncode => (
                &[
                    EXTERN_REF,
                    NULLABLE_ARRAY,
                    I32,
                    I32,
                    I32,
                    ARRAY_REF,
                    ARRAY_REF,
                ],
                &[ARRAY_REF],
            ),
            Self::StreamWriterEncodeChecked => (
                &[
                    EXTERN_REF,
                    NULLABLE_ARRAY,
                    I32,
                    I32,
                    I32,
                    ARRAY_REF,
                    ARRAY_REF,
                ],
                &[ARRAY_REF, I32],
            ),
            Self::StreamBufferWrite => (&[EXTERN_REF, NULLABLE_ARRAY, I32, I32], &[]),
            Self::StreamBufferLength => (&[EXTERN_REF], &[I32]),
            Self::StreamBufferClear => (&[EXTERN_REF], &[]),
            Self::StreamBufferBytes => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::StreamBufferText => (&[EXTERN_REF, NULLABLE_ARRAY, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::XmlFilterOmit => (&[EXTERN_REF, EXTERN_REF], &[]),
            Self::XmlStylesheetInstance => (&[EXTERN_REF], &[EXTERN_REF]),
            Self::XmlStylesheetPrepare => (&[EXTERN_REF, NULLABLE_ARRAY, NULLABLE_ARRAY], &[EXTERN, EXTERN]),
            Self::XmlStylesheetRequest => (&[EXTERN_REF, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::XmlStylesheetSupply => (&[EXTERN_REF, EXTERN_REF, NULLABLE_ARRAY], &[I32]),
            Self::XmlStylesheetFinish => (&[EXTERN_REF], &[EXTERN]),
            Self::XmlStylesheetCompile => (&[EXTERN_REF], &[EXTERN]),
            Self::XmlStylesheetApply => (&[EXTERN_REF, EXTERN_REF], &[EXTERN]),
            Self::XmlStylesheetEvaluate => (&[EXTERN_REF, EXTERN_REF, STRUCT_REF, I32, EXTERN], &[EXTERN, EXTERN, I32]),
            Self::XmlStylesheetApplyLocalized => {
                (&[EXTERN_REF, EXTERN_REF, STRUCT_REF, I32], &[EXTERN])
            }
            Self::XmlStylesheetOptions => (&[EXTERN, I32], &[EXTERN_REF]),
            Self::XmlStylesheetOutputMask => (&[EXTERN], &[I32]),
            Self::XmlStylesheetParameter => (&[EXTERN_REF, ARRAY_REF, I32, NULLABLE_ARRAY, F64], &[]),
            Self::XmlStylesheetClear => (&[EXTERN], &[]),
            Self::XmlOptionsNew => (&[], &[EXTERN_REF]),
            Self::XmlOptionsSet => (&[EXTERN_REF, ARRAY_REF, ARRAY_REF], &[I32]),
            Self::XmlOptionsGet => (&[EXTERN_REF, ARRAY_REF, ARRAY_REF], &[I32, NULLABLE_ARRAY]),
            Self::XmlSchemaStep => (&[EXTERN_REF, EXTERN_REF, I32], &[EXTERN, I32, EXTERN, I32]),
            Self::XmlSchemaFlag => (&[EXTERN_REF, I32, I32], &[I32]),
            Self::XmlSchemaItem => (&[EXTERN_REF, I32, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::XmlSchemaDerived => (&[EXTERN_REF, I32, NULLABLE_ARRAY, NULLABLE_ARRAY, I32], &[I32]),
            Self::XmlSchemaMark => (&[EXTERN_REF, I32, I32, I32, NULLABLE_ARRAY, NULLABLE_ARRAY], &[]),
            Self::XmlSchemaDiagnosticId => (&[EXTERN_REF, I32, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::XmlSchemaSystemId => (&[ARRAY_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::XmlSchemaText => (&[EXTERN_REF, ARRAY_REF, I32, I32], &[I32]),
            Self::XmlSchemaStage => (&[EXTERN, EXTERN, NULLABLE_ARRAY, I32], &[EXTERN, I32]),
            Self::XmlSchemaRequest => (&[EXTERN_REF, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::XmlSchemaCompile => (&[EXTERN_REF], &[EXTERN]),
            Self::XmlSchemaSources => (&[EXTERN, EXTERN, I32], &[EXTERN]),
            Self::XmlSchemaEvent => (
                &[EXTERN, I32, NULLABLE_ARRAY, NULLABLE_ARRAY, NULLABLE_ARRAY, NULLABLE_ARRAY],
                &[EXTERN],
            ),
            Self::XmlSchemaCheck => (&[EXTERN_REF, EXTERN_REF, I32], &[EXTERN, I32]),
            Self::XmlSchemaLocation => (&[EXTERN_REF, I32, I32], &[I32]),
            Self::XmlSchemaDiagnostic => (&[EXTERN_REF, I32, ARRAY_REF], &[ARRAY_REF]),
            Self::XmlSchemaApply | Self::XmlSchemaValidate => (&[EXTERN_REF, EXTERN_REF], &[I32]),
            Self::XmlDtdIds => (
                &[EXTERN_REF, NULLABLE_ARRAY, NULLABLE_ARRAY, ARRAY_REF],
                &[NULLABLE_ARRAY, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::XmlParseResolver => (
                &[EXTERN_REF, I32, NULLABLE_ARRAY, NULLABLE_ARRAY, EQ, STRUCT_REF,
                  Ref(RefType::FUNCREF), Ref(RefType::FUNCREF), ARRAY_REF, ARRAY_REF],
                &[I32, EXTERN, EQ],
            ),
            Self::XmlParseResolved => (
                &[EXTERN_REF, I32, NULLABLE_ARRAY, NULLABLE_ARRAY, EXTERN_REF, NULLABLE_ARRAY],
                &[I32, EXTERN],
            ),
            Self::XmlParseInput => (
                &[EXTERN_REF, I32, NULLABLE_ARRAY, NULLABLE_ARRAY],
                &[I32, EXTERN],
            ),
            Self::XmlWrite => (&[EXTERN, EXTERN_REF, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::XmlCopy | Self::XmlSchemaCopy => (&[EXTERN, EXTERN, EXTERN], &[I32, EXTERN]),
            Self::XmlMetadataGet => (&[EXTERN_REF, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::XmlMetadataSet => (&[EXTERN_REF, I32, NULLABLE_ARRAY], &[I32]),
            Self::XmlStandalone => (&[EXTERN_REF, I32], &[I32]),
            Self::DocumentBuffer => (&[I32], &[EXTERN_REF]),
            Self::SaxNamespaceNew => (&[], &[EXTERN_REF]),
            Self::SaxNamespaceEdit => (&[EXTERN_REF, I32, NULLABLE_ARRAY, NULLABLE_ARRAY], &[I32]),
            Self::SaxNamespaceQuery => (
                &[EXTERN_REF, I32, NULLABLE_ARRAY, ARRAY_REF, STRUCT_REF, ARRAY_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::SaxParseResolved => (
                &[
                    STRUCT_REF, Ref(RefType::FUNCREF), Ref(RefType::FUNCREF),
                    ARRAY_REF, ARRAY_REF, STRUCT_REF, ARRAY_REF, NULLABLE_ARRAY, I32,
                    EQ, STRUCT_REF, Ref(RefType::FUNCREF), ARRAY_REF, NULLABLE_ARRAY,
                ],
                &[EQ],
            ),
            Self::SaxParse => (
                &[
                    STRUCT_REF,
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                    ARRAY_REF,
                    ARRAY_REF,
                    STRUCT_REF,
                    ARRAY_REF,
                    NULLABLE_ARRAY,
                    I32,
                ],
                &[EQ],
            ),
            Self::StaxOpen => (&[I32, NULLABLE_ARRAY, I32], &[EXTERN_REF]),
            Self::StaxAdvance => (
                &[
                    EXTERN_REF,
                    STRUCT_REF,
                    Ref(RefType::FUNCREF),
                    ARRAY_REF,
                    I32,
                ],
                &[I32, EQ],
            ),
            Self::StaxInt => (&[EXTERN_REF, I32, I32], &[I32]),
            Self::StaxText => (
                &[
                    EXTERN_REF,
                    I32,
                    I32,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    ARRAY_REF,
                ],
                &[I32, NULLABLE_ARRAY],
            ),
            Self::StaxOutput => (&[I32], &[EXTERN_REF]),
            Self::StaxWrite => (
                &[EXTERN_REF, I32, NULLABLE_ARRAY, NULLABLE_ARRAY, NULLABLE_ARRAY, NULLABLE_ARRAY, ARRAY_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::StaxClose => (&[EXTERN_REF], &[]),
            Self::StaxCopyText => (&[EXTERN_REF, ARRAY_REF, I32, I32, I32], &[I32]),
            Self::StaxSnapshot => (&[EXTERN_REF], &[EXTERN_REF]),
            Self::StaxLocation => (&[EXTERN_REF], &[I32, I32, I32]),
            Self::StaxPrefixes => (
                &[EXTERN_REF, ARRAY_REF, ARRAY_REF, STRUCT_REF, ARRAY_REF],
                &[ARRAY_REF],
            ),
            Self::DocumentAppend => (&[EXTERN_REF, ARRAY_REF, I32], &[]),
            Self::InputBufferTake => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::DocumentParse => (&[EXTERN_REF, I32], &[I32, EXTERN]),
            Self::DocumentNode => (&[EXTERN_REF, I32, NULLABLE_ARRAY, I32], &[I32, EXTERN]),
            Self::DocumentText => (
                &[EXTERN_REF, I32, NULLABLE_ARRAY, ARRAY_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::DocumentInt => (&[EXTERN_REF, I32], &[I32]),
            Self::DocumentSerialize => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::DocumentNumber => (&[EXTERN_REF, I32], &[I64, I32]),
            Self::DomRangeCompare => (&[EXTERN_REF, I32, EXTERN_REF, I32], &[I32]),
            Self::DomRangeMutate => (&[EXTERN_REF, I32, EXTERN_REF, EXTERN, I32], &[I32, EXTERN]),
            Self::DomRangeBulk => (&[EXTERN_REF, I32, NULLABLE_ARRAY, I32], &[I32, EXTERN]),
            Self::DomRangeAdjust => (&[EXTERN_REF, EXTERN_REF, I32], &[I32, I32, I32]),
            Self::DomRangeEditTracked => (
                &[EXTERN_REF, I32, EXTERN_REF, I32, I32, EXTERN, I32],
                &[I32, I32, I32, I32, I32, I32, I32, I32, EXTERN],
            ),
            Self::DomRangeEdit => (
                &[EXTERN_REF, I32, EXTERN_REF, I32, I32, EXTERN],
                &[I32, I32, I32, I32, I32, I32, I32, I32],
            ),
            Self::DomIteratorNew => (&[EXTERN_REF], &[EXTERN_REF]),
            Self::DomIteratorPosition => (&[EXTERN_REF], &[I32, I32, I32]),
            Self::DomIteratorAccept => (&[EXTERN_REF, EXTERN_REF, I32], &[]),
            Self::DomRangeText => (&[EXTERN_REF, I32, EXTERN_REF, I32, ARRAY_REF], &[ARRAY_REF]),
            Self::DomFeatures => (&[NULLABLE_ARRAY, NULLABLE_ARRAY, I32], &[I32]),
            Self::DomLsParse => (
                &[EXTERN_REF, STRUCT_REF, Ref(RefType::FUNCREF), Ref(RefType::FUNCREF),
                  ARRAY_REF, NULLABLE_ARRAY, NULLABLE_ARRAY, I32],
                &[I32, I32, EQ],
            ),
            Self::DomNew => (&[], &[EXTERN_REF]),
            Self::DomDocumentType => (
                &[EXTERN_REF, ARRAY_REF, NULLABLE_ARRAY, NULLABLE_ARRAY],
                &[I32, I32],
            ),
            Self::DomCreate => (
                &[EXTERN_REF, I32, NULLABLE_ARRAY, NULLABLE_ARRAY],
                &[I32, I32],
            ),
            Self::DomSelect => (
                &[EXTERN_REF, I32, NULLABLE_ARRAY, NULLABLE_ARRAY, I32],
                &[I32, I32, EXTERN],
            ),
            Self::DomHandle => (&[EXTERN_REF, I32], &[EXTERN_REF]),
            Self::DomCompare => (&[EXTERN_REF, EXTERN_REF, I32], &[I32]),
            Self::DomMutate => (&[EXTERN_REF, I32, EXTERN_REF, EXTERN], &[I32]),
            Self::DomDerived => (&[EXTERN_REF, NULLABLE_ARRAY, NULLABLE_ARRAY, I32], &[I32]),
            Self::DomSet => (
                &[
                    EXTERN_REF,
                    I32,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                ],
                &[I32],
            ),
            Self::DomAttribute => (
                &[EXTERN_REF, I32, EXTERN, NULLABLE_ARRAY, NULLABLE_ARRAY, I32],
                &[I32, I32],
            ),
            Self::DomCopy => (&[EXTERN_REF, EXTERN, I32], &[I32, I32, I32, EXTERN]),
            Self::DomCopyStart => (&[EXTERN_REF, EXTERN, I32], &[I32, I32, I32, EXTERN, EXTERN]),
            Self::DomCopyNext => (&[EXTERN_REF, I32], &[I32, I32, I32, I32]),
            Self::DomAdopt => (&[STRUCT_REF, STRUCT_REF], &[I32]),
            Self::DomText => (
                &[EXTERN_REF, I32, NULLABLE_ARRAY, NULLABLE_ARRAY, ARRAY_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::DomCharacters => (
                &[EXTERN_REF, I32, I32, I32, NULLABLE_ARRAY, ARRAY_REF],
                &[I32, I32, NULLABLE_ARRAY],
            ),
            Self::Base64Encode => (
                &[I32, I32, I32, NULLABLE_ARRAY, ARRAY_REF, NULLABLE_ARRAY],
                &[I32, NULLABLE_ARRAY],
            ),
            Self::Base64Decode => (
                &[I32, I32, ARRAY_REF, NULLABLE_ARRAY, ARRAY_REF],
                &[I32, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::Base64Separator => (&[ARRAY_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::Base64StreamRead => (
                &[
                    STRUCT_REF,
                    NULLABLE_ARRAY,
                    I32,
                    I32,
                    Ref(RefType::FUNCREF),
                    ARRAY_REF,
                ],
                &[I32, NULLABLE_ARRAY],
            ),
            Self::Base64StreamWrite => (
                &[
                    STRUCT_REF,
                    NULLABLE_ARRAY,
                    I32,
                    I32,
                    I32,
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                    ARRAY_REF,
                ],
                &[I32, NULLABLE_ARRAY],
            ),
            Self::BigIntegerRandom => (
                &[EXTERN, NULLABLE_ARRAY, I32, I32, I32, I32],
                &[EXTERN_REF, I32],
            ),
            Self::BigIntegerPrime => (&[EXTERN_REF, I32, I32], &[EXTERN_REF, I32]),
            Self::BigIntegerParse => (&[ARRAY_REF, I32], &[EXTERN]),
            Self::BigIntegerFromLong => (&[I64], &[EXTERN_REF]),
            Self::BigIntegerFromBytes => (&[I32, ARRAY_REF, I32, I32], &[EXTERN]),
            Self::BigIntegerRender => (&[EXTERN_REF, I32, ARRAY_REF], &[ARRAY_REF]),
            Self::BigIntegerToBytes => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::BigIntegerRead => (&[EXTERN_REF, I32, I32], &[I64]),
            Self::BigIntegerUnary => (&[EXTERN_REF, I32, I32], &[EXTERN]),
            Self::BigIntegerBinary => (&[EXTERN_REF, EXTERN_REF, I32], &[EXTERN]),
            Self::BigIntegerPair => (&[EXTERN_REF, EXTERN, I32], &[EXTERN, EXTERN]),
            Self::BigIntegerCompare => (&[EXTERN_REF, EXTERN_REF], &[I32]),
            Self::BigIntegerModPow => (&[EXTERN_REF, EXTERN_REF, EXTERN_REF], &[EXTERN]),
            Self::BigDecimalParse => (&[ARRAY_REF, I32, I32, I32], &[EXTERN, I32, NULLABLE_ARRAY]),
            Self::MathContextParse => (&[ARRAY_REF, I32], &[I32, I32]),
            Self::BigDecimalExactDouble => (&[I64], &[EXTERN, I32]),
            Self::BigDecimalContext => (
                &[EXTERN_REF, I32, EXTERN_REF, I32, I32, I32, I32],
                &[EXTERN, I32, I32],
            ),
            Self::BigDecimalBinary => (
                &[EXTERN_REF, I32, EXTERN_REF, I32, I32],
                &[EXTERN, I32, I32],
            ),
            Self::BigDecimalDivide => (
                &[EXTERN_REF, I32, EXTERN_REF, I32, I32, I32],
                &[EXTERN, I32, I32],
            ),
            Self::BigDecimalUnary => (&[EXTERN_REF, I32, I32, I32], &[EXTERN, I32, I32]),
            Self::BigDecimalRead => (&[EXTERN_REF, I32, I32, I32], &[I32, I64]),
            Self::BigDecimalCompare => (&[EXTERN_REF, I32, EXTERN_REF, I32], &[I32]),
            Self::BigDecimalRender => (&[EXTERN_REF, I32, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::CrlRead => (&[EXTERN_REF], &[EXTERN]),
            Self::CrlEncode => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::CrlRevoked => (&[EXTERN_REF, EXTERN_REF], &[I32]),
            Self::CrlIssuer => (&[EXTERN_REF], &[EXTERN_REF]),
            Self::X500Aliases => (&[EXTERN, ARRAY_REF, ARRAY_REF], &[EXTERN_REF]),
            Self::X500ParseMapped => (&[ARRAY_REF, EXTERN], &[EXTERN]),
            Self::X500NameMapped => (&[EXTERN_REF, NULLABLE_ARRAY, ARRAY_REF, EXTERN], &[NULLABLE_ARRAY]),
            Self::X500Parse => (&[ARRAY_REF], &[EXTERN]),
            Self::XmlDsigKeyName => (&[ARRAY_REF], &[EXTERN_REF]),
            Self::XmlDsigX509Data => (&[ARRAY_REF], &[I32, EXTERN]),
            Self::XmlDsigIssuerSerial => (&[ARRAY_REF, EXTERN_REF], &[EXTERN]),
            Self::XmlDsigKeyItem => (
                &[EXTERN_REF, I32, ARRAY_REF, ARRAY_REF],
                &[I32, EXTERN, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::XmlDsigReadKeyInfo => (&[EXTERN_REF], &[EXTERN]),
            Self::CertificateSerial => (&[EXTERN_REF], &[EXTERN_REF]),
            Self::XmlDsigKeyValue => (&[ARRAY_REF], &[EXTERN]),
            Self::XmlDsigKeyInfo => (&[ARRAY_REF, NULLABLE_ARRAY], &[I32, EXTERN]),
            Self::XmlDsigPublicKey => (&[EXTERN_REF], &[EXTERN_REF]),
            Self::XmlDsigAlgorithm => (&[I32, ARRAY_REF], &[I32]),
            Self::XmlDsigReference => (
                &[
                    NULLABLE_ARRAY,
                    ARRAY_REF,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                ],
                &[I32, EXTERN],
            ),
            Self::XmlDsigInfo => (
                &[ARRAY_REF, ARRAY_REF, ARRAY_REF, NULLABLE_ARRAY],
                &[I32, EXTERN],
            ),
            Self::XmlDsigNew => (
                &[EXTERN_REF, NULLABLE_ARRAY, NULLABLE_ARRAY, EXTERN],
                &[EXTERN_REF],
            ),
            Self::XmlDsigRead => (&[EXTERN_REF], &[I32, EXTERN]),
            Self::XmlDsigRun => (
                &[
                    I32,
                    EXTERN_REF,
                    EXTERN_REF,
                    EXTERN,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    EXTERN,
                ],
                &[I32, I32],
            ),
            Self::XmlDsigText => (&[EXTERN_REF, I32, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::XmlDsigValue => (&[EXTERN_REF, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::XmlDsigPart => (&[EXTERN_REF, I32, I32], &[EXTERN]),
            Self::XmlDsigCount => (&[EXTERN_REF, I32], &[I32]),
            Self::XmlDsigId => (
                &[EXTERN, EXTERN_REF, NULLABLE_ARRAY, ARRAY_REF],
                &[I32, EXTERN],
            ),
            Self::SignatureOpen => (&[ARRAY_REF, NULLABLE_ARRAY, I32], &[I32, EXTERN]),
            Self::SignatureInit => (&[EXTERN_REF, I32, EXTERN, NULLABLE_ARRAY], &[I32]),
            Self::SignatureParams => (
                &[EXTERN_REF, ARRAY_REF, ARRAY_REF, ARRAY_REF, I32, I32],
                &[I32],
            ),
            Self::SignatureState => (&[EXTERN_REF], &[I32]),
            Self::SignatureUpdate => (&[EXTERN_REF, NULLABLE_ARRAY, I32, I32], &[I32]),
            Self::SignatureFinish => (
                &[EXTERN_REF, I32, NULLABLE_ARRAY, I32, I32, ARRAY_REF],
                &[I32, I32, NULLABLE_ARRAY],
            ),
            Self::TextLayout => (&[EXTERN_REF, ARRAY_REF, F32, I32], &[EXTERN_REF]),
            Self::TextMeasure => (&[EXTERN_REF, I32], &[F32]),
            Self::TextLevel => (&[EXTERN_REF, I32], &[I32]),
            Self::GraphicsTransform => (&[F64, F64, F64, F64, F64, F64], &[EXTERN, I32, I32]),
            Self::GraphicsClipPath => (
                &[EXTERN, EXTERN_REF, EXTERN, I32, I32, I32],
                &[I32, I32, I32, I32, EXTERN_REF, I32],
            ),
            Self::GraphicsContains => (&[EXTERN_REF, F64, F64], &[I32]),
            Self::GraphicsPath => (
                &[I32, I32, EXTERN, I32, EXTERN_REF, I32, I32, I32],
                &[EXTERN],
            ),
            Self::GraphicsClip => (
                &[EXTERN, EXTERN, I32, I32, I32, I32, I32, I32],
                &[I32, I32, I32, I32, EXTERN_REF, I32],
            ),
            Self::GraphicsPreciseBounds => (&[EXTERN_REF], &[F64, F64, F64, F64]),
            Self::GraphicsPathIterator => (
                &[EXTERN_REF, F64, F64, F64, F64, F64, F64, F64],
                &[EXTERN_REF, I32, I32],
            ),
            Self::GraphicsReadSegment => (
                &[EXTERN_REF, I32],
                &[I32, I32, F64, F64, F64, F64, F64, F64],
            ),
            Self::GraphicsBeginPath => (&[I32, I32], &[EXTERN_REF]),
            Self::GraphicsAddSegment => (&[EXTERN_REF, I32, F64, F64, F64, F64, F64, F64], &[]),
            Self::GraphicsFinishPath => (&[EXTERN_REF], &[I32, I32, I32, I32, EXTERN_REF, I32]),
            Self::GraphicsRectanglePath => (&[F64, F64, F64, F64, I32], &[EXTERN_REF]),
            Self::GraphicsClipBounds => (&[EXTERN_REF, EXTERN, I32, I32], &[I32, I32, I32, I32]),
            Self::GraphicsClipSpan => (&[EXTERN_REF, I32, I32, I32], &[I32, I32]),
            Self::GraphicsBounds => (
                &[EXTERN_REF, I32, I32, I32, I32, I32],
                &[I32, I32, I32, I32],
            ),
            Self::GraphicsPolygon => (
                &[
                    I32, I32, EXTERN, I32, I32, ARRAY_REF, ARRAY_REF, I32, I32, I32,
                ],
                &[EXTERN],
            ),
            Self::GraphicsCurve => (
                &[I32, I32, EXTERN, I32, I32, I32, I32, I32, I32, I32, I32],
                &[EXTERN],
            ),
            Self::GraphicsShape => (&[I32, I32, EXTERN, I32, I32, I32, I32, I32, I32], &[EXTERN]),
            Self::GraphicsGlyphs => (
                &[
                    I32,
                    I32,
                    EXTERN,
                    I32,
                    EXTERN_REF,
                    F32,
                    EXTERN,
                    NULLABLE_ARRAY,
                    F32,
                    F32,
                ],
                &[EXTERN],
            ),
            Self::GraphicsSpan => (&[EXTERN_REF, I32], &[I32, I32, I32, I32, I32]),
            Self::GraphicsImage => (
                &[
                    I32, I32, EXTERN, I32, ARRAY_REF, I32, I32, I32, I32, I32, I32,
                ],
                &[EXTERN],
            ),
            Self::GraphicsImageSpan => (&[EXTERN_REF, I32], &[I32, I32, I32, I32, I32]),
            Self::Affine => (
                &[
                    I32, F64, F64, F64, F64, F64, F64, F64, F64, F64, F64, F64, F64,
                ],
                &[F64, F64, F64, F64, F64, F64, I32],
            ),
            Self::AffineInfo => (&[I32, F64, F64, F64, F64, F64, F64], &[I32]),
            Self::FontRegisterHint => (&[EQ, EQ, I32], &[I32]),
            Self::FontOpen => (&[ARRAY_REF, I32], &[EXTERN]),
            Self::FontLoad => (&[EXTERN_REF, I32], &[EXTERN]),
            Self::FontName => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::FontGlyph => (&[EXTERN_REF, I32], &[I32]),
            Self::FontShape => (
                &[EXTERN_REF, ARRAY_REF, I32, I32, F32, I32, I32],
                &[EXTERN_REF],
            ),
            Self::GlyphInfo => (&[EXTERN_REF, I32, I32], &[I32]),
            Self::GlyphPosition => (&[EXTERN_REF, I32], &[F32, F32]),
            Self::ImageSniff => (&[ARRAY_REF, I32], &[I32]),
            Self::ImageReaderOpen => (&[EXTERN_REF, ARRAY_REF], &[EXTERN, I32, I32]),
            Self::ImageReaderFrame => (&[EXTERN_REF, I32, I32], &[I32]),
            Self::ImageJpegOptions => (
                &[ARRAY_REF, ARRAY_REF, ARRAY_REF, ARRAY_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::ImageReaderRead => (
                &[EXTERN_REF, ARRAY_REF, ARRAY_REF],
                &[ARRAY_REF, I32, I32, I32, I32, I32, NULLABLE_ARRAY],
            ),
            Self::ImageCmyk => (&[I32, I32], &[I32]),
            Self::ImageDecode => (&[EXTERN_REF, I32, ARRAY_REF], &[ARRAY_REF, I32, I32, I32, NULLABLE_ARRAY]),
            Self::ImagePngSamples => (
                &[ARRAY_REF, I32, I32, I32, I32, I32, NULLABLE_ARRAY, ARRAY_REF, NULLABLE_ARRAY],
                &[ARRAY_REF, I32],
            ),
            Self::ImageEncode => (
                &[ARRAY_REF, ARRAY_REF, I32, I32, I32, I32, NULLABLE_ARRAY, ARRAY_REF, NULLABLE_ARRAY],
                &[ARRAY_REF, I32],
            ),
            Self::CatalogOpen => (&[ARRAY_REF, ARRAY_REF, I32], &[EXTERN]),
            Self::CatalogQuery => (&[EXTERN_REF, I32, ARRAY_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::XmlDatatype => (&[ARRAY_REF, I32, ARRAY_REF, ARRAY_REF, I64], &[NULLABLE_ARRAY, I32]),
            Self::GssOid => (&[I32, ARRAY_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::XPathCompile => (&[ARRAY_REF, I32, I32], &[EXTERN]),
            Self::XPathEvaluate => (&[EXTERN_REF, EXTERN, ARRAY_REF, I32], &[EXTERN, NULLABLE_ARRAY, F64, I32]),
            Self::SaslExchange => (&[I32, ARRAY_REF, NULLABLE_ARRAY, NULLABLE_ARRAY, NULLABLE_ARRAY, NULLABLE_ARRAY, NULLABLE_ARRAY], &[NULLABLE_ARRAY]),
            Self::XPathFrame => (&[EXTERN_REF], &[EXTERN]),
            Self::XPathBound => (&[EXTERN_REF, EXTERN, ARRAY_REF, I32, EXTERN_REF, STRUCT_REF, Ref(RefType::FUNCREF)], &[EXTERN, NULLABLE_ARRAY, F64, I32]),
            Self::XPathArgument => (&[EXTERN_REF, ARRAY_REF, I32], &[EXTERN, NULLABLE_ARRAY, F64, I32, Ref(RefType::EQREF)]),
            Self::XPathReturn => (&[EXTERN_REF, I32, NULLABLE_ARRAY, F64, EXTERN, Ref(RefType::EQREF)], &[]),
            Self::XPathNamespace => (&[EXTERN_REF, ARRAY_REF, NULLABLE_ARRAY], &[NULLABLE_ARRAY]),
            Self::KerberosText => (&[I32, ARRAY_REF, ARRAY_REF, I32], &[NULLABLE_ARRAY]),
            Self::KerberosDerive => (&[ARRAY_REF, ARRAY_REF, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::KerberosTab => (
                &[ARRAY_REF, NULLABLE_STRUCT, ARRAY_REF, STRUCT_REF, ARRAY_REF, I32],
                &[ARRAY_REF, I32],
            ),
            Self::SecurityKeyKind => (&[EXTERN_REF, I32], &[I32]),
            Self::SecurityKeyBytes => (&[EXTERN_REF, I32, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::SecurityKeyComponent => (&[EXTERN_REF, I32, I32], &[EXTERN]),
            Self::DhConfigure => (&[EXTERN, EXTERN, I32], &[EXTERN, I32]),
            Self::DhGenerate => (&[EXTERN_REF, NULLABLE_ARRAY], &[EXTERN, EXTERN, I32]),
            Self::DhLength => (&[EXTERN_REF, I32], &[I32]),
            Self::DhComponent => (&[EXTERN_REF, I32, I32], &[EXTERN_REF]),
            Self::DhImport => (&[I32, EXTERN_REF, EXTERN_REF, EXTERN_REF], &[EXTERN]),
            Self::PbkdfOpen => (&[ARRAY_REF, NULLABLE_ARRAY, I32], &[I32, I32]),
            Self::SecretKeyName => (&[I32, ARRAY_REF], &[ARRAY_REF]),
            Self::PbePassword => (&[ARRAY_REF, ARRAY_REF, I32], &[NULLABLE_ARRAY]),
            Self::DesMaterial => (&[ARRAY_REF, I32, I32, I32], &[NULLABLE_ARRAY, I32]),
            Self::PbeRecover => (&[ARRAY_REF, ARRAY_REF, ARRAY_REF, ARRAY_REF, I32], &[NULLABLE_ARRAY]),
            Self::PbkdfDerive => (
                &[I32, ARRAY_REF, ARRAY_REF, I32, I32, ARRAY_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::AsymmetricOpen => (&[ARRAY_REF, NULLABLE_ARRAY, I32], &[I32, I32]),
            Self::AsymmetricParams => (&[I32, I32, NULLABLE_ARRAY, I32], &[I32]),
            Self::AsymmetricGenerate => (&[I32, I32, I32], &[EXTERN, EXTERN]),
            Self::AsymmetricDecode => (&[I32, I32, ARRAY_REF], &[EXTERN]),
            Self::PublicKeyAlgorithm => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::PublicKeyEncode => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::CertificatePublicKey => (&[EXTERN_REF], &[EXTERN]),
            Self::CertificateCanVerify => (&[EXTERN_REF], &[I32]),
            Self::DigestOpen => (&[I32, ARRAY_REF], &[I32, EXTERN]),
            Self::DigestInit => (&[EXTERN_REF, ARRAY_REF], &[I32]),
            Self::DigestUpdate => (&[EXTERN_REF, NULLABLE_ARRAY, I32, I32], &[I32]),
            Self::DigestFinish => (&[EXTERN_REF, ARRAY_REF], &[I32, NULLABLE_ARRAY]),
            Self::DigestReset | Self::TlsInit | Self::TlsProtocols => (&[EXTERN_REF], &[I32]),
            Self::CipherOpen => (&[ARRAY_REF, NULLABLE_ARRAY], &[I32, EXTERN]),
            Self::CipherInit => (
                &[
                    EXTERN_REF,
                    I32,
                    ARRAY_REF,
                    ARRAY_REF,
                    NULLABLE_ARRAY,
                    I32,
                    I32,
                ],
                &[I32],
            ),
            Self::CipherSize => (&[EXTERN_REF, I32], &[I32, I32]),
            Self::CipherIv => (&[EXTERN_REF, I32, ARRAY_REF], &[I32, I32, NULLABLE_ARRAY]),
            Self::CipherParametersName => (&[ARRAY_REF, NULLABLE_ARRAY], &[I32, I32]),
            Self::CertificatePssSpec => (&[ARRAY_REF, ARRAY_REF], &[ARRAY_REF, ARRAY_REF, I32]),
            Self::CipherParametersDer => (
                &[I32, I32, I32, ARRAY_REF, NULLABLE_ARRAY],
                &[I32, I32, NULLABLE_ARRAY],
            ),
            Self::CipherTransfer => (
                &[
                    EXTERN_REF,
                    I32,
                    NULLABLE_ARRAY,
                    I32,
                    I32,
                    NULLABLE_ARRAY,
                    I32,
                    I32,
                    I32,
                    ARRAY_REF,
                ],
                &[I32, I32, NULLABLE_ARRAY],
            ),
            Self::CryptoRandomBytes => (&[ARRAY_REF], &[I32]),
            Self::SecureRandomSha1 => (&[I32], &[EXTERN_REF]),
            Self::SecureRandomBytes => (&[EXTERN, ARRAY_REF], &[I32]),
            Self::SecureRandomSeed => (&[EXTERN, NULLABLE_ARRAY, I64], &[]),
            Self::TlsOpen => (&[ARRAY_REF], &[I32, EXTERN]),
            Self::TlsOpenWithCipherOrder => (&[ARRAY_REF, I32], &[I32, EXTERN]),
            Self::TlsOpenWithPeerTrust => (&[ARRAY_REF, I32], &[I32, EXTERN]),
            Self::TlsEngine => (&[EXTERN_REF, NULLABLE_ARRAY], &[I32, EXTERN]),
            Self::TlsEngineWithPeer => (&[EXTERN_REF, NULLABLE_ARRAY, I32], &[I32, EXTERN]),
            Self::TlsEngineControl => (&[EXTERN_REF, I32], &[I32]),
            Self::TlsEnginePeerKey => (&[EXTERN_REF], &[EXTERN_REF]),
            Self::TlsEngineTransfer => (
                &[EXTERN_REF, I32, ARRAY_REF, I32, I32, ARRAY_REF, I32, I32],
                &[I32, I32, I32, I32],
            ),
            Self::TlsEngineSession => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF, ARRAY_REF]),
            Self::TlsEngineSessionCertificates | Self::SocketSessionCertificates => {
                (&[EXTERN_REF], &[EXTERN])
            }
            Self::TlsEngineConfigure => (&[EXTERN_REF, I32, I32, NULLABLE_ARRAY], &[I32]),
            Self::TlsEngineParameters | Self::SocketTlsParameters => {
                (&[EXTERN_REF, I32, STRUCT_REF], &[I32])
            }
            Self::TlsEngineDefaultName | Self::SocketDefaultTlsName => {
                (&[EXTERN_REF, STRUCT_REF], &[NULLABLE_STRUCT])
            }
            Self::TlsEngineSniTask | Self::SocketSniTask => (
                &[EXTERN_REF, ARRAY_REF, STRUCT_REF, STRUCT_REF],
                &[EXTERN, NULLABLE_ARRAY],
            ),
            Self::TlsEngineAlpnTask | Self::SocketAlpnTask => (
                &[EXTERN_REF, ARRAY_REF, STRUCT_REF],
                &[EXTERN, NULLABLE_ARRAY],
            ),
            Self::AlpnDecision => (&[EXTERN_REF, NULLABLE_ARRAY, I32], &[]),
            Self::SniDecision => (&[EXTERN_REF, I32], &[]),
            Self::SniRegexCompile => (&[ARRAY_REF], &[EXTERN]),
            Self::SniRegexCompileVersioned => (&[ARRAY_REF, I32], &[EXTERN, NULLABLE_ARRAY, I32]),
            Self::SniRegexMatches => (&[EXTERN_REF, ARRAY_REF], &[I32]),
            Self::TlsEngineOptions => (
                &[
                    EXTERN_REF,
                    I32,
                    I32,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                ],
                &[I32],
            ),
            Self::TlsCipherSuites => (&[EXTERN_REF, I32, ARRAY_REF, STRUCT_REF], &[ARRAY_REF]),
            Self::TlsEngineAlpn => (&[EXTERN_REF, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::KeyStoreOpen | Self::KeyStoreOpenJks => (&[], &[EXTERN_REF]),
            Self::KeyStoreOpenCompatible => (&[I32], &[EXTERN_REF]),
            Self::KeyStoreDomainOpen => (&[], &[EXTERN_REF]),
            Self::KeyStoreDomainPlan => (
                &[ARRAY_REF, ARRAY_REF, I32, ARRAY_REF, ARRAY_REF, STRUCT_REF],
                &[EXTERN, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::KeyStoreDomainMember => (
                &[EXTERN_REF, I32, I32, I32, NULLABLE_ARRAY, ARRAY_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::KeyStoreDomainFinish => (&[EXTERN_REF, EXTERN_REF], &[]),
            Self::KeyStoreLoad => (&[EXTERN_REF, EXTERN, NULLABLE_ARRAY], &[I32]),
            Self::KeyStoreStore => (
                &[EXTERN_REF, NULLABLE_ARRAY, ARRAY_REF],
                &[I32, NULLABLE_ARRAY],
            ),
            Self::KeyStoreSetPrivateKey => (
                &[
                    EXTERN_REF,
                    ARRAY_REF,
                    EXTERN,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                ],
                &[I32],
            ),
            Self::KeyStoreSize => (&[EXTERN_REF], &[I32]),
            Self::KeyStoreAliases => (
                &[EXTERN_REF, ARRAY_REF, ARRAY_REF, STRUCT_REF],
                &[ARRAY_REF],
            ),
            Self::KeyStoreCertificate => (&[EXTERN_REF, ARRAY_REF], &[EXTERN]),
            Self::KeyStoreSetCertificate => (&[EXTERN_REF, ARRAY_REF, EXTERN], &[I32]),
            Self::CertificateRead => (&[EXTERN_REF], &[EXTERN]),
            Self::CertificateBlockStart => (&[], &[EXTERN_REF]),
            Self::CertificateBlockFeed => (&[EXTERN_REF, ARRAY_REF, I32], &[I32]),
            Self::CertificateBlockDecode => (&[EXTERN_REF, I32], &[EXTERN]),
            Self::CertificateBlockPkcs7 | Self::CertificateBlockPkcs7Crls => {
                (&[EXTERN_REF, ARRAY_REF, STRUCT_REF], &[NULLABLE_ARRAY])
            }
            Self::CertificatePathEncode => (&[ARRAY_REF, I32, ARRAY_REF], &[I32, NULLABLE_ARRAY]),
            Self::CertificatePathDecode => {
                (&[EXTERN_REF, I32, ARRAY_REF, STRUCT_REF], &[NULLABLE_ARRAY])
            }
            Self::CertificateEncode => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::CertificateCompare => (&[EXTERN_REF, EXTERN_REF], &[I32]),
            Self::TlsTrustManager => (&[EXTERN], &[EXTERN]),
            Self::TlsTrustIssuers => (&[EXTERN_REF, ARRAY_REF, STRUCT_REF], &[ARRAY_REF]),
            Self::TlsTrustCheck => (&[EXTERN_REF, ARRAY_REF, I32], &[I32]),
            Self::TlsTrustPath => (&[EXTERN_REF, ARRAY_REF, I32, STRUCT_REF], &[ARRAY_REF]),
            Self::TlsTrustPurpose => (&[ARRAY_REF, ARRAY_REF, I32], &[I32]),
            Self::TlsTrustEndpoint => (
                &[ARRAY_REF, ARRAY_REF, NULLABLE_ARRAY, NULLABLE_ARRAY],
                &[I32],
            ),
            Self::TlsInitTrust => (&[EXTERN_REF, EXTERN, I32], &[I32]),
            Self::TrustAlgorithm => (&[I32, ARRAY_REF], &[I32]),
            Self::CertificateHash => (&[EXTERN_REF], &[I32]),
            Self::CertificateBasicConstraints => (&[EXTERN_REF], &[I32]),
            Self::CertificateVersion => (&[EXTERN_REF], &[I32]),
            Self::CertificateDate => (&[EXTERN_REF, I32], &[I64]),
            Self::CertificateBinary => (&[EXTERN_REF, I32, ARRAY_REF], &[ARRAY_REF]),
            Self::CertificateVerify => (&[EXTERN_REF, EXTERN, NULLABLE_ARRAY], &[I32]),
            Self::CertificateAlgorithm => (&[EXTERN_REF, I32, ARRAY_REF], &[ARRAY_REF]),
            Self::CertificateParameters => (&[EXTERN_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::CertificateExtensionValue => {
                (&[EXTERN_REF, NULLABLE_ARRAY, ARRAY_REF], &[NULLABLE_ARRAY])
            }
            Self::CertificateAltNames => (&[EXTERN, NULLABLE_ARRAY, I32, I32], &[EXTERN, I32]),
            Self::CertificateAltName => (
                &[EXTERN_REF, I32, ARRAY_REF, ARRAY_REF],
                &[I32, I32, ARRAY_REF, NULLABLE_ARRAY, I32, NULLABLE_ARRAY],
            ),
            Self::CertificateAnchorConstraints => (&[ARRAY_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::CertificatePathSearch => (&[], &[EXTERN_REF]),
            Self::CertificatePathNext => (
                &[ARRAY_REF, ARRAY_REF, ARRAY_REF, I32, I32, I64, ARRAY_REF, EXTERN],
                &[NULLABLE_ARRAY],
            ),
            Self::CertificatePathBuild => (
                &[ARRAY_REF, ARRAY_REF, ARRAY_REF, I32, I32, I64, ARRAY_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::CertificatePathValidate => {
                (&[ARRAY_REF, ARRAY_REF, I64, I32], &[I32, I32, I32, EXTERN])
            }
            Self::CertificatePathValidateAnchors => (
                &[ARRAY_REF, ARRAY_REF, ARRAY_REF, I64, I32],
                &[I32, I32, I32, EXTERN],
            ),
            Self::CertificatePathCheckCrls => (
                &[ARRAY_REF, ARRAY_REF, ARRAY_REF, I32, ARRAY_REF, I64],
                &[I32, I32, I64, I32, EXTERN],
            ),
            Self::CertificateInvalidityDate => (&[ARRAY_REF], &[I64]),
            Self::CertificateKeyUsage => (&[EXTERN_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::CertificatePolicyTree => (&[ARRAY_REF, I32], &[I32, I32, I32, EXTERN]),
            Self::CertificatePolicyTreeOptions => {
                (&[ARRAY_REF, ARRAY_REF, I32], &[I32, I32, I32, EXTERN])
            }
            Self::CertificatePolicyNode => (
                &[EXTERN_REF, I32, ARRAY_REF, ARRAY_REF, ARRAY_REF],
                &[I32, I32, I32, ARRAY_REF, ARRAY_REF],
            ),
            Self::CertificatePolicyText => (&[EXTERN_REF, I32, ARRAY_REF], &[ARRAY_REF]),
            Self::CertificatePolicyExpected => (
                &[EXTERN_REF, I32, ARRAY_REF, ARRAY_REF, STRUCT_REF],
                &[ARRAY_REF],
            ),
            Self::CertificatePolicyQualifier => {
                (&[ARRAY_REF, ARRAY_REF], &[NULLABLE_ARRAY, NULLABLE_ARRAY])
            }
            Self::KeyStoreEntryType => (&[EXTERN_REF, ARRAY_REF], &[I32]),
            Self::KeyStoreCreationDate => (&[EXTERN_REF, ARRAY_REF], &[I32, I64]),
            Self::KeyStoreUnqualifyAlias => {
                (&[EXTERN_REF, ARRAY_REF, ARRAY_REF], &[NULLABLE_ARRAY])
            }
            Self::KeyStoreReadAttributes => {
                (&[EXTERN_REF, ARRAY_REF, ARRAY_REF, ARRAY_REF], &[ARRAY_REF])
            }
            Self::Pkcs12AttributeEncode => (&[ARRAY_REF, ARRAY_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::Pkcs12AttributeDecode => (
                &[ARRAY_REF, ARRAY_REF, I32],
                &[I32, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::KeyStorePrivateKey => (&[EXTERN_REF, ARRAY_REF, NULLABLE_ARRAY], &[I32, EXTERN]),
            Self::KeyManagerOpen => (&[EXTERN, NULLABLE_ARRAY], &[I32, EXTERN]),
            Self::KeyManagerPrivateKey => (&[EXTERN_REF, ARRAY_REF], &[EXTERN]),
            Self::KeyCertificateChain => (
                &[EXTERN_REF, I32, ARRAY_REF, ARRAY_REF, STRUCT_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::PrivateKeyAlgorithm | Self::PrivateKeyEncode => {
                (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF])
            }
            Self::TlsInitManagers => (&[EXTERN_REF, EXTERN, I32, EXTERN], &[I32]),
            Self::TlsInitJavaKeys | Self::TlsInitJavaTrust | Self::TlsInitJavaPeerTrust => {
                (&[EXTERN_REF, EXTERN, I32], &[I32])
            }
            Self::TlsEngineTrustTask | Self::SocketTrustTask => (
                &[EXTERN_REF, ARRAY_REF, STRUCT_REF, STRUCT_REF],
                &[EXTERN, NULLABLE_ARRAY, NULLABLE_STRUCT],
            ),
            Self::TlsTrustDecision => (&[EXTERN_REF, I32], &[]),
            Self::TlsTrustSetIssuers => (&[EXTERN_REF, NULLABLE_ARRAY], &[]),
            Self::TlsEngineKeyTask | Self::SocketKeyTask => (
                &[EXTERN_REF, ARRAY_REF, STRUCT_REF, ARRAY_REF, STRUCT_REF],
                &[EXTERN, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::TlsKeyDecision => (
                &[
                    EXTERN_REF,
                    EXTERN,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    I32,
                ],
                &[I32],
            ),
            Self::TlsKeyCertificate => (&[NULLABLE_ARRAY], &[EXTERN]),
            Self::SocketHandshakeAlpn => (&[EXTERN_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::KeyManagerAliases => (
                &[
                    EXTERN_REF,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    I32,
                    ARRAY_REF,
                    STRUCT_REF,
                ],
                &[NULLABLE_ARRAY],
            ),
            Self::SocketOpen => (&[EXTERN, I32], &[I32, EXTERN]),
            Self::SocketOpenDatagram => (&[STRUCT_REF, I32], &[I32, EXTERN]),
            Self::SocketSetProxy => (&[EXTERN_REF, I32, STRUCT_REF], &[]),
            Self::SocketLayer => (
                &[EXTERN_REF, EXTERN_REF, NULLABLE_ARRAY, EXTERN, I32, I32],
                &[I32, EXTERN],
            ),
            Self::SocketConnect => (&[EXTERN_REF, NULLABLE_ARRAY, I32, I32], &[I32]),
            Self::SocketBindAddress => (&[EXTERN_REF, NULLABLE_STRUCT, I32], &[I32]),
            Self::SocketConnectAddress => (
                &[EXTERN_REF, STRUCT_REF, I32, NULLABLE_STRUCT, I32, I32],
                &[I32],
            ),
            Self::SocketPeerAddress => (&[EXTERN_REF], &[NULLABLE_STRUCT]),
            Self::SocketAccept => (&[EXTERN_REF], &[I32, EXTERN]),
            Self::SocketPeerKey => (&[EXTERN_REF], &[EXTERN_REF]),
            Self::SocketControl => (&[EXTERN_REF, I32, I32], &[I32]),
            Self::SocketGenericOption => (&[EXTERN, I32, I32, I32], &[I32]),
            Self::SocketAddressInfo => (
                &[EXTERN_REF, I32, ARRAY_REF, ARRAY_REF],
                &[NULLABLE_ARRAY, I32, I32, NULLABLE_ARRAY],
            ),
            Self::UrlParse | Self::BootUrlParse => {
                (&[NULLABLE_ARRAY, ARRAY_REF, I32], &[I32, NULLABLE_ARRAY])
            }
            Self::JarUrlResolve => (&[ARRAY_REF, ARRAY_REF, I32], &[ARRAY_REF]),
            Self::MountedDirectoryResource => (&[ARRAY_REF, ARRAY_REF, I32], &[NULLABLE_ARRAY]),
            Self::MountedJarResource => (&[ARRAY_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::JarLoaderResource | Self::DirectoryLoaderResource => {
                (&[ARRAY_REF, ARRAY_REF], &[NULLABLE_ARRAY, NULLABLE_ARRAY])
            }
            Self::UrlHandlerStart => (
                &[
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    ARRAY_REF,
                    I32,
                ],
                &[I32, I32, I32, I32, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::UrlHandlerParse => (
                &[ARRAY_REF, ARRAY_REF, I32, I32, I32],
                &[
                    I32,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    I32,
                ],
            ),
            Self::UrlConstructParts | Self::UrlConstructPartsWithHandler => (
                match self {
                    Self::UrlConstructParts => &[
                        NULLABLE_ARRAY,
                        NULLABLE_ARRAY,
                        I32,
                        NULLABLE_ARRAY,
                        ARRAY_REF,
                        I32,
                    ],
                    _ => &[
                        NULLABLE_ARRAY,
                        NULLABLE_ARRAY,
                        I32,
                        NULLABLE_ARRAY,
                        ARRAY_REF,
                        I32,
                        I32,
                    ],
                },
                &[
                    I32,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    I32,
                ],
            ),
            Self::UrlMimeInit => (&[I32], &[]),
            Self::UrlText => (&[ARRAY_REF, I32, I32], &[NULLABLE_ARRAY]),
            Self::UrlPort => (&[ARRAY_REF, I32, I32], &[I32]),
            Self::HttpUrlRedirectLimit => (&[], &[I32]),
            Self::OpenHttpUrl => (&[ARRAY_REF, I32], &[I32, EXTERN]),
            Self::NewHttpUrlConnection => (&[ARRAY_REF, I32], &[EXTERN_REF]),
            Self::HttpUrlProxy | Self::HttpUrlAuthenticatedProxy | Self::HttpUrlSocksProxy => (&[EXTERN_REF, Ref(RefType::EQREF)], &[]),
            Self::HttpUrlConnectionNumber => (&[EXTERN_REF, I32, I32], &[I64]),
            Self::HttpUrlIfModifiedSince => (&[EXTERN_REF, I64], &[]),
            Self::HttpUrlConnectionText => (
                &[EXTERN_REF, I32, NULLABLE_ARRAY, NULLABLE_ARRAY, ARRAY_REF],
                &[I32, NULLABLE_ARRAY],
            ),
            Self::HttpUrlConnectionBody => (&[EXTERN_REF, I32], &[I32, EXTERN]),
            Self::HttpUrlConnectionIndexedHeader => {
                (&[EXTERN_REF, I32, I32, ARRAY_REF], &[NULLABLE_ARRAY])
            }
            Self::NewHttpUrlAuthCache => (&[], &[EXTERN_REF]),
            Self::PrepareHttpUrlAuth => (&[EXTERN_REF, EXTERN], &[]),
            Self::HttpUrlAuthChallenge | Self::HttpUrlTunnelChallenge => (
                &[EXTERN_REF, EXTERN, ARRAY_REF, ARRAY_REF],
                &[I32, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::HttpUrlAuthWithCookies | Self::HttpUrlAuthWithCookieStreaming => (
                &[
                    EXTERN_REF, EXTERN, EQ, ARRAY_REF, ARRAY_REF, ARRAY_REF, STRUCT_REF, STRUCT_REF,
                ],
                &[I32, NULLABLE_ARRAY, NULLABLE_ARRAY, EQ],
            ),
            Self::HttpUrlAuthRetry => (&[EXTERN_REF, EQ], &[I32]),
            Self::OpenHttpUrlOutput => (&[EXTERN_REF], &[I32, EXTERN]),
            Self::OpenHttpUrlCookieOutput => (
                &[EXTERN_REF, EQ, ARRAY_REF, ARRAY_REF, STRUCT_REF, STRUCT_REF],
                &[I32, EXTERN, EQ],
            ),
            Self::WriteHttpUrlOutput => (&[EXTERN_REF, NULLABLE_ARRAY, I32, I32], &[I32]),
            Self::HttpUrlOutputControl => (&[EXTERN_REF, I32], &[I32]),
            Self::ConfigureHttpUrlOutput => (&[EXTERN_REF, I32, I64], &[]),
            Self::FileUrlMetadata => (&[NULLABLE_ARRAY, I32], &[I64]),
            Self::SocketRead | Self::SocketWrite => {
                (&[EXTERN_REF, NULLABLE_ARRAY, I32, I32], &[I32])
            }
            Self::SocketOptions => (
                &[
                    EXTERN_REF,
                    I32,
                    I32,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                ],
                &[I32],
            ),
            Self::SocketCiphers => (&[EXTERN_REF, I32, ARRAY_REF, STRUCT_REF], &[ARRAY_REF]),
            Self::SocketSession => (
                &[EXTERN_REF, ARRAY_REF],
                &[ARRAY_REF, ARRAY_REF, NULLABLE_ARRAY, I32],
            ),
            Self::TlsSessionChain => (&[EXTERN, I32, ARRAY_REF, STRUCT_REF], &[NULLABLE_ARRAY]),
            Self::TlsSessionPrincipal => (&[EXTERN, I32], &[EXTERN]),
            Self::TlsSessionState => (&[EXTERN, I32], &[I64]),
            Self::TlsSessionId => (&[EXTERN, ARRAY_REF], &[ARRAY_REF]),
            Self::TlsSessionContext => (&[EXTERN], &[EXTERN]),
            Self::TlsSessionEqual => (&[EXTERN, EXTERN], &[I32]),
            Self::TlsSessionHash => (&[EXTERN], &[I32]),
            Self::TlsSessionView => (
                &[EXTERN_REF, STRUCT_REF, STRUCT_REF, ARRAY_REF],
                &[STRUCT_REF],
            ),
            Self::TlsEngineHandshakeSession | Self::SocketHandshakeSession => {
                (&[EXTERN_REF, I32], &[I32, EXTERN])
            }
            Self::TlsUpdateHandshakeView => (&[EXTERN_REF, STRUCT_REF, I32], &[]),
            Self::TlsExportKeyingMaterial => (
                &[EXTERN, ARRAY_REF, NULLABLE_ARRAY, I32, ARRAY_REF],
                &[I32, NULLABLE_ARRAY],
            ),
            Self::TlsSignatureSchemes => (&[EXTERN, I32, ARRAY_REF, STRUCT_REF], &[ARRAY_REF]),
            Self::TlsSessionServerNames => {
                (&[EXTERN, ARRAY_REF, STRUCT_REF, STRUCT_REF], &[ARRAY_REF])
            }
            Self::TlsSessionStatuses => (&[EXTERN, ARRAY_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::SniHostName => (
                &[I32, ARRAY_REF, ARRAY_REF, STRUCT_REF],
                &[NULLABLE_ARRAY, NULLABLE_STRUCT],
            ),
            Self::SniNameValue => (
                &[I32, I32, ARRAY_REF, NULLABLE_ARRAY, NULLABLE_ARRAY],
                &[I32, NULLABLE_ARRAY],
            ),
            Self::TlsBindingValue => (
                &[
                    STRUCT_REF,
                    STRUCT_REF,
                    I32,
                    Ref(RefType::EQREF),
                    NULLABLE_STRUCT,
                ],
                &[Ref(RefType::EQREF)],
            ),
            Self::TlsBindingNames => (&[STRUCT_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::TlsContextFor => (&[EXTERN_REF, I32], &[EXTERN_REF]),
            Self::TlsCacheControl => (&[EXTERN_REF, I32, I32], &[I32]),
            Self::TlsCacheLookup => (
                &[EXTERN_REF, ARRAY_REF, STRUCT_REF, STRUCT_REF, ARRAY_REF],
                &[NULLABLE_STRUCT],
            ),
            Self::TlsCacheIds => (&[EXTERN_REF, ARRAY_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::CertificatePrincipal => (&[EXTERN_REF, I32], &[EXTERN_REF]),
            Self::X500Read => (&[ARRAY_REF], &[EXTERN]),
            Self::X500Name => (
                &[EXTERN_REF, I32, NULLABLE_ARRAY, ARRAY_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::X500Encode => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::X500Equal => (&[EXTERN_REF, EXTERN_REF], &[I32]),
            Self::X500Hash => (&[EXTERN_REF], &[I32]),
            Self::SocketAlpn => (&[EXTERN_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::JsonValueNew => (&[I32, I64, NULLABLE_ARRAY], &[EXTERN]),
            Self::JsonBuilderNew => (&[I32, EXTERN], &[EXTERN_REF]),
            Self::JsonBuilderUpdate => (
                &[
                    EXTERN_REF,
                    I32,
                    NULLABLE_ARRAY,
                    I32,
                    I32,
                    I64,
                    NULLABLE_ARRAY,
                    EXTERN,
                ],
                &[I32],
            ),
            Self::JsonBuilderBuild => (&[EXTERN_REF], &[EXTERN_REF]),
            Self::JsonRetainedGet => (&[EXTERN_REF, ARRAY_REF], &[EQ]),
            Self::JsonRetainedProject => (
                &[EXTERN_REF, NULLABLE_ARRAY, NULLABLE_ARRAY],
                &[NULLABLE_ARRAY],
            ),
            Self::JsonRetainedResolve => (&[EXTERN_REF, ARRAY_REF], &[EXTERN_REF]),
            Self::JsonPointerNew => (&[ARRAY_REF], &[EXTERN]),
            Self::JsonPointerApply => (&[EXTERN_REF, EXTERN_REF, I32, EXTERN], &[I32, EXTERN]),
            Self::JsonPointerRetainedApply => (
                &[
                    EXTERN_REF,
                    EXTERN_REF,
                    NULLABLE_ARRAY,
                    I32,
                    EXTERN,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                ],
                &[I32, EXTERN, EQ, NULLABLE_ARRAY],
            ),
            Self::JsonMerge => (&[EXTERN_REF, EXTERN_REF, I32], &[EXTERN_REF]),
            Self::JsonMergeRetained => (
                &[
                    EXTERN_REF,
                    NULLABLE_ARRAY,
                    EXTERN_REF,
                    NULLABLE_ARRAY,
                    I32,
                    ARRAY_REF,
                    Ref(RefType::FUNCREF),
                ],
                &[EXTERN_REF, NULLABLE_ARRAY],
            ),
            Self::JsonPatchApply => (&[EXTERN_REF, EXTERN_REF], &[I32, EXTERN]),
            Self::JsonPatchRetainedApply => (
                &[
                    EXTERN_REF,
                    EQ,
                    NULLABLE_ARRAY,
                    EXTERN_REF,
                    NULLABLE_ARRAY,
                    ARRAY_REF,
                    Ref(RefType::FUNCREF),
                ],
                &[I32, EXTERN, EQ, NULLABLE_ARRAY],
            ),
            Self::JsonPatchDiff => (&[EXTERN_REF, EXTERN_REF], &[EXTERN_REF]),
            Self::JsonPatchDiffRetained => (
                &[STRUCT_REF, STRUCT_REF, ARRAY_REF, Ref(RefType::FUNCREF)],
                &[EXTERN_REF, NULLABLE_ARRAY],
            ),
            Self::JsonQuote => (&[ARRAY_REF], &[ARRAY_REF]),
            Self::JsonGeneratorNew | Self::JsonGeneratorPretty => (&[], &[EXTERN_REF]),
            Self::JsonGeneratorStep => (
                &[
                    EXTERN_REF,
                    I32,
                    NULLABLE_ARRAY,
                    I32,
                    I64,
                    NULLABLE_ARRAY,
                    EXTERN,
                ],
                &[I32],
            ),
            Self::JsonGeneratorDrain => (&[EXTERN_REF, I32, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::JsonParserOpen => (&[I32], &[EXTERN_REF]),
            Self::JsonParserModel => (&[EXTERN, NULLABLE_ARRAY], &[EXTERN_REF]),
            Self::JsonParserModelNext => (&[EXTERN_REF, NULLABLE_ARRAY], &[I32, EQ]),
            Self::JsonParserFeed => (&[EXTERN_REF, ARRAY_REF, I32], &[]),
            Self::JsonParserStep => (&[EXTERN_REF, I32], &[I32]),
            Self::JsonParserText => (&[EXTERN_REF, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::JsonParserNumber => (&[EXTERN_REF, I32], &[I32, I64]),
            Self::JsonParserLocation => (&[EXTERN_REF, I32], &[I64, I64, I64]),
            Self::JsonParserValue => (&[EXTERN_REF, I32], &[I32, I32, EXTERN]),
            Self::JsonParserContext => (&[EXTERN_REF], &[I32, I64]),
            Self::JsonParserKeyStrategy => (&[EXTERN_REF, I32], &[]),
            Self::RestResourceIndex => (&[ARRAY_REF, ARRAY_REF, ARRAY_REF], &[I32]),
            Self::RestResponseMedia => (&[ARRAY_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::ServletText => (&[I64, I32, NULLABLE_ARRAY, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::ServletRequestHeaders => (
                &[I64, I32, NULLABLE_ARRAY, ARRAY_REF, STRUCT_REF, ARRAY_REF],
                &[ARRAY_REF],
            ),
            Self::ServletRequestLocalePreferences => (
                &[I64, I32, STRUCT_REF, STRUCT_REF, ARRAY_REF, ARRAY_REF],
                &[ARRAY_REF, NULLABLE_ARRAY],
            ),
            Self::ServletRequestLocales => (
                &[I64, I32, STRUCT_REF, STRUCT_REF, ARRAY_REF, ARRAY_REF],
                &[ARRAY_REF],
            ),
            Self::ServletContentLength => (&[I64], &[I64]),
            Self::ServletParseHeaderDate => (&[ARRAY_REF], &[I64]),
            Self::ServletRequestPort => (&[I64, I32], &[I32]),
            Self::ServletRequestIdentity => (&[I64, I32, EQ], &[EQ]),
            Self::ServletStatic => (&[I64], &[]),
            Self::ServletStaticPrepare => (&[I64, I32], &[I32, I32]),
            Self::ServletStaticPlan
            | Self::ServletStaticResponse
            | Self::ServletStaticRedispatch => (&[I64, I32], &[I32, I32, I32, I64, EXTERN]),
            Self::ServletStaticHeader => (
                &[EXTERN_REF, I32, ARRAY_REF],
                &[NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::ServletStaticPart => (&[EXTERN_REF, I32, ARRAY_REF], &[I32, I32, NULLABLE_ARRAY]),
            Self::ServletStaticText => (&[I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::ServletStaticTextChunk => (&[I32, I32, ARRAY_REF], &[ARRAY_REF, I32]),
            Self::ServletResource => (&[NULLABLE_ARRAY], &[I32]),
            Self::ServletResourceRange => (&[I32], &[I32, I32]),
            Self::ServletResourceText => {
                (&[I32, I32, NULLABLE_ARRAY, ARRAY_REF], &[NULLABLE_ARRAY])
            }
            Self::ServletResourcePaths => (
                &[NULLABLE_ARRAY, ARRAY_REF, STRUCT_REF, ARRAY_REF],
                &[I32, NULLABLE_ARRAY],
            ),
            Self::ServletStatus => (&[I64, I32], &[I32]),
            Self::ServletSendError => (&[I64, I32, NULLABLE_ARRAY], &[I32]),
            Self::ServletErrorBegin => (&[I64, NULLABLE_ARRAY, NULLABLE_ARRAY, I32], &[I32, I32]),
            Self::ServletErrorEnd => (&[I64, I32], &[]),
            Self::ServletIsCommitted => (&[I64], &[I32]),
            Self::ServletHeader => (&[I64, ARRAY_REF, ARRAY_REF, I32], &[I32]),
            Self::ServletContainsHeader => (&[I64, NULLABLE_ARRAY], &[I32]),
            Self::ServletResponseHeaders => (
                &[I64, I32, NULLABLE_ARRAY, ARRAY_REF, STRUCT_REF, ARRAY_REF],
                &[I32, ARRAY_REF],
            ),
            Self::ServletDateHeader => (&[I64, NULLABLE_ARRAY, I64, I32], &[]),
            Self::ServletRedirect => (&[I64, NULLABLE_ARRAY, I32, I32], &[I32]),
            Self::ServletWrite => (&[I64, NULLABLE_ARRAY, I32], &[I32]),
            Self::ServletWriteChars => (&[I64, ARRAY_REF, I32, I32], &[I32]),
            Self::ServletWriteBytes => (&[I64, NULLABLE_ARRAY, I32, I32], &[I32]),
            Self::ServletWriteBuffer => (&[I64, ARRAY_REF, I32, I32, STRUCT_REF, I32], &[I32]),
            Self::ServletResponseOutput => (&[I64, I32, I64], &[I32]),
            Self::ServletMethod => (&[I64], &[I32]),
            Self::ServletReadBody => (&[I64, NULLABLE_ARRAY, I32, I32, I32], &[I32]),
            Self::ServletReadAll => (&[I64, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::ServletBodyState | Self::ServletFilterAt => (&[I64, I32], &[I32]),
            Self::ServletRequestTrailers | Self::ServletRequestCookies => {
                (&[I64, ARRAY_REF, STRUCT_REF, ARRAY_REF], &[NULLABLE_ARRAY])
            }
            Self::ServletGetResponseTrailers => (&[I64], &[EQ]),
            Self::ServletSetResponseTrailers => (&[I64, EQ, Ref(RefType::FUNCREF)], &[I32]),
            Self::ServletResponseTrailerEntry => (&[I64, NULLABLE_ARRAY, NULLABLE_ARRAY], &[]),
            Self::ServletAddCookie => (&[I64, NULLABLE_STRUCT], &[I32]),
            Self::ServletCookieName => (&[NULLABLE_ARRAY], &[I32]),
            Self::ServletCookieAttribute => (&[STRUCT_REF, STRUCT_REF], &[NULLABLE_STRUCT]),
            Self::ServletCookieSetAttribute => (
                &[STRUCT_REF, NULLABLE_STRUCT, NULLABLE_STRUCT, ARRAY_REF],
                &[I32],
            ),
            Self::ServletCookieEquals => (&[STRUCT_REF, STRUCT_REF], &[I32]),
            Self::ServletCookieHash => (&[STRUCT_REF], &[I32]),
            Self::ServletCookieAttributeKeysEqual => (&[STRUCT_REF, ARRAY_REF], &[I32]),
            Self::ServletParameterMap => (&[I64, EQ], &[EQ]),
            Self::ServletParameters => (
                &[
                    I64,
                    I32,
                    NULLABLE_ARRAY,
                    ARRAY_REF,
                    ARRAY_REF,
                    STRUCT_REF,
                    ARRAY_REF,
                ],
                &[I32, EQ],
            ),
            Self::ServletSetRequestEncoding => (&[I64, NULLABLE_ARRAY], &[I32]),
            Self::ServletSetContextRequestEncoding | Self::ServletSetContextResponseEncoding => {
                (&[NULLABLE_ARRAY], &[I32])
            }
            Self::ServletContextConfigure => (&[I32, I32], &[I32]),
            Self::ServletDeclareRole => (&[ARRAY_REF], &[]),
            Self::ServletRegister => (&[I32, ARRAY_REF], &[I32]),
            Self::ServletRegistrationMappings => (
                &[I32, I32, ARRAY_REF, STRUCT_REF, ARRAY_REF],
                &[I32, NULLABLE_ARRAY],
            ),
            Self::ServletFilterMappingAdd => (&[I32, I32, I32, I32, ARRAY_REF], &[I32]),
            Self::ServletStartupOrder => (&[ARRAY_REF], &[I32]),
            Self::ServletRequireSecurity
            | Self::ServletRequireDescriptorSecurity
            | Self::ServletRequireDenyUncovered
            | Self::ServletRequireRoleReferences
            | Self::ServletRequireProtectedTransport => (&[], &[]),
            Self::ServletAuthentication => (&[I64, I32, NULLABLE_ARRAY], &[I32]),
            Self::ServletCredentials => (&[I64, I32, NULLABLE_ARRAY, NULLABLE_ARRAY], &[I32]),
            Self::ServletSetResponseText => (&[I64, I32, NULLABLE_ARRAY], &[I32]),
            Self::ServletGetResponseLocale => (&[I64], &[I32, EQ]),
            Self::ServletSetResponseLocale => (
                &[
                    I64,
                    EQ,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                ],
                &[],
            ),
            Self::ServletSetMultipartConfig => (
                &[
                    I32,
                    EQ,
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                    Ref(RefType::FUNCREF),
                ],
                &[I32],
            ),
            Self::ServletGetParts => (
                &[I64, I32, NULLABLE_ARRAY, STRUCT_REF, ARRAY_REF],
                &[I32, EQ],
            ),
            Self::ServletPartText => (
                &[
                    I64,
                    I32,
                    I32,
                    NULLABLE_ARRAY,
                    STRUCT_REF,
                    ARRAY_REF,
                    ARRAY_REF,
                ],
                &[EQ],
            ),
            Self::ServletPartAction => (&[I64, I32, I32, NULLABLE_ARRAY], &[I64]),
            Self::ServletPartRead => (&[I64, I32, I64, NULLABLE_ARRAY, I32, I32], &[I32]),
            Self::ServletDispatcherTarget => (&[I64, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::ServletDispatchBegin => (&[I64, ARRAY_REF, I32, I32], &[I32]),
            Self::ServletDispatchEnd => (&[I64, I32], &[]),
            Self::ServletDispatchType => (&[I64], &[I32]),
            Self::ServletDispatchAttributeNames => {
                (&[I64, ARRAY_REF, STRUCT_REF, ARRAY_REF], &[ARRAY_REF])
            }
            Self::CdiTargetInfo | Self::CdiParameter => (&[I32, I32], &[I32]),
            Self::CdiSynthetic => (&[I32, I32, ARRAY_REF, I32], &[I32]),
            Self::CdiSyntheticWide => (&[I32, I32, I64], &[I32]),
            Self::CdiEnhanceNext | Self::CdiRegisterNext => (&[I32], &[I32]),
            Self::CdiMetaRegister => (&[I32, ARRAY_REF], &[I32]),
            Self::CdiMessage | Self::CdiMetaAdd | Self::CdiTargetName => (&[I32, ARRAY_REF], &[]),
            Self::CdiScannedAdd => (&[ARRAY_REF], &[]),
            Self::ServletConversationStatus => (&[], &[I32]),
            Self::ServletConversationBegin => (&[I64, NULLABLE_ARRAY], &[I32]),
            Self::ServletConversationId => (&[ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::ServletConversationState => (&[I32, I64], &[I64]),
            Self::ServletConversationBean => (&[I32, EQ], &[EQ]),
            Self::ServletSessionBean => (&[I64, I32, EQ], &[EQ]),
            Self::ServletCurrentToken => (&[], &[I64]),
            Self::ServletRequestBean => (&[I32, EQ], &[EQ]),
            Self::ServletRequestActive => (&[], &[I32]),
            Self::ServletRequestControl => (&[I64, EQ, I32], &[I32]),
            Self::ServletContextualRequestBean => (&[I64, I32, EQ], &[EQ]),
            Self::ServletAsync => (&[I64, I64, I32, I64, EQ], &[I64]),
            Self::ServletAsyncDispatch => (&[I64, I64, NULLABLE_ARRAY], &[I32]),
            Self::ServletAsyncListen => (&[I64, I64, EQ, EQ, EQ, I32], &[I32]),
            Self::ServletUpgrade => (&[I64, I32, EQ], &[I32]),
            Self::ServletGetSession => (&[I64], &[NULLABLE_STRUCT]),
            Self::ServletNewSession => (&[I64, STRUCT_REF, ARRAY_REF], &[I32]),
            Self::ServletSessionText => (&[I64, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::ServletSessionState => (&[I64, I32, I32], &[I64]),
            Self::ServletSessionCookieConfigure => (&[I32, NULLABLE_ARRAY, NULLABLE_ARRAY], &[]),
            Self::ServletAccessSession => (&[I64, ARRAY_REF, Ref(RefType::EQREF)], &[I32]),
            Self::ServletEncodeSessionUrl => (&[I64, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::ServletCloseSessions => (&[], &[]),
            Self::SystemTime => (&[I32], &[I64]),
            Self::AvailableProcessors => (&[], &[I32]),
            Self::HeapTotalMemory | Self::HeapFreeMemory | Self::HeapMaxMemory => (&[], &[I64]),
            Self::MemoryUsageSample => (&[I32], &[I64, I64, I64, I64]),
            Self::MemoryManagementControl => (&[I32, I32], &[I32]),
            Self::OperatingSystemMemory | Self::GarbageCollectorMetric => (&[I32], &[I64]),
            Self::ThreadCpuMetric => (&[I32, I64], &[I64]),
            Self::ThreadCpuSchedule => (&[I32, I64], &[]),
            Self::ClassLoadingMetric => (&[I32, I32], &[I64]),
            Self::RuntimeManagementMetric => (&[I32], &[I64]),
            Self::RuntimeManagementName => (&[ARRAY_REF], &[ARRAY_REF]),
            Self::RuntimeInputArguments => (&[ARRAY_REF, ARRAY_REF, STRUCT_REF], &[ARRAY_REF]),
            Self::JmxPermission => (&[I32, ARRAY_REF, ARRAY_REF, I32], &[ARRAY_REF, I32]),
            Self::JmxServiceUrl => (
                &[ARRAY_REF, NULLABLE_ARRAY, I32, NULLABLE_ARRAY],
                &[ARRAY_REF, ARRAY_REF, ARRAY_REF, ARRAY_REF, I32],
            ),
            Self::JmxNameParse => (&[ARRAY_REF, NULLABLE_ARRAY], &[EXTERN]),
            Self::JmxNameText => (
                &[EXTERN, I32, NULLABLE_ARRAY, I32, ARRAY_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::JmxNameInt => (&[EXTERN_REF, I32, EXTERN, NULLABLE_ARRAY], &[I32]),
            Self::FindDeadlockedThreads | Self::FindLegacyDeadlockedThreads => {
                (&[ARRAY_REF, I32], &[NULLABLE_ARRAY])
            }
            Self::TrackSynchronizer => (&[Ref(RefType::EQREF), I64, I64], &[]),
            Self::OwnedSynchronizers => (&[I64, ARRAY_REF], &[ARRAY_REF]),
            Self::OperatingSystemLoad => (&[I32], &[F64]),
            Self::ZipDecodeText | Self::ZipEncodeText => {
                (&[ARRAY_REF, ARRAY_REF, ARRAY_REF], &[NULLABLE_ARRAY])
            }
            Self::ZipLocalHeader => (&[ARRAY_REF], &[I32, I32, I64, I64, I64, I32, I32]),
            Self::ZipExtraTimes => (&[ARRAY_REF, I32], &[I64, I64, I64]),
            Self::ZipOutputEntryTimed => (
                &[
                    EXTERN_REF,
                    ARRAY_REF,
                    ARRAY_REF,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    I32,
                    I64,
                    I64,
                    I64,
                    I64,
                    I64,
                    I64,
                    I64,
                    I32,
                    ARRAY_REF,
                ],
                &[NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::ZipPackTime => (&[I64], &[I64, I32]),
            Self::ZipUnpackTime => (&[I64, I32], &[I64]),
            Self::ZipLocalTime => (&[ARRAY_REF, NULLABLE_ARRAY, I32], &[I64]),
            Self::JarUrlLookup => (&[I64, ARRAY_REF], &[I64, I32]),
            Self::JarUrlCacheGet => (&[ARRAY_REF, I64, STRUCT_REF], &[NULLABLE_STRUCT]),
            Self::JarUrlCachePut => (&[ARRAY_REF, I64, STRUCT_REF, EXTERN_REF], &[]),
            Self::BootJarCacheClear => (&[], &[]),
            Self::JarUrlParts => (
                &[ARRAY_REF, I32],
                &[
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                ],
            ),
            Self::ZipFileOpen => (&[ARRAY_REF, I32, I32], &[EXTERN, I32]),
            Self::ZipFileOpenCharset => (&[ARRAY_REF, I32, I32, ARRAY_REF], &[EXTERN, I32]),
            Self::ZipFileOpenBytes => (&[ARRAY_REF], &[EXTERN, I32]),
            Self::ZipFileArchiveSize => (&[EXTERN_REF], &[I64]),
            Self::ZipFsRelease => (&[EXTERN_REF, I32, I32, ARRAY_REF], &[I32]),
            Self::ZipFsAliases => (&[EXTERN_REF], &[EXTERN]),
            Self::ZipFsUriPath => (&[EXTERN_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::ZipFsPermissions => (&[EXTERN_REF, ARRAY_REF], &[I32]),
            Self::ZipFileLookup => (&[EXTERN_REF, ARRAY_REF, I32], &[I32]),
            Self::JarFileInfo | Self::JarFileInfoModern => (&[EXTERN_REF], &[I32, I32]),
            Self::JarNames => (&[I32], &[EXTERN_REF]),
            Self::JarNextName => (&[EXTERN_REF, EXTERN_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::JarFileLookup => (&[EXTERN_REF, ARRAY_REF, I32, I32], &[I32]),
            Self::ZipFileEntry => (
                &[EXTERN_REF, I32, ARRAY_REF, ARRAY_REF],
                &[
                    ARRAY_REF,
                    I64,
                    I64,
                    I64,
                    I32,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                ],
            ),
            Self::ZipFileEntryTimed => (
                &[EXTERN_REF, I32, ARRAY_REF, ARRAY_REF, I32],
                &[
                    ARRAY_REF,
                    I64,
                    I64,
                    I64,
                    I32,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    I64,
                ],
            ),
            Self::ZipFileComment => (&[EXTERN_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::ZipFileStream => (&[EXTERN_REF, I32, I32], &[EXTERN]),
            Self::JarFileVerifiedStream => (&[EXTERN_REF, I32, I32], &[EXTERN, I32]),
            Self::JarInputSigningStart => (&[ARRAY_REF, I32], &[EXTERN_REF]),
            Self::JarInputSigningEntry => (&[EXTERN_REF, ARRAY_REF], &[I32]),
            Self::JarInputSigningUpdate => (&[EXTERN_REF, NULLABLE_ARRAY, I32, I32], &[I32]),
            Self::JarInputSignerChains => (
                &[EXTERN_REF, ARRAY_REF, ARRAY_REF, STRUCT_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::JarFileSignerChains => (
                &[EXTERN_REF, ARRAY_REF, ARRAY_REF, ARRAY_REF, STRUCT_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::ZipFileClose => (&[EXTERN_REF], &[]),
            Self::JarManifestRead => (&[I32], &[EXTERN_REF]),
            Self::JarManifestPush => (&[EXTERN_REF, ARRAY_REF, I32], &[]),
            Self::JarManifestNext => (
                &[EXTERN_REF, ARRAY_REF],
                &[I32, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::JarManifestFold => (&[ARRAY_REF, ARRAY_REF, ARRAY_REF, I32], &[ARRAY_REF]),
            Self::ZipFileRead => (&[EXTERN_REF, NULLABLE_ARRAY, I32, I32], &[I32]),
            Self::ZipFileStreamState => (&[EXTERN_REF, I32, I64], &[I64, I32]),
            Self::ZipOutputOpen => (&[], &[EXTERN_REF]),
            Self::ZipOutputEntry => (
                &[
                    EXTERN_REF,
                    ARRAY_REF,
                    ARRAY_REF,
                    NULLABLE_ARRAY,
                    NULLABLE_ARRAY,
                    I32,
                    I64,
                    I64,
                    I64,
                    I64,
                    ARRAY_REF,
                ],
                &[NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::ZipOutputEndEntry => (
                &[EXTERN_REF, I64, I64, I64, ARRAY_REF, ARRAY_REF],
                &[NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::ZipOutputFinishEntry => {
                (&[EXTERN_REF, NULLABLE_ARRAY, ARRAY_REF], &[NULLABLE_ARRAY])
            }
            Self::ZipOutputFinish => (&[EXTERN_REF, NULLABLE_ARRAY, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::ZipLocalSizes => (&[ARRAY_REF, I64, I64], &[I64, I64, I32]),
            Self::ZipEntryCrc | Self::ZipAdler32 | Self::ZipCrc32c => {
                (&[I32, ARRAY_REF, I32, I32], &[I32])
            }
            Self::ZipInflateOpen => (&[], &[I64]),
            Self::ZipInflateStep => (
                &[I64, ARRAY_REF, I32, I32, ARRAY_REF, I32, I32, I32],
                &[I32, I32, I32, I32, I32],
            ),
            Self::ZipInflateClose => (&[I64], &[]),
            Self::ZipDataDescriptor => (&[ARRAY_REF, I32], &[I64, I64, I64, I32]),
            Self::ZipCodecOpen => (&[STRUCT_REF, I32, I32, I32], &[I64]),
            Self::ZipCodecControl => (&[I64, I32, I32], &[I32]),
            Self::ZipCodecDictionary => (&[I64, I32, ARRAY_REF, I32, I32], &[I32]),
            Self::ZipCodecStep => (
                &[
                    I64,
                    I32,
                    NULLABLE_ARRAY,
                    I32,
                    I32,
                    ARRAY_REF,
                    I32,
                    I32,
                    I32,
                    I32,
                ],
                &[I64, I32],
            ),
            Self::ZipCodecError => (&[I64, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::InstantNow => (&[I32], &[I64, I32]),
            Self::InstantMath => (&[I32, I64, I32, I64, I32], &[I32, I64, I32]),
            Self::InstantUntil => (&[I64, I32, I64, I32, I32, I32], &[I32, I64]),
            Self::InstantEpochMilli => (&[I64, I32], &[I32, I64]),
            Self::InstantParse => (
                &[ARRAY_REF, I32],
                &[I64, I32, I32, I32, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::InstantFormat => (&[ARRAY_REF, I64, I32], &[ARRAY_REF]),
            Self::PeriodParse => (&[ARRAY_REF], &[I32, I32, I32, I32, I32]),
            Self::DurationScale => (&[I64, I32, I64], &[I64, I32]),
            Self::DurationParse => (&[ARRAY_REF, I32], &[I64, I32, NULLABLE_ARRAY]),
            Self::DurationParseDetailed => (
                &[ARRAY_REF, I32],
                &[I64, I32, NULLABLE_ARRAY, I32, NULLABLE_ARRAY],
            ),
            Self::DurationArithmetic => (
                &[ARRAY_REF, I64, I32, I64, I32, I32],
                &[I64, I32, NULLABLE_ARRAY],
            ),
            Self::DurationFormat => (&[ARRAY_REF, I64, I32, I32], &[ARRAY_REF]),
            Self::FullFence | Self::AcquireFence | Self::ReleaseFence => (&[], &[]),
            Self::ThreadPark => (&[I64], &[]),
            Self::Exit => (&[I32], &[]),
        }
    }
}

#[doc(hidden)]
pub fn floating_text(bits: i64, double: bool) -> String {
    if double {
        super::strings::floating_decimal(f64::from_bits(bits as u64))
    } else {
        super::strings::floating_decimal(f32::from_bits(bits as u32))
    }
}

#[doc(hidden)]
pub fn legacy_floating_text(bits: i64, double: bool) -> String {
    super::strings::legacy_floating_text(bits, double, true)
}

#[doc(hidden)]
pub fn floating_text_for_release(bits: i64, double: bool, release: u16) -> String {
    if release <= 17 {
        legacy_floating_text(bits, double)
    } else {
        floating_text(bits, double)
    }
}

#[doc(hidden)]
pub fn formatter_floating_text(value: f64, release: i32) -> String {
    let bits = value.to_bits() as i64;
    if release <= 17 {
        super::strings::legacy_floating_text(bits, true, false)
    } else {
        floating_text(bits, true)
    }
}

pub const TEXT: i32 = 0;
pub const TEXT_LINE: i32 = 1;
pub const LINE: i32 = 2;
pub const INTEGER: i32 = 0;
pub const BOOLEAN: i32 = 1;
pub const CHARACTER: i32 = 2;

pub const HTTP_TEXT: i32 = 0;
pub const HTTP_BYTES: i32 = 1;
pub const HTTP_DISCARD: i32 = 2;
pub const HTTP_STREAM: i32 = 3;
pub const HTTP_PUBLISH: i32 = 4;
pub const HTTP_RESPONSE_COMPLETE: i32 = 0;
pub const HTTP_RESPONSE_IO_ERROR: i32 = 1;
pub const HTTP_RESPONSE_BAD_DEMAND: i32 = 2;
pub const HTTP_RESPONSE_DUPLICATE: i32 = 3;
pub const HTTP_RESPONSE_CALLBACK_ERROR: i32 = 4;
pub mod http_body_eof {
    pub const FIXED: i32 = 0;
    pub const CHUNK_DATA: i32 = 1;
    pub const UNPROCESSED: i32 = 2;
}

pub mod http_chunk_control {
    pub const LENGTH_EOF: i32 = 0;
    pub const INVALID_SIZE: i32 = 1;
    pub const INVALID_HEADER: i32 = 2;
    pub const EXPECTED_CR: i32 = 3;
    pub const EXPECTED_LF: i32 = 4;
}

pub const HTTP_BODY_IO_ERROR: i32 = -2;
pub const HTTP_BODY_CAPACITY: i32 = -3;
pub const HTTP_BODY_TIMEOUT: i32 = -4;
pub const HTTP_BODY_AVAILABLE: i32 = 0;
pub const HTTP_BODY_CLOSE: i32 = 1;
pub const HTTP_IO_ERROR: i32 = -1;
pub const HTTP_TIMEOUT: i32 = -2;
pub const HTTP_CONNECT_TIMEOUT: i32 = -3;
pub const HTTP_UPLOAD_FAILURE: i32 = -4;
pub const HTTP_TLS_FAILURE: i32 = -5;
pub const HTTP_TLS_CALLBACK_FAILURE: i32 = -6;
pub const HTTP_COOKIE_CALLBACK_FAILURE: i32 = -7;
pub const HTTP_CLIENT_CLOSED: i32 = -8;
pub const HTTP_CLIENT_ABORTED: i32 = -9;
pub const HTTP_BIND_FAILURE: i32 = -10;
pub const HTTP_RETRY_LIMIT: i32 = -11;
pub const HTTP_PROTOCOL_FAILURE: i32 = -12;
pub const HTTP_NO_RESPONSE_HEAD: i32 = -13;
pub const HTTP_NO_HEAD_RETRY_LIMIT: i32 = -14;
pub const HTTP_MISSING_LOCATION: i32 = -15;
pub const HTTP_MALFORMED_LOCATION: i32 = -16;
pub const HTTP_MISSING_REDIRECT_AUTHORITY: i32 = -17;
pub const HTTP_INVALID_ENDPOINT: i32 = -18;
pub const HTTP_CONNECT_REFUSED: i32 = -19;
pub const HTTP_CONNECT_CLOSED: i32 = -20;
pub const HTTP_CONNECT_RETRY_LIMIT: i32 = -21;
pub const HTTP_REQUEST_CANCELLED: i32 = -22;
pub const HTTP_UNPROCESSED: i32 = -23;
pub const HTTP_UNPROCESSED_RETRY_LIMIT: i32 = -24;
pub const HTTP_EARLY_UPGRADE: i32 = -25;
pub const HTTP_VERSION_UNSPECIFIED: i32 = 0;
pub const HTTP_VERSION_1_1: i32 = 1;
pub const HTTP_VERSION_2: i32 = 2;

pub mod websocket {
    pub const OPEN: i32 = 0;
    pub const PENDING: i32 = 1;
    pub const ARGUMENT: i32 = 2;
    pub const IO: i32 = 3;
    pub const TIMEOUT: i32 = 4;
    pub const REJECTED: i32 = 5;
    pub const UNSUPPORTED: i32 = 6;
    pub const SEND_STATE: i32 = 7;
    pub const TLS: i32 = 8;
    pub const CONNECT_TIMEOUT: i32 = 9;
    pub const PROXY_CALLBACK: i32 = 10;
    pub const FRAME_TEXT: i32 = 1;
    pub const FRAME_BINARY: i32 = 2;
    pub const FRAME_CLOSE: i32 = 8;
    pub const FRAME_PING: i32 = 9;
    pub const FRAME_PONG: i32 = 10;
    pub const FRAME_PROTOCOL: i32 = 11;
    pub const FRAME_IO: i32 = 12;
}
pub const HTTP_UPLOAD_BYTES: i32 = 0;
pub const HTTP_UPLOAD_STREAM: i32 = 1;
pub const HTTP_UPLOAD_FLOW: i32 = 2;
pub const HTTP_EXPECT_DISABLED: i32 = 0;
pub const HTTP_EXPECT_CONTINUE: i32 = 1;
pub const HTTP_EXPECT_FALLBACK: i32 = 2;

pub mod cookie {
    pub const NAME_CHECK: i32 = 0;
    pub const PARSE: i32 = 1;
    pub const DOMAIN_MATCH: i32 = 2;
    pub const TEXT: i32 = 3;
    pub const EQUAL: i32 = 4;
    pub const HASH: i32 = 5;
    pub const EXPIRED: i32 = 6;
    pub const LOWER_CASE: i32 = 7;

    pub const ADD: i32 = 0;
    pub const REMOVE: i32 = 1;
    pub const CLEAR: i32 = 2;
    pub const GET: i32 = 3;
    pub const GET_ALL: i32 = 4;
    pub const GET_URIS: i32 = 5;
    pub const PREPARE: i32 = 6;
    pub const POLICY_MATCH: i32 = 7;
    pub const SELECT: i32 = 8;
    pub const MEMBERS: i32 = 9;

    pub const INVALID_NAME: i32 = 1;
    pub const INVALID_PAIR: i32 = 2;
    pub const EMPTY_HEADER: i32 = 3;
    pub const INVALID_AGE: i32 = 4;
    pub const INVALID_VERSION: i32 = 5;

    pub const NAME: u32 = 0;
    pub const VALUE: u32 = 1;
    pub const COMMENT: u32 = 2;
    pub const COMMENT_URL: u32 = 3;
    pub const DOMAIN: u32 = 4;
    pub const PATH: u32 = 5;
    pub const PORTS: u32 = 6;
    pub const MAX_AGE: u32 = 7;
    pub const CREATED: u32 = 8;
    pub const FLAGS: u32 = 9;
    pub const VERSION: u32 = 10;

    pub const SECURE: i32 = 1;
    pub const HTTP_ONLY: i32 = 2;
    pub const DISCARD: i32 = 4;
}

pub mod http_file {
    pub const MISSING: i64 = -2;
    pub const WAIT: i32 = 0;
    pub const DATA: i32 = 1;
    pub const END: i32 = 2;
    pub const OPEN_FAILED: i32 = 3;
    pub const READ_FAILED: i32 = 4;
    pub const BAD_DEMAND: i32 = 5;
}
pub const HTTP_FLOW_SUBSCRIBED: i32 = 0;
pub const HTTP_FLOW_COMPLETED: i32 = 1;
pub const HTTP_FLOW_FAILED: i32 = 2;
pub const HTTP_REDIRECT_NEVER: i32 = 0;
pub const HTTP_REDIRECT_ALWAYS: i32 = 1;
pub const HTTP_REDIRECT_NORMAL: i32 = 2;
pub const HTTP_REDIRECT_URL: i32 = 3;
// New guests opt in to the retry budget and its explicit failure status.
pub const HTTP_ENFORCE_RETRY_LIMIT: i32 = 4;
pub const HTTP_ENFORCE_INTERIM_LIMIT: i32 = 8;
pub const HTTP_REPLAY_EMPTY_HEAD: i32 = 16;
pub const HTTP_OBSERVE_CHUNK_CONTROL: i32 = 32;
pub const HTTP_RETRY_CONNECT: i32 = 64;
pub const HTTP_RETRY_UNPROCESSED: i32 = 128;
pub const HTTP_REPORT_EARLY_UPGRADE: i32 = 256;
pub const HTTP_PENDING: i32 = 1;
pub const HTTP_EXECUTOR_DEFERRED: i32 = 1;
pub const HTTP_EXECUTOR_IMMEDIATE: i32 = 2;
pub const HTTP_TASKS_WAIT: i32 = 0;
pub const HTTP_TASKS_CANCEL: i32 = 1;
pub const HTTP_TASKS_AWAIT_TERMINATION: i32 = 2;
pub const HTTP_TASKS_SHUTDOWN: i32 = 3;

/// SAX parse flags, input state and callbacks shared by the guest and host.
pub mod sax {
    pub mod namespace {
        pub const PUSH: i32 = 1;
        pub const POP: i32 = 2;
        pub const DECLARE: i32 = 3;
        pub const ENABLE: i32 = 4;
        pub const DISABLE: i32 = 5;
        pub const ENABLED: i32 = 6;
        pub const URI: i32 = 7;
        pub const PREFIX: i32 = 8;
        pub const PREFIXES: i32 = 9;
        pub const DECLARED: i32 = 10;
        pub const FILTERED: i32 = 11;
        pub const ELEMENT: i32 = 12;
        pub const ATTRIBUTE: i32 = 13;
    }
    pub const READER_SLOT: usize = 0;
    pub const OPTIONS: usize = 4;
    pub const READ_COUNT: usize = 3;
    pub const CHARACTERS: i32 = 1;
    pub const NAMESPACES: i32 = 2;
    pub const NAMESPACE_PREFIXES: i32 = 4;
    pub const XMLNS_URIS: i32 = 8;
    pub const VALIDATION: i32 = 32;
    pub const START_DOCUMENT: i32 = 0;
    pub const END_DOCUMENT: i32 = 1;
    pub const START_ELEMENT: i32 = 2;
    pub const END_ELEMENT: i32 = 3;
    pub const TEXT: i32 = 4;
    pub const PROCESSING_INSTRUCTION: i32 = 5;
    pub const START_PREFIX: i32 = 6;
    pub const END_PREFIX: i32 = 7;
    pub const FATAL: i32 = 8;
    pub const UNSUPPORTED_ENCODING: i32 = 9;
    pub const COMMENT: i32 = 10;
    pub const START_CDATA: i32 = 11;
    pub const END_CDATA: i32 = 12;
    pub const VALIDITY_ERROR: i32 = 13;
    pub const IGNORABLE_WHITESPACE: i32 = 14;
    pub const MALFORMED_BYTES: i32 = 15;
    pub const LOCATOR_ENCODING: i32 = 16;
    pub const XML_DECLARATION: i32 = 17;
    pub const START_ENTITY: i32 = 18;
    pub const END_ENTITY: i32 = 19;
    pub const START_DTD: i32 = 20;
    pub const END_DTD: i32 = 21;
    pub const LEXICAL_EVENTS: i32 = 256;
    pub const LEGACY_BYTE_ERRORS: i32 = 64;
    pub const LEGACY_DTD_ERRORS: i32 = 128;
    // Attribute flag characters retain declared/specified in the low bits.
    pub const ATTRIBUTE_TYPES: [&str;9] = ["CDATA","ID","IDREF","IDREFS","NMTOKEN","NMTOKENS","ENTITY","ENTITIES","NOTATION"];
}

/// XMLStreamReader event types, cursor operations and query selectors.
pub mod stax {
    pub mod output {
        pub const START: i32 = 0;
        pub const EMPTY: i32 = 1;
        pub const END: i32 = 2;
        pub const ATTR: i32 = 3;
        pub const NS: i32 = 4;
        pub const BIND: i32 = 5;
        pub const PREFIX: i32 = 6;
        pub const DOC: i32 = 7;
        pub const END_DOC: i32 = 8;
        pub const TEXT: i32 = 9;
        pub const RAW: i32 = 10;
        pub const CDATA: i32 = 11;
        pub const COMMENT: i32 = 12;
        pub const ENTITY: i32 = 13;
        pub const PI: i32 = 14;
    }

    // XmlSchemaEvent only. SAX reports mappings before their start tag.
    pub const SAX_PREFIX_MAPPING: i32 = -13;
    pub const SAX_ATTRIBUTE: i32 = -10;
    pub const SAX_START: i32 = -START_ELEMENT;
    pub const SAX_END: i32 = -END_ELEMENT;
    // StaxOpen input flags. Older modules pass 0 (bytes) or 1 (characters).
    pub const CHARACTER_INPUT: i32 = 1;
    pub const ACTIVE_PREFIXES_ONLY: i32 = 2;

    pub const START_ELEMENT: i32 = 1;
    pub const END_ELEMENT: i32 = 2;
    pub const PROCESSING_INSTRUCTION: i32 = 3;
    pub const CHARACTERS: i32 = 4;
    pub const COMMENT: i32 = 5;
    pub const START_DOCUMENT: i32 = 7;
    pub const END_DOCUMENT: i32 = 8;

    pub const NEXT: i32 = 0;
    pub const NEXT_TAG: i32 = 1;
    pub const ELEMENT_TEXT: i32 = 2;
    pub const OK: i32 = 0;
    pub const STREAM_ERROR: i32 = -1;
    pub const NO_MORE: i32 = -2;
    pub const ILLEGAL_STATE: i32 = -3;
    pub const BAD_INDEX: i32 = -4;

    pub const EVENT: i32 = 0;
    pub const HAS_NEXT: i32 = 1;
    pub const HAS_NAME: i32 = 2;
    pub const HAS_TEXT: i32 = 3;
    pub const WHITE_SPACE: i32 = 4;
    pub const ATTRIBUTE_COUNT: i32 = 5;
    pub const NAMESPACE_COUNT: i32 = 6;
    pub const TEXT_LENGTH: i32 = 7;
    pub const STANDALONE: i32 = 8;
    pub const STANDALONE_SET: i32 = 9;
    pub const ATTRIBUTE_SPECIFIED: i32 = 10;
    pub const COALESCING: i32 = 11;

    pub const TEXT: i32 = 0;
    pub const LOCAL_NAME: i32 = 1;
    pub const PREFIX: i32 = 2;
    pub const URI: i32 = 3;
    pub const SCOPE_URI: i32 = 4;
    pub const DECL_PREFIX: i32 = 5;
    pub const DECL_URI: i32 = 6;
    pub const ATTR_LOCAL_NAME: i32 = 7;
    pub const ATTR_PREFIX: i32 = 8;
    pub const ATTR_URI: i32 = 9;
    pub const ATTR_VALUE: i32 = 10;
    pub const ATTR_TYPE: i32 = 11;
    pub const ATTR_LOOKUP: i32 = 12;
    pub const PI_TARGET: i32 = 13;
    pub const PI_DATA: i32 = 14;
    pub const ENCODING: i32 = 15;
    pub const ENCODING_SCHEME: i32 = 16;
    pub const VERSION: i32 = 17;
    pub const RESULT_TEXT: i32 = 18;
    pub const REQUIRE: i32 = 19;
    pub const SCOPE_PREFIX: i32 = 20;
}

/// Fields of the WasmGC objects accepted and constructed by SendHttpWithPolicy.
pub mod http_layout {
    pub const REQUEST_URI: u32 = 0;
    pub const REQUEST_METHOD: u32 = 1;
    pub const REQUEST_PUBLISHER: u32 = 2;
    pub const REQUEST_HEADERS: u32 = 3;
    pub const REQUEST_TIMEOUT: u32 = 4;
    pub const REQUEST_VERSION: u32 = 5;
    pub const REQUEST_EXPECT_CONTINUE: u32 = 6;
    pub const REQUEST_HEADERS_VIEW: u32 = 7;
    pub const RESPONSE_BODY: u32 = 1;
    pub const RESPONSE_HEADERS: u32 = 3;
    pub const RESPONSE_PREVIOUS: u32 = 4;
    pub const RESPONSE_SSL_SESSION: u32 = 5;
    pub const RESPONSE_VERSION: u32 = 6;
    pub const RESPONSE_CONNECTION_LABEL: u32 = 7;
    pub const CLIENT_CONNECT_TIMEOUT: u32 = 0;
    pub const CLIENT_SHUTDOWN: u32 = 1;
    pub const CLIENT_TASKS: u32 = 3;
    pub const CLIENT_SSL_CONTEXT: u32 = 4;
    pub const CLIENT_SSL_PARAMETERS: u32 = 5;
    pub const CLIENT_VERSION: u32 = 6;
    pub const CLIENT_COOKIE_HANDLER: u32 = 7;
    pub const CLIENT_PROXY_SELECTOR: u32 = 8;
    pub const CLIENT_EFFECTIVE_PROXY: u32 = 9;
    pub const CLIENT_AUTHENTICATOR: u32 = 10;
    pub const CLIENT_AUTH_RELEASE: u32 = 11;
    pub const CLIENT_EXECUTOR: u32 = 12;
    pub const CLIENT_LOCAL_ADDRESS: u32 = 13;
    pub const INET_ADDRESS_BYTES: u32 = 0;
    pub const INET_ADDRESS_NAME: u32 = 1;
    pub const INET_ADDRESS_SCOPE: u32 = 2;
    pub const INET_ADDRESS_CANONICAL: u32 = 3;
    pub const INET6_ADDRESS_INTERFACE: u32 = 4;
    pub const INET6_EXPLICIT_ZERO: u32 = 5;
    pub const HANDLED_PUBLISHER: u32 = 5;
}

pub mod http_proxy {
    pub const ARGUMENT_ERROR: i32 = -1;
    pub const DIRECT: i32 = 0;
    pub const HTTP: i32 = 1;
    pub const SOCKS: i32 = 2;
}

pub mod network_interface {
    pub const ALL: i32 = 0;
    pub const NAME_QUERY: i32 = 1;
    pub const INDEX_QUERY: i32 = 2;
    pub const ADDRESS_QUERY: i32 = 3;

    pub const UP: i32 = 0;
    pub const LOOPBACK: i32 = 1;
    pub const POINT_TO_POINT: i32 = 2;
    pub const MULTICAST: i32 = 3;
    pub const MTU: i32 = 4;
    pub const HARDWARE: i32 = 5;

    pub const NAME: u32 = 0;
    pub const DISPLAY: u32 = 1;
    pub const INDEX_FIELD: u32 = 2;
    pub const ADDRESSES: u32 = 3;
    pub const BINDINGS: u32 = 4;
    pub const CHILDREN: u32 = 5;
    pub const PARENT: u32 = 6;
    pub const VIRTUAL: u32 = 7;

    pub const BOUND_ADDRESS: u32 = 0;
    pub const BROADCAST: u32 = 1;
    pub const PREFIX: u32 = 2;
}

pub mod inet_address {
    pub const RAW: i32 = 0;
    pub const LOOKUP: i32 = 1;
    pub const LOOPBACK: i32 = 2;
    pub const LITERAL: i32 = 3;
    pub const LITERAL_V4: i32 = 4;
    pub const POSIX_V4: i32 = 5;
    pub const LITERAL_V6: i32 = 6;
    pub const RAW_V6: i32 = 7;
    pub const NAMED_SCOPE: i32 = 3;
    pub const ZERO_SCOPE: i32 = 4;
    pub const NO_NAME: i32 = 0;
    pub const INPUT_NAME: i32 = 1;
    pub const LOCALHOST: i32 = 2;
}

/// Shared fields and operation codes for archive completion stages.
pub mod future {
    pub const STATE: u32 = 0;
    pub const OUTCOME: u32 = 1;
    pub const LISTENERS: u32 = 2;
    pub const PRODUCER: u32 = 3;
    pub const CANCEL_ORIGIN: u32 = 4;
    pub const HTTP_EXECUTOR: u32 = 9;

    pub const PENDING: i32 = 0;
    pub const SUCCESS: i32 = 1;
    pub const FAILURE: i32 = 2;
    pub const CANCELLED: i32 = 3;

    pub const NEXT: u32 = 0;
    pub const SOURCE: u32 = 1;
    pub const TARGET: u32 = 2;
    pub const ACTION: u32 = 3;
    pub const KIND: u32 = 4;

    pub const APPLY: i32 = 0;
    pub const ACCEPT: i32 = 1;
    pub const RUN: i32 = 2;
    pub const COMPOSE: i32 = 3;
    pub const RECOVER: i32 = 4;
    pub const RECOVER_COMPOSE: i32 = 5;
    pub const HANDLE: i32 = 6;
    pub const OBSERVE: i32 = 7;
    pub const RELAY: i32 = 8;
    pub const SUPPRESS: i32 = 9;
    pub const HTTP_HANDLER: i32 = 10;
    pub const HTTP_BODY: i32 = 11;
    pub const HTTP_SUBSCRIBE: i32 = 12;
    pub const HTTP_BODY_STAGE: i32 = 13;
    pub const HTTP_ABORT: i32 = 14;
    pub const ALL_LEFT: i32 = 15;
    pub const ALL_RIGHT: i32 = 16;
    pub const COMBINE: i32 = 17;
    pub const ACCEPT_BOTH: i32 = 18;
    pub const RUN_BOTH: i32 = 19;
    pub const APPLY_EITHER: i32 = 20;
    pub const ACCEPT_EITHER: i32 = 21;
    pub const RUN_EITHER: i32 = 22;
    pub const ANY_OF: i32 = 23;

    pub const SUBMIT: i32 = 24;
    pub const ASYNC: i32 = 0x100;
    pub const ASYNC_RELAY_FAILURE: i32 = 0x200;
    pub const STAGE_FLAGS: i32 = ASYNC | ASYNC_RELAY_FAILURE;
    pub const ASYNC_EXECUTOR: u32 = 0;
    pub const ASYNC_CALLBACK: u32 = 1;
    pub const ASYNC_NODE: u32 = 2;

    pub fn is_pair(kind: i32) -> bool {
        matches!(
            kind & !STAGE_FLAGS,
            COMBINE | ACCEPT_BOTH | RUN_BOTH | APPLY_EITHER | ACCEPT_EITHER | RUN_EITHER
        )
    }

    pub const TIMER_TIMEOUT: i32 = 0;
    pub const TIMER_VALUE: i32 = 1;
    pub const TIMER_EXECUTE: i32 = 2;

    pub const PAIR_LEFT: u32 = 0;
    pub const PAIR_RIGHT: u32 = 1;
    pub const PAIR_CALLBACK: u32 = 2;
}

pub const SERVLET_METHOD: i32 = 0;
pub const SERVLET_URI: i32 = 1;
pub const SERVLET_QUERY: i32 = 2;
pub const SERVLET_PATH: i32 = 3;
pub const SERVLET_PATH_INFO: i32 = 4;
pub const SERVLET_HEADER_VALUE: i32 = 5;
pub const SERVLET_INVALID_HEADER_DATE: i64 = i64::MIN;
/// Default Tomcat connector maxLocaleCount for a request.
pub const SERVLET_MAX_LOCALES: i32 = 10;
pub const SERVLET_PARAMETER: i32 = 6;
pub const REST_COOKIE: i32 = 101;
pub const REST_FORM: i32 = 102;
pub const SERVLET_CONTEXT: i32 = 7;
pub const SERVLET_DISPATCH_ATTRIBUTE: i32 = 8;
pub const SERVLET_MAPPING_PATTERN: i32 = 9;
pub const SERVLET_MAPPING_VALUE: i32 = 10;
pub const SERVLET_MAPPING_NAME: i32 = 11;
pub const SERVLET_MAPPING_KIND: i32 = 12;
pub const SERVLET_LEGACY_DISPATCH_ATTRIBUTE: i32 = 13;
pub const SERVLET_ERROR_ATTRIBUTE: i32 = 14;
pub const SERVLET_CONTENT_TYPE: i32 = 15;
pub const SERVLET_RESPONSE_ENCODING: i32 = 16;
pub const SERVLET_REQUEST_ENCODING: i32 = 17;
pub const SERVLET_REQUEST_CONTENT_TYPE: i32 = 18;
pub const SERVLET_CONTEXT_REQUEST_ENCODING: i32 = 19;
pub const SERVLET_CONTEXT_RESPONSE_ENCODING: i32 = 20;
pub const SERVLET_RESPONSE_HEADER_VALUE: i32 = 21;
pub const SERVLET_REQUEST_READER_ENCODING: i32 = 32;
pub const SERVLET_CONTEXT_SERVER_INFO: i32 = 33;
pub const SERVLET_REQUEST_CONTEXT_PATH: i32 = 38;
pub const SERVLET_HEADER_INTEGER: i32 = 2;
pub const SERVLET_HEADER_NULL_VALUE: i32 = 4;
pub const SERVLET_COOKIE_OK: i32 = 0;
pub const SERVLET_COOKIE_INVALID: i32 = 1;
pub const SERVLET_COOKIE_NULL: i32 = 2;
pub const SERVLET_RESPONSE_MEDIA_TYPE: i32 = 0;
pub const SERVLET_RESPONSE_CHARSET: i32 = 1;
pub const SERVLET_WRITER_UNSUPPORTED_ENCODING: i32 = -1;
pub const SERVLET_OUTPUT_STREAM: i32 = 0;
pub const SERVLET_OUTPUT_LENGTH: i32 = 1;
pub const SERVLET_OUTPUT_RESET_BUFFER: i32 = 2;
pub const SERVLET_OUTPUT_RESET: i32 = 3;
pub const SERVLET_OUTPUT_GET_BUFFER_SIZE: i32 = 4;
pub const SERVLET_OUTPUT_SET_BUFFER_SIZE: i32 = 5;
pub const SERVLET_STATIC_HEAD: i32 = 1;
pub const SERVLET_STATIC_LENGTH: i32 = 2;
pub const SERVLET_STATIC_TEXT: i32 = 4;
pub const SERVLET_STATIC_WRITER_LENGTH: i32 = 8;
pub const SERVLET_STATIC_MULTIPART: i32 = 16;
pub const SERVLET_STATIC_INCLUDE_MISSING: i32 = -1;
pub const SERVLET_STATIC_ERROR_MESSAGE: i32 = -2;
/// Guest path of the private, writable directory owned by a Servlet deployment.
pub const SERVLET_TEMP_MOUNT: &str = "/.javawc-tmp";
pub const SERVLET_TEMP_ATTRIBUTE: &str = "jakarta.servlet.context.tempdir";
pub const SERVLET_ERROR_ATTRIBUTES: [&str; 8] = [
    "status_code",
    "exception_type",
    "message",
    "exception",
    "request_uri",
    "query_string",
    "servlet_name",
    "method",
];
pub const SERVLET_MAPPING_KINDS: [&str; 5] =
    ["CONTEXT_ROOT", "DEFAULT", "EXACT", "EXTENSION", "PATH"];
pub const DISPATCH_FORWARD: i32 = 0;
pub const DISPATCH_INCLUDE: i32 = 1;
pub const DISPATCH_REQUEST: i32 = 2;
pub const DISPATCH_ASYNC: i32 = 3;
pub const DISPATCH_ERROR: i32 = 4;
pub const SERVLET_ERROR_EXCEPTION_ALLOW_COMMITTED: i32 = 2;
pub const DISPATCH_TYPES: [&str; 5] = ["FORWARD", "INCLUDE", "REQUEST", "ASYNC", "ERROR"];
pub const DISPATCH_ABSOLUTE: i32 = 0;
pub const DISPATCH_RELATIVE: i32 = 1;
pub const DISPATCH_NAMED: i32 = 2;
pub const DISPATCH_NOT_FOUND: i32 = -1;
pub const DISPATCH_COMMITTED: i32 = -2;
pub const DISPATCH_INACTIVE: i32 = -3;
pub const SERVLET_REQUEST_GET: i32 = 0;
pub const SERVLET_REQUEST_HEAD: i32 = 1;
pub const SERVLET_REQUEST_POST: i32 = 2;
pub const SERVLET_REQUEST_PUT: i32 = 3;
pub const SERVLET_REQUEST_DELETE: i32 = 4;
pub const SERVLET_REQUEST_OTHER: i32 = 5;
pub const SERVLET_BODY_AVAILABLE: i32 = 0;
pub const SERVLET_BODY_FINISHED: i32 = 1;
pub const SERVLET_BODY_CLOSE: i32 = 2;
pub const SERVLET_BODY_SELECT: i32 = 3;
pub const SERVLET_BODY_READY: i32 = 4;
pub const SERVLET_BODY_BLOCKING: i32 = 5;
pub const SERVLET_BODY_TRAILERS_READY: i32 = 6;
pub const SERVLET_BODY_SELECT_READER: i32 = 7;
pub const SERVLET_BODY_READER_SELECTED: i32 = 8;
pub const SERVLET_BODY_ERROR: i32 = -2;
pub const SERVLET_BODY_NOT_READY: i32 = -3;
pub const SERVLET_BODY_READ_ONLY: i32 = -4;
pub const SERVLET_READ_BUFFER: i32 = 2;
pub const SERVLET_READ_ONLY_BUFFER: i32 = 3;
pub const ASYNC_SUPPORTED: i32 = 0;
pub const ASYNC_STARTED: i32 = 1;
pub const ASYNC_START: i32 = 2;
pub const ASYNC_ATTACH: i32 = 3;
pub const ASYNC_QUEUE: i32 = 4;
pub const ASYNC_COMPLETE: i32 = 5;
pub const ASYNC_SET_TIMEOUT: i32 = 6;
pub const ASYNC_GET_TIMEOUT: i32 = 7;
pub const ASYNC_VALID: i32 = 8;
pub const ASYNC_HAS_CONTEXT: i32 = 9;
pub const ASYNC_ABORT: i32 = 10;
pub const ASYNC_READ_LISTENER: i32 = 11;
pub const ASYNC_FAILURE: i32 = 12;
pub const ASYNC_WRITE_LISTENER: i32 = 13;
pub const ASYNC_WRITE_READY: i32 = 14;
pub const ASYNC_DISPATCH_READY: i32 = 15;
pub const ASYNC_DISPATCH_TARGET: i32 = 16;
pub const ASYNC_DISPATCH_INVALID_PATH: i64 = -1;
pub const ASYNC_DISPATCH_NO_TARGET: i64 = -2;
pub const ASYNC_VALIDATE_REQUEST_RESPONSE: i64 = 1;
pub const ASYNC_START_ORIGINAL_REQUEST: i64 = 1;
pub const ASYNC_START_SUPPLIED_REQUEST: i64 = 2;
pub const UPGRADE_CHECK: i32 = 0;
pub const UPGRADE_REGISTER: i32 = 1;
pub const UPGRADE_CLOSE: i32 = 2;
pub const ASYNC_READ_DATA: i32 = 0;
pub const ASYNC_READ_END: i32 = 1;
pub const ASYNC_READ_ERROR: i32 = 2;
pub const SERVLET_OUTPUT_NOT_READY: i32 = -1;
pub const BUFFER_POSITION_FIELD: u32 = 1;
pub const ASYNC_ON_COMPLETE: i32 = 0;
pub const ASYNC_ON_TIMEOUT: i32 = 1;
pub const ASYNC_ON_ERROR: i32 = 2;
pub const ASYNC_ON_START: i32 = 3;
pub const ASYNC_STORE_ERROR: i32 = 4;

pub mod servlet_authentication {
    pub const AUTH_TYPE: i32 = 34;
    pub const REMOTE_USER: i32 = 35;
    pub const PRINCIPAL_SLOT: i32 = 3;
    pub const CHECK: i32 = 0;
    pub const BEGIN: i32 = 1;
    pub const IS_USER_IN_ROLE: i32 = 2;
}

pub mod servlet_credentials {
    pub const CHALLENGE_TEXT: i32 = 37;
    pub const CHECK: i32 = 0;
    pub const AUTHENTICATE: i32 = 1;
    pub const LOGIN: i32 = 2;
    pub const LOGOUT: i32 = 3;
    pub const CACHE: i32 = 4;

    pub const FAILED: i32 = 0;
    pub const SUCCESS: i32 = 1;
    pub const CHALLENGE: i32 = 2;
    pub const ROTATE: i32 = 3;
    pub const ALREADY_AUTHENTICATED: i32 = 4;

    pub const DENIED_FLAG: i32 = 1;
    pub const ROTATE_FLAG: i32 = 2;
}

pub mod servlet_request_origin {
    pub const PROTOCOL: i32 = 22;
    pub const SCHEME: i32 = 23;
    pub const SERVER_NAME: i32 = 24;
    pub const REMOTE_ADDR: i32 = 25;
    pub const LOCAL_ADDR: i32 = 26;
    pub const REQUEST_URL: i32 = 27;
    pub const REQUEST_ID: i32 = 28;
    pub const CONNECTION_ID: i32 = 29;
    pub const CONNECTION_PROTOCOL: i32 = 30;
    pub const PROTOCOL_REQUEST_ID: i32 = 31;
    pub const LOCAL_NAME: i32 = 36;

    pub const SERVER_PORT: i32 = 0;
    pub const REMOTE_PORT: i32 = 1;
    pub const LOCAL_PORT: i32 = 2;
    pub const SECURE: i32 = 3;

    pub const REQUEST_ID_SLOT: i32 = 0;
    pub const CONNECTION_SLOT: i32 = 1;
    pub const PROTOCOL_REQUEST_ID_SLOT: i32 = 2;
}

pub mod servlet_request_tls {
    pub const PROTOCOL: i32 = 39;
    pub const CIPHER_SUITE: i32 = 40;
    pub const SESSION_ID: i32 = 41;
    pub const KEY_SIZE: i32 = 4;

    pub const KEY_SIZE_ATTRIBUTE: &str = "jakarta.servlet.request.key_size";
    pub const TEXT_ATTRIBUTES: [(i32, &str); 3] = [
        (PROTOCOL, "jakarta.servlet.request.secure_protocol"),
        (CIPHER_SUITE, "jakarta.servlet.request.cipher_suite"),
        (SESSION_ID, "jakarta.servlet.request.ssl_session_id"),
    ];
}

pub mod servlet_context_settings {
    pub const CHECK_STARTING: i32 = 0;
    pub const SESSION_TIMEOUT: i32 = 1;
    pub const SERVLET_ASYNC_ENABLE: i32 = 2;
    pub const SERVLET_ASYNC_DISABLE: i32 = 3;
    pub const FILTER_ASYNC_ENABLE: i32 = 4;
    pub const FILTER_ASYNC_DISABLE: i32 = 5;
    pub const SESSION_TRACKING_MODES: i32 = 6;

    pub const TRACK_COOKIE: i32 = 1;
    pub const TRACK_URL: i32 = 2;
    pub const DEFAULT_TRACKING: i32 = TRACK_COOKIE | TRACK_URL;
}

pub mod servlet_registration_mappings {
    pub const READ: i32 = 0;
    pub const ADD: i32 = 1;
    pub const READ_FILTER_SERVLET_NAMES: i32 = 2;
    pub const READ_FILTER_URL_PATTERNS: i32 = 3;
    // Object[][] rows contain method name (null for the default), empty role
    // semantic, transport guarantee and String[] roles. Return conflicting URLs.
    pub const SET_SECURITY: i32 = 4;
    pub const OK: i32 = 0;
    pub const INVALID: i32 = 1;
    pub const INITIALIZED: i32 = 2;
}

pub mod servlet_parameters {
    // Newer guests can retrieve named values from a dispatch's live map.
    pub const DISPATCH_AWARE: i32 = 0x100;
    pub const USE_MAP: i32 = 6;
    pub const FIRST: i32 = 0;
    pub const VALUES: i32 = 1;
    pub const NAMES: i32 = 2;
    pub const MAP: i32 = 3;
    pub const OK: i32 = 0;
    pub const INVALID: i32 = 1;
    pub const LIMIT: i32 = 2;
    pub const IO: i32 = 3;
    pub const REENTRANT: i32 = 4;
    pub const BODY_ACCESS_CONFLICT: i32 = 5;
}
pub mod servlet_multipart {
    pub const OK: i32 = 0;
    pub const UNCONFIGURED: i32 = 1;
    pub const INVALID: i32 = 2;
    pub const LIMIT: i32 = 3;
    pub const IO: i32 = 4;
    pub const REENTRANT: i32 = 5;
    pub const NAME: i32 = 0;
    pub const FILENAME: i32 = 1;
    pub const CONTENT_TYPE: i32 = 2;
    pub const HEADER: i32 = 3;
    pub const HEADERS: i32 = 4;
    pub const HEADER_NAMES: i32 = 5;
    pub const SIZE: i32 = 0;
    pub const OPEN: i32 = 1;
    pub const DELETE: i32 = 2;
    pub const WRITE: i32 = 3;
    pub const CLOSE: i32 = 4;
}
pub const SERVLET_FILTER_END: i32 = -1;
pub const SERVLET_FILTER_INACTIVE: i32 = -2;
pub const SERVLET_REDIRECT_BAD_INPUT: i32 = -1;
pub const SESSION_HANDLE_FIELD: u32 = 0;
pub const SESSION_CONTEXT_FIELD: u32 = 1;
pub const SESSION_ATTRIBUTES_FIELD: u32 = 2;
pub const SESSION_ID_FIELD: u32 = 3;
pub const SESSION_REQUESTED_ID: i32 = 0;
pub const SESSION_ROTATE_ID: i32 = 1;
pub const SESSION_VALID: i32 = 0;
pub const SESSION_NEW: i32 = 1;
pub const SESSION_CREATED: i32 = 2;
pub const SESSION_ACCESSED: i32 = 3;
pub const SESSION_INTERVAL: i32 = 4;
pub const SESSION_SET_INTERVAL: i32 = 5;
pub const SESSION_INVALIDATE: i32 = 6;
pub const SESSION_REQUESTED_VALID: i32 = 7;
pub const SESSION_REQUESTED_COOKIE: i32 = 8;
pub const SESSION_BEGIN_INVALIDATE: i32 = 9;
pub const SESSION_FINISH_INVALIDATE: i32 = 10;
pub const SESSION_REQUESTED_URL: i32 = 11;
pub const SESSION_ACCESSIBLE: i32 = 12;
pub const SESSION_INVALID: i64 = i64::MIN;

pub mod affine {
    pub const COPY: i32 = 0;
    pub const TRANSLATE: i32 = 1;
    pub const SCALE: i32 = 2;
    pub const SHEAR: i32 = 3;
    pub const ROTATE: i32 = 4;
    pub const VECTOR: i32 = 5;
    pub const QUADRANT: i32 = 6;
    pub const CONCAT: i32 = 7;
    pub const PRE: i32 = 8;
    pub const INVERSE: i32 = 9;
    pub const TYPE: i32 = 0;
    pub const HASH: i32 = 1;
    pub const HASH_SIGNED_ZERO: i32 = 2;
}


/// Conversation operations shared by the WAR compiler and the Servlet host.
pub mod conversation {
    pub const ACTIVE: i32 = 0;
    pub const INACTIVE: i32 = 1;
    pub const MISSING: i32 = 2;
    pub const BUSY: i32 = 3;
    pub const END: i32 = 0;
    pub const TRANSIENT: i32 = 1;
    pub const TIMEOUT: i32 = 2;
    pub const SET_TIMEOUT: i32 = 3;
}

pub mod trace_state {
    pub const PARSE: i32 = 0;
    pub const GET: i32 = 1;
    pub const PUT: i32 = 2;
    pub const REMOVE: i32 = 3;
}
