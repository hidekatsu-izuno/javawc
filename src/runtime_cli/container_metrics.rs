//! Cgroup native queries over the guest's filesystem capabilities.

#[cfg(target_os = "linux")]
mod linux;

use wasmtime::component::Linker;
use wasmtime_wasi::{
    filesystem::{Descriptor, Dir, WasiFilesystemView},
    p2::bindings::filesystem::preopens,
};

use super::http_host::HostState;

pub(super) const CORE_MODULE: &str = "javawc:runtime/container-metrics";
pub(super) const COMPONENT_INTERFACE: &str = "javawc:runtime/container-metrics@0.1.0";

#[derive(Clone, Copy, Default)]
pub(super) struct Snapshot {
    totals: Option<(i64, i64)>,
    supported: bool,
    containerized: bool,
}

impl Snapshot {
    pub fn capture(mounts: &[(String, Dir)]) -> Self {
        #[cfg(target_os = "linux")]
        {
            linux::capture(mounts)
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = mounts;
            Self::default()
        }
    }

    pub fn query(self, kind: i32) -> i64 {
        match kind {
            0 => i64::from(self.supported),
            1 => i64::from(self.containerized),
            2 => self.totals.map_or(-1, |(memory, _)| memory),
            3 => self.totals.map_or(-1, |(_, swap)| swap),
            _ => -1,
        }
    }
}

pub(super) fn link(linker: &mut Linker<HostState>) -> wasmtime::Result<()> {
    linker.instance(COMPONENT_INTERFACE)?.func_wrap_async(
        "query",
        |mut store, (kind,): (i32,)| {
            Box::new(async move {
                if let Some(snapshot) = store.data().container_metrics {
                    return Ok((snapshot.query(kind),));
                }
                let mut filesystem = store.data_mut().filesystem();
                let mut mounts = Vec::new();
                for (resource, name) in preopens::Host::get_directories(&mut filesystem)? {
                    if let Descriptor::Dir(dir) = filesystem.table.delete(resource)? {
                        mounts.push((name, dir));
                    }
                }
                let snapshot =
                    tokio::task::spawn_blocking(move || Snapshot::capture(&mounts)).await?;
                store.data_mut().container_metrics = Some(snapshot);
                Ok((snapshot.query(kind),))
            })
        },
    )?;
    Ok(())
}
