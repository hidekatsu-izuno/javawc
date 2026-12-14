# Wasmtime dependency for javawc

This directory contains the published `wasmtime` 51.0.1 crate. The upstream
revision is `af889753ac9218cb98eb0ed3ffd5e26ee8650c3e`. The published archive has
SHA-256 `4fe4d7f7bae504c067d5eaf3c990f706f416d9aba0c86fbd17f69aa1625514c9`.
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

The `ArrayRef::copy_*_range_to_slice` and `copy_*_range_from_slice` methods
transfer i8, i16, i32, i64, f32 and f64 arrays by element index. They check
the exact storage type, bounds and write permission before accessing the
range under a no-GC guard. Numeric values use little-endian encoding,
including the original NaN payloads. No guest pointer leaves the copy.
