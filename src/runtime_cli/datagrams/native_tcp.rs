//! Host TCP operations needed by Java's extended socket contract.

#[cfg(target_os = "linux")]
pub(super) mod linux;

use super::{Caller, Datagrams, HostState, LinkerInstance, Result, abi};

pub(in crate::runtime_cli) const INTERFACE: &str = "javawc:runtime/network@0.17.0";

impl Datagrams {
    pub(super) async fn open_configured_socket(
        &mut self,
        ipv6: bool,
        stream: bool,
        reuse: bool,
    ) -> Result<i32> {
        #[cfg(target_os = "linux")]
        if stream {
            return Ok(self.open_host_tcp(ipv6, reuse));
        }
        let _ = reuse;
        self.open_socket(ipv6, stream).await
    }

    fn tcp_urgent(&self, fd: i32, value: i32) -> i32 {
        #[cfg(unix)]
        if let Some(socket) = self.native.socket(fd) {
            return if value == -1 {
                socket.discard_urgent()
            } else {
                u8::try_from(value).map_or(abi::FAILED, |byte| socket.send_urgent(byte))
            };
        }
        let _ = value;
        self.io_failure(fd)
    }
}

pub(in crate::runtime_cli) fn link_core<T: 'static>(
    linker: &mut wasmtime::Linker<T>,
    state: fn(&mut T) -> &mut Datagrams,
) -> Result<()> {
    use crate::runtime_cli::network::CORE_MODULE as MODULE;
    use wasmtime_wasi::runtime::in_tokio;

    linker.func_wrap(
        MODULE,
        "socket-open-configured",
        move |mut caller: Caller<'_, T>, ipv6: i32, stream: i32, reuse: i32| {
            in_tokio(state(caller.data_mut()).open_configured_socket(
                ipv6 != 0,
                stream != 0,
                reuse != 0,
            ))
        },
    )?;
    linker.func_wrap(
        MODULE,
        "tcp-urgent",
        move |mut caller: Caller<'_, T>, fd: i32, value: i32| {
            state(caller.data_mut()).tcp_urgent(fd, value)
        },
    )?;
    Ok(())
}

pub(in crate::runtime_cli) fn link_component(
    interface: &mut LinkerInstance<'_, HostState>,
) -> Result<()> {
    interface.func_wrap_async(
        "socket-open-configured",
        |mut store, (ipv6, stream, reuse): (bool, bool, bool)| {
            Box::new(async move {
                Ok((store
                    .data_mut()
                    .datagrams
                    .open_configured_socket(ipv6, stream, reuse)
                    .await?,))
            })
        },
    )?;
    interface.func_wrap("tcp-urgent", |store, (fd, value): (i32, i32)| {
        Ok((store.data().datagrams.tcp_urgent(fd, value),))
    })?;
    Ok(())
}
