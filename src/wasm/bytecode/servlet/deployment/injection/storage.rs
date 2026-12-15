//! Storage shared by managed beans and producer results. Slot numbers are
//! allocated after linking dependencies, before emitting the factory body.
use super::*;
pub(in crate::wasm::bytecode) mod custom;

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
        bean: &Bean,
        unwrap: &[W<'static>],
        callbacks: Vec<u32>,
        proxy: Option<u32>,
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) -> Result<()> {
        if !matches!(self, Self::Dependent) {
            let release = linker.dependents()?.release;
            if let Some(proxy) = proxy {
                let code = &mut linker.client_destruction;
                code.extend([
                    W::LocalGet(0),
                    W::GlobalGet(proxy),
                    W::RefEq,
                    W::If(BlockType::Empty),
                ]);
                self.destroy(&callbacks, release, 1, code);
                code.extend([W::Return, W::End]);
            }
            let id = linker.context_id(bean);
            let factory = linker.context_factory(bean);
            let code = &mut linker.context_operations;
            code.extend([
                W::LocalGet(0),
                W::I32Const(id),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::LocalGet(1),
                W::I32Eqz,
                W::If(BlockType::Empty),
            ]);
            // Peek at the existing instance without invoking its factory.
            self.read(false, code);
            code.extend([
                W::LocalTee(2),
                W::RefIsNull,
                W::If(BlockType::Empty),
                W::RefNull(NULL_REF),
                W::Return,
                W::End,
                W::LocalGet(2),
            ]);
            code.extend_from_slice(unwrap);
            code.extend([
                W::Return,
                W::End,
                W::LocalGet(1),
                W::I32Const(1),
                W::I32Eq,
                W::If(BlockType::Empty),
                W::RefNull(NULL_REF),
                W::RefNull(NULL_REF),
                W::Call(factory),
                W::Return,
                W::End,
            ]);
            self.destroy(&callbacks, release, 2, code);
            code.extend([W::RefNull(NULL_REF), W::Return, W::End]);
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

    fn read(&self, take: bool, code: &mut Vec<W<'static>>) {
        match self {
            Self::Dependent => unreachable!(),
            Self::Global { index, .. } => {
                code.push(W::GlobalGet(*index));
                if take {
                    code.extend([W::RefNull(NULL_REF), W::GlobalSet(*index)]);
                }
            }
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
                code.extend([
                    W::I32Const(if take { !*slot } else { *slot }),
                    W::RefNull(NULL_REF),
                    W::Call(*access),
                ]);
            }
        }
    }

    // Detach before running callbacks so reentrant lookups see a fresh instance.
    fn destroy(&self, callbacks: &[u32], release: u32, instance: u32, code: &mut Vec<W<'static>>) {
        self.read(true, code);
        let failure = instance + 1;
        code.extend([
            W::LocalTee(instance),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
        ]);
        for &method in callbacks.iter().chain(std::iter::once(&release)) {
            remember_failure_at(
                [W::LocalGet(instance), W::Call(method)],
                failure,
                failure + 1,
                code,
            );
        }
        code.extend([
            W::LocalGet(failure),
            W::RefIsNull,
            W::I32Eqz,
            W::If(BlockType::Empty),
            W::LocalGet(failure),
            W::Throw(TAG),
            W::End,
            W::End,
        ]);
    }
}
