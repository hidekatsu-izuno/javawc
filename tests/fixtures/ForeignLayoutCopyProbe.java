import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.SegmentAllocator;
import java.lang.foreign.ValueLayout;
import java.nio.ByteOrder;
import java.util.Arrays;
import static java.lang.foreign.ValueLayout.*;

public class ForeignLayoutCopyProbe {
    static final ValueLayout.OfShort LE16 = JAVA_SHORT_UNALIGNED.withOrder(ByteOrder.LITTLE_ENDIAN);
    static final ValueLayout.OfShort BE16 = JAVA_SHORT_UNALIGNED.withOrder(ByteOrder.BIG_ENDIAN);
    static final ValueLayout.OfInt LE32 = JAVA_INT_UNALIGNED.withOrder(ByteOrder.LITTLE_ENDIAN);
    static final ValueLayout.OfFloat BE32 = JAVA_FLOAT_UNALIGNED.withOrder(ByteOrder.BIG_ENDIAN);
    static final ValueLayout.OfLong LE64 = JAVA_LONG_UNALIGNED.withOrder(ByteOrder.LITTLE_ENDIAN);
    static final ValueLayout.OfDouble BE64 = JAVA_DOUBLE_UNALIGNED.withOrder(ByteOrder.BIG_ENDIAN);

    static MemorySegment sample() {
        byte[] data = new byte[24];
        for (int i = 0; i < data.length; i++) data[i] = (byte) (i - 3);
        return MemorySegment.ofArray(data);
    }

    static void show(MemorySegment s) {
        System.out.println(Arrays.toString(s.toArray(JAVA_BYTE)));
    }

    static void overlap(ValueLayout from, ValueLayout to, int source, int target, int count) {
        MemorySegment s = sample();
        MemorySegment a = s.asSlice(source).asReadOnly();
        MemorySegment b = s.asSlice(target);
        MemorySegment.copy(a, from, 1, b, to, 1, count);
        show(s);
    }

    static void check(MemorySegment src, ValueLayout a, long start, MemorySegment dst,
                      ValueLayout b, long end, long n) {
        try {
            MemorySegment.copy(src, a, start, dst, b, end, n);
            System.out.println("ok");
        } catch (IndexOutOfBoundsException expected) {
            System.out.println("bounds");
        } catch (IllegalArgumentException expected) {
            System.out.println("argument");
        } catch (NullPointerException expected) {
            System.out.println("null");
        } catch (IllegalStateException expected) {
            System.out.println("closed");
        }
    }

    static void failures() {
        MemorySegment a = sample();
        MemorySegment b = sample().fill((byte) 77);
        check(a, LE32, 24, b, BE32, 24, 0);
        check(a, LE32, 0, b, BE32, 0, -1);
        check(a, LE32, -1, b, BE32, 0, 0);
        check(a, LE32, 21, b, BE32, 0, 1);
        check(a, LE32, 0, b, BE32, 21, 1);
        check(a, LE32, 0, b, BE32, Long.MAX_VALUE, 0);
        check(a, LE32, 0, b, BE32, 0, Long.MAX_VALUE);
        // JDK-8389627 is checked independently in ForeignOverflowProbe.
        check(a, LE32, 0, b, BE16, 0, 1);
        check(a, LE32.withByteAlignment(8), 0, b, BE32, 0, 0);
        check(a, JAVA_INT, 0, b, BE32, 0, 0);
        check(a, LE32, 0, b, JAVA_INT, 0, 1);
        check(a, LE32, 0, b.asReadOnly(), BE32, 0, 0);
        check(a, LE32, -1, b.asReadOnly(), BE32, 0, 1);
        check(null, LE32, 0, b, BE32, 0, 1);
        check(a, null, 0, b, BE32, 0, 1);
        check(a, LE32, 0, null, BE32, 0, 1);
        check(a, LE32, 0, b, null, 0, -1);
        show(b);
    }

    static void allocate(SegmentAllocator allocator) {
        MemorySegment s = sample().asReadOnly();
        show(allocator.allocateFrom(JAVA_FLOAT.withOrder(ByteOrder.BIG_ENDIAN), s, LE32, 3, 4));
        show(allocator.allocateFrom(JAVA_BYTE, s, JAVA_BYTE, 24, 0));
        try {
            allocator.allocateFrom(LE32, s, BE32, 0, -1);
        } catch (IllegalArgumentException expected) {
            System.out.println("negative size");
        }
        try {
            allocator.allocateFrom(LE32, s, BE32, 1, 6);
        } catch (IndexOutOfBoundsException expected) {
            System.out.println("short source");
        }
        try {
            allocator.allocateFrom(LE32, s, null, 0, 1);
        } catch (NullPointerException expected) {
            System.out.println("null layout");
        }
    }

    // Include both overlap directions, exact aliasing and zero-length copies.
    static void compareOffsets() {
        long hash = 1;
        int cases = 0;
        for (ValueLayout from : new ValueLayout[]{JAVA_BYTE, LE16, LE32, LE64}) {
            for (ByteOrder order : new ByteOrder[]{ByteOrder.LITTLE_ENDIAN, ByteOrder.BIG_ENDIAN}) {
                ValueLayout to = from.withOrder(order);
                for (int src = 0; src < 8; src++) {
                    for (int dst = 0; dst < 8; dst++) {
                        for (int count = 0; count <= 5; count++) {
                            byte[] bytes = new byte[48];
                            for (int i = 0; i < bytes.length; i++) bytes[i] = (byte)(i * 117 + 33);
                            MemorySegment segment = MemorySegment.ofArray(bytes);
                            MemorySegment.copy(segment, from, src, segment, to, dst, count);
                            hash = hash * 31 + Arrays.hashCode(bytes);
                            cases++;
                        }
                    }
                }
            }
        }
        System.out.println(cases + " " + hash);
    }

    public static void main(String[] args) {
        compareOffsets();
        overlap(JAVA_BYTE, JAVA_BYTE, 1, 2, 18);
        overlap(LE32, LE32, 4, 1, 4);
        overlap(LE16, BE16, 1, 2, 9);
        overlap(BE32, LE32, 3, 0, 5);
        overlap(LE64, BE64, 0, 0, 2);
        overlap(LE64, BE64, 1, 5, 2);
        failures();
        MemorySegment nativeView;
        try (Arena arena = Arena.ofConfined()) {
            allocate(arena);
            nativeView = arena.allocate(24, 8);
            MemorySegment.copy(sample(), LE64, 3, nativeView, JAVA_DOUBLE.withOrder(ByteOrder.BIG_ENDIAN), 8, 2);
            show(nativeView);
            check(nativeView, JAVA_LONG, 1, sample(), LE64, 0, 1);
            check(sample(), LE64, 0, nativeView, JAVA_LONG, 1, 1);
        }
        check(nativeView, LE32, 0, sample(), BE32, 0, 1);
        check(sample(), LE32, 0, nativeView, BE32, 0, 0);
    }
}
