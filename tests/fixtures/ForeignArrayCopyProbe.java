import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.ValueLayout;
import java.nio.ByteOrder;
import java.util.Arrays;
import static java.lang.foreign.ValueLayout.*;

public class ForeignArrayCopyProbe {
    private static void copy(MemorySegment segment, ValueLayout layout,
                             Object source, Object result) {
        long width = layout.byteSize();
        segment.fill((byte) 0x5a);
        MemorySegment.copy(source, 1, segment, layout, width, 2);
        System.out.println(Arrays.toString(segment.asSlice(width - 1, width * 2 + 2)
                .toArray(JAVA_BYTE)));
        MemorySegment.copy(segment.asReadOnly(), layout, width, result, 2, 2);
        // Serialize the whole destination, including untouched elements and
        // any NaN payload, in a fixed order for byte-for-byte comparison.
        MemorySegment.copy(result, 0, segment, layout.withOrder(ByteOrder.BIG_ENDIAN), 0, 4);
        System.out.println(Arrays.toString(segment.asSlice(0, width * 4).toArray(JAVA_BYTE)));
    }

    private static void primitives(MemorySegment segment, ByteOrder order) {
        copy(segment, JAVA_BYTE.withOrder(order), new byte[] {0, -128, 1}, new byte[4]);
        copy(segment, JAVA_CHAR.withOrder(order), new char[] {0, 0x1234, 0xff80}, new char[4]);
        copy(segment, JAVA_SHORT.withOrder(order), new short[] {0, -1234, 256}, new short[4]);
        copy(segment, JAVA_INT.withOrder(order), new int[] {0, -2, 0x12345678}, new int[4]);
        copy(segment, JAVA_LONG.withOrder(order), new long[] {0, 0x123456789abcdefL, -3}, new long[4]);
        copy(segment, JAVA_FLOAT.withOrder(order),
                new float[] {0, Float.intBitsToFloat(0x7fc01234), -0.0f}, new float[4]);
        copy(segment, JAVA_DOUBLE.withOrder(order),
                new double[] {0, Double.longBitsToDouble(0x7ff800000000abcdL), -0.0}, new double[4]);
    }

    private static void attempt(boolean toArray, MemorySegment segment, ValueLayout layout,
                                long offset, Object array, int index, int count) {
        try {
            if (toArray) MemorySegment.copy(segment, layout, offset, array, index, count);
            else MemorySegment.copy(array, index, segment, layout, offset, count);
            System.out.println("ok");
        } catch (IllegalArgumentException expected) {
            System.out.println("argument");
        } catch (IndexOutOfBoundsException expected) {
            System.out.println("bounds");
        } catch (IllegalStateException expected) {
            System.out.println("closed");
        } catch (WrongThreadException expected) {
            System.out.println("thread");
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
    }

    private static void errors(boolean toArray, MemorySegment segment) {
        int[] data = {10, 20};
        attempt(toArray, segment, JAVA_INT, 0, data, 2, 0);
        attempt(toArray, segment, JAVA_INT, 0, data, -1, 1);
        attempt(toArray, segment, JAVA_INT, 0, data, 1, 2);
        attempt(toArray, segment, JAVA_INT, 0, data, 1, -1);
        attempt(toArray, segment, JAVA_INT, 0, data, 1, Integer.MAX_VALUE);
        attempt(toArray, segment, JAVA_INT, -4, data, 0, 1);
        attempt(toArray, segment, JAVA_INT, 1L << 32, data, 0, 1);
        attempt(toArray, segment, JAVA_INT, 32, data, 0, 1);
        attempt(toArray, segment, JAVA_INT, 1, data, 0, 1);
        attempt(toArray, segment, JAVA_INT.withByteAlignment(8), 0, data, 0, 1);
        attempt(toArray, segment, JAVA_FLOAT, 0, data, 0, 1);
        attempt(toArray, segment, JAVA_BOOLEAN, 0, new boolean[2], 0, 1);
        attempt(toArray, segment, JAVA_BYTE, 0, new Object[2], 0, 1);
        attempt(toArray, segment, JAVA_BYTE, 0, "abc", 0, 1);
        attempt(toArray, segment, JAVA_INT, 0, null, 0, 1);
        attempt(toArray, segment, null, 0, data, 0, 1);
        attempt(toArray, null, JAVA_INT, 0, data, 0, 1);
        attempt(toArray, segment.asReadOnly(), JAVA_INT, 0, data, 0, 0);
    }

    public static void main(String[] args) throws InterruptedException {
        byte[] bytes = {0, 1, 2, 3, 4, 5, 6, 7};
        MemorySegment heap = MemorySegment.ofArray(bytes).asSlice(1, 6);
        MemorySegment.copy(bytes, 0, heap, JAVA_BYTE, 1, 5);
        System.out.println(Arrays.toString(bytes));
        MemorySegment.copy(heap, JAVA_BYTE, 0, bytes, 0, 6);
        System.out.println(Arrays.toString(bytes));
        int[] values = {0x12345678};
        attempt(false, heap, JAVA_INT, 0, values, 0, 1);
        MemorySegment.copy(values, 0, heap, JAVA_INT_UNALIGNED.withOrder(ByteOrder.BIG_ENDIAN), 0, 1);
        MemorySegment.copy(heap, JAVA_INT_UNALIGNED.withOrder(ByteOrder.LITTLE_ENDIAN), 0, values, 0, 1);
        System.out.println(values[0]);

        MemorySegment allocated;
        try (Arena arena = Arena.ofConfined()) {
            allocated = arena.allocate(40, 8).asSlice(8);
            primitives(allocated, ByteOrder.BIG_ENDIAN);
            primitives(allocated, ByteOrder.LITTLE_ENDIAN);
            errors(true, allocated);
            errors(false, allocated);
            Thread other = new Thread(() -> {
                attempt(true, allocated, JAVA_INT, 0, values, 0, 1);
                attempt(false, allocated, JAVA_INT, 0, values, 0, 1);
            });
            other.start();
            other.join();
        }
        attempt(true, allocated, JAVA_INT, 0, values, 0, 1);
        attempt(false, allocated, JAVA_INT, 0, values, 0, 0);
    }
}
