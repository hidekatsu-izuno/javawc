//! JVM classfiles and Java deployment archives.

pub mod access_flags;
pub mod binary_archive;
pub(crate) mod classfile;
#[doc(hidden)]
pub use classfile::{ClassFormatFailure, append_modified_utf8, append_write_utf, bound_declaration_stub, modified_utf8};
#[doc(hidden)]
pub mod collation;
pub mod compiler;
#[doc(hidden)]
pub mod floating;
pub mod identifier;
#[doc(hidden)]
pub mod jar_signing;
pub(crate) mod manifest;
pub mod module_descriptor;
pub(crate) mod platform;
#[doc(hidden)]
pub mod properties;
pub(crate) mod services;
pub mod source_version;

use std::str::FromStr;

/// The Java release targeted by the archive compiler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum JavaVersion {
    Java8,
    Java11,
    Java17,
    Java21,
    #[default]
    Java25,
}

impl JavaVersion {
    pub const fn release(self) -> u16 {
        match self {
            Self::Java8 => 8,
            Self::Java11 => 11,
            Self::Java17 => 17,
            Self::Java21 => 21,
            Self::Java25 => 25,
        }
    }
}

impl FromStr for JavaVersion {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "8" => Ok(Self::Java8),
            "11" => Ok(Self::Java11),
            "17" => Ok(Self::Java17),
            "21" => Ok(Self::Java21),
            "25" => Ok(Self::Java25),
            _ => Err("expected a Java version of 8, 11, 17, 21, or 25"),
        }
    }
}
