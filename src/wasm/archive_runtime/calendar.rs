//! Operations shared by the Wasm Calendar wrappers and the native runtime.

pub const FIELD: i32 = 0;
pub const SET_FIELD: i32 = 1;
pub const CLEAR_FIELD: i32 = 2;
pub const CLEAR: i32 = 3;
pub const IS_SET: i32 = 4;
pub const TIME: i32 = 5;
pub const SET_TIME: i32 = 6;
pub const LENIENT: i32 = 7;
pub const SET_LENIENT: i32 = 8;
pub const FIRST_DAY: i32 = 9;
pub const SET_FIRST_DAY: i32 = 10;
pub const MIN_DAYS: i32 = 11;
pub const SET_MIN_DAYS: i32 = 12;
pub const CUTOVER: i32 = 13;
pub const SET_CUTOVER: i32 = 14;
pub const LEAP: i32 = 15;
pub const ADD: i32 = 16;
pub const WEEK_YEAR: i32 = 17;
pub const WEEKS_IN_YEAR: i32 = 18;
pub const SET_WEEK_DATE: i32 = 19;
pub const INIT_HOUR: i32 = 20;
pub const MINIMUM: i32 = 21;
pub const MAXIMUM: i32 = 22;
pub const GREATEST_MINIMUM: i32 = 23;
pub const LEAST_MAXIMUM: i32 = 24;
pub const ACTUAL_MINIMUM: i32 = 25;
pub const ACTUAL_MAXIMUM: i32 = 26;
pub const HASH: i32 = 27;
pub const ROLL: i32 = 28;
pub const COMPUTE_FIELDS: i32 = 29;
pub const COMPUTE_TIME: i32 = 30;
pub const RAW_FIELD: i32 = 31;
pub const COMPLETE: i32 = 32;
pub const KIND: i32 = 33;

// Logical WasmGC slots following the native handle and zone.
pub const FIELDS: u32 = 2;
pub const IS_SET_ARRAY: u32 = 3;
pub const MILLIS: u32 = 4;
pub const TIME_SET: u32 = 5;
pub const FIELDS_SET: u32 = 6;
pub const ALL_FIELDS: u32 = 7;

pub const COMPARE_TIME: i32 = 0;
pub const EQUAL_CALENDAR: i32 = 1;
pub const EQUAL_GREGORIAN: i32 = 2;

pub const GREGORIAN: i32 = 1;
pub const EMPTY_GREGORIAN: i32 = 2;
pub const FACTORY: i32 = 3;

pub const OK: i32 = 0;
pub const INVALID_FIELD: i32 = 1;
pub const INVALID_DATE: i32 = 2;

pub mod builder {
    pub const INSTANT: i32 = 0;
    pub const FIELDS: i32 = 1;
    pub const WEEK_DATE: i32 = 2;
    pub const LENIENT: i32 = 3;
    pub const WEEK: i32 = 4;
    pub const TYPE: i32 = 5;
    pub const SINGLE: i32 = 6;

    pub const BAD_ARGUMENT: i32 = -1;
    pub const BAD_FIELD: i32 = -2;
    pub const HAS_INSTANT: i32 = -3;
    pub const HAS_FIELDS: i32 = -4;
    pub const BAD_TYPE: i32 = -5;
    pub const OVERRIDE: i32 = -6;
    pub const UNSUPPORTED_WEEK: i32 = -7;

    pub const GREGORY: i32 = 0;
    pub const ISO: i32 = 1;
    pub const BUDDHIST: i32 = 2;
    pub const JAPANESE: i32 = 3;
}
