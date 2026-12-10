//! OpenJDK's epoll contract over Java-owned descriptors and WASI pollables.

use std::{
    collections::{BTreeMap, HashMap, HashSet, btree_map::Entry},
    future::{Future, pending, poll_fn},
    ops::Bound::{Excluded, Unbounded},
    pin::pin,
    task::Poll,
    time::Duration,
};

use javawc::wasm::{datagram_address as datagram, epoll_abi as abi};
use wasmtime_wasi::p2::bindings::io::poll::Host;

use super::{
    Caller, Datagrams, Descriptor, HostIncomingDatagramStream, HostOutgoingDatagramStream,
    HostPollable, HostState, LinkerInstance, Memory, Result, WasiSocketsView, borrow,
};

pub(in crate::runtime_cli) const INTERFACE: &str = "javawc:runtime/network@0.12.0";

const ADD: i32 = 1;
const DEL: i32 = 2;
const MOD: i32 = 3;
pub(super) const READ: i32 = 1;
pub(super) const PRIORITY: i32 = 2;
pub(super) const WRITE: i32 = 4;
pub(super) const ERROR: i32 = 8;
pub(super) const HANGUP: i32 = 16;
pub(super) const INVALID: i32 = 32;
const ONESHOT: i32 = 1 << 30;

const ENOENT: i32 = 2;
const EBADF: i32 = 9;
const EEXIST: i32 = 17;
const EINVAL: i32 = 22;
const ELOOP: i32 = 40;

#[derive(Default)]
pub(super) struct Selectors {
    pollers: HashMap<i32, Poller>,
    pub(super) events: HashMap<i32, u64>,
}

#[derive(Default)]
struct Poller {
    interests: BTreeMap<i32, i32>,
    cursor: i32,
}

impl Selectors {
    pub(super) fn close(&mut self, fd: i32) -> bool {
        let closed = self.pollers.remove(&fd).is_some() || self.events.remove(&fd).is_some();
        if closed {
            self.deregister(fd);
        }
        closed
    }

    pub(super) fn deregister(&mut self, fd: i32) {
        for poller in self.pollers.values_mut() {
            poller.interests.remove(&fd);
        }
    }

    fn reaches(&self, start: i32, target: i32) -> bool {
        let mut seen = HashSet::new();
        let mut pending = vec![start];
        while let Some(fd) = pending.pop() {
            if fd == target {
                return true;
            }
            if let Some(poller) = self.pollers.get(&fd).filter(|_| seen.insert(fd)) {
                pending.extend(poller.interests.keys().copied());
            }
        }
        false
    }

    // Visit nested selectors before their parents. Only a readable nested
    // selector contributes readiness, and its events are left pending.
    fn sources(&self, root: i32) -> (Vec<i32>, HashMap<i32, i32>) {
        let mut order = Vec::new();
        let mut sources = HashMap::new();
        let mut seen = HashSet::new();
        let mut pending = vec![(root, false)];
        while let Some((fd, visited)) = pending.pop() {
            if visited {
                order.push(fd);
            } else if seen.insert(fd) {
                pending.push((fd, true));
                for (&source, &mask) in &self.pollers[&fd].interests {
                    if self.pollers.contains_key(&source) {
                        if mask & READ != 0 {
                            pending.push((source, false));
                        }
                    } else if mask & (READ | PRIORITY | WRITE) != 0 {
                        *sources.entry(source).or_default() |= mask & (READ | PRIORITY | WRITE);
                    }
                }
            }
        }
        (order, sources)
    }
}

fn selected(mask: i32, ready: i32) -> i32 {
    if mask == 0 {
        0
    } else {
        ready & (mask | ERROR | HANGUP)
    }
}

