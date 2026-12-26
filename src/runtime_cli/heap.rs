//! Access to the Wasmtime GC heap belonging to the calling store.

use wasmtime::{AsContext, Caller};

use super::http_host::HostState;

pub(super) const CORE_MODULE: &str = "unjw:runtime/gc";
pub(super) const COMPONENT_INTERFACE: &str = "unjw:runtime/gc@0.1.0";
pub(super) const COMPONENT_INTERFACE_WITH_MEMORY_LIMITS: &str = "unjw:runtime/gc@0.2.0";

pub(super) fn capacity(store: impl AsContext) -> i64 {
    i64::try_from(store.as_context().gc_heap_capacity()).unwrap_or(i64::MAX)
}

pub(super) fn free_memory(store: impl AsContext) -> i64 {
    i64::try_from(store.as_context().gc_heap_available_bytes()).unwrap_or(i64::MAX)
}

pub(super) fn max_memory(store: impl AsContext) -> i64 {
    i64::try_from(store.as_context().gc_heap_maximum_bytes()).unwrap_or(i64::MAX)
}

pub(super) fn link_core<T: 'static>(linker: &mut wasmtime::Linker<T>) -> wasmtime::Result<()> {
    linker.func_wrap(CORE_MODULE, "total-memory", |caller: Caller<'_, T>| {
        capacity(caller)
    })?;
    linker.func_wrap(CORE_MODULE, "free-memory", |caller: Caller<'_, T>| {
        free_memory(caller)
    })?;
    linker.func_wrap(CORE_MODULE, "max-memory", |caller: Caller<'_, T>| {
        max_memory(caller)
    })?;
    linker.func_wrap(CORE_MODULE, "collect", |mut caller: Caller<'_, T>| {
        caller.gc(None)
    })?;
    Ok(())
}

pub(super) fn link(linker: &mut wasmtime::component::Linker<HostState>) -> wasmtime::Result<()> {
    for name in [COMPONENT_INTERFACE, COMPONENT_INTERFACE_WITH_MEMORY_LIMITS] {
        let mut interface = linker.instance(name)?;
        interface.func_wrap("total-memory", |store, ()| Ok((capacity(store),)))?;
        if name == COMPONENT_INTERFACE_WITH_MEMORY_LIMITS {
            interface.func_wrap("free-memory", |store, ()| Ok((free_memory(store),)))?;
            interface.func_wrap("max-memory", |store, ()| Ok((max_memory(store),)))?;
        }
        interface.func_wrap_async("collect", |mut store, ()| {
            Box::new(async move { store.gc_async(None).await })
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{
        future::Future,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        task::{Context, Waker},
    };

    use wasmtime::{
        AsContext, AsContextMut, Caller, ExternRef, FieldType, Func, Instance, Module, Mutability,
        RootScope, Store, StructRef, StructRefPre, StructType, Val, ValType, WeakGcRef,
    };

    #[test]
    fn skipped_collection_preserves_heap_statistics() {
        let engine = super::super::engine(false).unwrap();
        let mut store = Store::new(&engine, ());
        ExternRef::new(&mut store, 42).unwrap();
        let wasm = wat::parse_str(
            r#"(module
                (import "host" "collect" (func $collect))
                (func (export "run") call $collect))"#,
        )
        .unwrap();
        let module = Module::new(&engine, wasm).unwrap();
        let collect = Func::wrap(&mut store, |mut caller: Caller<'_, ()>| {
            // The calling thread still owns the active Wasm frames.
            std::thread::scope(|scope| scope.spawn(move || caller.gc(None)).join().unwrap())
        });
        let instance = Instance::new(&mut store, &module, &[collect.into()]).unwrap();
        let run = instance.get_typed_func::<(), ()>(&mut store, "run").unwrap();
        let before = store.as_context();
        let count = before.gc_collection_count();
        let time = before.gc_collection_time();
        let epoch = before.gc_weak_collection_epoch();
        run.call(&mut store, ()).unwrap();
        assert_eq!(store.as_context().gc_collection_count(), count);
        assert_eq!(store.as_context().gc_collection_time(), time);
        assert_eq!(store.as_context().gc_weak_collection_epoch(), epoch);

        store.gc(None).unwrap();
        assert_eq!(store.as_context().gc_collection_count(), count + 1);
        assert_eq!(store.as_context().gc_weak_collection_epoch(), epoch + 1);
    }

    #[test]
    fn traces_finalizable_cycles_until_delivery() {
        struct Witness(Arc<AtomicBool>);
        impl Drop for Witness {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Relaxed);
            }
        }

        let engine = super::super::engine(false).unwrap();
        let mut store = Store::new(&engine, ());
        let ty = StructType::new(
            &engine,
            [
                FieldType::new(Mutability::Var, ValType::ANYREF.into()),
                FieldType::new(Mutability::Const, ValType::EXTERNREF.into()),
            ],
        )
        .unwrap();
        let released = Arc::new(AtomicBool::new(false));
        let weak;
        {
            let mut scope = RootScope::new(&mut store);
            let witness = ExternRef::new(&mut scope, Witness(Arc::clone(&released))).unwrap();
            let allocator = StructRefPre::new(&mut scope, ty);
            let child = StructRef::new(
                &mut scope,
                &allocator,
                &[Val::AnyRef(None), Val::ExternRef(Some(witness.into()))],
            )
            .unwrap();
            let parent = StructRef::new(
                &mut scope,
                &allocator,
                &[Val::AnyRef(Some(child.to_anyref().into())), Val::ExternRef(None)],
            )
            .unwrap();
            child
                .set_field(&mut scope, 0, Val::AnyRef(Some(parent.to_anyref().into())))
                .unwrap();
            weak = WeakGcRef::new(&mut scope, parent.to_anyref()).unwrap();
            assert!(
                scope
                    .as_context_mut()
                    .gc_register_finalizer(parent.to_anyref(), 42)
                    .unwrap()
            );
        }
        {
            let mut gc = Box::pin(store.gc_async(None));
            let mut context = Context::from_waker(Waker::noop());
            // Cancel after discovery, while the finalizable graph still needs tracing.
            assert!(gc.as_mut().poll(&mut context).is_pending());
            assert!(gc.as_mut().poll(&mut context).is_pending());
        }
        assert!(!released.load(Ordering::Relaxed));
        for _ in 0..2 {
            store.gc(None).unwrap();
            assert!(!released.load(Ordering::Relaxed));
            assert!(weak.is_cleared());
        }
        {
            let mut scope = RootScope::new(&mut store);
            let (_, token) = scope.as_context_mut().gc_take_pending_finalizer().unwrap();
            assert_eq!(token, 42);
            assert!(weak.upgrade(&mut scope).unwrap().is_none());
            scope.as_context_mut().gc(None).unwrap();
            assert!(!released.load(Ordering::Relaxed));
        }
        store.gc(None).unwrap();
        assert!(released.load(Ordering::Relaxed));
        assert!(store.as_context_mut().gc_take_pending_finalizer().is_none());
    }
}
