//! CDI conversations belong to a session, but a transient conversation needs no session.
//! Moving the state into the exchange also keeps it rooted across async suspension.
use super::super::{Deployment, request_beans::State};
use super::*;
use abi::conversation as op;

#[derive(Default)]
pub(super) struct Conversations {
    next: u64,
    // A reserved ID maps to None while its exchange owns the actual roots.
    entries: HashMap<String, Option<Idle>>,
}
struct Idle {
    beans: State,
    timeout: i64,
    last_used: Instant,
}

pub(super) struct Current {
    owner: Option<(i64, String)>,
    timeout: i64,
    beans: State,
}

impl Default for Current {
    fn default() -> Self {
        Self {
            owner: None,
            timeout: 600_000,
            beans: Vec::new(),
        }
    }
}

impl Conversations {
    pub(super) fn expire(&mut self) -> State {
        let mut retired = Vec::new();
        self.entries.retain(|_, value| {
            if let Some(idle) = value
                && idle.last_used.elapsed().as_millis() > idle.timeout.max(0) as u128
            {
                retired.append(&mut idle.beans);
                return false;
            }
            true
        });
        retired
    }

    pub(super) fn drain(&mut self) -> State {
        self.entries
            .drain()
            .filter_map(|(_, s)| s)
            .flat_map(|s| s.beans)
            .collect()
    }

    fn reserve(&mut self, requested: Option<String>) -> Option<String> {
        let id = if let Some(id) = requested {
            if self.entries.contains_key(&id) {
                return None;
            }
            id
        } else {
            loop {
                self.next = self.next.wrapping_add(1);
                let id = self.next.to_string();
                if !self.entries.contains_key(&id) {
                    break id;
                }
            }
        };
        self.entries.insert(id.clone(), None);
        Some(id)
    }
}

fn status(mut caller: Caller<'_, Host>) -> wasmtime::Result<i32> {
    let Some(exchange) = caller.data().exchange.as_ref() else {
        return Ok(op::INACTIVE);
    };
    if exchange.session.conversation_closed {
        return Ok(op::INACTIVE);
    }
    if exchange.session.conversation.is_some() {
        return Ok(op::ACTIVE);
    }
    let token = exchange.token;
    let requested = super::super::parameters::conversation_id(&mut caller, token)?;
    Ok(acquire(caller.data_mut(), requested))
}

fn acquire(host: &mut Host, requested: Option<String>) -> i32 {
    let Some(exchange) = host.exchange.as_mut() else {
        return op::INACTIVE;
    };
    if exchange.session.conversation.is_some() {
        return op::ACTIVE;
    }
    // A failed restore leaves a fresh transient context for exception handling.
    let current = exchange.session.conversation.insert(Current::default());
    let Some(id) = requested else {
        return op::ACTIVE;
    };
    let Some(handle) = exchange.session.handle else {
        return op::MISSING;
    };
    let Some(session) = host
        .sessions
        .entries
        .get_mut(&handle)
        .filter(|s| !s.invalidating)
    else {
        return op::MISSING;
    };
    let Some(entry) = session.conversations.entries.get_mut(&id) else {
        return op::MISSING;
    };
    let Some(idle) = entry.take() else {
        return op::BUSY;
    };
    current.owner = Some((handle, id));
    current.beans = idle.beans;
    current.timeout = idle.timeout;
    op::ACTIVE
}

fn begin(
    mut caller: Caller<'_, Host>,
    handle: i64,
    id: Option<GuestArray>,
) -> wasmtime::Result<i32> {
    let id = id.map(|value| string(&mut caller, &value)).transpose()?;
    let host = caller.data_mut();
    let Some(exchange) = host.exchange.as_mut() else {
        return Ok(0);
    };
    let Some(current) = exchange.session.conversation.as_mut() else {
        return Ok(0);
    };
    if current.owner.is_some() || exchange.session.handle != Some(handle) {
        return Ok(0);
    }
    let Some(session) = host
        .sessions
        .entries
        .get_mut(&handle)
        .filter(|s| !s.invalidating)
    else {
        return Ok(0);
    };
    let Some(id) = session.conversations.reserve(id) else {
        // A duplicate ID is an invalid argument, distinct from a second begin.
        return Ok(-1);
    };
    current.owner = Some((handle, id));
    Ok(1)
}

