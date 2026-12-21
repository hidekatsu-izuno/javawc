pub const SCHEME: i32 = 0;
pub const SPECIFIC: i32 = 1;
pub const AUTHORITY: i32 = 2;
pub const USER_INFO: i32 = 3;
pub const HOST: i32 = 4;
pub const PATH: i32 = 5;
pub const QUERY: i32 = 6;
pub const FRAGMENT: i32 = 7;
pub const ASCII: i32 = 8;

pub const DECODE_ALL: i32 = 1;
pub const DECODE_PRESERVE_BRACKETS: i32 = 2;

pub const DERIVED: i32 = 0;
pub const REUSE_BASE: i32 = 1;
pub const REUSE_CHILD: i32 = 2;

pub const FILE_OK: i32 = 0;
pub const FILE_ARGUMENT: i32 = 1;
pub const FILE_NULL_SCHEME: i32 = 2;

/// Operations on an immutable Jakarta REST URI builder snapshot.
pub mod rest {
    pub const URI: i32 = 0;
    pub const SCHEME: i32 = 1;
    pub const SPECIFIC: i32 = 2;
    pub const USER: i32 = 3;
    pub const HOST: i32 = 4;
    pub const PORT: i32 = 5;
    pub const REPLACE_PATH: i32 = 6;
    pub const PATH: i32 = 7;
    pub const SEGMENTS: i32 = 8;
    pub const MATRIX: i32 = 9;
    pub const MATRIX_PARAM: i32 = 10;
    pub const REPLACE_MATRIX_PARAM: i32 = 11;
    pub const QUERY: i32 = 12;
    pub const QUERY_PARAM: i32 = 13;
    pub const REPLACE_QUERY_PARAM: i32 = 14;
    pub const FRAGMENT: i32 = 15;
    pub const RESOLVE: i32 = 16;
    pub const BUILD: i32 = 17;
    pub const MAP: i32 = 18;
    pub const TEMPLATE: i32 = 19;
    pub const ENCODED: i32 = 1;
    pub const ALLOW_SLASH: i32 = 2;
}
