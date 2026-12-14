import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.nio.ByteOrder;
import java.util.Arrays;
import static java.lang.foreign.ValueLayout.*;
import static java.nio.charset.StandardCharsets.UTF_16BE;

public class ForeignPrimitiveProbe {
    private static void attempt(String label, Runnable operation) {
        try {
            operation.run();
            System.out.println(label + " ok");
        } catch (RuntimeException error) {
            System.out.println(label + " " + error.getClass().getName());
        }
    }

    private static void bytes(MemorySegment segment) {
        System.out.println(Arrays.toString(segment.toArray(JAVA_BYTE)));
    }

    private static void inspect(Object array, MemorySegment segment) {
        MemorySegment odd = segment.asSlice(1);
        MemorySegment readOnly = odd.asReadOnly();
        System.out.println(array.getClass().getName() + " " + segment.byteSize() + " "
                + segment.maxByteAlignment() + " " + odd.maxByteAlignment() + " "
                + segment.asSlice(2).maxByteAlignment() + " " + segment.asSlice(4).maxByteAlignment()
                + " " + segment.asSlice(8).maxByteAlignment());
        System.out.println((segment.heapBase().get() == array) + " " + (odd.heapBase().get() == array)
                + " " + readOnly.heapBase().isPresent() + " " + odd.address() + " " + odd.isNative());
        attempt("buffer", () -> segment.asByteBuffer());
        attempt("read-only buffer", () -> readOnly.asByteBuffer());
        attempt("short", () -> segment.get(JAVA_SHORT, 0));
        attempt("int", () -> segment.get(JAVA_INT, 0));
        attempt("long", () -> segment.get(JAVA_LONG, 0));
        attempt("misaligned", () -> odd.get(JAVA_SHORT, 0));
        attempt("realigned", () -> odd.get(JAVA_SHORT, 1));
        attempt("read-only", () -> readOnly.set(JAVA_BYTE, 0, (byte) 42));
        bytes(segment);
        odd.set(JAVA_LONG_UNALIGNED.withOrder(ByteOrder.BIG_ENDIAN), 0, 0x0123456789abcdefL);
        System.out.println(odd.get(JAVA_INT_UNALIGNED.withOrder(ByteOrder.LITTLE_ENDIAN), 0)
                + " " + segment.get(JAVA_SHORT_UNALIGNED.withOrder(ByteOrder.BIG_ENDIAN), 6));
        segment.asSlice(3, 3).fill((byte) 0x9a);
        bytes(segment);
    }

    private static void aliases() {
        char[] chars = {'a', 'b', 'c', 'd', 'e', 'f'};
        short[] shorts = {-1, 2, -3, 4, -5, 6};
        int[] ints = {0x12345678, -1, 17};
        long[] longs = {-1, 0x76543210fedcba98L};
        float[] floats = {Float.intBitsToFloat(0x7fc01234), -0.0f, 1.0f};
        double[] doubles = {Double.longBitsToDouble(0x7ff800000000abcdL), -0.0};
        inspect(chars, MemorySegment.ofArray(chars));
        inspect(shorts, MemorySegment.ofArray(shorts));
        inspect(ints, MemorySegment.ofArray(ints));
        inspect(longs, MemorySegment.ofArray(longs));
        inspect(floats, MemorySegment.ofArray(floats));
        inspect(doubles, MemorySegment.ofArray(doubles));
        System.out.println((int) chars[2] + " " + shorts[2] + " " + ints[1] + " " + longs[0]);
        System.out.println(Float.floatToRawIntBits(floats[0]) + " " + Double.doubleToRawLongBits(doubles[0]));

        MemorySegment f = MemorySegment.ofArray(floats);
        MemorySegment d = MemorySegment.ofArray(doubles);
        floats[0] = Float.intBitsToFloat(0x7fc12345);
        doubles[0] = Double.longBitsToDouble(0x7ff8000012345678L);
        System.out.println(f.get(JAVA_INT, 0) + " " + d.get(JAVA_LONG, 0));
        f.setAtIndex(JAVA_FLOAT, 1, Float.intBitsToFloat(0x7fc56789));
        d.setAtIndex(JAVA_DOUBLE, 1, Double.longBitsToDouble(0x7ff8000087654321L));
        System.out.println(Float.floatToRawIntBits(floats[1]) + " " + Double.doubleToRawLongBits(doubles[1]));
        f.set(JAVA_FLOAT_UNALIGNED.withOrder(ByteOrder.BIG_ENDIAN), 1, floats[0]);
        d.set(JAVA_DOUBLE_UNALIGNED.withOrder(ByteOrder.BIG_ENDIAN), 1, doubles[0]);
        System.out.println(Float.floatToRawIntBits(f.get(JAVA_FLOAT_UNALIGNED.withOrder(ByteOrder.BIG_ENDIAN), 1)));
        System.out.println(Double.doubleToRawLongBits(d.get(JAVA_DOUBLE_UNALIGNED.withOrder(ByteOrder.BIG_ENDIAN), 1)));
    }

