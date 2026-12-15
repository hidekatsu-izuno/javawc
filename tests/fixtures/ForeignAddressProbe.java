import java.lang.foreign.AddressLayout;
import java.lang.foreign.Arena;
import java.lang.foreign.MemoryLayout;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.nio.ByteOrder;
import java.util.Arrays;
import static java.lang.foreign.MemorySegment.NULL;
import static java.lang.foreign.ValueLayout.*;

public class ForeignAddressProbe {
    private static void attempt(String label, Runnable task) {
        try {
            task.run();
            System.out.println(label + " ok");
        } catch (RuntimeException ex) {
            System.out.println(label + " " + ex.getClass().getName());
        }
    }

    private static void describe(AddressLayout layout) {
        System.out.println(layout + " " + layout.byteSize() + " " + layout.byteAlignment()
                + " " + layout.carrier().getName() + " " + layout.order()
                + " " + layout.name().orElse("-") + " " + layout.targetLayout().orElse(null));
    }

    private static void compare(AddressLayout left, Object right) {
        boolean equal = left.equals(right);
        System.out.println(equal + " " + (right != null && right.equals(left))
                + " " + (!equal || left.hashCode() == right.hashCode()));
    }

    private static void layouts() {
        describe(ADDRESS);
        describe(ADDRESS_UNALIGNED);
        compare(ADDRESS_UNALIGNED, ADDRESS.withByteAlignment(1));
        MemoryLayout target = MemoryLayout.sequenceLayout(2, JAVA_INT).withName("values");
        AddressLayout named = ADDRESS.withTargetLayout(target).withName("ptr")
                .withByteAlignment(16).withOrder(ByteOrder.BIG_ENDIAN);
        describe(named);
        describe(named.withoutName());
        describe(named.withoutTargetLayout());
        describe(named.withTargetLayout(JAVA_DOUBLE).withOrder(ByteOrder.LITTLE_ENDIAN));
        System.out.println((named.targetLayout().get() == target) + " " + (ADDRESS == ADDRESS.withoutTargetLayout())
                + " " + (ADDRESS == ADDRESS.withoutName()));
        ValueLayout value = named;
        ValueLayout copy = value.withoutName().withOrder(ByteOrder.BIG_ENDIAN)
                .withByteAlignment(16).withName("ptr");
        MemoryLayout layout = named;
        MemoryLayout other = layout.withByteAlignment(16).withoutName().withName(new String("ptr"));
        compare(named, copy);
        compare(named, other);
        compare(named, named.withoutTargetLayout());
        compare(named, named.withTargetLayout(JAVA_LONG));
        compare(ADDRESS, JAVA_LONG);
        compare(ADDRESS, null);
        attempt("null target", () -> ADDRESS.withTargetLayout(null));
        attempt("null name", () -> ADDRESS.withName(null));
        attempt("null order", () -> ADDRESS.withOrder(null));
        attempt("bad alignment", () -> ADDRESS.withByteAlignment(3));
    }

    private static void rawAddresses() {
        MemorySegment zero = MemorySegment.ofAddress(0);
        System.out.println((zero == NULL) + " " + zero.equals(NULL) + " "
                + (zero.hashCode() == NULL.hashCode()) + " " + (NULL.scope() == Arena.global().scope()));
        for (long address : new long[] {0, 1, 64, 0x0102030405060708L, -1L, Long.MIN_VALUE}) {
            MemorySegment pointer = MemorySegment.ofAddress(address);
            System.out.println(pointer.address() + " " + pointer.byteSize() + " " + pointer.isNative()
                    + " " + pointer.isReadOnly() + " " + pointer.maxByteAlignment()
                    + " " + pointer.heapBase().isEmpty() + " " + pointer.equals(MemorySegment.ofAddress(address)));
        }
        attempt("empty read", () -> NULL.get(JAVA_BYTE, 0));
        byte[] bytes = new byte[17];
        MemorySegment block = MemorySegment.ofArray(bytes);
        MemorySegment raw = MemorySegment.ofAddress(0x0102030405060708L);
        for (ByteOrder order : new ByteOrder[] {ByteOrder.BIG_ENDIAN, ByteOrder.LITTLE_ENDIAN}) {
            AddressLayout format = ADDRESS_UNALIGNED.withOrder(order);
            block.set(format, 1, raw);
            block.asSlice(1).setAtIndex(format, 1, NULL);
            System.out.println(Arrays.toString(bytes));
            System.out.println(block.get(format, 1).address() + " " + block.get(format, 1).byteSize()
                    + " " + block.asSlice(1).getAtIndex(format, 1).equals(NULL));
        }
        attempt("heap storage alignment", () -> block.get(ADDRESS, 0));
        attempt("heap pointer", () -> block.set(ADDRESS_UNALIGNED, 0, block));
        attempt("null pointer", () -> block.set(ADDRESS_UNALIGNED, 0, null));
        attempt("read only", () -> block.asReadOnly().setAtIndex(ADDRESS_UNALIGNED, 0, raw));
        attempt("bounds", () -> block.getAtIndex(ADDRESS_UNALIGNED, 2));
        attempt("negative", () -> block.set(ADDRESS_UNALIGNED, -1, NULL));
    }

