import java.lang.foreign.Arena;
import java.lang.foreign.MemoryLayout;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.VarHandle;
import java.nio.ByteOrder;
import static java.lang.foreign.MemoryLayout.*;
import static java.lang.foreign.MemoryLayout.PathElement.*;
import static java.lang.foreign.ValueLayout.*;
import static java.lang.invoke.VarHandle.AccessMode.*;

public class ForeignVarHandleProbe {
    private static void attempt(String label, Runnable action) {
        try {
            action.run();
            System.out.println(label + " ok");
        } catch (RuntimeException ex) {
            System.out.println(label + " " + ex.getClass().getName());
        }
    }

    private static void describe(VarHandle handle) {
        long modes = 0;
        for (VarHandle.AccessMode mode : VarHandle.AccessMode.values()) {
            if (handle.isAccessModeSupported(mode)) modes |= 1L << mode.ordinal();
        }
        System.out.println(handle.varType().getName() + " " + handle.coordinateTypes() + " " + modes);
        System.out.println(handle.accessModeType(GET) + " " + handle.accessModeType(COMPARE_AND_SET)
                + " " + handle.accessModeType(GET_AND_ADD));
    }

    private static void metadata() {
        for (ValueLayout layout : new ValueLayout[]{JAVA_BOOLEAN, JAVA_BYTE, JAVA_SHORT, JAVA_CHAR,
                JAVA_INT, JAVA_LONG, JAVA_FLOAT, JAVA_DOUBLE, ADDRESS, JAVA_INT_UNALIGNED,
                JAVA_LONG.withByteAlignment(4), ADDRESS_UNALIGNED, JAVA_INT.withOrder(ByteOrder.BIG_ENDIAN)}) {
            describe(layout.varHandle());
        }
        MemoryLayout value = JAVA_INT;
        System.out.println(JAVA_INT.varHandle() == value.varHandle());
        System.out.println(JAVA_INT.varHandle() == JAVA_INT.withName("code").varHandle());
        attempt("group", () -> structLayout(JAVA_INT).varHandle());
        attempt("sequence", () -> sequenceLayout(2, JAVA_INT).arrayElementVarHandle());
        attempt("padding", () -> paddingLayout(2).varHandle());
        attempt("bad index", () -> sequenceLayout(2, JAVA_INT).varHandle(sequenceElement(2)));
        attempt("null step", () -> value.varHandle((PathElement) null));
    }

