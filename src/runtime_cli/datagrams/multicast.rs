//! Java NIO multicast bindings and the configured UDP socket provider.

#[cfg(target_os = "linux")]
mod linux;

use super::{Caller, Datagrams, HostState, LinkerInstance, Result, abi};

pub(in crate::runtime_cli) const INTERFACE: &str = "javawc:runtime/network@0.18.0";

impl Datagrams {
    pub(super) async fn open_ip_socket(&mut self, ipv6: bool, stream: bool, reuse: bool) -> Result<i32> {
        #[cfg(target_os = "linux")]
        if !stream && crate::runtime_cli::network::unrestricted() {
            return Ok(self.open_host_udp(ipv6, reuse));
        }
        self.open_configured_socket(ipv6, stream, reuse).await
    }

    pub(super) fn multicast4(
        &self,
        fd: i32,
        interface: i32,
        group: i32,
        source: i32,
        filter: bool,
        enable: bool,
    ) -> i32 {
        #[cfg(target_os = "linux")]
        if let Some(socket) = self.native.socket(fd).filter(|socket| socket.is_datagram()) {
            return socket.membership4(
                interface as u32,
                group as u32,
                source as u32,
                filter,
                enable,
            );
        }
        let _ = (interface, group, source, filter, enable);
        self.multicast_unavailable(fd, enable)
    }

    pub(super) fn multicast6(
        &self,
        fd: i32,
        interface: i32,
        group: (u64, u64),
        source: (u64, u64),
        specified: bool,
        filter: bool,
        enable: bool,
    ) -> i32 {
        #[cfg(target_os = "linux")]
        if let Some(socket) = self.native.socket(fd).filter(|socket| socket.is_datagram()) {
            let Ok(interface) = u32::try_from(interface) else {
                return abi::FAILED;
            };
            return socket.membership6(
                interface,
                group,
                specified.then_some(source),
                filter,
                enable,
            );
        }
        let _ = (interface, group, source, specified, filter, enable);
        self.multicast_unavailable(fd, enable)
    }

    fn multicast_unavailable(&self, fd: i32, enable: bool) -> i32 {
        if enable && matches!(self.descriptors.get(&fd), Some(super::Descriptor::Open(_))) {
            return abi::UNAVAILABLE;
        }
        self.io_failure(fd)
    }

    pub(super) fn multicast_interface(&self, fd: i32, ipv6: bool, value: Option<i32>) -> i64 {
        #[cfg(target_os = "linux")]
        if let Some(socket) = self.native.socket(fd).filter(|socket| socket.is_datagram()) {
            return socket
                .multicast_interface(ipv6, value)
                .map_or(abi::OPTION_FAILED, i64::from);
        }
        let _ = (fd, ipv6, value);
        abi::OPTION_FAILED
    }
}

fn capability(kind: i32) -> bool {
    #[cfg(target_os = "linux")]
    return linux::capability(kind);
    #[cfg(not(target_os = "linux"))]
    {
        let _ = kind;
        false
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
        "socket-open-ip",
        move |mut caller: Caller<'_, T>, ipv6: i32, stream: i32, reuse: i32| {
            in_tokio(state(caller.data_mut()).open_ip_socket(ipv6 != 0, stream != 0, reuse != 0))
        },
    )?;
    linker.func_wrap(MODULE, "socket-capability", |kind: i32| {
        i32::from(capability(kind))
    })?;
    linker.func_wrap(
        MODULE,
        "multicast-ipv4",
        move |mut caller: Caller<'_, T>,
              fd: i32,
              interface: i32,
              group: i32,
              source: i32,
              filter: i32,
              enable: i32| {
            state(caller.data_mut()).multicast4(
                fd,
                interface,
                group,
                source,
                filter != 0,
                enable != 0,
            )
        },
    )?;
    linker.func_wrap(
        MODULE,
        "multicast-ipv6",
        move |mut caller: Caller<'_, T>,
              fd: i32,
              interface: i32,
              group_low: u64,
              group_high: u64,
              source_low: u64,
              source_high: u64,
              specified: i32,
              filter: i32,
              enable: i32| {
            state(caller.data_mut()).multicast6(
                fd,
                interface,
                (group_low, group_high),
                (source_low, source_high),
                specified != 0,
                filter != 0,
                enable != 0,
            )
        },
    )?;
    linker.func_wrap(
        MODULE,
        "multicast-interface",
        move |mut caller: Caller<'_, T>, fd: i32, ipv6: i32, set: i32, value: i32| {
            state(caller.data_mut()).multicast_interface(fd, ipv6 != 0, (set != 0).then_some(value))
        },
    )?;
    Ok(())
}

pub(in crate::runtime_cli) fn link_component(
    interface: &mut LinkerInstance<'_, HostState>,
) -> Result<()> {
    interface.func_wrap_async(
        "socket-open-ip",
        |mut store, (ipv6, stream, reuse): (bool, bool, bool)| {
            Box::new(async move {
                Ok((store
                    .data_mut()
                    .datagrams
                    .open_ip_socket(ipv6, stream, reuse)
                    .await?,))
            })
        },
    )?;
    interface.func_wrap("socket-capability", |_, (kind,): (i32,)| {
        Ok((capability(kind),))
    })?;
    interface.func_wrap(
        "multicast-ipv4",
        |store,
         (fd, interface, group, source, filter, enable): (i32, i32, i32, i32, bool, bool)| {
            Ok((store
                .data()
                .datagrams
                .multicast4(fd, interface, group, source, filter, enable),))
        },
    )?;
    interface.func_wrap(
        "multicast-ipv6",
        |store,
         (
            fd,
            interface,
            group_low,
            group_high,
            source_low,
            source_high,
            specified,
            filter,
            enable,
        ): (i32, i32, u64, u64, u64, u64, bool, bool, bool)| {
            Ok((store.data().datagrams.multicast6(
                fd,
                interface,
                (group_low, group_high),
                (source_low, source_high),
                specified,
                filter,
                enable,
            ),))
        },
    )?;
    interface.func_wrap(
        "multicast-interface",
        |store, (fd, ipv6, set, value): (i32, bool, bool, i32)| {
            Ok((store
                .data()
                .datagrams
                .multicast_interface(fd, ipv6, set.then_some(value)),))
        },
    )?;
    Ok(())
}
