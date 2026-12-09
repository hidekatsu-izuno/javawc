//! Unix-domain NIO sockets scoped to the filesystem directories supplied to WASI.

#[cfg(target_os = "linux")]
pub(super) mod linux;

use wasmtime_wasi::filesystem::Dir;

#[cfg(not(target_os = "linux"))]
use super::abi;
use super::{Caller, Datagrams, HostState, LinkerInstance, Memory, Result};

pub(in crate::runtime_cli) const INTERFACE: &str = "javawc:runtime/network@0.19.0";

impl Datagrams {
    fn unix_socket_open(&mut self) -> i32 {
        #[cfg(target_os = "linux")]
        return self.open_host_unix();
        #[cfg(not(target_os = "linux"))]
        abi::FAILED
    }

    async fn unix_endpoint(
        &mut self,
        memory: &mut Memory,
        mounts: &[(String, Dir)],
        fd: i32,
        address: i64,
        length: i32,
        connect: bool,
        block: bool,
    ) -> Result<i32> {
        #[cfg(target_os = "linux")]
        return self
            .host_unix_endpoint(memory, mounts, fd, address, length, connect, block)
            .await;
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (memory, mounts, fd, address, length, connect, block);
            Ok(abi::FAILED)
        }
    }

    async fn unix_accept(&mut self, fd: i32, block: bool) -> Result<i32> {
        #[cfg(target_os = "linux")]
        return self.accept_host_unix(fd, block).await;
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (fd, block);
            Ok(abi::FAILED)
        }
    }

    fn unix_address(&self, fd: i32, peer: bool, offset: i32) -> i32 {
        #[cfg(target_os = "linux")]
        return self.host_unix_address(fd, peer, offset);
        #[cfg(not(target_os = "linux"))]
        {
            let _ = (fd, peer, offset);
            abi::FAILED
        }
    }
}

pub(in crate::runtime_cli) fn link_core<T: 'static>(
    linker: &mut wasmtime::Linker<T>,
    state: fn(&mut T) -> (&mut Datagrams, &mut Memory, &[(String, Dir)]),
) -> Result<()> {
    use crate::runtime_cli::network::CORE_MODULE;
    use wasmtime_wasi::runtime::in_tokio;

    linker.func_wrap(CORE_MODULE, "unix-sockets-supported", || {
        i32::from(cfg!(target_os = "linux"))
    })?;
    linker.func_wrap(
        CORE_MODULE,
        "unix-socket-open",
        move |mut caller: Caller<'_, T>| state(caller.data_mut()).0.unix_socket_open(),
    )?;
    linker.func_wrap(
        CORE_MODULE,
        "unix-socket-endpoint",
        move |mut caller: Caller<'_, T>,
              fd: i32,
              address: i64,
              length: i32,
              connect: i32,
              block: i32| {
            let (sockets, memory, mounts) = state(caller.data_mut());
            in_tokio(sockets.unix_endpoint(
                memory,
                mounts,
                fd,
                address,
                length,
                connect != 0,
                block != 0,
            ))
        },
    )?;
    linker.func_wrap(
        CORE_MODULE,
        "unix-socket-accept",
        move |mut caller: Caller<'_, T>, fd: i32, block: i32| {
            in_tokio(state(caller.data_mut()).0.unix_accept(fd, block != 0))
        },
    )?;
    linker.func_wrap(
        CORE_MODULE,
        "unix-socket-address",
        move |mut caller: Caller<'_, T>, fd: i32, peer: i32, offset: i32| {
            state(caller.data_mut())
                .0
                .unix_address(fd, peer != 0, offset)
        },
    )?;
    Ok(())
}

pub(in crate::runtime_cli) fn link_component(
    interface: &mut LinkerInstance<'_, HostState>,
) -> Result<()> {
    use wasmtime_wasi::{
        filesystem::{Descriptor, WasiFilesystemView},
        p2::bindings::filesystem::preopens,
    };

    interface.func_wrap("unix-sockets-supported", |_, ()| {
        Ok((cfg!(target_os = "linux"),))
    })?;
    interface.func_wrap("unix-socket-open", |mut store, ()| {
        Ok((store.data_mut().datagrams.unix_socket_open(),))
    })?;
    interface.func_wrap_async(
        "unix-socket-endpoint",
        |mut store, (fd, address, length, connect, block): (i32, i64, i32, bool, bool)| {
            Box::new(async move {
                let state = store.data_mut();
                let mut filesystem = state.filesystem();
                let mut mounts = Vec::new();
                for (resource, name) in preopens::Host::get_directories(&mut filesystem)? {
                    if let Descriptor::Dir(directory) = filesystem.table.delete(resource)? {
                        mounts.push((name, directory));
                    }
                }
                Ok((state
                    .datagrams
                    .unix_endpoint(
                        &mut state.native_memory,
                        &mounts,
                        fd,
                        address,
                        length,
                        connect,
                        block,
                    )
                    .await?,))
            })
        },
    )?;
    interface.func_wrap_async(
        "unix-socket-accept",
        |mut store, (fd, block): (i32, bool)| {
            Box::new(async move { Ok((store.data_mut().datagrams.unix_accept(fd, block).await?,)) })
        },
    )?;
    interface.func_wrap(
        "unix-socket-address",
        |store, (fd, peer, offset): (i32, bool, i32)| {
            Ok((store.data().datagrams.unix_address(fd, peer, offset),))
        },
    )?;
    Ok(())
}