    private static void scalar(MemorySegment segment) throws Throwable {
        VarHandle h = JAVA_INT.varHandle();
        VarHandle exact = h.withInvokeExactBehavior();
        System.out.println(h.hasInvokeExactBehavior() + " " + exact.hasInvokeExactBehavior()
                + " " + exact.withInvokeBehavior().hasInvokeExactBehavior());
        h.set(segment, 0, (short) 17);
        System.out.println((long) h.get(segment, 0));
        System.out.println((int) exact.get(segment, 0L));
        attempt("exact offset", () -> System.out.println((int) exact.get(segment, 0)));
        attempt("exact result", () -> System.out.println((long) exact.get(segment, 0L)));
        exact.set(segment, 0L, 20);
        MethodHandle get = h.toMethodHandle(GET);
        MethodHandle set = h.toMethodHandle(SET);
        System.out.println(get.type() + " " + set.type());
        System.out.println((int) get.invokeExact(segment, 0L));
        set.invokeExact(segment, 0L, 23);
        System.out.println((long) get.invoke(segment, 0));
        System.out.println(h.compareAndSet(segment, 0L, 20, 30));
        System.out.println(h.compareAndSet(segment, 0L, 23, 31));
        System.out.println((int) h.getAndAdd(segment, 0L, 9));
        System.out.println((int) h.compareAndExchangeAcquire(segment, 0L, 40, 41));
        System.out.println((int) h.getAndBitwiseXorRelease(segment, 0L, 7));
        System.out.println((int) h.getVolatile(segment, 0L));
        h.setOpaque(segment, 4L, 123);
        System.out.println((int) h.getOpaque(segment, 4L));
        h.setRelease(segment, 4L, 124);
        System.out.println((int) h.getAcquire(segment, 4L));
        VarHandle big = JAVA_INT.withOrder(ByteOrder.BIG_ENDIAN).varHandle();
        big.setVolatile(segment, 8L, 0x12345678);
        System.out.println((int) big.getAndAdd(segment, 8L, 1));
        System.out.println(segment.get(JAVA_INT, 8));
        VarHandle packed = JAVA_INT_UNALIGNED.withOrder(ByteOrder.BIG_ENDIAN).varHandle();
        packed.set(segment, 1L, 0x01020304);
        System.out.println((int) packed.get(segment, 1L));
        attempt("packed ordered", () -> System.out.println((int) packed.getVolatile(segment, 0L)));
        attempt("packed cas", () -> packed.compareAndSet(segment, 1L, 0, 1));
        MethodHandle unsupported = packed.toMethodHandle(GET_VOLATILE);
        System.out.println(unsupported.type());
        try {
            System.out.println((int) unsupported.invokeExact(segment, 1L));
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
        }

        VarHandle flag = JAVA_BOOLEAN.varHandle();
        flag.setRelease(segment, 1L, true);
        System.out.println((boolean) flag.getAcquire(segment, 1L));
        attempt("boolean cas", () -> flag.compareAndSet(segment, 1L, true, false));
        VarHandle floating = JAVA_FLOAT.varHandle();
        floating.set(segment, 4L, -0.0f);
        System.out.println(floating.compareAndSet(segment, 4L, 0.0f, 1.0f));
        System.out.println(floating.compareAndSet(segment, 4L, -0.0f, 2.5f));
        System.out.println((float) floating.getAndSet(segment, 4L, 1.0f));
        attempt("float add", () -> floating.getAndAdd(segment, 4L, 1.0f));
    }

    private static void paths(MemorySegment segment) throws Throwable {
        VarHandle array = JAVA_LONG.arrayElementVarHandle();
        describe(array);
        array.set(segment, 8L, 2L, 100L);
        System.out.println(segment.get(JAVA_LONG, 24));
        System.out.println((long) array.getAndAdd(segment, 8L, 2L, 2L));
        System.out.println((long) array.get(segment, 8, 2));
        attempt("negative base", () -> array.get(segment, -8L, 1L));
        attempt("negative index", () -> array.get(segment, 8L, -1L));
        attempt("overflow", () -> array.get(segment, 8L, Long.MAX_VALUE));
        attempt("end", () -> array.get(segment, 0L, 8L));
        MemoryLayout row = structLayout(JAVA_LONG, sequenceLayout(2, JAVA_INT).withName("data"));
        MemoryLayout table = sequenceLayout(2, row);
        PathElement[] path = {sequenceElement(), groupElement("data"), sequenceElement(1, -1)};
        VarHandle nested = table.varHandle(path);
        VarHandle tables = table.arrayElementVarHandle(path);
        path[0] = null;
        describe(nested);
        describe(tables);
        nested.set(segment, 0L, 1L, 0L, 45);
        System.out.println(segment.get(JAVA_INT, 28));
        System.out.println(nested.compareAndSet(segment, 0L, 1L, 0L, 45, 46));
        System.out.println((int) nested.toMethodHandle(GET).invokeExact(segment, 0L, 1L, 0L));
        tables.setRelease(segment, 0L, 1L, 0L, 1L, 77);
        System.out.println(segment.get(JAVA_INT, 40));
        System.out.println((int) tables.getAcquire(segment, 0L, 1L, 0L, 1L));
        attempt("bad row", () -> nested.get(segment, 0L, 2L, 0L));
        attempt("bad range", () -> nested.get(segment, 0L, 0L, 2L));
        attempt("short root", () -> nested.get(segment.asSlice(0, 16), 0L, 0L, 0L));
        attempt("root alignment", () -> nested.get(segment, 4L, 0L, 0L));
        attempt("bad row and alignment", () -> nested.get(segment, 4L, 2L, 0L));
    }

