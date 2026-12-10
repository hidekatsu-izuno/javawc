//! Operations used by archive guests for Java's mutable legacy time zones.

pub const DEFAULT: i32 = 0;
pub const FROM_STRING: i32 = 1;
pub const FROM_ZONE_ID: i32 = 2;

pub const RAW: i32 = 0;
pub const SET_RAW: i32 = 1;
pub const OFFSET: i32 = 2;
pub const USES_DAYLIGHT: i32 = 3;
pub const OBSERVES_DAYLIGHT: i32 = 4;
pub const IN_DAYLIGHT: i32 = 5;
pub const SAVINGS: i32 = 6;
