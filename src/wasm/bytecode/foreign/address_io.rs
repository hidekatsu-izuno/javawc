//! AddressLayout accesses store 64-bit guest addresses. Native pointer values
//! are never passed to the host or interpreted as host memory.
use super::*;

const SEGMENT: Builtin = Builtin::Foreign(Segment);
const STORAGE: Builtin = Builtin::Foreign(Heap);
pub(super) const GET: &str =
    "(Ljava/lang/foreign/AddressLayout;J)Ljava/lang/foreign/MemorySegment;";
const SET: &str = "(Ljava/lang/foreign/AddressLayout;JLjava/lang/foreign/MemorySegment;)V";
const GET_LONG: &str = "(Ljava/lang/foreign/ValueLayout$OfLong;J)J";
const SET_LONG: &str = "(Ljava/lang/foreign/ValueLayout$OfLong;JJ)V";
const ALLOCATE_FROM: &str = "(Ljava/lang/foreign/AddressLayout;Ljava/lang/foreign/MemorySegment;)Ljava/lang/foreign/MemorySegment;";

#[derive(Clone, Copy)]
pub(in crate::wasm::bytecode) enum Op {
    Abstract,
    Get(bool),
    Set(bool),
    Allocate,
}

impl Op {
    runtime_methods! {
        [pub(super) fn] class, name, descriptor => Self;
        (Segment, "get" | "getAtIndex", GET) => Self::Abstract,
        (Segment, "set" | "setAtIndex", SET) => Self::Abstract,
        (Heap, "get" | "getAtIndex", GET) => Self::Get(name == "getAtIndex"),
        (Heap, "set" | "setAtIndex", SET) => Self::Set(name == "setAtIndex"),
        (Allocator | ArenaImpl | SliceAllocator | Heap, "allocateFrom", ALLOCATE_FROM) => Self::Allocate,
    }

    pub(super) fn access(self) -> u16 {
        match self {
            Self::Abstract => PUBLIC | ABSTRACT,
            _ => PUBLIC,
        }
    }

    pub(super) fn emit<R: Read + Seek>(
        self,
        class: u32,
        l: &mut Linker<R>,
        c: &mut Vec<W<'static>>,
    ) -> Result<Vec<ValType>> {
        match self {
            Self::Abstract => c.push(W::Unreachable),
            Self::Allocate => {
                nonnull(2, l, c);
                nonnull(1, l, c);
                let size = virtual_call(Builtin::Foreign(Layout), "byteSize", "()J", l)?;
                let align = virtual_call(Builtin::Foreign(Layout), "byteAlignment", "()J", l)?;
                let allocate = virtual_call(
                    Builtin::Foreign(Allocator),
                    "allocate",
                    "(JJ)Ljava/lang/foreign/MemorySegment;",
                    l,
                )?;
                c.extend([
                    W::LocalGet(0),
                    W::LocalGet(1),
                    W::Call(size),
                    W::LocalGet(1),
                    W::Call(align),
                    W::Call(allocate),
                    W::LocalSet(3),
                ]);
                nonnull(3, l, c);
                c.extend([
                    W::LocalGet(3),
                    W::LocalGet(1),
                    W::I64Const(0),
                    W::LocalGet(2),
                    W::Call(virtual_call(SEGMENT, "set", SET, l)?),
                    W::LocalGet(3),
                ]);
                return Ok(vec![PAYLOAD]);
            }
            Self::Get(indexed) => {
                nonnull(1, l, c);
                let method = if indexed { "getAtIndex" } else { "get" };
                let read = virtual_call(SEGMENT, method, GET_LONG, l)?;
                let resolve = static_call(
                    class,
                    STORAGE,
                    "resolveAddress",
                    "(Ljava/lang/foreign/MemorySegment;JLjava/lang/foreign/MemoryLayout;)Ljava/lang/foreign/MemorySegment;",
                    l,
                )?;
                c.push(W::LocalGet(0));
                long_access(l, c);
                c.push(W::Call(read));
                field(
                    l.classes.load_builtin(Builtin::Foreign(AddressImpl)),
                    3,
                    1,
                    c,
                );
                c.push(W::Call(resolve));
            }
            Self::Set(indexed) => {
                nonnull(3, l, c);
                nonnull(1, l, c);
                // Only the destination is accessed. Extracting the numeric
                // address does not require the pointee's scope to be alive.
                c.extend([
                    W::LocalGet(3),
                    W::Call(virtual_call(SEGMENT, "isNative", "()Z", l)?),
                    W::I32Eqz,
                ]);
                reject(Builtin::IllegalArgumentException, l, c);
                let method = if indexed { "setAtIndex" } else { "set" };
                let write = virtual_call(SEGMENT, method, SET_LONG, l)?;
                let retain = static_call(
                    class,
                    STORAGE,
                    "retainAddress",
                    "(Ljava/lang/foreign/MemorySegment;Ljava/lang/foreign/MemorySegment;)V",
                    l,
                )?;
                long_access(l, c);
                c.extend([
                    W::LocalGet(3),
                    W::Call(virtual_call(SEGMENT, "address", "()J", l)?),
                    W::Call(write),
                    // Retain a reference only after all access checks succeeded.
                    W::LocalGet(0),
                    W::LocalGet(3),
                    W::Call(retain),
                ]);
            }
        }
        Ok(vec![])
    }
}

// Reuse the primitive long accessors for byte order, alignment, indexing,
// read-only status, bounds checks and arena lifetime enforcement.
fn long_access<R: Read + Seek>(l: &mut Linker<R>, c: &mut Vec<W<'static>>) {
    let address = l.classes.load_builtin(Builtin::Foreign(AddressImpl));
    let long = l.builtin_instance(Builtin::Foreign(Impl(Primitive::Long)));
    let value = Builtin::Foreign(Value);
    let value_class = l.classes.load_builtin(value);
    let aligned = l.object_constant(value, "JAVA_LONG").index;
    let unaligned = l.object_constant(value, "JAVA_LONG_UNALIGNED").index;

    // Reuse the long constants for native-order addresses, including named
    // and targeted layouts. Their names and targets do not affect the bits.
    c.extend([W::Call(l.initialize(value_class)), W::LocalGet(0)]);
    field(address, 1, 1, c);
    field(address, 0, 1, c);
    c.extend([W::I64Const(8), W::I64Eq]);
    field(address, 0, 1, c);
    c.extend([
        W::I64Const(1),
        W::I64Eq,
        W::I32Or,
        W::I32And,
        W::If(BlockType::Result(PAYLOAD)),
        W::GlobalGet(aligned),
        W::GlobalGet(unaligned),
    ]);
    field(address, 0, 1, c);
    c.extend([W::I64Const(8), W::I64Eq, W::TypedSelect(PAYLOAD), W::Else]);
    for index in 0..3 {
        field(address, index, 1, c);
    }
    c.extend([W::StructNew(long), W::End, W::LocalGet(2)]);
}
