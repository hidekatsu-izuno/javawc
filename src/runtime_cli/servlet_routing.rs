//! Per-deployment servlet URL mapping index.

use std::collections::HashMap;

use wasmtime::component::Linker;

use super::http_host::HostState;

const SLASH: u16 = b'/' as u16;
const STAR: u16 = b'*' as u16;
const DOT: u16 = b'.' as u16;
const NOT_FOUND: i32 = -1;
const INCOMPLETE: i32 = -2;

#[derive(Default)]
pub(super) struct Mappings {
    root: Option<i32>,
    exact: HashMap<Box<[u16]>, i32>,
    prefix: Prefix,
    extension: HashMap<Box<[u16]>, i32>,
    default: Option<i32>,
}

impl Mappings {
    pub(super) fn insert(&mut self, pattern: &[u16], slot: i32) {
        if pattern.is_empty() {
            self.root.get_or_insert(slot);
        } else if pattern == [SLASH] {
            self.default.get_or_insert(slot);
        } else if let Some(prefix) = pattern.strip_suffix(&[SLASH, STAR]) {
            self.prefix.insert(prefix, slot);
        } else if let Some(suffix) = pattern.strip_prefix(&[STAR]) {
            self.extension.entry(suffix.into()).or_insert(slot);
        } else {
            self.exact.entry(pattern.into()).or_insert(slot);
        }
    }

    pub(super) fn select(&self, path: &[u16]) -> Option<i32> {
        if path == [SLASH]
            && let Some(root) = self.root
        {
            return Some(root);
        }
        if let Some(&exact) = self.exact.get(path) {
            return Some(exact);
        }
        if let Some(prefix) = self.prefix.select(path) {
            return Some(prefix);
        }
        if !self.extension.is_empty()
            && let Some(segment) = path.rsplit(|&unit| unit == SLASH).next()
            && let Some(dot) = segment.iter().rposition(|&unit| unit == DOT)
            && let Some(&slot) = self.extension.get(&segment[dot..])
        {
            return Some(slot);
        }
        self.default
    }
}

#[derive(Default)]
struct Prefix {
    nodes: Vec<PrefixNode>,
}

#[derive(Default)]
struct PrefixNode {
    slot: Option<i32>,
    children: HashMap<Box<[u16]>, usize>,
}

impl Prefix {
    fn insert(&mut self, pattern: &[u16], slot: i32) {
        if self.nodes.is_empty() {
            self.nodes.push(PrefixNode::default());
        }
        let mut node = 0;
        if let Some(relative) = pattern.strip_prefix(&[SLASH]) {
            for segment in relative.split(|&unit| unit == SLASH) {
                node = if let Some(&child) = self.nodes[node].children.get(segment) {
                    child
                } else {
                    let child = self.nodes.len();
                    self.nodes[node].children.insert(segment.into(), child);
                    self.nodes.push(PrefixNode::default());
                    child
                };
            }
        }
        self.nodes[node].slot.get_or_insert(slot);
    }

    fn select(&self, path: &[u16]) -> Option<i32> {
        let mut node = self.nodes.first()?;
        if path.is_empty() {
            return node.slot;
        }
        let relative = path.strip_prefix(&[SLASH])?;
        let mut selected = node.slot;
        for segment in relative.split(|&unit| unit == SLASH) {
            let Some(&child) = node.children.get(segment) else {
                break;
            };
            node = &self.nodes[child];
            selected = node.slot.or(selected);
        }
        selected
    }
}

#[derive(Default)]
pub(super) struct Routing {
    mappings: Mappings,
    // Keep the Java string in UTF-16 so comparing mapping names needs no
    // replacement or normalization of individual code units.
    text: Vec<u16>,
    remaining: Option<usize>,
}

impl Routing {
    fn begin(&mut self, length: i32) {
        self.text.clear();
        self.remaining = usize::try_from(length).ok();
    }

    fn append(&mut self, mut word: u64) {
        if let Some(remaining) = &mut self.remaining {
            let count = (*remaining).min(4);
            for _ in 0..count {
                self.text.push(word as u16);
                word >>= 16;
            }
            *remaining -= count;
        }
    }

    fn process(&mut self, slot: i32) -> i32 {
        if self.remaining.take() != Some(0) {
            return INCOMPLETE;
        }
        if slot >= 0 {
            self.mappings.insert(&self.text, slot);
            slot
        } else {
            self.mappings.select(&self.text).unwrap_or(NOT_FOUND)
        }
    }

    fn select_incoming(&mut self, path: &str) -> i32 {
        self.remaining = None;
        self.text.clear();
        self.text.extend(path.encode_utf16());
        self.mappings.select(&self.text).unwrap_or(NOT_FOUND)
    }
}

pub(super) fn link(linker: &mut Linker<HostState>) -> anyhow::Result<()> {
    let mut root = linker.root();
    root.func_wrap("javawc-servlet-routes-reset", |mut store, ()| {
        store.data_mut().servlet_routing = Routing::default();
        Ok(())
    })?;
    root.func_wrap(
        "javawc-servlet-routes-begin",
        |mut store, (length,): (i32,)| {
            store.data_mut().servlet_routing.begin(length);
            Ok(())
        },
    )?;
    root.func_wrap(
        "javawc-servlet-routes-append",
        |mut store, (word,): (i64,)| {
            store.data_mut().servlet_routing.append(word as u64);
            Ok(())
        },
    )?;
    root.func_wrap(
        "javawc-servlet-routes-process",
        |mut store, (slot,): (i32,)| Ok((store.data_mut().servlet_routing.process(slot),)),
    )?;
    root.func_wrap("javawc-servlet-routes-incoming", |mut store, ()| {
        let state = store.data_mut();
        let route = state
            .servlet_connection
            .canonical_path()
            .map_or(INCOMPLETE, |path| {
                state.servlet_routing.select_incoming(path)
            });
        Ok((route,))
    })?;
    Ok(())
}
