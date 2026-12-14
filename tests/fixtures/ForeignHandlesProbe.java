import java.lang.foreign.Arena;
import java.lang.foreign.MemoryLayout;
import java.lang.foreign.MemoryLayout.PathElement;
import java.lang.foreign.MemorySegment;
import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import static java.lang.foreign.MemoryLayout.*;
import static java.lang.foreign.MemoryLayout.PathElement.*;
import static java.lang.foreign.ValueLayout.*;

public class ForeignHandlesProbe {
    private static void one(MethodHandle handle, long base) throws Throwable {
        try {
            System.out.println("offset " + base + " -> " + (long) handle.invokeExact(base));
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
        }
    }

    private static void two(MethodHandle handle, long base, long index) throws Throwable {
        try {
            System.out.println(base + " " + index + " -> " + (long) handle.invokeExact(base, index));
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
        }
    }

    private static void rootSlice(MethodHandle handle, MemorySegment segment, long base) throws Throwable {
        try {
            MemorySegment result = (MemorySegment) handle.invokeExact(segment, base);
            describe(segment, result);
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
        }
    }

    private static void slice(MethodHandle handle, MemorySegment segment, long base, long index) throws Throwable {
        try {
            MemorySegment result = (MemorySegment) handle.invokeExact(segment, base, index);
            describe(segment, result);
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
        }
    }

    private static void describe(MemorySegment base, MemorySegment result) {
        System.out.println("slice " + (result.address() - base.address()) + " " + result.byteSize()
                + " " + result.isReadOnly() + " " + result.scope().isAlive());
    }

    private static void invalid(MemoryLayout layout, PathElement... path) {
        try {
            System.out.println(layout.byteOffsetHandle(path).type());
        } catch (RuntimeException ex) {
            System.out.println("offset " + ex.getClass().getName());
        }
        try {
            System.out.println(layout.sliceHandle(path).type());
        } catch (RuntimeException ex) {
            System.out.println("slice " + ex.getClass().getName());
        }
    }

    private static void offsets() throws Throwable {
        MethodHandle scale = JAVA_INT.scaleHandle();
        System.out.println(scale.type());
        System.out.println((long) scale.invoke(7, 3));
        two(scale, 5, 4);
        two(scale, -1, 0);
        two(scale, 0, -1);
        two(scale, Long.MAX_VALUE, 1);
        two(scale, 0, Long.MAX_VALUE);
        two(sequenceLayout(0, JAVA_INT).scaleHandle(), Long.MAX_VALUE, Long.MAX_VALUE);

        MemoryLayout layout = sequenceLayout(6, JAVA_SHORT);
        MethodHandle root = layout.byteOffsetHandle();
        MethodHandle fixed = layout.byteOffsetHandle(sequenceElement(4));
        MethodHandle open = layout.byteOffsetHandle(sequenceElement());
        System.out.println(root.type() + " " + fixed.type() + " " + open.type());
        one(root, Long.MIN_VALUE);
        one(fixed, -9);
        one(fixed, Long.MAX_VALUE);
        two(open, -8, 3);
        two(open, 1, -1);
        two(open, 1, 6);
        two(open, Long.MAX_VALUE, 1);
        two(open, Long.MAX_VALUE, 6);
        two(sequenceLayout(0, JAVA_SHORT).byteOffsetHandle(sequenceElement()), 0, 0);

        MethodHandle forward = layout.byteOffsetHandle(sequenceElement(1, 2));
        MethodHandle reverse = layout.byteOffsetHandle(sequenceElement(4, -2));
        for (int i = 0; i < 4; ++i) {
            two(forward, 7, i);
            two(reverse, 7, i);
        }
        two(reverse, Long.MAX_VALUE, 2);
        two(layout.byteOffsetHandle(sequenceElement(1, Long.MIN_VALUE)), 0, 0);
        two(layout.byteOffsetHandle(sequenceElement(1, Long.MAX_VALUE)), 0, 0);
        invalid(layout, sequenceElement(6));
        invalid(layout, sequenceElement(6, -1));
        invalid(layout, groupElement("missing"));
        invalid(layout, (PathElement) null);
        invalid(layout, (PathElement[]) null);
        invalid(ADDRESS, dereferenceElement());
    }

