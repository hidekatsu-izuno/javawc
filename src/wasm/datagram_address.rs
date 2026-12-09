//! Native socket-address layout shared by the Java compiler and runtime.

pub const IPV4: u16 = 2;
pub const IPV6: u16 = 10;
pub const IPV4_SIZE: usize = 16;
pub const IPV6_SIZE: usize = 28;
pub const FAMILY: usize = 0;
pub const PORT: usize = 2;
pub const IPV4_ADDRESS: usize = 4;
pub const IPV6_FLOW: usize = 4;
pub const IPV6_ADDRESS: usize = 8;
pub const IPV6_SCOPE: usize = 24;
pub const IOV_MAX: i32 = 1024;

// Positive descriptor numbers reserved for the Rust network providers.
pub const FIRST_DESCRIPTOR: i32 = 1 << 30;
pub const FAILED: i32 = -1;
pub const UNAVAILABLE: i32 = -2;
pub const INTERRUPTED: i32 = -3;
pub const REFUSED: i32 = -7;
pub const CONNECT_TIMEOUT: i32 = -8;
pub const UNREACHABLE: i32 = -9;
pub const OPTION_FAILED: i64 = i64::MIN;
