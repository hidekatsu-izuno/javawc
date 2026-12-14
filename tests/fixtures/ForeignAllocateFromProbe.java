import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.SegmentAllocator;
import java.lang.foreign.ValueLayout;
import java.nio.ByteOrder;
import java.util.Arrays;
import static java.lang.foreign.ValueLayout.*;

public class ForeignAllocateFromProbe {
    static void show(MemorySegment s) {
        System.out.println(s.byteSize() + ":" + Arrays.toString(s.toArray(JAVA_BYTE)));
    }

    static void primitives(SegmentAllocator allocator) {
        var c = JAVA_CHAR.withOrder(ByteOrder.BIG_ENDIAN);
        var s = JAVA_SHORT.withOrder(ByteOrder.LITTLE_ENDIAN);
        var i = JAVA_INT.withOrder(ByteOrder.BIG_ENDIAN);
        var l = JAVA_LONG.withOrder(ByteOrder.LITTLE_ENDIAN);
        var f = JAVA_FLOAT.withOrder(ByteOrder.BIG_ENDIAN);
        var d = JAVA_DOUBLE.withOrder(ByteOrder.LITTLE_ENDIAN);

        show(allocator.allocateFrom(JAVA_BYTE, (byte) -128));
        show(allocator.allocateFrom(c, '\uffff'));
        show(allocator.allocateFrom(s, (short) -300));
        show(allocator.allocateFrom(i, 0x89abcdef));
        show(allocator.allocateFrom(l, 0x0102030405060708L));
        show(allocator.allocateFrom(f, -0.0f));
        show(allocator.allocateFrom(d, 0.125));

        byte[] input = {0, -1, 127};
        MemorySegment copy = allocator.allocateFrom(JAVA_BYTE, input);
        input[0] = 1;
        show(copy);
        show(allocator.allocateFrom(c, 'A', '\u3000', '\ufffe'));
        show(allocator.allocateFrom(s, (short) 1, Short.MIN_VALUE, Short.MAX_VALUE));
        show(allocator.allocateFrom(i, 0, -1, 127, Integer.MIN_VALUE));
        show(allocator.allocateFrom(l, 2L, -7L, Long.MAX_VALUE));
        show(allocator.allocateFrom(f, 1.0f, -0.0f, Float.POSITIVE_INFINITY));
        show(allocator.allocateFrom(d, -2.5, -0.0, Double.NEGATIVE_INFINITY));
        show(allocator.allocateFrom(JAVA_BYTE));
        show(allocator.allocateFrom(d, new double[0]));

        try {
            allocator.allocateFrom((ValueLayout.OfInt) null, 2);
        } catch (NullPointerException expected) {
            System.out.println("null layout");
        }
        try {
            allocator.allocateFrom(i, (int[]) null);
        } catch (NullPointerException expected) {
            System.out.println("null array");
        }
        try {
            allocator.allocateFrom(i.withByteAlignment(8), new int[0]);
        } catch (IllegalArgumentException expected) {
            System.out.println("over-aligned array");
        }
    }

    static class BufferAllocator implements SegmentAllocator {
        final byte[] data = new byte[12];
        public MemorySegment allocate(long size, long alignment) {
            System.out.println("allocate " + size + ":" + alignment);
            return MemorySegment.ofArray(data).asSlice(2, Math.min(size, 8));
        }
    }

    static void custom(SegmentAllocator allocator) {
        show(allocator.allocateFrom(JAVA_BYTE, (byte) 39));
        show(allocator.allocateFrom(JAVA_SHORT_UNALIGNED, (short) 123, (short) -10));
        try {
            allocator.allocateFrom(JAVA_INT, new int[0]);
        } catch (IllegalArgumentException expected) {
            System.out.println("misaligned allocation");
        }
        try {
            allocator.allocateFrom(JAVA_INT_UNALIGNED, 1, 2, 3);
        } catch (IndexOutOfBoundsException expected) {
            System.out.println("short allocation");
        }
    }

    public static void main(String[] args) {
        try (Arena arena = Arena.ofConfined()) {
            primitives(arena);
            show(arena.allocateFrom(JAVA_INT.withByteAlignment(8), 0x12345678));
        }
        BufferAllocator buffer = new BufferAllocator();
        custom(buffer);
        System.out.println(Arrays.toString(buffer.data));
    }
}
