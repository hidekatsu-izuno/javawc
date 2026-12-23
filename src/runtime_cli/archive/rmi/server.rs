//! Registry identifiers are private to this Wasm runtime. Never bind a host
//! socket, including loopback.
use std::collections::HashSet;

#[derive(Default)]
pub(crate) struct Registries(HashSet<u16>);

impl Registries {
    pub(super) fn create(&mut self, port: i32) -> Option<i32> {
        let mut port = u16::try_from(port).ok()?;
        if port == 0 {
            port = (49152..=u16::MAX)
                .chain(1..49152)
                .find(|p| !self.0.contains(p))?;
        }
        if self.0.contains(&port) {
            return None;
        }
        self.0.insert(port);
        Some(port.into())
    }

    pub(super) fn stop(&mut self, port: i32) {
        if let Ok(port) = u16::try_from(port) {
            self.0.remove(&port);
        }
    }
}
