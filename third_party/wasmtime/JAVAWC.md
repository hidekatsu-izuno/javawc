# Wasmtime dependency for javawc

This directory is based on the published `wasmtime` 51.0.2 crate. The upstream
revision is `64d947f7a7e9d4f7e57514242653738f63d19dce`. The published archive has
SHA-256 `165b619af78c258e1b1b33c3699ec415d04ca6ef99de1c917b624cb67192b21b`.
The upstream license is in [LICENSE](LICENSE).

The javawc changes expose `StoreContext::gc_heap_capacity()`,
`StoreContext::gc_heap_available_bytes()`, and
`StoreContext::gc_heap_maximum_bytes()` for the Java runtime. The copying
collector reports the distance from its allocation cursor to the end of the
active space. The other collectors report their free blocks or remaining
bump allocation space. The maximum comes from the GC backing memory type.
The host can read these values without allocating or requesting collection.
The copying collector also backs
`StoreContextMut::gc_register_finalizer` and
`StoreContextMut::gc_take_pending_finalizer`. It discovers registrations
after tracing ordinary roots and traces the newly pending objects before
reclaiming the old space. Pending objects remain roots across collections.
The store delivers each object with its registration token. A weak record
of delivery prevents registration again after resurrection.
Other collectors reject finalizer registration.

`WeakGcRef` is a store-bound weak handle. After tracing ordinary roots, the
copying collector updates weak handles to point to forwarded objects and
clears handles to unreachable objects. This precedes discovery of new
finalizable objects so that finalization cannot restore a cleared handle.
Upgrading a live handle makes an ordinary scope-bound root. Other collectors
reject weak handle registration.
The weak-collection generation exposed through `StoreContext` lets the
archive runtime skip re-scanning each reference queue until GC has processed
weak slots again.
When Wasmtime skips a collection because another thread has active Wasm
frames, the weak-reference generation, collection count and accumulated
collection time stay unchanged.

The `ArrayRef::copy_*_range_to_slice` and `copy_*_range_from_slice` methods
transfer i8, i16, i32, i64, f32 and f64 arrays by element index. They check
the exact storage type, bounds and write permission before accessing the
range under a no-GC guard. Numeric values use little-endian encoding,
including the original NaN payloads. No guest pointer leaves the copy.

## Native build dependencies

JavaWC builds this crate and the sibling [fiber crate](../wasmtime-internal-fiber)
without a C compiler or external assembler. On ELF hosts, Rust's `global_asm!`
declares the same weak libunwind references as upstream's C helper. This keeps
static linking and the distinction between libgcc and libunwind intact. macOS
still resolves the optional section APIs from the image providing
`__register_frame`. Native unwind information remains enabled.

The optional `debug-builtins` entry points use versioned Rust exports.
JavaWC leaves this feature off. Windows executables enabling it separately
may need linker export directives for native debuggers.

The fiber crate comes from `wasmtime-internal-fiber` 51.0.2 at the same upstream
revision (crate SHA-256 `98e4b3044447d281eee7c7525622b8ab0c8ca5e26dcd412238c3c3c5811ba782`).
It retains upstream's stack switching. On Windows, inline Rust assembly reads
`NT_TIB.FiberData` using the SDK's architecture-specific thread pointer.
The build script still detects AddressSanitizer.
