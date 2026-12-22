//! Link annotations on container-managed web components before emitting Wasm.
use super::*;
use crate::java::classfile::{PRIVATE, STATIC};

#[derive(Default)]
pub(super) struct Callbacks {
    injections: Vec<Vec<W<'static>>>,
    release: Option<u32>,
    pub(super) post: Vec<u32>,
    pre: Vec<(u32, u32)>,
}

impl Callbacks {
    pub(super) fn link<R: Read + Seek>(
        class: u32,
        actual: &[crate::java::classfile::signatures::Argument],
        servlet: Option<&LifecycleMethods>,
        linker: &mut Linker<R>,
    ) -> Result<Self> {
        let mut callbacks = Self::default();
        callbacks.injections = injection::members(class, actual, linker)?;
        if !callbacks.injections.is_empty() {
            callbacks.release = Some(linker.dependents()?.release);
        }
        let interceptor = injection::is_interceptor(class, linker);
        let mut current = Some(class);
        while let Some(owner) = current {
            current = linker.classes.parent(owner);
            let Some(file) = linker.classes.file(owner) else {
                continue;
            };
            let name = linker.classes.name(owner).to_owned();
            let post_name = servlet.and_then(|methods| methods.post.get(&name));
            let pre_name = servlet.and_then(|methods| methods.pre.get(&name));
            let mut post = None;
            let mut pre = None;
            for method in &file.methods {
                // Interceptor callbacks run on the target's lifecycle chain.
                // Weld also skips zero-argument lifecycle annotations when
                // creating and destroying the interceptor instance itself.
                if interceptor
                    && method
                        .descriptor
                        .starts_with("(Ljakarta/interceptor/InvocationContext;)")
                {
                    continue;
                }
                let annotations = if servlet.is_some() {
                    file.runtime_member_annotations(&method.name, &method.descriptor, false)?
                } else {
                    linker.bean_discovery.member_annotations(
                        class,
                        &file,
                        &method.name,
                        &method.descriptor,
                    )?
                };
                for (configured, descriptor, slot) in [
                    (post_name, "Ljakarta/annotation/PostConstruct;", &mut post),
                    (pre_name, "Ljakarta/annotation/PreDestroy;", &mut pre),
                ] {
                    // A descriptor overrides annotations only in its declaring class and phase.
                    let selected = match configured {
                        Some(callback) => callback == &method.name,
                        None => {
                            !interceptor && annotations.iter().any(|a| a.descriptor == descriptor)
                        }
                    };
                    if !selected {
                        continue;
                    }
                    // CDI 4.1 §4.2: even an unannotated override suppresses
                    // the inherited callback. Private methods remain distinct.
                    if servlet.is_none()
                        && injection::overridden(
                            class,
                            owner,
                            &method.name,
                            &method.descriptor,
                            method.access,
                            linker,
                        )
                    {
                        continue;
                    }
                    ensure!(slot.is_none(), "duplicate {descriptor} callback in {name}");
                    ensure!(
                        method.access & STATIC == 0
                            && method.descriptor == "()V"
                            && method.exceptions.is_empty(),
                        "invalid lifecycle callback {name}.{}{} (expected instance void method without parameters or throws)",
                        method.name,
                        method.descriptor
                    );
                    let target = MethodRef {
                        class: name.clone(),
                        name: method.name.clone(),
                        descriptor: method.descriptor.clone(),
                    };
                    *slot = Some(if method.access & PRIVATE != 0 {
                        linker.special_call(owner, &target, false)?.0
                    } else {
                        linker.virtual_call(owner, &target, false)?.0
                    });
                }
            }
            for (configured, selected) in [(post_name, post), (pre_name, pre)] {
                if let Some(method) = configured {
                    ensure!(
                        selected.is_some(),
                        "missing lifecycle callback {name}.{method}()V"
                    );
                }
            }
            callbacks.post.extend(post);
            // Tomcat caches lifecycle metadata per declaring class when it
            // manages an instance. A supplied servlet skips that step, but
            // may inherit callbacks already cached for a managed superclass.
            if let Some(method) = pre {
                let flag = if let Some(&flag) = linker.servlet_lifecycle_flags.get(&owner) {
                    flag
                } else {
                    let flag = linker.global(Value::Int);
                    linker.servlet_lifecycle_flags.insert(owner, flag);
                    flag
                };
                callbacks.pre.push((method, flag));
            }
        }
        // Tomcat's DefaultInstanceManager visits superclasses first in both phases.
        callbacks.post.reverse();
        callbacks.pre.reverse();
        Ok(callbacks)
    }

    pub(super) fn post_construct(&self, local: u32) -> impl Iterator<Item = W<'static>> {
        self.post_construct_for(local, local)
    }

    pub(super) fn post_construct_for(
        &self,
        local: u32,
        owner: u32,
    ) -> impl Iterator<Item = W<'static>> {
        self.injections
            .iter()
            .flat_map(move |ops| {
                std::iter::once(W::LocalGet(local)).chain(injection::bind_owner(ops, owner))
            })
            .chain(
                self.pre
                    .iter()
                    .flat_map(|&(_, flag)| [W::I32Const(1), W::GlobalSet(flag)])
                    .chain(
                        self.post
                            .iter()
                            .flat_map(move |&f| [W::LocalGet(local), W::Call(f)]),
                    ),
            )
    }
    pub(super) fn destruction_methods(&self) -> Vec<u32> {
        self.pre.iter().map(|&(method, _)| method).collect()
    }
    pub(super) fn has_pre_destroy(&self) -> bool {
        self.release.is_some() || !self.pre.is_empty()
    }
    pub(super) fn pre_destroy(&self, local: u32) -> impl Iterator<Item = W<'static>> {
        self.pre
            .iter()
            .flat_map(move |&(f, flag)| {
                [
                    W::GlobalGet(flag),
                    W::If(BlockType::Empty),
                    W::LocalGet(local),
                    W::Call(f),
                    W::End,
                ]
            })
            .chain(
                self.release
                    .into_iter()
                    .flat_map(move |release| [W::LocalGet(local), W::Call(release)]),
            )
    }
}