    private static void addresses(MemorySegment segment) {
        VarHandle pointer = ADDRESS.varHandle();
        MemorySegment target = segment.asSlice(32, 8);
        target.set(JAVA_LONG, 0, 991L);
        pointer.set(segment, 0L, target);
        MemorySegment value = (MemorySegment) pointer.get(segment, 0L);
        System.out.println(value.equals(target) + " " + value.byteSize());
        VarHandle typed = ADDRESS.withTargetLayout(JAVA_LONG).varHandle();
        MemorySegment view = (MemorySegment) typed.get(segment, 0L);
        System.out.println(view.byteSize() + " " + view.get(JAVA_LONG, 0));
        System.out.println(pointer.compareAndSet(segment, 0L, target, MemorySegment.NULL));
        System.out.println(((MemorySegment) pointer.getVolatile(segment, 0L)).address());
        MemorySegment previous = (MemorySegment) pointer.getAndAdd(segment, 0L, MemorySegment.ofAddress(13));
        System.out.println(previous.address() + " " + ((MemorySegment) pointer.get(segment, 0L)).address());
        attempt("heap address", () -> pointer.set(segment, 0L, MemorySegment.ofArray(new byte[1])));
    }

    private static void pointers() {
        var values = sequenceLayout(4, JAVA_INT);
        var pointer = ADDRESS.withOrder(ByteOrder.BIG_ENDIAN).withTargetLayout(values);
        var row = structLayout(JAVA_LONG, pointer.withName("data"));
        var table = sequenceLayout(2, row);
        var path = table.varHandle(sequenceElement(), groupElement("data"),
                dereferenceElement(), sequenceElement());
        var outer = ADDRESS.withTargetLayout(table);
        var chain = outer.arrayElementVarHandle(dereferenceElement(), sequenceElement(),
                groupElement("data"), dereferenceElement(), sequenceElement(2));
        describe(path);
        describe(chain);
        attempt("not pointer", () -> JAVA_INT.varHandle(dereferenceElement()));
        attempt("missing target", () -> ADDRESS.varHandle(dereferenceElement()));
        MemorySegment rows;
        try (Arena arena = Arena.ofConfined()) {
            rows = arena.allocate(table);
            var data = arena.allocate(values);
            var slots = arena.allocate(32, 8);
            rows.set(pointer, 24, data);
            slots.set(outer, 16, rows);
            path.set(rows, 0L, 1L, 2L, 41);
            System.out.println(data.getAtIndex(JAVA_INT, 2));
            System.out.println((int) chain.getAndAdd(slots, 8L, 1L, 1L, 5));
            System.out.println((int) path.get(rows, 0L, 1L, 2L));
            attempt("outer index", () -> path.get(rows, 0L, 2L, 1L));
            attempt("inner index", () -> path.get(rows, 0L, 1L, 4L));
        }
        attempt("closed pointer", () -> path.get(rows, 0L, 1L, 2L));
    }

    public static void main(String[] args) throws Throwable {
        metadata();
        pointers();
        VarHandle handle = JAVA_INT.varHandle();
        MemorySegment segment;
        try (Arena arena = Arena.ofConfined()) {
            segment = arena.allocate(64, 8);
            scalar(segment);
            paths(segment);
            addresses(segment);
            attempt("alignment", () -> handle.get(segment, 1L));
            attempt("bounds", () -> handle.get(segment, 64L));
            attempt("read-only", () -> handle.set(segment.asReadOnly(), 0L, 1));
            attempt("read-only cas", () -> handle.compareAndSet(segment.asReadOnly(), 0L, 7, 1));
            Thread other = new Thread(() -> attempt("thread", () -> handle.get(segment, 0L)));
            other.start();
            other.join();
        }
        attempt("closed", () -> handle.get(segment, 0L));
        attempt("closed bounds", () -> handle.get(segment, 64L));
    }
}
