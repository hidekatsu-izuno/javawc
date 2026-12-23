//! Source locations for Java functions in a binary archive artifact.

use std::collections::{BTreeMap, BTreeSet};

use anyhow::Result;

pub const SECTION: &str = "javawc-archive-stack-trace";

pub struct Frame {
    pub class: String,
    pub method: String,
    pub file: Option<String>,
    pub descriptor: String,
    // A line marker below -2 indexes the (source line, bytecode index)
    // table. This keeps both coordinates together across Wasm rewrites.
    pub sites: Vec<(i32, i32)>,
    pub hidden_at_capture: bool,
    /// A parent-defined method in a deployment with an unnamed child loader.
    pub app_loader: bool,
    /// Runtime definition identity, including the defining loader.
    pub definition: Option<i32>,
    /// The first offset after generated method entry checks.
    pub entry: usize,
    pub lines: Vec<(usize, i32)>,
}

pub type Frames = BTreeMap<u32, Frame>;

/// A package may contribute methods to both the main image and a split library.
pub(crate) fn traced_packages(frames: &Frames) -> BTreeSet<&str> {
    frames
        .values()
        .filter_map(|frame| frame.class.rsplit_once('.').map(|(package, _)| package))
        .collect()
}

/// One Wasm function can implement several Java frames, including a native
/// entry point and its public overload. Keep these independent of the
/// application class loader and bytecode line table.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct PlatformFrame {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loader: Option<String>,
    pub class: String,
    pub method: String,
    pub file: Option<String>,
    pub module: Option<String>,
    pub version: Option<String>,
    pub line: i32,
}

pub type PlatformFrames = BTreeMap<u32, Vec<PlatformFrame>>;

/// Batches share adapters between callers. Record the actual entry point
/// separately so ordinary target exceptions never acquire initializer frames.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct InitializationFrames {
    /// Named application modules by package.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub packages: BTreeMap<String, (String, Option<String>)>,
    /// Stop at the server adapter when collecting an in-process RMI trace.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub remote_calls: BTreeSet<u32>,
    pub initializers: BTreeSet<u32>,
    pub accessors: BTreeMap<u32, usize>,
    /// Reflection functions shared with other runtime services are only
    /// handle accessors when called by the specified dispatcher.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub handles: BTreeMap<u32, (u32, usize)>,
    pub class_new: BTreeMap<u32, usize>,
    /// Reflective method and constructor calls have separate locations for the target and its exception wrapper.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub invocations: BTreeMap<u32, (usize, usize)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_exception: Option<u32>,
    /// Accessor-specific failure paths, indexed by the throwing helper.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub failures: BTreeMap<u32, usize>,
    pub chains: Vec<Vec<PlatformFrame>>,
}

// Captured application frames show module versions but suppress the
// built-in loader name. Explicitly constructed elements display both.
pub const SHOW_VERSION: i32 = 1;
pub const SHOW_LOADER: i32 = 2;
pub const RETAIN_CLASS_REFERENCE: i32 = 1;
pub const FRAME_CLASS: u32 = 4;

pub struct TraceMap {
    pub initialization: InitializationFrames,
    pub platform: PlatformFrames,
    pub loader: Option<String>,
    pub frames: Frames,
}

mod packed;
pub(crate) use packed::encode;

pub fn decode(bytes: &[u8]) -> Result<TraceMap> {
    let payload = bytes
        .strip_prefix(packed::MAGIC)
        .ok_or_else(|| anyhow::anyhow!("invalid Java stack trace section header"))?;
    packed::decode(payload)
}
