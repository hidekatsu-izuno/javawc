//! Source locations for Java functions in a binary archive artifact.

use std::collections::BTreeMap;

use anyhow::Result;

pub const SECTION: &str = "javawc-archive-stack-trace";

pub struct Frame {
    pub class: String,
    pub method: String,
    pub file: Option<String>,
    pub hidden_at_capture: bool,
    /// The first offset after generated method entry checks.
    pub entry: usize,
    pub lines: Vec<(usize, i32)>,
}

pub type Frames = BTreeMap<u32, Frame>;
pub struct TraceMap {
    pub loader: Option<String>,
    pub frames: Frames,
}
type EncodedFrame = (
    String,
    String,
    Option<String>,
    bool,
    usize,
    Vec<(usize, i32)>,
);

pub(crate) fn encode(frames: &Frames, loader: Option<&str>) -> Result<Vec<u8>> {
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
                ),
            )
        })
        .collect();
    Ok(serde_json::to_vec(&(loader, entries))?)
}

pub fn decode(bytes: &[u8]) -> Result<TraceMap> {
    let (loader, entries): (Option<String>, BTreeMap<u32, EncodedFrame>) =
        serde_json::from_slice(bytes)?;
    let frames = entries
        .into_iter()
        .map(
            |(index, (class, method, file, hidden_at_capture, entry, lines))| {
                (
                    index,
                    Frame {
                        class,
                        method,
                        file,
                        hidden_at_capture,
                        entry,
                        lines,
                    },
                )
            },
        )
        .collect();
    Ok(TraceMap { loader, frames })
}
