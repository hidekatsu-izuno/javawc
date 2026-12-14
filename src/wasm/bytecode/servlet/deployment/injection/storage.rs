//! Storage shared by managed beans and producer results. Slot numbers are
//! allocated after linking dependencies, before emitting the factory body.
use super::*;

pub(super) enum Storage {
    Dependent,
    Global {
        index: u32,
        local: u32,
    },
    Context {
        slot: i32,
        access: u32,
        local: u32,
        session: Option<(u32, u32)>,
        thread: Vec<W<'static>>,
        guard: Vec<W<'static>>,
    },
}

impl Storage {
    pub(super) fn new<R: Read + Seek>(
        scope: BeanScope,
        class: u32,
        local: u32,
        handle: u32,
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        Ok(match scope {
            BeanScope::Dependent => Self::Dependent,
            BeanScope::Application | BeanScope::Singleton => Self::Global {
                index: linker.global(Value::Ref(class)),
                local,
            },
            BeanScope::Session | BeanScope::Request | BeanScope::Conversation => {
                let slot = i32::try_from(linker.contextual_callbacks.len())?;
                // Manually activated requests are identified by their Java thread.
                let thread = if scope == BeanScope::Request {
                    crate::wasm::bytecode::cdi::control::thread(linker).to_vec()
                } else {
                    Vec::new()
                };
                let mut guard = thread.clone();
                let access = if scope == BeanScope::Conversation {
                    // A transient conversation must not create an HTTP session.
                    crate::wasm::bytecode::cdi::conversation::guard(linker, &mut guard);
                    Import::ServletConversationBean
                } else {
                    let access = if scope == BeanScope::Request {
                        guard.extend([
                            W::RefNull(NULL_REF),
                            W::I32Const(0),
                            W::Call(linker.import(Import::ServletRequestControl)),
                        ]);
                        Import::ServletContextualRequestBean
                    } else {
                        guard.push(W::Call(linker.import(Import::ServletRequestActive)));
                        Import::ServletSessionBean
                    };
                    guard.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                    guard.extend(exceptions::throw_new(
                        linker.exception(Builtin::ContextNotActiveException),
                    ));
                    guard.push(W::End);
                    access
                };
                let session =
                    (scope == BeanScope::Session).then(|| (linker.bean_session(), handle));
                let access = linker.import(access);
                Self::Context {
                    slot,
                    access,
                    local,
                    session,
                    thread,
                    guard,
                }
            }
        })
    }

    pub(super) fn lookup(&self, code: &mut Vec<W<'static>>, unwrap: &[W<'static>]) {
        let mut prefix = Vec::new();
        let get = match self {
            Self::Dependent => return,
            Self::Global { index, .. } => {
                prefix.push(W::GlobalGet(*index));
                W::GlobalGet(*index)
            }
            Self::Context {
                slot,
                access,
                local,
                session,
                thread,
                guard,
            } => {
                prefix.extend_from_slice(guard);
                prefix.extend_from_slice(thread);
                if let Some((get, handle)) = session {
                    prefix.extend([W::Call(*get), W::LocalTee(*handle)]);
                }
                prefix.extend([
                    W::I32Const(*slot),
                    W::RefNull(NULL_REF),
                    W::Call(*access),
                    W::LocalTee(*local),
                ]);
                W::LocalGet(*local)
            }
        };
        prefix.extend([W::RefIsNull, W::I32Eqz, W::If(BlockType::Empty), get]);
        prefix.extend_from_slice(unwrap);
        prefix.extend([W::Return, W::End]);
        code.splice(..0, prefix);
    }

    pub(super) fn publish<R: Read + Seek>(
        self,
        callbacks: Vec<u32>,
        proxy: Option<u32>,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        if let Some(proxy) = proxy {
            let release = linker.dependents()?.release;
            self.destroy(proxy, &callbacks, release, &mut linker.client_destruction);
        }
        match self {
            Self::Dependent => {}
            Self::Global { index, local } => {
                code.extend([W::LocalGet(local), W::GlobalSet(index)]);
                linker.servlet_singletons.push((index, callbacks));
            }
            Self::Context {
                slot,
                access,
                local,
                session,
                thread,
                ..
            } => {
                code.extend(thread);
                if let Some((_, handle)) = session {
                    code.push(W::LocalGet(handle));
                }
                code.extend([
                    W::I32Const(slot),
                    W::LocalGet(local),
                    W::Call(access),
                    W::Drop,
                ]);
                debug_assert_eq!(slot as usize, linker.contextual_callbacks.len());
                linker.contextual_callbacks.push(callbacks);
            }
        }
        Ok(())
    }

    // One branch per normal-scoped bean, keyed by the canonical client proxy.
    // Detach before running callbacks so reentrant lookups see a fresh instance.
    fn destroy(&self, proxy: u32, callbacks: &[u32], release: u32, code: &mut Vec<W<'static>>) {
        code.extend([
            W::LocalGet(0),
            W::GlobalGet(proxy),
            W::RefEq,
            W::If(BlockType::Empty),
        ]);
        match self {
            Self::Dependent => unreachable!(),
            Self::Global { index, .. } => code.extend([
                W::GlobalGet(*index),
                W::RefNull(NULL_REF),
                W::GlobalSet(*index),
            ]),
            Self::Context {
                guard,
                thread,
                session,
                slot,
                access,
                ..
            } => {
                code.extend_from_slice(guard);
                code.extend_from_slice(thread);
                if let Some((get, _)) = session {
                    code.push(W::Call(*get));
                }
                // Negative slots request an atomic take from the host context.
                code.extend([W::I32Const(!*slot), W::RefNull(NULL_REF), W::Call(*access)]);
            }
        }
        code.extend([
            W::LocalTee(1),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
        ]);
        for &method in callbacks.iter().chain(std::iter::once(&release)) {
            remember_failure_at([W::LocalGet(1), W::Call(method)], 2, 3, code);
        }
        code.extend([
            W::LocalGet(2),
            W::RefIsNull,
            W::If(BlockType::Empty),
            W::Return,
            W::End,
            W::LocalGet(2),
            W::Throw(TAG),
            W::End,
        ]);
    }
}
