//! Bounded hints for the deployment compiler, never native transition tables.
//! Check the actual full UTF-16 source again when dispatching a match.
use std::collections::BTreeSet;

pub const SECTION: &str = "javawc.regex.full-ascii.v1";
pub const MAX_ENTRIES: usize = 32;
pub const MAX_LEN: usize = 192;

#[derive(Default)]
pub struct Candidates(BTreeSet<Vec<u8>>);

impl Candidates {
    pub fn add(&mut self, source: &[u16], release: u16) -> bool {
        if !(2..=MAX_LEN).contains(&source.len())
            || !source.iter().all(|&c| c < 128)
            || !source.iter().any(|&c| matches!(c, 43 | 123 | 124))
        {
            return false;
        }
        use crate::java::regex::{linear, parse};
        let Ok(parsed) = parse::parse(source, 0, i32::from(release)) else {
            return false;
        };
        if linear::plan(&parsed.node) == linear::Plan::General {
            return false;
        }
        let bytes = source.iter().map(|&c| c as u8).collect::<Vec<_>>();
        if self.0.len() == MAX_ENTRIES {
            return self.0.contains(&bytes);
        }
        self.0.insert(bytes);
        true
    }

    pub fn encode(&self, release: u16) -> Option<Vec<u8>> {
        if self.0.is_empty() {
            return None;
        }
        let mut data = vec![release as u8];
        for source in &self.0 {
            data.push(source.len() as u8);
            data.extend_from_slice(source);
        }
        Some(data)
    }
}

pub fn decode(data: &[u8]) -> Option<(i32, Vec<&[u8]>)> {
    let (&release, mut data) = data.split_first()?;
    if !matches!(release, 8 | 11 | 17 | 21 | 25) {
        return None;
    }
    let mut sources = Vec::new();
    while let Some((&len, rest)) = data.split_first() {
        if sources.len() >= MAX_ENTRIES || !(2..=MAX_LEN).contains(&usize::from(len)) {
            return None;
        }
        let (source, tail) = rest.split_at_checked(usize::from(len))?;
        if !source.is_ascii() {
            return None;
        }
        sources.push(source);
        data = tail;
    }
    Some((i32::from(release), sources))
}
