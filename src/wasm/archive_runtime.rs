//! Core imports used by the Rust runtime for compiled JVM archives.

pub mod calendar;
pub mod filesystem;
mod servlet;
pub mod stack_trace;
pub mod uri;
pub mod web;

pub(crate) use servlet::matches_path as matches_servlet_path;
pub use servlet::{FilterMapping, FilterTarget, MultipartConfig, ServletMappings, SessionSettings};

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
pub const ASSERTION_OPTIONS_ENV: &str = "JAVAWC_ASSERTION_OPTIONS";
pub const COMMAND_SECTION: &str = "javawc-archive-command";
pub const SERVLET_SECTION: &str = "javawc-archive-servlet";
pub const SERVLET_START: &str = "javawc-servlet-start";
pub const SERVLET_HANDLE: &str = "javawc-servlet-handle";
pub const SERVLET_STOP: &str = "javawc-servlet-stop";
pub const SERVLET_ASYNC_RUN: &str = "javawc-servlet-async-run";
pub const SERVLET_ASYNC_DISPATCH: &str = "javawc-servlet-async-dispatch";
pub const SERVLET_ASYNC_FINISH: &str = "javawc-servlet-async-finish";
pub const SERVLET_ASYNC_READ: &str = "javawc-servlet-async-read";
pub const SERVLET_ASYNC_WRITE: &str = "javawc-servlet-async-write";
pub const SERVLET_ASYNC_NOTIFY: &str = "javawc-servlet-async-notify";
pub const SERVLET_ASYNC_ERROR: &str = "javawc-servlet-async-error";
pub const SERVLET_UPGRADE_INIT: &str = "javawc-servlet-upgrade-init";
pub const SERVLET_UPGRADE_DESTROY: &str = "javawc-servlet-upgrade-destroy";
pub const SERVLET_EXPIRE_SESSION: &str = "javawc-servlet-expire-session";
pub const SERVLET_CONSUME_SESSION: &str = "javawc-servlet-consume-session";
pub const FUTURE_POLL: &str = "javawc-future-poll";
pub const FUTURE_WATCH: &str = "javawc-future-watch";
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
pub const HTTP_TLS_TASK: &str = "javawc-http-tls-task";
pub const HTTP_FLOW_TEMPLATE: &str = "javawc-http-flow-template";
pub const HTTP_FLOW_LENGTH: &str = "javawc-http-flow-length";
pub const HTTP_FLOW_SUBSCRIBE: &str = "javawc-http-flow-subscribe";
pub const HTTP_FLOW_REQUEST: &str = "javawc-http-flow-request";
pub const HTTP_FLOW_CANCEL: &str = "javawc-http-flow-cancel";
pub const HTTP_RESPONSE_SUBSCRIBED: &str = "javawc-http-response-subscribed";
pub const HTTP_RESPONSE_NEXT: &str = "javawc-http-response-next";
pub const HTTP_RESPONSE_END: &str = "javawc-http-response-end";
pub const HTTP_RESPONSE_ERROR: &str = "javawc-http-response-error";
pub const HTTP_RESPONSE_FAIL: &str = "javawc-http-response-fail";

pub mod transform {
    pub const VERSION: i32 = 0;
    pub const ENCODING: i32 = 1;
    pub const INPUT_ENCODING: i32 = 2;
    pub const URI: i32 = 3;
    pub const STANDALONE: i32 = 4;

    pub const OK: i32 = 0;
    pub const INVALID: i32 = 1;
}

pub mod document {
    pub const JSON: i32 = 0;
    pub const XML: i32 = 1;
    pub const XML_NAMESPACE_AWARE: i32 = 2;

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

    pub const DOM_HANDLE_FIELD: usize = 0;
    pub const DOM_OWNER_FIELD: usize = 1;
    pub const DOM_CACHE_FIELD: usize = 2;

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

    pub const DOM_APPEND: i32 = 0;
    pub const DOM_INSERT: i32 = 1;
    pub const DOM_REPLACE: i32 = 2;
    pub const DOM_REMOVE: i32 = 3;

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

    pub const JSON_ADD: i32 = 0;
    pub const JSON_INSERT: i32 = 1;
    pub const JSON_SET: i32 = 2;
    pub const JSON_REMOVE: i32 = 3;
    pub const JSON_MERGE: i32 = 4;

    pub const JSON_BAD_INDEX: i32 = 1;
    pub const JSON_BAD_NUMBER: i32 = 2;
}

pub mod big_integer {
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

pub mod xml_signature {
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
    pub mod signature {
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
    pub const CIPHERS_CONTEXT_DEFAULT: i32 = 0;
    pub const CIPHERS_CONTEXT_SUPPORTED: i32 = 1;
    pub const CIPHERS_ENGINE_ENABLED: i32 = 2;
    pub const CIPHERS_ENGINE_SUPPORTED: i32 = 3;
    pub const PKCS12_KEYSTORE: i32 = 0;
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
    }

    impl Error {
        pub const ALL: [Self; 12] = [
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
                Self::ArgumentIndex => "java/util/IllegalFormatArgumentIndexException",
            }
        }
    }
}

