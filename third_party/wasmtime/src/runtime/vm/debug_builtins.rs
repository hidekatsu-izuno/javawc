#![doc(hidden)]

use crate::runtime::vm::{Instance, VMContext};
use core::ptr::NonNull;
use wasmtime_environ::{EntityRef, MemoryIndex};
use wasmtime_versioned_export_macros::versioned_export;

static mut VMCTX_AND_MEMORY: (NonNull<VMContext>, usize) = (NonNull::dangling(), 0);

#[versioned_export]
pub unsafe extern "C" fn wasmtime_resolve_vmctx_memory_ptr(p: *const u32) -> *const u8 {
    unsafe {
        let ptr = core::ptr::read(p);
        assert!(
            VMCTX_AND_MEMORY.0 != NonNull::dangling(),
            "must call `__vmctx->set()` before resolving Wasm pointers"
        );
        Instance::enter_host_from_wasm(VMCTX_AND_MEMORY.0, |store, instance| {
            let handle = store.instance_mut(instance);
            assert!(
                VMCTX_AND_MEMORY.1 < handle.env_module().memories.len(),
                "memory index for debugger is out of bounds"
            );
            let index = MemoryIndex::new(VMCTX_AND_MEMORY.1);
            let mem = handle.get_memory(index);
            mem.base.as_ptr().add(ptr as usize)
        })
    }
}

#[versioned_export]
pub unsafe extern "C" fn wasmtime_set_vmctx_memory(vmctx_ptr: *mut VMContext) {
    unsafe {
        // TODO multi-memory
        VMCTX_AND_MEMORY = (NonNull::new(vmctx_ptr).unwrap(), 0);
    }
}

// Keep the versioned entry points referenced by native DWARF alive.
pub fn init() {
    core::hint::black_box(wasmtime_resolve_vmctx_memory_ptr as *const ());
    core::hint::black_box(wasmtime_set_vmctx_memory as *const ());
}