impl Datagrams {
    async fn poll_array(
        &mut self,
        memory: &mut Memory,
        address: i64,
        count: i32,
        timeout: i32,
    ) -> Result<i32> {
        // OpenJDK's pollfd array contains a descriptor and two short masks.
        const ENTRY_SIZE: usize = 8;
        const REVENTS: i64 = 6;
        let Some(length) = count
            .checked_mul(ENTRY_SIZE as i32)
            .filter(|&length| length >= 0)
        else {
            return Ok(datagram::FAILED);
        };
        memory.check_write(address, i64::from(length))?;
        let entries = memory.with_bytes(address, i64::from(length), |bytes| {
            Ok(bytes
                .chunks_exact(ENTRY_SIZE)
                .map(|entry| {
                    (
                        i32::from_le_bytes(entry[..4].try_into().unwrap()),
                        i32::from(u16::from_le_bytes(entry[4..6].try_into().unwrap())),
                    )
                })
                .collect::<Vec<_>>())
        })?;
        let mut sources = HashMap::new();
        let mut invalid = HashSet::new();
        for &(fd, mask) in &entries {
            if fd < 0 {
                continue;
            }
            #[cfg(target_os = "linux")]
            let native = self.native.contains_socket(fd);
            #[cfg(not(target_os = "linux"))]
            let native = false;
            if native
                || self.pipes.readiness(fd).is_some()
                || self.selectors.events.contains_key(&fd)
                || matches!(
                    self.descriptors.get(&fd),
                    Some(Descriptor::Open(_) | Descriptor::Tcp)
                )
            {
                *sources.entry(fd).or_default() |= mask;
            } else {
                invalid.insert(fd);
            }
        }
        let timeout = if invalid.is_empty() {
            i64::from(timeout)
        } else {
            0
        };
        let readiness = self.poll_sources(sources, timeout).await?;
        let mut ready = 0;
        for (index, (fd, mask)) in entries.into_iter().enumerate() {
            let events = if invalid.contains(&fd) {
                INVALID
            } else {
                readiness.get(&fd).copied().unwrap_or(0) & (mask | ERROR | HANGUP)
            };
            ready += i32::from(events != 0);
            memory.write_bytes(
                address + index as i64 * ENTRY_SIZE as i64 + REVENTS,
                &(events as u16).to_le_bytes(),
            )?;
        }
        Ok(ready)
    }

    pub(super) async fn socket_poll(&mut self, fd: i32, mask: i32, timeout: i64) -> Result<i32> {
        #[cfg(unix)]
        if let Some(socket) = self.native.socket(fd) {
            return socket.poll(mask, timeout).await;
        }
        if self.io_failure(fd) == datagram::INTERRUPTED {
            return Ok(datagram::INTERRUPTED);
        }
        if !self.descriptors.contains_key(&fd)
            && !self.pipes.contains(fd)
            && !self.selectors.events.contains_key(&fd)
        {
            return Ok(INVALID);
        }
        let readiness = self
            .poll_sources(HashMap::from([(fd, mask)]), timeout)
            .await?;
        Ok(selected(mask, readiness.get(&fd).copied().unwrap_or(0)))
    }

    fn selector_create(&mut self, event: bool) -> i32 {
        let Some(fd) = self.next_descriptor() else {
            return datagram::FAILED;
        };
        self.next += 1;
        if event {
            self.selectors.events.insert(fd, 0);
        } else {
            self.selectors.pollers.insert(fd, Poller::default());
        }
        fd
    }

    fn selector_control(&mut self, epfd: i32, opcode: i32, fd: i32, mask: i32) -> i32 {
        let nested = self.selectors.pollers.contains_key(&fd);
        #[cfg(target_os = "linux")]
        let native = self.native.contains_socket(fd);
        #[cfg(not(target_os = "linux"))]
        let native = false;
        if !self.selectors.pollers.contains_key(&epfd)
            || !(nested
                || native
                || self.selectors.events.contains_key(&fd)
                || matches!(
                    self.descriptors.get(&fd),
                    Some(Descriptor::Open(_) | Descriptor::Tcp)
                )
                || self.pipes.readiness(fd).is_some())
        {
            return EBADF;
        }
        if epfd == fd || !matches!(opcode, ADD | DEL | MOD) {
            return EINVAL;
        }
        if nested && opcode == ADD && self.selectors.reaches(fd, epfd) {
            return ELOOP;
        }
        let interests = &mut self.selectors.pollers.get_mut(&epfd).unwrap().interests;
        match (opcode, interests.entry(fd)) {
            (ADD, Entry::Vacant(entry)) => {
                entry.insert(mask);
                0
            }
            (MOD, Entry::Occupied(mut entry)) => {
                entry.insert(mask);
                0
            }
            (DEL, Entry::Occupied(entry)) => {
                entry.remove();
                0
            }
            (ADD, _) => EEXIST,
            _ => ENOENT,
        }
    }

