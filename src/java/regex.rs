//! Java Pattern syntax shared by archive compilation and runtime matching.
//! No Wasm instance or host class loader is needed to parse a pattern.

use super::case_data::point_at;

pub mod canonical;
pub mod classes;
pub mod linear;
pub mod parse;
mod unicode;
