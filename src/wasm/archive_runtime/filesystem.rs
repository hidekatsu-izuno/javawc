//! Operand selectors for file paths and WASI-backed filesystem operations.

pub const SEPARATOR: u16 = b'/' as u16;
pub const PATH_SEPARATOR: u16 = b':' as u16;
pub const ROOT: &str = "/";

pub mod matcher {
    pub const OK: i32 = 0;
    pub const MISSING_SYNTAX: i32 = 1;
    pub const UNKNOWN_SYNTAX: i32 = 2;
    pub const INVALID_PATTERN: i32 = 3;
}

pub mod text {
    pub const NORMALIZE: i32 = 0;
    pub const RESOLVE_CHILD: i32 = 1;
    pub const NAME: i32 = 2;
    pub const PARENT: i32 = 3;
    pub const ABSOLUTE: i32 = 4;
}

pub mod attribute {
    pub const EXISTS: i32 = 0;
    pub const IS_FILE: i32 = 1;
    pub const IS_DIRECTORY: i32 = 2;
    pub const LENGTH: i32 = 3;
    pub const LAST_MODIFIED: i32 = 4;
    pub const READ: i32 = 5;
    pub const WRITE: i32 = 6;
    pub const EXECUTE: i32 = 7;
    pub const TOTAL_SPACE: i32 = 8;
    pub const FREE_SPACE: i32 = 9;
    pub const USABLE_SPACE: i32 = 10;
    pub const IS_ABSOLUTE: i32 = 11;
    pub const IS_HIDDEN: i32 = 12;
    pub const NOT_EXISTS: i32 = 13;
    pub const IS_SYMBOLIC_LINK: i32 = 14;
}

pub mod mutation {
    pub const CREATE: i32 = 0;
    pub const DELETE: i32 = 1;
    pub const MKDIR: i32 = 2;
    pub const MKDIRS: i32 = 3;
    pub const RENAME: i32 = 4;
    pub const LAST_MODIFIED: i32 = 5;
}

pub mod path {
    pub const OK: i32 = 0;
    pub const NULL: i32 = 1;
    pub const NUL: i32 = 2;
    pub const UNMAPPABLE: i32 = 3;

    pub const NAME: i32 = 0;
    pub const PARENT: i32 = 1;
    pub const ROOT: i32 = 2;
    pub const ELEMENT: i32 = 3;
    pub const SUBPATH: i32 = 4;
    pub const ABSOLUTE: i32 = 5;
    pub const NORMALIZE: i32 = 6;
    pub const RESOLVE: i32 = 7;
    pub const SIBLING: i32 = 8;
    pub const RELATIVIZE: i32 = 9;
    pub const TO_URI: i32 = 10;

    pub const IS_ABSOLUTE: i32 = 0;
    pub const COUNT: i32 = 1;
    pub const COMPARE: i32 = 2;
    pub const HASH: i32 = 3;
    pub const STARTS_WITH: i32 = 4;
    pub const ENDS_WITH: i32 = 5;
}

pub mod path_io {
    pub const OK: i32 = 0;
    pub const MISSING: i32 = 1;
    pub const DENIED: i32 = 2;
    pub const NOT_DIRECTORY: i32 = 3;
    pub const FAILED: i32 = 4;
    pub const NOT_LINK: i32 = 5;
}

pub mod output {
    pub const STANDARD_OPTIONS: &[&str] = &[
        "READ",
        "WRITE",
        "APPEND",
        "TRUNCATE_EXISTING",
        "CREATE",
        "CREATE_NEW",
        "DELETE_ON_CLOSE",
        "SPARSE",
        "SYNC",
        "DSYNC",
    ];

    // StandardOpenOption's ordinal supplies the bit position.
    pub const READ: i32 = 1;
    pub const WRITE: i32 = 1 << 1;
    pub const APPEND: i32 = 1 << 2;
    pub const TRUNCATE: i32 = 1 << 3;
    pub const CREATE: i32 = 1 << 4;
    pub const EXCLUSIVE: i32 = 1 << 5;
    pub const DELETE_ON_CLOSE: i32 = 1 << 6;
    pub const SYNC: i32 = 1 << 8;
    pub const DSYNC: i32 = 1 << 9;
    pub const NOFOLLOW: i32 = 1 << 10;
    pub const FILE_OUTPUT_STREAM: i32 = 1 << 11;
    pub const FILE_CHANNEL: i32 = 1 << 12;

    pub const OK: i32 = 0;
    pub const MISSING: i32 = 1;
    pub const EXISTS: i32 = 2;
    pub const DENIED: i32 = 3;
    pub const FILESYSTEM: i32 = 4;
    pub const IO: i32 = 5;
    pub const CLOSED: i32 = 6;
    pub const INVALID_PATH: i32 = 7;
    pub const NON_WRITABLE: i32 = 8;
}