    fn event_set(&mut self, fd: i32) -> i32 {
        let Some(counter) = self.selectors.events.get_mut(&fd) else {
            return datagram::FAILED;
        };
        if *counter == u64::MAX - 1 {
            return datagram::FAILED;
        }
        *counter += 1;
        8
    }

    fn event_drain(&mut self, fd: i32) -> i32 {
        if self.pipes.contains(fd) {
            return self.pipes.drain(fd);
        }
        self.selectors
            .events
            .get_mut(&fd)
            .map(|count| i32::from(std::mem::take(count) != 0))
            .unwrap_or(datagram::FAILED)
    }

    async fn selector_wait(
        &mut self,
        memory: &mut Memory,
        epfd: i32,
        address: i64,
        max_events: i32,
        timeout: i32,
    ) -> Result<i32> {
        let Some(length) = max_events.checked_mul(abi::EVENT_SIZE).filter(|&n| n > 0) else {
            return Ok(datagram::FAILED);
        };
        if !self.selectors.pollers.contains_key(&epfd) {
            return Ok(datagram::FAILED);
        }
        memory.check_write(address, i64::from(length))?;
        let (mut order, sources) = self.selectors.sources(epfd);
        let mut readiness = self.poll_sources(sources, i64::from(timeout)).await?;
        order.pop();
        for nested in order {
            if self.selectors.pollers[&nested]
                .interests
                .iter()
                .any(|(fd, &mask)| selected(mask, readiness.get(fd).copied().unwrap_or(0)) != 0)
            {
                readiness.insert(nested, READ);
            }
        }

        let poller = self.selectors.pollers.get_mut(&epfd).unwrap();
        let events: Vec<_> = poller
            .interests
            .range((Excluded(poller.cursor), Unbounded))
            .chain(poller.interests.range(..=poller.cursor))
            .filter_map(|(&fd, &mask)| {
                let ready = selected(mask, readiness.get(&fd).copied().unwrap_or(0));
                (ready != 0).then_some((fd, ready, mask & ONESHOT != 0))
            })
            .take(max_events as usize)
            .collect();
        for (index, &(fd, ready, oneshot)) in events.iter().enumerate() {
            let mut event = [0; abi::EVENT_SIZE as usize];
            for (offset, value) in [(abi::EVENTS_OFFSET, ready), (abi::DATA_OFFSET, fd)] {
                let offset = offset as usize;
                event[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            }
            memory.write_bytes(
                address + (index as i64) * i64::from(abi::EVENT_SIZE),
                &event,
            )?;
            if oneshot {
                poller.interests.insert(fd, 0);
            }
            poller.cursor = fd;
        }
        Ok(events.len() as i32)
    }

    pub(super) async fn poll_sources(
        &mut self,
        sources: HashMap<i32, i32>,
        timeout: i64,
    ) -> Result<HashMap<i32, i32>> {
        let mut readiness = HashMap::new();
        let mut subscriptions = Vec::new();
        #[cfg(target_os = "linux")]
        let mut native_masks = HashMap::new();
        let result = async {
            for (fd, mask) in sources {
                #[cfg(target_os = "linux")]
                if let Some(socket) = self.native.socket(fd) {
                    let ready = socket.poll_snapshot(mask);
                    if ready != 0 {
                        readiness.insert(fd, if ready > 0 { ready } else { ERROR });
                    } else if timeout != 0 {
                        let pollable = socket.pollable(mask)?;
                        let table = self.wasi().sockets().table;
                        let owned = table.push(pollable)?;
                        let subscription = wasmtime_wasi::p2::subscribe(table, owned)?;
                        native_masks.insert(fd, mask);
                        subscriptions.push((fd, 0, subscription));
                    }
                    continue;
                }
                if let Some(&count) = self.selectors.events.get(&fd) {
                    let ready =
                        i32::from(count > 0) * READ + i32::from(count < u64::MAX - 1) * WRITE;
                    if ready & mask != 0 {
                        readiness.insert(fd, ready);
                    }
                } else if let Some(ready) = self.pipes.readiness(fd) {
                    if ready & (mask | ERROR | HANGUP) != 0 {
                        readiness.insert(fd, ready);
                    }
                } else if let Some((socket, mut wasi)) = self.tcp_socket(fd) {
                    let ready = socket.subscribe(&mut wasi, fd, mask, &mut subscriptions)?;
                    if ready != 0 {
                        readiness.insert(fd, ready);
                    }
                } else if let Some((socket, mut wasi)) = self.socket(fd) {
                    if socket.bound.is_none() {
                        // An unbound socket can send but cannot receive. Polling
                        // must leave its local port available for a later bind().
                        if mask & WRITE != 0 {
                            readiness.insert(fd, WRITE);
                        }
                        continue;
                    }
                    if let Err(error) = socket.ensure_streams(&mut wasi).await {
                        error.downcast()?;
                        readiness.insert(fd, ERROR);
                        continue;
                    }
                    let streams = socket.streams.as_ref().unwrap();
                    if mask & READ != 0 {
                        let pollable = HostIncomingDatagramStream::subscribe(
                            &mut wasi,
                            borrow(&streams.incoming),
                        )?;
                        subscriptions.push((fd, READ, pollable));
                    }
                    if mask & WRITE != 0 {
                        let pollable = HostOutgoingDatagramStream::subscribe(
                            &mut wasi,
                            borrow(&streams.outgoing),
                        )?;
                        subscriptions.push((fd, WRITE, pollable));
                    }
                }
            }
            let timeout = if readiness.is_empty() { timeout } else { 0 };
            if subscriptions.is_empty() {
                let _ = wait(pending::<()>(), timeout).await;
            } else {
                let wasi = self.wasi.as_mut().unwrap().sockets();
                let resources = subscriptions
                    .iter()
                    .map(|(_, _, resource)| borrow(resource))
                    .collect();
                if let Some(ready) = wait(Host::poll(&mut *wasi.table, resources), timeout).await {
                    for index in ready? {
                        let (fd, events, _) = subscriptions[index as usize];
                        #[cfg(target_os = "linux")]
                        let events = if let Some(&mask) = native_masks.get(&fd) {
                            let ready = self.native.socket(fd).unwrap().poll_snapshot(mask);
                            if ready >= 0 { ready } else { ERROR }
                        } else {
                            events
                        };
                        *readiness.entry(fd).or_default() |= events;
                    }
                }
            }
            Ok(readiness)
        }
        .await;

        if !subscriptions.is_empty() {
            let wasi = self.wasi.as_mut().unwrap().sockets();
            for (_, _, resource) in subscriptions {
                HostPollable::drop(&mut *wasi.table, resource)?;
            }
        }
        result
    }
}

pub(super) async fn wait<F: Future>(future: F, timeout: i64) -> Option<F::Output> {
    match timeout {
        ..0 => Some(future.await),
        0 => {
            let mut future = pin!(future);
            poll_fn(|cx| {
                Poll::Ready(match future.as_mut().poll(cx) {
                    Poll::Ready(value) => Some(value),
                    Poll::Pending => None,
                })
            })
            .await
        }
        _ => tokio::time::timeout(Duration::from_millis(timeout as u64), future)
            .await
            .ok(),
    }
}

pub(in crate::runtime_cli) fn link_core<T: 'static>(
    linker: &mut wasmtime::Linker<T>,
    state: fn(&mut T) -> (&mut Datagrams, &mut Memory),
) -> Result<()> {
    use crate::runtime_cli::network::CORE_MODULE as MODULE;
    use wasmtime_wasi::runtime::in_tokio;

    linker.func_wrap(
        MODULE,
        "selector-create",
        move |mut caller: Caller<'_, T>, event: i32| {
            state(caller.data_mut()).0.selector_create(event != 0)
        },
    )?;
    linker.func_wrap(
        MODULE,
        "selector-control",
        move |mut caller: Caller<'_, T>, epfd: i32, opcode: i32, fd: i32, mask: i32| {
            state(caller.data_mut())
                .0
                .selector_control(epfd, opcode, fd, mask)
        },
    )?;
    linker.func_wrap(
        MODULE,
        "selector-wait",
        move |mut caller: Caller<'_, T>, epfd: i32, address: i64, count: i32, timeout: i32| {
            let (datagrams, memory) = state(caller.data_mut());
            in_tokio(datagrams.selector_wait(memory, epfd, address, count, timeout))
        },
    )?;
    linker.func_wrap(
        MODULE,
        "event-set",
        move |mut caller: Caller<'_, T>, fd: i32| state(caller.data_mut()).0.event_set(fd),
    )?;
    linker.func_wrap(
        MODULE,
        "event-drain",
        move |mut caller: Caller<'_, T>, fd: i32| state(caller.data_mut()).0.event_drain(fd),
    )?;
    Ok(())
}

