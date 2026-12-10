//! Modes and results for form URL encoding and decoding.

pub const DEFAULT: i32 = 0;
pub const NAME: i32 = 1;
pub const CHARSET: i32 = 2;

pub const UNCHANGED: i32 = 0;
pub const CHANGED: i32 = 1;
pub const ILLEGAL_ESCAPE: i32 = 2;
pub const UNSUPPORTED_ENCODING: i32 = 3;
pub const NULL_ARGUMENT: i32 = 4;
