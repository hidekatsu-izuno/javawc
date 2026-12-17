//! Modes and results for form URL encoding and decoding.

pub const DEFAULT: i32 = 0;
pub const NAME: i32 = 1;
pub const CHARSET: i32 = 2;

pub const UNCHANGED: i32 = 0;
pub const CHANGED: i32 = 1;
pub const ILLEGAL_ESCAPE: i32 = 2;
pub const UNSUPPORTED_ENCODING: i32 = 3;
pub const NULL_ARGUMENT: i32 = 4;

// JSTL URL resolution and parameter building use the response charset.
pub const JSTL_IMPLICIT: i32 = 0;
pub const JSTL_EXPLICIT: i32 = 1;
pub const JSTL_PARAM: i32 = 2;
pub const JSTL_ABSOLUTE: i32 = 3;
pub const JSTL_CHARSET: i32 = 4;
pub const RELATIVE: i32 = 0;
pub const ABSOLUTE: i32 = 1;
pub const BAD_CONTEXT: i32 = 2;