pub(in crate::runtime_cli) fn link_component(
    interface: &mut LinkerInstance<'_, HostState>,
) -> Result<()> {
    interface.func_wrap("selector-create", |mut store, (event,): (bool,)| {
        Ok((store.data_mut().datagrams.selector_create(event),))
    })?;
    interface.func_wrap(
        "selector-control",
        |mut store, (epfd, opcode, fd, mask): (i32, i32, i32, i32)| {
            Ok((store
                .data_mut()
                .datagrams
                .selector_control(epfd, opcode, fd, mask),))
        },
    )?;
    interface.func_wrap_async(
        "selector-wait",
        |mut store, (epfd, address, count, timeout): (i32, i64, i32, i32)| {
            Box::new(async move {
                let state = store.data_mut();
                Ok((state
                    .datagrams
                    .selector_wait(&mut state.native_memory, epfd, address, count, timeout)
                    .await?,))
            })
        },
    )?;
    interface.func_wrap("event-set", |mut store, (fd,): (i32,)| {
        Ok((store.data_mut().datagrams.event_set(fd),))
    })?;
    interface.func_wrap("event-drain", |mut store, (fd,): (i32,)| {
        Ok((store.data_mut().datagrams.event_drain(fd),))
    })?;
    Ok(())
}

pub(in crate::runtime_cli) fn link_poll_core<T: 'static>(
    linker: &mut wasmtime::Linker<T>,
    state: fn(&mut T) -> (&mut Datagrams, &mut Memory),
) -> Result<()> {
    use crate::runtime_cli::network::CORE_MODULE;
    linker.func_wrap(
        CORE_MODULE,
        "poll-fds",
        move |mut caller: Caller<'_, T>, address: i64, count: i32, timeout: i32| {
            let (sockets, memory) = state(caller.data_mut());
            wasmtime_wasi::runtime::in_tokio(sockets.poll_array(memory, address, count, timeout))
        },
    )?;
    Ok(())
}

