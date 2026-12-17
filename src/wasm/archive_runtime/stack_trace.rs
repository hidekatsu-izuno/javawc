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
    /// The first offset after generated method entry checks.
    pub entry: usize,
    pub lines: Vec<(usize, i32)>,
}

pub type Frames = BTreeMap<u32, Frame>;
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

pub struct TraceMap {
    pub initialization: InitializationFrames,
    pub platform: PlatformFrames,
    pub loader: Option<String>,
    pub frames: Frames,
}
#[derive(serde::Deserialize)]
struct EncodedFrame(
    String,
    String,
    Option<String>,
    bool,
    usize,
    Vec<(usize, i32)>,
    #[serde(default)] String,
    #[serde(default)] Vec<(i32, i32)>,
);

pub(crate) fn encode(
    frames: &Frames,
    loader: Option<&str>,
    platform: &PlatformFrames,
    initialization: &InitializationFrames,
) -> Result<Vec<u8>> {
    let entries: BTreeMap<_, _> = frames
        .iter()
        .map(|(&index, frame)| {
            (
                index,
                (
                    &frame.class,
                    &frame.method,
                    &frame.file,
                    frame.hidden_at_capture,
                    frame.entry,
                    &frame.lines,
                    &frame.descriptor,
                    &frame.sites,
                ),
            )
        })
        .collect();
    // A dynamically loaded class can be initialized by a reflective
    // accessor in another Wasm module, even if this one has no accessors.
    if !initialization.invocations.is_empty()
        || !initialization.initializers.is_empty()
        || !initialization.remote_calls.is_empty()
    {
        return Ok(serde_json::to_vec(&(
            loader,
            entries,
            platform,
            initialization,
        ))?);
    }
    if platform.is_empty() {
        return Ok(serde_json::to_vec(&(loader, entries))?);
    }
    Ok(serde_json::to_vec(&(loader, entries, platform))?)
}

pub fn decode(bytes: &[u8]) -> Result<TraceMap> {
    #[derive(serde::Deserialize)]
    struct EncodedMap(
        Option<String>,
        BTreeMap<u32, EncodedFrame>,
        #[serde(default)] PlatformFrames,
        #[serde(default)] InitializationFrames,
    );
    let EncodedMap(loader, entries, platform, initialization) = serde_json::from_slice(bytes)?;
    let frames = entries
        .into_iter()
        .map(
            |(
                index,
                EncodedFrame(
                    class,
                    method,
                    file,
                    hidden_at_capture,
                    entry,
                    lines,
                    descriptor,
                    sites,
                ),
            )| {
                (
                    index,
                    Frame {
                        class,
                        method,
                        file,
                        descriptor,
                        sites,
                        hidden_at_capture,
                        entry,
                        lines,
                    },
                )
            },
        )
        .collect();
    Ok(TraceMap {
        initialization,
        loader,
        frames,
        platform,
    })
}
