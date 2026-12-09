//! File-channel transfer flags and OpenJDK IOStatus values.

pub const READ: i32 = 1;
pub const VECTOR: i32 = 2;
pub const POSITIONED: i32 = 4;
pub const APPEND: i32 = 8;
pub const UNIX_ERRNO: i32 = 16;
pub const ERRNO_BASE: i64 = 256;
pub const EIO: i32 = 5;
pub const EBADF: i32 = 9;
pub const EINVAL: i32 = 22;
pub const ECANCELED: i32 = 125;
pub const AT_FDCWD: i32 = -100;
pub const OPEN_APPEND: i32 = 0o2000;
pub const TRANSFER_LIMIT: i64 = 1 << 20;
pub const EOF: i64 = -1;
pub const UNAVAILABLE: i64 = -2;
pub const INTERRUPTED: i64 = -3;
pub const FAILED: i64 = -5;
pub const UNSUPPORTED_CASE: i64 = -6;

pub const fn unix_error(errno: i32) -> i64 {
    -ERRNO_BASE - errno as i64
}

pub const LOCKED: i32 = 0;
pub const NO_LOCK: i32 = -1;
pub const LOCK_INTERRUPTED: i32 = 2;
pub const LOCK_FAILED: i32 = -2;
