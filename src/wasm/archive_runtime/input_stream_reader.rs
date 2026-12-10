//! InputStreamReader buffer and status constants.

pub const BUFFER_SIZE: i32 = 8192;
pub const NEED_INPUT: i32 = i32::MIN;
pub const END: i32 = i32::MIN + 1;
pub const DECODER_ENDED: i32 = i32::MIN + 2;
