//! Registry identifiers are private to this Wasm runtime. Never bind a host
//! socket, including loopback. Keep the old import signatures for cached Wasm.
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(crate) struct Registries(HashMap<u16, HashSet<Vec<u16>>>);

impl Registries {
    pub(super) fn create(&mut self, port: i32) -> Option<i32> {
        let mut port = u16::try_from(port).ok()?;
        if port == 0 {
            port = (49152..=u16::MAX)
                .chain(1..49152)
                .find(|p| !self.0.contains_key(p))?;
        }
        if self.0.contains_key(&port) {
            return None;
        }
        self.0.insert(port, HashSet::new());
        Some(port.into())
    }

    pub(super) fn stop(&mut self, port: i32) {
        if let Ok(port) = u16::try_from(port) {
            self.0.remove(&port);
        }
    }

    // Older Wasm modules ask the host to check duplicate and missing names.
    pub(super) fn update(&mut self, port: i32, name: Vec<u16>, op: i32) -> i32 {
        let Some(names) = u16::try_from(port).ok().and_then(|p| self.0.get_mut(&p)) else {
            return super::MISSING;
        };
        match op {
            0 | 3 => {
                if names.insert(name) || op == 3 {
                    0
                } else {
                    super::DUPLICATE
                }
            }
            4 if names.remove(&name) => 0,
            _ => super::MISSING,
        }
    }
}
