//! Event records read by OpenJDK's Linux selector through Unsafe.

pub const EVENT_SIZE: i32 = 12;
pub const EVENTS_OFFSET: i32 = 0;
pub const DATA_OFFSET: i32 = 4;
