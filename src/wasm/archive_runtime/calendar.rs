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

pub const COMPARE_TIME: i32 = 0;
pub const EQUAL_CALENDAR: i32 = 1;
pub const EQUAL_GREGORIAN: i32 = 2;

pub const GREGORIAN: i32 = 1;
pub const EMPTY_GREGORIAN: i32 = 2;

pub const OK: i32 = 0;
pub const INVALID_FIELD: i32 = 1;
pub const INVALID_DATE: i32 = 2;