pub(in crate::runtime_cli) fn link_poll_component(
    interface: &mut LinkerInstance<'_, HostState>,
) -> Result<()> {
    interface.func_wrap_async(
        "poll-fds",
        |mut store, (address, count, timeout): (i64, i32, i32)| {
            Box::new(async move {
                let state = store.data_mut();
                Ok((state
                    .datagrams
                    .poll_array(&mut state.native_memory, address, count, timeout)
                    .await?,))
            })
        },
    )?;
    Ok(())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::runtime_cli::datagrams::inherited::SocketFile;
    use std::{
        io::Write,
        os::{fd::OwnedFd, unix::net::UnixStream},
    };

    #[tokio::test]
    async fn wakes_a_host_socket_through_the_wasi_poller() {
        let (socket, mut peer) = UnixStream::pair().unwrap();
        let mut sockets = Datagrams::default();
        let fd = sockets.insert_host_socket(SocketFile::new(
            socket2::Socket::from(OwnedFd::from(socket)),
            socket2::Type::STREAM,
        ));
        let sources = HashMap::from([(fd, READ)]);
        assert!(
            sockets
                .poll_sources(sources.clone(), 0)
                .await
                .unwrap()
                .is_empty()
        );

        let (ready, ()) = tokio::join!(sockets.poll_sources(sources, 1000), async {
            tokio::time::sleep(Duration::from_millis(10)).await;
            peer.write_all(&[42]).unwrap();
        });
        assert_eq!(ready.unwrap().get(&fd), Some(&READ));
        assert_eq!(sockets.close(fd).await.unwrap(), 0);
    }
}
