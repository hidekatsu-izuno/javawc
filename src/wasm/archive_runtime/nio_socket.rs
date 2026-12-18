//! Archive-mode NIO byte channels over the shared WASI TCP provider.

pub const BIND: i32 = 0;
pub const CONNECT: i32 = 1;

pub const CLOSE: i32 = 0;
pub const BLOCKING: i32 = 1;
pub const FINISH: i32 = 2;
pub const SHUTDOWN: i32 = 3;
pub const LISTEN: i32 = 4;
pub const ACCEPT: i32 = 5;
pub const AVAILABLE: i32 = 6;

pub const RECEIVE_BUFFER: i32 = 0;
pub const SEND_BUFFER: i32 = 1;
pub const KEEP_ALIVE: i32 = 2;
pub const REUSE_ADDRESS: i32 = 3;
pub const LINGER: i32 = 4;
pub const NO_DELAY: i32 = 5;
pub const BROADCAST: i32 = 6;
pub const TRAFFIC_CLASS: i32 = 7;
pub const MULTICAST_LOOP: i32 = 9;
pub const REUSE_PORT: i32 = 10;
pub const QUICK_ACK: i32 = 11;
pub const MULTICAST_IF: i32 = 12;

pub const PORTABLE_OPTIONS: i32 = (1 << RECEIVE_BUFFER) | (1 << SEND_BUFFER) | (1 << KEEP_ALIVE);
pub const LINUX_OPTIONS: i32 =
    PORTABLE_OPTIONS | (1 << NO_DELAY) | (1 << REUSE_ADDRESS) | (1 << REUSE_PORT);
pub const SERVER_OPTIONS: i32 = (1 << RECEIVE_BUFFER) | (1 << REUSE_ADDRESS) | (1 << REUSE_PORT);
pub const CLIENT_OPTIONS: i32 = LINUX_OPTIONS;

pub const EOF: i32 = -1;
pub const WOULD_BLOCK: i32 = -2;
pub const IO: i32 = -3;
pub const REFUSED: i32 = -4;
pub const UNREACHABLE: i32 = -5;
pub const NO_FAMILY: i32 = -6;

pub const INHERITED_LISTENER: i32 = 1;
pub const INHERITED_CONNECTED: i32 = 2;
