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
            BeanScope::Session | BeanScope::Request => {
                let slot = i32::try_from(linker.contextual_callbacks.len())?;
                // Session scope still requires a real HTTP exchange.
                let thread = if scope == BeanScope::Request {
                    crate::wasm::bytecode::cdi::control::thread(linker).to_vec()
                } else {
                    Vec::new()
                };
                let mut guard = thread.clone();
                if scope == BeanScope::Request {
                    guard.extend([
                        W::RefNull(NULL_REF),
                        W::I32Const(0),
                        W::Call(linker.import(Import::ServletRequestControl)),
                    ]);
                } else {
                    guard.push(W::Call(linker.import(Import::ServletRequestActive)));
                }
                guard.extend([W::I32Eqz, W::If(BlockType::Empty)]);
                guard.extend(exceptions::throw_new(
                    linker.exception(Builtin::ContextNotActiveException),
                ));
                guard.push(W::End);
                let session =
                    (scope == BeanScope::Session).then(|| (linker.bean_session(), handle));
                let access = linker.import(if session.is_some() {
                    Import::ServletSessionBean
                } else {
                    Import::ServletContextualRequestBean
                });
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
        linker: &mut Linker<R>,
        code: &mut Vec<W<'static>>,
    ) {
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
    }
}
