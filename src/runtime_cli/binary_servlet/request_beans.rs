//! Keep container-managed request beans with their exchange across async suspension.
use super::{Deployment, sessions};
pub(super) use crate::runtime_cli::archive::request_context::{Release, State, lookup};
use wasmtime::RootScope;

impl Deployment {
    pub(super) fn release_request_beans(&mut self) {
        self.finish_conversation();
        let Some(release) = self.release_request_bean.clone() else {
            return;
        };
        // Release consumers before their dependencies. Keep the current bean
        // accessible during its own callback, even when another bean is created.
        while let Some((slot, root)) = self.active_exchange().request_beans.last().cloned() {
            let mut scope = RootScope::new(&mut self.store);
            let value = root.to_rooted(&mut scope);
            if let Err(error) = release.call(&mut scope, (Some(value), slot)) {
                sessions::discard_exception(&mut scope, &error);
                eprintln!("error destroying request bean: {error:#}");
            }
            drop(scope);
            self.active_exchange()
                .request_beans
                .retain(|(key, _)| *key != slot);
        }
    }
}