    private static void nativeViews() {
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment data = arena.allocate(32, 16);
            MemorySegment target = data.asSlice(8, 8);
            target.set(JAVA_INT, 0, 1234);
            target.set(JAVA_INT, 4, 5678);
            AddressLayout pointer = ADDRESS.withTargetLayout(MemoryLayout.sequenceLayout(2, JAVA_INT));
            MemorySegment table = arena.allocate(32, 16);
            table.setAtIndex(pointer, 1, target);
            MemorySegment view = table.getAtIndex(pointer, 1);
            System.out.println((view.address() == target.address()) + " " + view.byteSize() + " "
                    + (view.scope() == target.scope()) + " " + (view.scope() == Arena.global().scope())
                    + " " + view.equals(target));
            System.out.println(Arrays.toString(view.toArray(JAVA_INT)));
            view.set(JAVA_INT, 4, 9123);
            System.out.println(data.get(JAVA_INT, 12));
            System.out.println(table.get(ADDRESS, 8).byteSize() + " " + table.get(pointer, 0).byteSize());
            MemorySegment slot = arena.allocateFrom(pointer, target);
            System.out.println(slot.byteSize() + " " + slot.get(pointer, 0).get(JAVA_INT, 4));
            slot.set(pointer, 0, MemorySegment.ofAddress(target.address()));
            System.out.println(slot.get(pointer, 0).get(JAVA_INT, 0));
            slot.set(pointer, 0, target.asReadOnly());
            System.out.println(slot.get(pointer, 0).isReadOnly());
            // The same slot is reachable through slices and direct buffer views.
            MemorySegment viaBuffer = MemorySegment.ofBuffer(table.asByteBuffer());
            System.out.println(viaBuffer.asSlice(8).get(pointer, 0).get(JAVA_INT, 4));
            MemorySegment heap = MemorySegment.ofArray(new byte[9]);
            AddressLayout packed = pointer.withByteAlignment(1).withOrder(ByteOrder.BIG_ENDIAN);
            heap.set(packed, 1, target);
            System.out.println(heap.asReadOnly().get(packed, 1).get(JAVA_INT, 0));
            MemorySegment another = arena.allocateFrom(JAVA_INT, 135);
            AddressLayout integer = ADDRESS.withTargetLayout(JAVA_INT);
            table.setAtIndex(integer, 3, another);
            System.out.println(table.getAtIndex(integer, 3).get(JAVA_INT, 0) + " "
                    + table.getAtIndex(pointer, 1).get(JAVA_INT, 4));
            // Bytewise copies within this arena preserve the target address.
            MemorySegment.copy(table, 8, table, 16, 8);
            System.out.println(table.get(pointer, 16).get(JAVA_INT, 0));
            System.out.println(java.lang.foreign.FunctionDescriptor.of(pointer, integer)
                    .toMethodType().toMethodDescriptorString());
            attempt("target write", () -> slot.set(pointer, 0, data.asSlice(1)));
            slot.set(ADDRESS, 0, data.asSlice(1));
            attempt("target read", () -> slot.get(pointer, 0));
            attempt("target array", () -> table.setAtIndex(pointer, 0, data.asSlice(1)));
            attempt("target indexed read", () -> table.getAtIndex(pointer, 0));
            attempt("target allocate", () -> arena.allocateFrom(pointer, data.asSlice(1)));
            attempt("misaligned storage", () -> table.get(ADDRESS, 1));
            attempt("overaligned scalar", () -> table.set(ADDRESS.withByteAlignment(16), 16, NULL));
            attempt("overaligned indexed get", () -> table.getAtIndex(ADDRESS.withByteAlignment(16), 0));
            attempt("overaligned indexed set", () -> table.setAtIndex(ADDRESS.withByteAlignment(16), 0, NULL));
            attempt("heap allocate", () -> arena.allocateFrom(ADDRESS, MemorySegment.ofArray(new byte[1])));
            attempt("null layout", () -> arena.allocateFrom((AddressLayout) null, target));
            attempt("null allocate", () -> arena.allocateFrom(ADDRESS, null));
        }
    }

    // The JVM does not guarantee safe access after close or to an unmapped
    // address. Exercise the additional WasmGC guards only inside JavaWC.
    private static void guestGuards() {
        if (!"JavaWC".equals(System.getProperty("java.vm.name"))) throw new AssertionError();
        AddressLayout pointer = ADDRESS.withTargetLayout(JAVA_INT);
        try (Arena storage = Arena.ofConfined()) {
            MemorySegment slot = storage.allocate(ADDRESS);
            var path = pointer.varHandle(MemoryLayout.PathElement.dereferenceElement());
            attempt("path-unmapped", () -> path.get(slot, 0L));
            MemorySegment missing = slot.get(pointer, 0);
            attempt("unmapped", () -> missing.get(JAVA_INT, 0));
            attempt("buffer", missing::asByteBuffer);
            MemorySegment alias;
            try (Arena owner = Arena.ofConfined()) {
                MemorySegment target = owner.allocateFrom(JAVA_INT, 42);
                slot.set(pointer, 0, target);
                alias = slot.get(pointer, 0);
                if (alias.get(JAVA_INT, 0) != 42) throw new AssertionError();
                MemorySegment unrelated = MemorySegment.ofArray(new byte[8]);
                unrelated.copyFrom(slot);
                attempt("unrelated", () -> unrelated.get(pointer.withByteAlignment(1), 0).get(JAVA_INT, 0));
            }
            attempt("closed", () -> alias.get(JAVA_INT, 0));
            attempt("reread", () -> slot.get(pointer, 0).set(JAVA_INT, 0, 1));
            attempt("path-closed", () -> path.set(slot, 0L, 1));
        }
    }

    public static void main(String[] args) {
        if (args.length != 0) {
            guestGuards();
            return;
        }
        layouts();
        rawAddresses();
        nativeViews();
    }
}