pub mod message_format {
    pub const END: i32 = -2;
    pub const LITERAL: i32 = -1;
    pub const PLAIN: i32 = 0;
    pub const NUMBER: i32 = 1;
    pub const CHOICE: i32 = 2;
    pub const UNSUPPORTED: i32 = 1;
    pub const NULL_LOCALE: i32 = 2;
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

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub enum Import {
    DirectoryOpen,
    DirectoryNext,
    DirectoryClose,
    ReadSymbolicLink,
    StringIntern,
    SystemInputRead,
    SystemInputClose,
    WeakQueue,
    WeakReference,
    SoftReference,
    WeakGet,
    WeakClear,
    WeakTake,
    ReachabilityFence,
    CollectGarbage,
    ArgumentCount,
    ArgumentLength,
    ReadArgument,
    DesiredAssertionStatus,
    UpdateAssertionStatus,
    RegexCompile,
    RegexState,
    RegexSnapshot,
    RegexStep,
    RegexControl,
    RegexProperty,
    RegexOffsets,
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
    ParseFloating,
    ParseSignedInteger,
    PackageVersionCompatible,
    FormatterStart,
    FormatterNext,
    FormatterCallback,
    FormatterCaseLocale,
    FormatterWrite,
    FormatterFinish,
    DatePattern,
    DateRender,
    DateDescribe,
    ClassNameParts,
    PrepareDefinedClass,
    PreparedClassKind,
    PreparedClassInterface,
    PreparedClassSamePackage,
    PublishDefinedClass,
    DefinedClassSimpleName,
    DefinedClassEnclosingName,
    DefinedEnclosingExecutable,
    LookupDefinedExecutable,
    DefinedClassAnnotations,
    DefinedClassInterface,
    DefinedClassPermits,
    DefinedClassAllowsSubtype,
    LookupDefinedMethod,
    ReadDefinedParameters,
    CallDefinedMethod,
    RegisterArrayClass,
    ReadArrayClass,
    CalendarNew,
    CalendarCopy,
    CalendarCompare,
    CalendarOp,
    CharacterCase,
    ChangeStringCase,
    ReplaceSequence,
    CompareStringCase,
    BreakScan,
    BreakMove,
    BreakChecksum,
    BreakDescription,
    BreakEqual,
    BreakLocales,
    CollatorProfile,
    CollatorCompare,
    CollatorRules,
    CollatorHash,
    CollationKey,
    CollationKeyBytes,
    CollatorLocales,
    MessageCompile,
    MessageStep,
    MessagePattern,
    MessageRender,
    MessageParse,
    IdentifierFlags,
    CharacterProperty,
    SourceNameCheck,
    ParseRuntimeVersion,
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
    TextDecoderLine,
    TextDecoderDiscardLine,
    FilePathText,
    CompareFilePaths,
    FileAttribute,
    FileMutation,
    FileList,
    NioPathNew,
    NioPathText,
    NioFileTest,
    NioOutputOpen,
    NioOutputWrite,
    NioOutputClose,
    NioPathNumber,
    NioSchemeLowercase,
    NioMatcherCreate,
    NioMatcherMatches,
    UriCheck,
    UriComponent,
    UriPort,
    FileUriPath,
    SystemProperty,
    SystemEnvironment,
    LocaleInitialize,
    LocaleText,
    LocaleHash,
    BundleCandidates,
    PropertyBundleEntries,
    PropertyLoadChunk,
    PropertyStoreText,
    PropertyStoreComment,
    CaptureStackTrace,
    ValidateHttpUri,
    ValidateHttpMethod,
    AddHttpHeader,
    EncodeUtf8,
    SendHttp,
    SendHttpWithPolicy,
    SendHttpWithClient,
    ReadHttpBody,
    ReadHttpBodyArray,
    SkipHttpBody,
    HttpBodyControl,
    HttpFlowSignal,
    HttpFlowBytes,
    SubscribeHttpResponse,
    RequestHttpResponse,
    CancelHttpResponse,
    SubscribeManagedHttpResponse,
    AbortHttpResponse,
    StartHttp,
    PollHttp,
    ReleaseHttp,
    HttpClientTasks,
    FutureDrive,
    FutureAttach,
    FutureNotify,
    FutureWatch,
    FutureEvents,
    FutureCancelSource,
    FirstHttpHeader,
    SortLongArray,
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
    OpenHttpFile,
    RequestHttpFile,
    ReadHttpFile,
    CloseHttpFile,
    HttpResponseCharset,
    TextCharsetName,
    TextDecode,
    TextEncode,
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
    XmlOptionsNew,
    XmlOptionsSet,
    XmlOptionsGet,
    XmlWrite,
    XmlParseInput,
    SaxParse,
    StaxOpen,
    StaxAdvance,
    StaxInt,
    StaxText,
    StaxCopyText,
    StaxLocation,
    StaxPrefixes,
    StaxClose,
    XmlCopy,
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
    DomNew,
    DomCreate,
    DomSelect,
    DomHandle,
    DomMutate,
    DomSet,
    DomAttribute,
    DomCopy,
    DomAdopt,
    DomText,
    DomCharacters,
    JsonValueNew,
    JsonBuilderNew,
    JsonBuilderUpdate,
    JsonBuilderBuild,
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
    CrlRead,
    CrlEncode,
    CrlRevoked,
    CrlIssuer,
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
    CipherParametersDer,
    CipherTransfer,
    CryptoRandomBytes,
    TlsOpen,
    TlsInit,
    TlsProtocols,
    TlsEngine,
    TlsEngineWithPeer,
    TlsEngineControl,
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
    KeyStoreLoad,
    KeyStoreSize,
    KeyStoreCertificate,
    KeyStoreSetCertificate,
    CertificateRead,
    CertificateEncode,
    CertificateCompare,
    TlsTrustManager,
    TlsTrustIssuers,
    TlsTrustCheck,
    TlsTrustEndpoint,
    TlsInitTrust,
    TrustAlgorithm,
    CertificateHash,
    KeyStoreEntryType,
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
    SocketLayer,
    SocketConnect,
    SocketAccept,
    SocketControl,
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
    ServletStatic,
    ServletStaticPrepare,
    ServletStaticPlan,
    ServletStaticHeader,
    ServletStaticPart,
    ServletStaticText,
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
    ServletParameters,
    ServletSetRequestEncoding,
    ServletGetParts,
    ServletPartText,
    ServletPartAction,
    ServletPartRead,
    ServletFilterAt,
    ServletDispatcherTarget,
    ServletDispatchBegin,
    ServletDispatchEnd,
    ServletDispatchType,
    ServletAsync,
    ServletAsyncDispatch,
    ServletAsyncListen,
    ServletUpgrade,
    ServletGetSession,
    ServletNewSession,
    ServletSessionText,
    ServletSessionState,
    ServletAccessSession,
    ServletEncodeSessionUrl,
    ServletCloseSessions,
    SystemTime,
    ThreadPark,
    Exit,
}

impl Import {
    pub fn name(self) -> &'static str {
        match self {
            Self::WeakQueue => "weak-queue",
            Self::WeakReference => "weak-reference",
            Self::SoftReference => "soft-reference",
            Self::WeakGet => "weak-get",
            Self::WeakClear => "weak-clear",
            Self::WeakTake => "weak-take",
            Self::ReachabilityFence => "reachability-fence",
            Self::CollectGarbage => "collect-garbage",
            Self::ArgumentCount => "argument-count",
            Self::ArgumentLength => "argument-length",
            Self::ReadArgument => "read-argument",
            Self::DesiredAssertionStatus => "desired-assertion-status",
            Self::UpdateAssertionStatus => "update-assertion-status",
            Self::RegexCompile => "regex-compile",
            Self::RegexState => "regex-state",
            Self::RegexSnapshot => "regex-snapshot",
            Self::RegexStep => "regex-step",
            Self::RegexControl => "regex-control",
            Self::RegexProperty => "regex-property",
            Self::RegexOffsets => "regex-offsets",
            Self::RegexReplace => "regex-replace",
            Self::RegexQuote => "regex-quote",
            Self::RegexSplit => "regex-split",
            Self::PrintText => "print-text",
            Self::PrintBytes => "print-bytes",
            Self::PrintError => "print-error",
            Self::PrintInt => "print-int",
            Self::PrintLong => "print-long",
            Self::FormatFloating => "format-floating",
            Self::FormatLegacyFloating => "format-legacy-floating",
            Self::ParseFloating => "parse-floating",
            Self::ParseSignedInteger => "parse-signed-integer",
            Self::PackageVersionCompatible => "package-version-compatible",
            Self::FormatterStart => "formatter-start",
            Self::FormatterNext => "formatter-next",
            Self::FormatterCallback => "formatter-callback",
            Self::FormatterCaseLocale => "formatter-case-locale",
            Self::FormatterWrite => "formatter-write",
            Self::FormatterFinish => "formatter-finish",
            Self::DatePattern => "date-pattern",
            Self::DateRender => "date-render",
            Self::DateDescribe => "date-describe",
            Self::ClassNameParts => "class-name-parts",
            Self::PrepareDefinedClass => "prepare-defined-class",
            Self::PreparedClassKind => "prepared-class-kind",
            Self::PreparedClassInterface => "prepared-class-interface",
            Self::PreparedClassSamePackage => "prepared-class-same-package",
            Self::PublishDefinedClass => "publish-defined-class",
            Self::DefinedClassSimpleName => "defined-class-simple-name",
            Self::DefinedClassEnclosingName => "defined-class-enclosing-name",
            Self::DefinedEnclosingExecutable => "defined-enclosing-executable",
            Self::LookupDefinedExecutable => "lookup-defined-executable",
            Self::DefinedClassAnnotations => "defined-class-annotations",
            Self::DefinedClassInterface => "defined-class-interface",
            Self::DefinedClassPermits => "defined-class-permits",
            Self::DefinedClassAllowsSubtype => "defined-class-allows-subtype",
            Self::LookupDefinedMethod => "lookup-defined-method",
            Self::ReadDefinedParameters => "read-defined-parameters",
            Self::CallDefinedMethod => "call-defined-method",
            Self::RegisterArrayClass => "register-array-class",
            Self::ReadArrayClass => "read-array-class",
            Self::CalendarNew => "calendar-new",
            Self::CalendarCopy => "calendar-copy",
            Self::CalendarCompare => "calendar-compare",
            Self::CalendarOp => "calendar-op",
            Self::CharacterCase => "character-case",
            Self::ChangeStringCase => "change-string-case",
            Self::ReplaceSequence => "replace-sequence",
            Self::CompareStringCase => "compare-string-case",
            Self::BreakScan => "break-scan",
            Self::BreakMove => "break-move",
            Self::BreakChecksum => "break-checksum",
            Self::BreakDescription => "break-description",
            Self::BreakEqual => "break-equal",
            Self::BreakLocales => "break-locales",
            Self::CollatorProfile => "collator-profile",
            Self::CollatorCompare => "collator-compare",
            Self::CollatorRules => "collator-rules",
            Self::CollatorHash => "collator-hash",
            Self::CollationKey => "collation-key",
            Self::CollationKeyBytes => "collation-key-bytes",
            Self::CollatorLocales => "collator-locales",
            Self::MessageCompile => "message-compile",
            Self::MessageStep => "message-step",
            Self::MessagePattern => "message-pattern",
            Self::MessageRender => "message-render",
            Self::MessageParse => "message-parse",
            Self::IdentifierFlags => "identifier-flags",
            Self::CharacterProperty => "character-property",
            Self::SourceNameCheck => "source-name-check",
            Self::ParseRuntimeVersion => "parse-runtime-version",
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
            Self::TextDecoderLine => "text-decoder-line",
            Self::TextDecoderDiscardLine => "text-decoder-discard-line",
            Self::FilePathText => "file-path-text",
            Self::CompareFilePaths => "compare-file-paths",
            Self::FileAttribute => "file-attribute",
            Self::FileMutation => "file-mutation",
            Self::FileList => "file-list",
            Self::NioPathNew => "nio-path-new",
            Self::DirectoryOpen => "directory-open",
            Self::DirectoryNext => "directory-next",
            Self::DirectoryClose => "directory-close",
            Self::ReadSymbolicLink => "read-symbolic-link",
            Self::NioPathText => "nio-path-text",
            Self::NioFileTest => "nio-file-test",
            Self::NioOutputOpen => "nio-output-open",
            Self::NioOutputWrite => "nio-output-write",
            Self::NioOutputClose => "nio-output-close",
            Self::NioPathNumber => "nio-path-number",
            Self::NioSchemeLowercase => "nio-scheme-lowercase",
            Self::NioMatcherCreate => "nio-matcher-create",
            Self::NioMatcherMatches => "nio-matcher-matches",
            Self::UriCheck => "uri-check",
            Self::UriComponent => "uri-component",
            Self::UriPort => "uri-port",
            Self::FileUriPath => "file-uri-path",
            Self::SystemProperty => "system-property",
            Self::SystemEnvironment => "system-environment",
            Self::LocaleInitialize => "locale-initialize",
            Self::LocaleText => "locale-text",
            Self::LocaleHash => "locale-hash",
            Self::BundleCandidates => "bundle-candidates",
            Self::PropertyBundleEntries => "property-bundle-entries",
            Self::PropertyLoadChunk => "property-load-chunk",
            Self::PropertyStoreText => "property-store-text",
            Self::PropertyStoreComment => "property-store-comment",
            Self::CaptureStackTrace => "capture-stack-trace",
            Self::ValidateHttpUri => "validate-http-uri",
            Self::ValidateHttpMethod => "validate-http-method",
            Self::AddHttpHeader => "add-http-header",
            Self::EncodeUtf8 => "encode-utf8",
            Self::SendHttp => "send-http",
            Self::SendHttpWithPolicy => "send-http-with-policy",
            Self::SendHttpWithClient => "send-http-with-client",
            Self::ReadHttpBody => "read-http-body",
            Self::ReadHttpBodyArray => "read-http-body-array",
            Self::SkipHttpBody => "skip-http-body",
            Self::HttpBodyControl => "http-body-control",
            Self::HttpFlowSignal => "http-flow-signal",
            Self::HttpFlowBytes => "http-flow-bytes",
            Self::SubscribeHttpResponse => "subscribe-http-response",
            Self::RequestHttpResponse => "request-http-response",
            Self::CancelHttpResponse => "cancel-http-response",
            Self::SubscribeManagedHttpResponse => "subscribe-managed-http-response",
            Self::AbortHttpResponse => "abort-http-response",
            Self::StartHttp => "start-http",
            Self::PollHttp => "poll-http",
            Self::ReleaseHttp => "release-http",
            Self::HttpClientTasks => "http-client-tasks",
            Self::FutureDrive => "future-drive",
            Self::FutureAttach => "future-attach",
            Self::FutureNotify => "future-notify",
            Self::FutureWatch => "future-watch",
            Self::FutureEvents => "future-events",
            Self::FutureCancelSource => "future-cancel-source",
            Self::FirstHttpHeader => "first-http-header",
            Self::SortLongArray => "sort-long-array",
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
            Self::OpenHttpFile => "open-http-file",
            Self::RequestHttpFile => "request-http-file",
            Self::ReadHttpFile => "read-http-file",
            Self::CloseHttpFile => "close-http-file",
            Self::HttpResponseCharset => "http-response-charset",
            Self::TextCharsetName => "text-charset-name",
            Self::TextDecode => "text-decode",
            Self::TextEncode => "text-encode",
            Self::StringIntern => "string-intern",
            Self::SystemInputRead => "system-input-read",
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
            Self::XmlOptionsNew => "xml-options-new",
            Self::XmlOptionsSet => "xml-options-set",
            Self::XmlOptionsGet => "xml-options-get",
            Self::XmlWrite => "xml-write",
            Self::XmlParseInput => "xml-parse-input",
            Self::SaxParse => "sax-parse",
            Self::StaxOpen => "stax-open",
            Self::StaxAdvance => "stax-advance",
            Self::StaxInt => "stax-int",
            Self::StaxText => "stax-text",
            Self::StaxCopyText => "stax-copy-text",
            Self::StaxLocation => "stax-location",
            Self::StaxPrefixes => "stax-prefixes",
            Self::StaxClose => "stax-close",
            Self::XmlCopy => "xml-copy",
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
            Self::DomNew => "dom-new",
            Self::DomCreate => "dom-create",
            Self::DomSelect => "dom-select",
            Self::DomHandle => "dom-handle",
            Self::DomMutate => "dom-mutate",
            Self::DomSet => "dom-set",
            Self::DomAttribute => "dom-attribute",
            Self::DomCopy => "dom-copy",
            Self::DomAdopt => "dom-adopt",
            Self::DomText => "dom-text",
            Self::DomCharacters => "dom-characters",
            Self::JsonValueNew => "json-value-new",
            Self::JsonBuilderNew => "json-builder-new",
            Self::JsonBuilderUpdate => "json-builder-update",
            Self::JsonBuilderBuild => "json-builder-build",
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
            Self::CrlRead => "crl-read",
            Self::CrlEncode => "crl-encode",
            Self::CrlRevoked => "crl-revoked",
            Self::CrlIssuer => "crl-issuer",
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
            Self::CipherParametersDer => "cipher-parameters-der",
            Self::CipherTransfer => "cipher-transfer",
            Self::CryptoRandomBytes => "crypto-random-bytes",
            Self::TlsOpen => "tls-open",
            Self::TlsInit => "tls-init",
            Self::TlsProtocols => "tls-protocols",
            Self::TlsEngine => "tls-engine",
            Self::TlsEngineWithPeer => "tls-engine-with-peer",
            Self::TlsEngineControl => "tls-engine-control",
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
            Self::KeyStoreLoad => "key-store-load",
            Self::KeyStoreSize => "key-store-size",
            Self::KeyStoreCertificate => "key-store-certificate",
            Self::KeyStoreSetCertificate => "key-store-set-certificate",
            Self::CertificateRead => "certificate-read",
            Self::CertificateEncode => "certificate-encode",
            Self::CertificateCompare => "certificate-compare",
            Self::TlsTrustManager => "tls-trust-manager",
            Self::TlsTrustIssuers => "tls-trust-issuers",
            Self::TlsTrustCheck => "tls-trust-check",
            Self::TlsTrustEndpoint => "tls-trust-endpoint",
            Self::TlsInitTrust => "tls-init-trust",
            Self::TrustAlgorithm => "trust-algorithm",
            Self::CertificateHash => "certificate-hash",
            Self::KeyStoreEntryType => "key-store-entry-type",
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
            Self::SocketLayer => "socket-layer",
            Self::SocketConnect => "socket-connect",
            Self::SocketAccept => "socket-accept",
            Self::SocketControl => "socket-control",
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
            Self::ServletStatic => "servlet-static",
            Self::ServletStaticPrepare => "servlet-static-prepare",
            Self::ServletStaticPlan => "servlet-static-plan",
            Self::ServletStaticHeader => "servlet-static-header",
            Self::ServletStaticPart => "servlet-static-part",
            Self::ServletStaticText => "servlet-static-text",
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
            Self::ServletParameters => "servlet-parameters",
            Self::ServletSetRequestEncoding => "servlet-set-request-encoding",
            Self::ServletGetParts => "servlet-get-parts",
            Self::ServletPartText => "servlet-part-text",
            Self::ServletPartAction => "servlet-part-action",
            Self::ServletPartRead => "servlet-part-read",
            Self::ServletFilterAt => "servlet-filter-at",
            Self::ServletDispatcherTarget => "servlet-dispatcher-target",
            Self::ServletDispatchBegin => "servlet-dispatch-begin",
            Self::ServletDispatchEnd => "servlet-dispatch-end",
            Self::ServletDispatchType => "servlet-dispatch-type",
            Self::ServletAsync => "servlet-async",
            Self::ServletAsyncDispatch => "servlet-async-dispatch-path",
            Self::ServletAsyncListen => "servlet-async-listen",
            Self::ServletUpgrade => "servlet-upgrade",
            Self::ServletGetSession => "servlet-get-session",
            Self::ServletNewSession => "servlet-new-session",
            Self::ServletSessionText => "servlet-session-text",
            Self::ServletSessionState => "servlet-session-state",
            Self::ServletAccessSession => "servlet-access-session",
            Self::ServletEncodeSessionUrl => "servlet-encode-session-url",
            Self::ServletCloseSessions => "servlet-close-sessions",
            Self::SystemTime => "system-time",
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
        use wasm_encoder::ValType::{I32, I64, Ref};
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
            Self::WeakQueue => (&[], &[EXTERN_REF]),
            Self::WeakReference | Self::SoftReference => (&[EQ, EQ, EXTERN], &[EXTERN]),
            Self::WeakGet => (&[EXTERN], &[EQ]),
            Self::WeakClear => (&[EXTERN], &[]),
            Self::WeakTake => (&[EXTERN_REF], &[EQ]),
            Self::ReachabilityFence => (&[EQ], &[]),
            Self::CollectGarbage => (&[], &[]),
            Self::ArgumentCount => (&[], &[I32]),
            Self::ArgumentLength => (&[I32], &[I32]),
            Self::ReadArgument => (&[I32, ARRAY_REF], &[]),
            Self::DesiredAssertionStatus => (&[EXTERN, ARRAY_REF, I32], &[I32]),
            Self::UpdateAssertionStatus => (&[EXTERN, NULLABLE_ARRAY, I32, I32], &[EXTERN_REF]),
            Self::RegexCompile => (&[ARRAY_REF, I32, I32], &[EXTERN, NULLABLE_ARRAY, I32, I32]),
            Self::RegexState => (&[I32], &[EXTERN_REF]),
            Self::RegexSnapshot => (&[EXTERN_REF], &[EXTERN_REF]),
            Self::RegexStep => (&[EXTERN_REF, EXTERN_REF, ARRAY_REF, I32, I32], &[I32]),
            Self::RegexControl => (&[EXTERN_REF, I32, I32, I32, I32], &[I32]),
            Self::RegexProperty => (&[EXTERN_REF, EXTERN_REF, I32], &[I32]),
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
            Self::FormatFloating | Self::FormatLegacyFloating => {
                (&[ARRAY_REF, I64, I32], &[ARRAY_REF])
            }
            Self::ParseFloating => (&[ARRAY_REF, I32, I32], &[I64, NULLABLE_ARRAY]),
            Self::ParseSignedInteger => (&[ARRAY_REF, I32, I32, I32], &[I64, NULLABLE_ARRAY]),
            Self::PackageVersionCompatible => {
                (&[ARRAY_REF, NULLABLE_ARRAY, I32], &[I32, NULLABLE_ARRAY])
            }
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
            Self::DatePattern => (
                &[ARRAY_REF, NULLABLE_STRUCT, EXTERN, I32, I32],
                &[EXTERN, NULLABLE_ARRAY, ARRAY_REF],
            ),
            Self::DateRender => (&[EXTERN_REF, ARRAY_REF, I64, I32], &[ARRAY_REF, I32, I32]),
            Self::DateDescribe => (&[ARRAY_REF, I64, I32], &[ARRAY_REF]),
            Self::ClassNameParts => (&[ARRAY_REF], &[I32, I32, NULLABLE_ARRAY]),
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
            Self::PreparedClassKind => (&[EXTERN_REF], &[I32]),
            Self::PreparedClassInterface => (&[EXTERN_REF, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::PreparedClassSamePackage => (&[EXTERN_REF, ARRAY_REF], &[I32]),
            Self::PublishDefinedClass => (&[EXTERN_REF, STRUCT_REF], &[]),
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
            Self::DefinedClassAllowsSubtype => (&[I32, ARRAY_REF], &[I32]),
            Self::LookupDefinedMethod => (&[I32, ARRAY_REF, NULLABLE_ARRAY, I32], &[I32, I32, I32]),
            Self::ReadDefinedParameters => (
                &[I32, ARRAY_REF, ARRAY_REF, ARRAY_REF],
                &[NULLABLE_ARRAY, NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::CallDefinedMethod => (
                &[I32, NULLABLE_ARRAY, ARRAY_REF],
                &[I64, I32, I32, NULLABLE_ARRAY],
            ),
            Self::RegisterArrayClass => (&[ARRAY_REF, STRUCT_REF], &[]),
            Self::ReadArrayClass => (&[ARRAY_REF], &[STRUCT_REF]),
            Self::CalendarNew => (&[NULLABLE_STRUCT, I32, I32, I64], &[EXTERN_REF]),
            Self::CalendarCopy => (&[EXTERN_REF], &[EXTERN_REF]),
            Self::CalendarCompare => (&[EXTERN_REF, EXTERN_REF, I32], &[I32, I32]),
            Self::CalendarOp => (&[EXTERN_REF, I32, I32, I64], &[I64, I32]),
            Self::CharacterCase => (&[I32, I32, I32], &[I32]),
            Self::ChangeStringCase => (&[ARRAY_REF, STRUCT_REF, I32, I32], &[NULLABLE_ARRAY]),
            Self::ReplaceSequence => (
                &[ARRAY_REF, ARRAY_REF, ARRAY_REF, I32],
                &[NULLABLE_ARRAY, I32],
            ),
            Self::CompareStringCase => (&[ARRAY_REF, ARRAY_REF, I32, I32, I32, I32, I32], &[I32]),
            Self::BreakScan => (
                &[ARRAY_REF, STRUCT_REF, I32, I32, I32, I32, I32],
                &[EXTERN_REF],
            ),
            Self::BreakMove => (&[EXTERN_REF, I32, I32, I32], &[I32, I32]),
            Self::BreakChecksum => (&[EXTERN_REF], &[I64]),
            Self::BreakDescription => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::BreakEqual => (&[EXTERN_REF, EXTERN_REF], &[I32]),
            Self::BreakLocales => (
                &[STRUCT_REF, STRUCT_REF, ARRAY_REF, ARRAY_REF, I32],
                &[ARRAY_REF],
            ),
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
            Self::MessageCompile => (&[ARRAY_REF, I32, I32], &[EXTERN, NULLABLE_ARRAY, I32]),
            Self::MessageStep => (&[EXTERN_REF, ARRAY_REF, I32], &[I32, I32, NULLABLE_ARRAY]),
            Self::MessagePattern => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::MessageRender => (
                &[EXTERN_REF, ARRAY_REF, I32, I32, I64, NULLABLE_STRUCT, I32],
                &[NULLABLE_ARRAY],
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
                    ARRAY_REF,
                    NULLABLE_STRUCT,
                    I32,
                ],
                &[NULLABLE_ARRAY, I32, I32],
            ),
            Self::IdentifierFlags => (&[I32, I32], &[I32]),
            Self::CharacterProperty => (&[I32, I32, I32, I32], &[I32]),
            Self::SourceNameCheck => (&[ARRAY_REF, I32, I32, I32], &[I32]),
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
            Self::SystemEnvironment => (&[ARRAY_REF], &[NULLABLE_ARRAY]),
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
            Self::LocaleText => (&[STRUCT_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::LocaleHash => (&[STRUCT_REF, I32], &[I32]),
            Self::BundleCandidates => (
                &[ARRAY_REF, STRUCT_REF, STRUCT_REF, ARRAY_REF],
                &[ARRAY_REF],
            ),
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
            Self::TextDecoderLine => (&[EXTERN_REF, ARRAY_REF], &[I32, NULLABLE_ARRAY]),
            Self::TextDecoderDiscardLine => (&[EXTERN_REF], &[]),
            Self::FilePathText => (&[ARRAY_REF, NULLABLE_ARRAY, I32], &[NULLABLE_ARRAY]),
            Self::CompareFilePaths => (&[ARRAY_REF, ARRAY_REF], &[I32]),
            Self::FileAttribute => (&[ARRAY_REF, I32, I32], &[I64]),
            Self::NioFileTest => (&[ARRAY_REF, I32, I32], &[I32]),
            Self::NioOutputOpen => (&[ARRAY_REF, I32], &[EXTERN, I32, NULLABLE_ARRAY]),
            Self::NioOutputWrite => (&[EXTERN_REF, NULLABLE_ARRAY, I32, I32], &[I32]),
            Self::NioOutputClose => (&[EXTERN_REF], &[]),
            Self::FileMutation => (&[ARRAY_REF, NULLABLE_ARRAY, I64, I32, I32], &[I32]),
            Self::FileList => (&[ARRAY_REF, I32, ARRAY_REF, STRUCT_REF], &[NULLABLE_ARRAY]),
            Self::NioPathNew => (&[ARRAY_REF, NULLABLE_ARRAY], &[I32, ARRAY_REF]),
            Self::DirectoryOpen => (&[ARRAY_REF], &[EXTERN, I32]),
            Self::DirectoryNext => (&[EXTERN_REF, ARRAY_REF], &[I32, NULLABLE_ARRAY]),
            Self::DirectoryClose => (&[EXTERN_REF], &[]),
            Self::ReadSymbolicLink => (&[ARRAY_REF], &[I32, NULLABLE_ARRAY]),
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
            Self::UriCheck => (&[ARRAY_REF], &[I32, NULLABLE_ARRAY]),
            Self::UriComponent => (&[ARRAY_REF, I32, I32], &[NULLABLE_ARRAY]),
            Self::UriPort => (&[ARRAY_REF], &[I32]),
            Self::FileUriPath => (&[ARRAY_REF, I32], &[I32, ARRAY_REF]),
            Self::CaptureStackTrace => (
                &[ARRAY_REF, STRUCT_REF, STRUCT_REF, ARRAY_REF],
                &[ARRAY_REF],
            ),
            Self::ValidateHttpUri | Self::ValidateHttpMethod => (&[ARRAY_REF], &[I32]),
            Self::AddHttpHeader => (&[ARRAY_REF, ARRAY_REF, ARRAY_REF, I32], &[NULLABLE_ARRAY]),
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
            Self::HttpFlowSignal => (&[EXTERN, I32, Ref(RefType::EQREF)], &[]),
            Self::HttpFlowBytes => (&[EXTERN, ARRAY_REF, I32, I32], &[]),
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
            Self::ReleaseHttp => (&[EXTERN, I32], &[]),
            Self::HttpClientTasks => (&[STRUCT_REF, I32, I64], &[I32]),
            Self::FutureDrive => (&[STRUCT_REF, I64], &[]),
            Self::FutureAttach | Self::FutureNotify | Self::FutureCancelSource => {
                (&[STRUCT_REF], &[])
            }
            Self::FutureWatch => (&[STRUCT_REF, EXTERN, I32], &[]),
            Self::FutureEvents => (&[I64], &[I32]),
            Self::FirstHttpHeader => (&[ARRAY_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::SortLongArray => (&[ARRAY_REF], &[]),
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
            Self::OpenHttpFile => (&[ARRAY_REF], &[EXTERN_REF, I32]),
            Self::RequestHttpFile => (&[EXTERN_REF, I64, I32], &[I32]),
            Self::ReadHttpFile => (&[EXTERN_REF, ARRAY_REF], &[I32, NULLABLE_ARRAY]),
            Self::CloseHttpFile => (&[EXTERN_REF], &[]),
            Self::HttpResponseCharset => (&[NULLABLE_ARRAY, ARRAY_REF], &[ARRAY_REF]),
            Self::TextCharsetName => (&[ARRAY_REF, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::TextDecode => (
                &[ARRAY_REF, I32, I32, NULLABLE_ARRAY, ARRAY_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::TextEncode => (&[ARRAY_REF, NULLABLE_ARRAY, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::StringIntern => (&[STRUCT_REF, ARRAY_REF], &[STRUCT_REF]),
            Self::SystemInputRead => (&[NULLABLE_ARRAY, I32, I32], &[I32]),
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
            Self::XmlOptionsNew => (&[], &[EXTERN_REF]),
            Self::XmlOptionsSet => (&[EXTERN_REF, ARRAY_REF, ARRAY_REF], &[I32]),
            Self::XmlOptionsGet => (&[EXTERN_REF, ARRAY_REF, ARRAY_REF], &[I32, NULLABLE_ARRAY]),
            Self::XmlParseInput => (
                &[EXTERN_REF, I32, NULLABLE_ARRAY, NULLABLE_ARRAY],
                &[I32, EXTERN],
            ),
            Self::XmlWrite => (&[EXTERN, EXTERN_REF, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::XmlCopy => (&[EXTERN, EXTERN, EXTERN], &[I32, EXTERN]),
            Self::XmlMetadataGet => (&[EXTERN_REF, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::XmlMetadataSet => (&[EXTERN_REF, I32, NULLABLE_ARRAY], &[I32]),
            Self::XmlStandalone => (&[EXTERN_REF, I32], &[I32]),
            Self::DocumentBuffer => (&[I32], &[EXTERN_REF]),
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
            Self::StaxClose => (&[EXTERN_REF], &[]),
            Self::StaxCopyText => (&[EXTERN_REF, ARRAY_REF, I32, I32, I32], &[I32]),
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
            Self::DomNew => (&[], &[EXTERN_REF]),
            Self::DomCreate => (
                &[EXTERN_REF, I32, NULLABLE_ARRAY, NULLABLE_ARRAY],
                &[I32, I32],
            ),
            Self::DomSelect => (
                &[EXTERN_REF, I32, NULLABLE_ARRAY, NULLABLE_ARRAY, I32],
                &[I32, I32, EXTERN],
            ),
            Self::DomHandle => (&[EXTERN_REF, I32], &[EXTERN_REF]),
            Self::DomMutate => (&[EXTERN_REF, I32, EXTERN_REF, EXTERN], &[I32]),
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
            Self::DomAdopt => (&[STRUCT_REF, STRUCT_REF], &[I32]),
            Self::DomText => (
                &[EXTERN_REF, I32, NULLABLE_ARRAY, NULLABLE_ARRAY, ARRAY_REF],
                &[NULLABLE_ARRAY],
            ),
            Self::DomCharacters => (
                &[EXTERN_REF, I32, I32, I32, NULLABLE_ARRAY, ARRAY_REF],
                &[I32, I32, NULLABLE_ARRAY],
            ),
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
            Self::CrlRead => (&[EXTERN_REF], &[EXTERN]),
            Self::CrlEncode => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::CrlRevoked => (&[EXTERN_REF, EXTERN_REF], &[I32]),
            Self::CrlIssuer => (&[EXTERN_REF], &[EXTERN_REF]),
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
            Self::TlsOpen => (&[ARRAY_REF], &[I32, EXTERN]),
            Self::TlsEngine => (&[EXTERN_REF, NULLABLE_ARRAY], &[I32, EXTERN]),
            Self::TlsEngineWithPeer => (&[EXTERN_REF, NULLABLE_ARRAY, I32], &[I32, EXTERN]),
            Self::TlsEngineControl => (&[EXTERN_REF, I32], &[I32]),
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
            Self::KeyStoreOpen => (&[], &[EXTERN_REF]),
            Self::KeyStoreLoad => (&[EXTERN_REF, EXTERN, NULLABLE_ARRAY], &[I32]),
            Self::KeyStoreSize => (&[EXTERN_REF], &[I32]),
            Self::KeyStoreCertificate => (&[EXTERN_REF, ARRAY_REF], &[EXTERN]),
            Self::KeyStoreSetCertificate => (&[EXTERN_REF, ARRAY_REF, EXTERN], &[I32]),
            Self::CertificateRead => (&[EXTERN_REF], &[EXTERN]),
            Self::CertificateEncode => (&[EXTERN_REF, ARRAY_REF], &[ARRAY_REF]),
            Self::CertificateCompare => (&[EXTERN_REF, EXTERN_REF], &[I32]),
            Self::TlsTrustManager => (&[EXTERN], &[EXTERN]),
            Self::TlsTrustIssuers => (&[EXTERN_REF, ARRAY_REF, STRUCT_REF], &[ARRAY_REF]),
            Self::TlsTrustCheck => (&[EXTERN_REF, ARRAY_REF, I32], &[I32]),
            Self::TlsTrustEndpoint => (
                &[ARRAY_REF, ARRAY_REF, NULLABLE_ARRAY, NULLABLE_ARRAY],
                &[I32],
            ),
            Self::TlsInitTrust => (&[EXTERN_REF, EXTERN, I32], &[I32]),
            Self::TrustAlgorithm => (&[I32, ARRAY_REF], &[I32]),
            Self::CertificateHash => (&[EXTERN_REF], &[I32]),
            Self::KeyStoreEntryType => (&[EXTERN_REF, ARRAY_REF], &[I32]),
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
            Self::SocketLayer => (
                &[EXTERN_REF, EXTERN_REF, NULLABLE_ARRAY, EXTERN, I32, I32],
                &[I32, EXTERN],
            ),
            Self::SocketConnect => (&[EXTERN_REF, NULLABLE_ARRAY, I32, I32], &[I32]),
            Self::SocketAccept => (&[EXTERN_REF], &[I32, EXTERN]),
            Self::SocketControl => (&[EXTERN_REF, I32, I32], &[I32]),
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
            Self::ServletText => (&[I64, I32, NULLABLE_ARRAY, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::ServletStatic => (&[I64], &[]),
            Self::ServletStaticPrepare => (&[I64, I32], &[I32, I32]),
            Self::ServletStaticPlan => (&[I64, I32], &[I32, I32, I32, I64, EXTERN]),
            Self::ServletStaticHeader => (
                &[EXTERN_REF, I32, ARRAY_REF],
                &[NULLABLE_ARRAY, NULLABLE_ARRAY],
            ),
            Self::ServletStaticPart => (&[EXTERN_REF, I32, ARRAY_REF], &[I32, I32, NULLABLE_ARRAY]),
            Self::ServletStaticText => (&[I32, ARRAY_REF], &[NULLABLE_ARRAY]),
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
            Self::ServletRequestTrailers => {
                (&[I64, ARRAY_REF, STRUCT_REF, ARRAY_REF], &[NULLABLE_ARRAY])
            }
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
            Self::ServletAsync => (&[I64, I64, I32, I64, EQ], &[I64]),
            Self::ServletAsyncDispatch => (&[I64, I64, NULLABLE_ARRAY], &[I32]),
            Self::ServletAsyncListen => (&[I64, I64, EQ, EQ, EQ, I32], &[I32]),
            Self::ServletUpgrade => (&[I64, I32, EQ], &[I32]),
            Self::ServletGetSession => (&[I64], &[NULLABLE_STRUCT]),
            Self::ServletNewSession => (&[I64, STRUCT_REF, ARRAY_REF], &[I32]),
            Self::ServletSessionText => (&[I64, I32, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::ServletSessionState => (&[I64, I32, I32], &[I64]),
            Self::ServletAccessSession => (&[I64, ARRAY_REF, Ref(RefType::EQREF)], &[I32]),
            Self::ServletEncodeSessionUrl => (&[I64, ARRAY_REF], &[NULLABLE_ARRAY]),
            Self::ServletCloseSessions => (&[], &[]),
            Self::SystemTime => (&[I32], &[I64]),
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
pub const HTTP_BODY_IO_ERROR: i32 = -2;
pub const HTTP_BODY_CAPACITY: i32 = -3;
pub const HTTP_BODY_AVAILABLE: i32 = 0;
pub const HTTP_BODY_CLOSE: i32 = 1;
pub const HTTP_IO_ERROR: i32 = -1;
pub const HTTP_TIMEOUT: i32 = -2;
pub const HTTP_CONNECT_TIMEOUT: i32 = -3;
pub const HTTP_UPLOAD_FAILURE: i32 = -4;
pub const HTTP_TLS_FAILURE: i32 = -5;
pub const HTTP_TLS_CALLBACK_FAILURE: i32 = -6;
pub const HTTP_VERSION_UNSPECIFIED: i32 = 0;
pub const HTTP_VERSION_1_1: i32 = 1;
pub const HTTP_VERSION_2: i32 = 2;
pub const HTTP_UPLOAD_BYTES: i32 = 0;
pub const HTTP_UPLOAD_STREAM: i32 = 1;
pub const HTTP_UPLOAD_FLOW: i32 = 2;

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
pub const HTTP_PENDING: i32 = 1;
pub const HTTP_TASKS_WAIT: i32 = 0;
pub const HTTP_TASKS_CANCEL: i32 = 1;
pub const HTTP_TASKS_AWAIT_TERMINATION: i32 = 2;
pub const HTTP_TASKS_SHUTDOWN: i32 = 3;

/// SAX parse flags, input state and callbacks shared by the guest and host.
pub mod sax {
    pub const READER_SLOT: usize = 0;
    pub const OPTIONS: usize = 4;
    pub const READ_COUNT: usize = 3;
    pub const CHARACTERS: i32 = 1;
    pub const NAMESPACES: i32 = 2;
    pub const NAMESPACE_PREFIXES: i32 = 4;
    pub const XMLNS_URIS: i32 = 8;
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
}

/// XMLStreamReader event types, cursor operations and query selectors.
pub mod stax {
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
    pub const RESPONSE_BODY: u32 = 1;
    pub const RESPONSE_HEADERS: u32 = 3;
    pub const RESPONSE_PREVIOUS: u32 = 4;
    pub const RESPONSE_SSL_SESSION: u32 = 5;
    pub const RESPONSE_VERSION: u32 = 6;
    pub const CLIENT_SHUTDOWN: u32 = 1;
    pub const CLIENT_TASKS: u32 = 3;
    pub const CLIENT_SSL_CONTEXT: u32 = 4;
    pub const CLIENT_SSL_PARAMETERS: u32 = 5;
    pub const CLIENT_VERSION: u32 = 6;
    pub const HANDLED_PUBLISHER: u32 = 5;
}

/// Shared fields and operation codes for archive completion stages.
pub mod future {
    pub const STATE: u32 = 0;
    pub const OUTCOME: u32 = 1;
    pub const LISTENERS: u32 = 2;
    pub const PRODUCER: u32 = 3;
    pub const CANCEL_ORIGIN: u32 = 4;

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
}

pub const SERVLET_METHOD: i32 = 0;
pub const SERVLET_URI: i32 = 1;
pub const SERVLET_QUERY: i32 = 2;
pub const SERVLET_PATH: i32 = 3;
pub const SERVLET_PATH_INFO: i32 = 4;
pub const SERVLET_HEADER_VALUE: i32 = 5;
pub const SERVLET_PARAMETER: i32 = 6;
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
pub const SERVLET_BODY_ERROR: i32 = -2;
pub const SERVLET_BODY_NOT_READY: i32 = -3;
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

pub mod servlet_parameters {
    pub const FIRST: i32 = 0;
    pub const VALUES: i32 = 1;
    pub const NAMES: i32 = 2;
    pub const MAP: i32 = 3;
    pub const OK: i32 = 0;
    pub const INVALID: i32 = 1;
    pub const LIMIT: i32 = 2;
    pub const IO: i32 = 3;
    pub const REENTRANT: i32 = 4;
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