    private static void copies() {
        int[] values = {1, 2, 3, 4, 5, 6};
        MemorySegment a = MemorySegment.ofArray(values);
        MemorySegment b = MemorySegment.ofArray(values);
        System.out.println(a.equals(b) + " " + a.mismatch(b));
        System.out.println(a.asSlice(3, 8).asOverlappingSlice(b.asSlice(7)).get().byteSize());
        MemorySegment.copy(a, 0, b, 4, 20);
        System.out.println(Arrays.toString(values));
        a.asSlice(0, 20).copyFrom(b.asSlice(4));
        System.out.println(Arrays.toString(values));
        MemorySegment.copy(values, 0, a, JAVA_INT, 8, 4);
        System.out.println(Arrays.toString(values));
        MemorySegment.copy(b, JAVA_INT, 4, values, 0, 5);
        System.out.println(Arrays.toString(values));

        short[] words = new short[12];
        MemorySegment dest = MemorySegment.ofArray(words);
        dest.copyFrom(a.asReadOnly());
        System.out.println(dest.mismatch(a));
        values[3] = 0x11223344;
        System.out.println(dest.mismatch(a) + " " + MemorySegment.mismatch(dest, 4, 24, a, 4, 24));
        MemorySegment.copy(a, 1, dest, 3, 13);
        System.out.println(Arrays.toString(words));
        MemorySegment.copy(a, JAVA_INT.withOrder(ByteOrder.BIG_ENDIAN), 0, dest,
                JAVA_INT_UNALIGNED.withOrder(ByteOrder.LITTLE_ENDIAN), 0, 6);
        System.out.println(Arrays.toString(words));
        long[] out = new long[3];
        MemorySegment.copy(dest, JAVA_LONG_UNALIGNED.withOrder(ByteOrder.BIG_ENDIAN), 0, out, 0, 3);
        System.out.println(Arrays.toString(out));
        MemorySegment.copy(out, 1, dest, JAVA_LONG_UNALIGNED.withOrder(ByteOrder.LITTLE_ENDIAN), 1, 2);
        bytes(dest);
        try (Arena arena = Arena.ofConfined()) {
            MemorySegment nativeCopy = arena.allocate(24);
            nativeCopy.copyFrom(dest);
            a.fill((byte) 0).copyFrom(nativeCopy);
            System.out.println(dest.mismatch(a) + " " + Arrays.toString(values));
        }
    }

    // The byte range can start partway through an array element. Verify
    // both copy directions, including byte swaps over overlapping ranges.
    private static void overlappingCopies() {
        long hash = 0;
        int count = 0;
        for (int offset = 0; offset < 12; offset++) {
            for (int index = 0; index < 5; index++) {
                for (int length = 0; length <= 3; length++) {
                    for (int mode = 0; mode < 4; mode++) {
                        int[] data = {1, 432, -21234, 0x44556677, 827, 22, 512};
                        MemorySegment view = MemorySegment.ofArray(data);
                        var layout = JAVA_INT_UNALIGNED.withOrder((mode & 1) == 0
                                ? ByteOrder.LITTLE_ENDIAN : ByteOrder.BIG_ENDIAN);
                        if ((mode & 2) == 0) {
                            MemorySegment.copy(data, index, view, layout, offset, length);
                        } else {
                            MemorySegment.copy(view, layout, offset, data, index, length);
                        }
                        hash = 31 * hash + Arrays.hashCode(data);
                        count++;
                    }
                }
            }
        }
        System.out.println("overlap " + count + " " + hash);
    }

    private static void strings() {
        long[] data = new long[4];
        MemorySegment segment = MemorySegment.ofArray(data).fill((byte) -1);
        segment.setString(3, "Aéあ😀");
        System.out.println(segment.asReadOnly().getString(3) + " " + Arrays.toString(data));
        segment.asSlice(1).setString(2, "β文", UTF_16BE);
        System.out.println(segment.getString(3, UTF_16BE) + " " + Arrays.toString(data));
        data[0] = 0;
        System.out.println(segment.getString(3).length());
        attempt("bounds", () -> segment.setString(31, "abc"));
        attempt("read-only", () -> segment.asReadOnly().setString(0, "abc"));
    }

    public static void main(String[] args) {
        aliases();
        copies();
        overlappingCopies();
        strings();
        MemorySegment empty = MemorySegment.ofArray(new double[0]);
        System.out.println(empty.byteSize() + " " + empty.maxByteAlignment());
        attempt("null", () -> MemorySegment.ofArray((int[]) null));
    }
}