    private static void arityLimits() {
        MemoryLayout layout = JAVA_BYTE;
        for (int n = 1; n <= 127; n++) {
            layout = sequenceLayout(1, layout);
            if (n < 124) continue;
            PathElement[] path = new PathElement[n];
            for (int i = 0; i < n; i++) path[i] = sequenceElement();
            try {
                System.out.println("offset arity " + n + " " + layout.byteOffsetHandle(path).type().parameterCount());
            } catch (IllegalArgumentException ex) {
                System.out.println("offset limit " + n);
            }
            try {
                System.out.println("slice arity " + n + " " + layout.sliceHandle(path).type().parameterCount());
            } catch (IllegalArgumentException ex) {
                System.out.println("slice limit " + n);
            }
        }
    }

    private static void adapted() throws Throwable {
        MemoryLayout row = sequenceLayout(4, JAVA_INT);
        MethodHandle offset = row.byteOffsetHandle(sequenceElement());
        MethodHandle bound = MethodHandles.insertArguments(offset, 0, 5L);
        System.out.println("bound " + (long) bound.invokeExact(2L));
        System.out.println("boxed " + offset.invokeWithArguments(1L, 3L));
        var widened = bound.asType(MethodType.methodType(long.class, int.class));
        System.out.println("adapted " + (long) widened.invokeExact(3));
        try {
            System.out.println((long) bound.invokeExact(2));
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
        }
        int[] data = {10, 20, 30, 40};
        var segment = MemorySegment.ofArray(data);
        MethodHandle part = row.sliceHandle(sequenceElement()).bindTo(segment);
        var selected = (MemorySegment) part.invokeExact(0L, 2L);
        selected.set(JAVA_INT, 0, 75);
        System.out.println("array " + data[2] + " " + selected.address());
        two(sequenceLayout(0, JAVA_SHORT).byteOffsetHandle(sequenceElement()), 0, 0);
        two(unionLayout(JAVA_LONG, row.withName("row")).byteOffsetHandle(
                groupElement("row"), sequenceElement(3, -1)), 7, 1);
    }

    private static void nested(MemorySegment segment) throws Throwable {
        MemoryLayout row = structLayout(JAVA_INT.withName("id"),
                sequenceLayout(4, JAVA_BYTE).withName("data"));
        MemoryLayout table = sequenceLayout(3, row);
        PathElement[] path = {sequenceElement(), groupElement("data"), sequenceElement(3, -2)};
        MethodHandle offset = table.byteOffsetHandle(path);
        MethodHandle slice = table.sliceHandle(path);
        path[0] = sequenceElement(0);
        path[1] = null;
        System.out.println(offset.type() + " " + slice.type());
        System.out.println((long) offset.invokeExact(4L, 2L, 1L));
        System.out.println((long) offset.invoke(4, 2, 0));
        MemorySegment part = (MemorySegment) slice.invokeExact(segment, 4L, 2L, 1L);
        describe(segment, part);
        part.set(JAVA_BYTE, 0, (byte) 73);
        System.out.println(segment.get(JAVA_BYTE, 25));
        describe(segment, (MemorySegment) slice.invoke(segment, 4, 1, 0));
        try {
            System.out.println((long) offset.invokeExact(0L, 2L, 2L));
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
        }
    }

    public static void main(String[] args) throws Throwable {
        offsets();
        adapted();
        arityLimits();
        MemoryLayout layout = structLayout(JAVA_LONG, sequenceLayout(8, JAVA_BYTE));
        MethodHandle whole = layout.sliceHandle();
        MethodHandle fixed = layout.sliceHandle(groupElement(1));
        MethodHandle dynamic = layout.sliceHandle(groupElement(1), sequenceElement());
        System.out.println(whole.type() + " " + fixed.type() + " " + dynamic.type());
        MemorySegment segment;
        try (Arena arena = Arena.ofConfined()) {
            segment = arena.allocate(32, 8);
            nested(segment);
            rootSlice(whole, segment, 8);
            rootSlice(whole, segment, 1);
            rootSlice(whole, segment, 17);
            rootSlice(fixed, segment, 8);
            rootSlice(fixed, segment, 1);
            slice(dynamic, segment, 16, 7);
            slice(dynamic, segment.asReadOnly(), 0, 2);
            slice(dynamic, segment.asSlice(1), 7, 0);
            slice(dynamic, segment, 0, -1);
            slice(dynamic, segment, 0, 8);
            slice(dynamic, segment, 1, 8);
            slice(dynamic, segment, -8, 0);
            slice(dynamic, segment, Long.MAX_VALUE, 7);
            slice(dynamic, segment.asSlice(0, 10), 0, 0);
            slice(dynamic, MemorySegment.ofArray(new byte[32]), 0, 0);
            slice(dynamic, null, 0, 0);
        }
        rootSlice(whole, segment, 0);
        slice(dynamic, segment, 8, 1);
    }
}