fn state(mut caller: Caller<'_, Host>, op: i32, value: i64) -> i64 {
    let host = caller.data_mut();
    let Some(current) = host
        .exchange
        .as_mut()
        .and_then(|x| x.session.conversation.as_mut())
    else {
        return 0;
    };
    match op {
        op::TRANSIENT => i64::from(current.owner.is_none()),
        op::TIMEOUT => current.timeout,
        op::SET_TIMEOUT => {
            current.timeout = value;
            0
        }
        op::END => {
            let Some((handle, id)) = current.owner.take() else {
                return 0;
            };
            if let Some(session) = host.sessions.entries.get_mut(&handle) {
                session.conversations.entries.remove(&id);
            }
            1
        }
        _ => 0,
    }
}
fn id(mut caller: Caller<'_, Host>, template: GuestArray) -> wasmtime::Result<Option<GuestArray>> {
    let id = caller
        .data()
        .exchange
        .as_ref()
        .and_then(|x| x.session.conversation.as_ref())
        .and_then(|c| c.owner.as_ref())
        .map(|(_, id)| id.clone());
    id.map(|id| char_array(&mut caller, &template, id.encode_utf16()))
        .transpose()
}

type Guest = Option<Rooted<EqRef>>;
fn bean(mut caller: Caller<'_, Host>, slot: i32, instance: Guest) -> wasmtime::Result<Guest> {
    let root = instance
        .map(|v| v.to_owned_rooted(&mut caller))
        .transpose()?;
    let Some(current) = caller
        .data_mut()
        .exchange
        .as_mut()
        .and_then(|x| x.session.conversation.as_mut())
    else {
        return Ok(None);
    };
    if let Some(root) = root {
        current.beans.push((slot, root));
        return Ok(None);
    }
    let found = super::super::request_beans::lookup(&mut current.beans, slot);
    Ok(found.map(|root| root.to_rooted(&mut caller)))
}

pub(super) fn link(linker: &mut Linker<Host>) -> wasmtime::Result<()> {
    linker.func_wrap(
        abi::MODULE,
        Import::ServletConversationStatus.name(),
        status,
    )?;
    linker.func_wrap(abi::MODULE, Import::ServletConversationBegin.name(), begin)?;
    linker.func_wrap(abi::MODULE, Import::ServletConversationState.name(), state)?;
    linker.func_wrap(abi::MODULE, Import::ServletConversationId.name(), id)?;
    linker.func_wrap(abi::MODULE, Import::ServletConversationBean.name(), bean)?;
    Ok(())
}

impl Deployment {
    pub(in crate::runtime_cli::binary_servlet) fn finish_conversation(&mut self) {
        let host = self.store.data_mut();
        let Some(exchange) = host.exchange.as_mut() else {
            return;
        };
        let session = &mut exchange.session;
        session.conversation_closed = true;
        let mut retired = std::mem::take(&mut session.expired_conversations);
        if let Some(current) = session.conversation.take() {
            if let Some((handle, id)) = current.owner
                && let Some(owner) = host
                    .sessions
                    .entries
                    .get_mut(&handle)
                    .filter(|s| !s.invalidating)
                && let Some(entry) = owner.conversations.entries.get_mut(&id)
            {
                *entry = Some(Idle {
                    beans: current.beans,
                    timeout: current.timeout,
                    last_used: Instant::now(),
                });
            } else {
                retired.extend(current.beans);
            }
        }
        let Some(release) = self.release_request_bean.clone() else {
            return;
        };
        for (slot, root) in retired.into_iter().rev() {
            let mut scope = RootScope::new(&mut self.store);
            let value = root.to_rooted(&mut scope);
            if let Err(error) = release.call(&mut scope, (Some(value), slot)) {
                discard_exception(&mut scope, &error);
                eprintln!("error destroying conversation bean: {error:#}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reservations_exclude_other_requests_and_expiry_only_removes_idle_entries() {
        let mut conversations = Conversations::default();
        let explicit = conversations.reserve(Some("1".into())).unwrap();
        let generated = conversations.reserve(None).unwrap();
        assert_ne!(explicit, generated);
        assert!(conversations.reserve(Some(explicit.clone())).is_none());

        let now = Instant::now();
        for (id, timeout) in [("old", 50), ("current", 60_000)] {
            conversations.entries.insert(
                id.into(),
                Some(Idle {
                    beans: Vec::new(),
                    timeout,
                    last_used: now - Duration::from_secs(1),
                }),
            );
        }
        conversations.expire();
        assert!(!conversations.entries.contains_key("old"));
        assert!(conversations.entries.contains_key("current"));
        assert!(conversations.entries[&explicit].is_none());
        assert!(conversations.entries[&generated].is_none());
        assert!(conversations.reserve(Some("old".into())).is_some());
        conversations.drain();
        assert!(conversations.entries.is_empty());
    }
}
