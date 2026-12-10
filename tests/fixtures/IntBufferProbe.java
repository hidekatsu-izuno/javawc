import java.nio.Buffer;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.IntBuffer;
import java.lang.reflect.Method;
import java.util.Arrays;

public class IntBufferProbe {
    private static void expectedFailure(Runnable operation) {
        try {
            operation.run();
            throw new AssertionError("expected buffer operation to fail");
        } catch (RuntimeException failure) {
            System.out.println(failure.getClass().getSimpleName());
        }
    }

    private static void state(String label, IntBuffer buffer) {
        System.out.println(label + ":" + buffer.getClass().getName() + ":"
                + buffer.position() + "/" + buffer.limit() + "/" + buffer.capacity()
                + ":" + buffer.order() + ":" + buffer.isReadOnly()
                + ":" + buffer.isDirect() + ":" + buffer.hasArray());
    }

    private static void byteViews() {
        byte[] bytes = new byte[18];
        ByteBuffer source = ByteBuffer.wrap(bytes, 2, 14);
        source.position(3);
        source.mark();
        IntBuffer big = source.asIntBuffer();
        source.order(ByteOrder.LITTLE_ENDIAN);
        IntBuffer little = source.asIntBuffer();
        state("big", big);
        state("little", little);
        big.put(0, 0x01020304).put(0x90abcdef);
        little.put(1, 0x11223344);
        System.out.println("shared:" + big.position() + ":" + little.position() + ":"
                + source.position() + ":" + source.limit() + ":" + Arrays.toString(bytes));
        source.reset();
        bytes[14] = 0x7e;
        source.put(11, (byte) 0xff);
        System.out.println("updates:" + Integer.toHexString(big.get(2))
                + ":" + Integer.toHexString(little.get(2)));
        IntBuffer slice = little.slice();
        state("slice", slice);
        slice.position(1);
        slice.mark();
        IntBuffer copy = slice.duplicate();
        copy.get();
        copy.reset();
        System.out.println("mark:" + copy.position() + ":" + slice.position());
        IntBuffer ro = big.asReadOnlyBuffer();
        state("ro", ro);
        expectedFailure(() -> ro.put(100, 1));
        expectedFailure(ro::array);
        expectedFailure(big::arrayOffset);
        int[] output = { -1, -1, -1, -1, -1 };
        little.get(output, 1, 3);
        System.out.println("bulk-read:" + Arrays.toString(output));
        expectedFailure(little::get);
        expectedFailure(() -> big.get(-1));
        expectedFailure(() -> big.get(3));
        big.clear();
        big.put(new int[] { 101, 102, 103 });
        expectedFailure(() -> big.put(104));
        big.position(1);
        big.limit(3);
        big.mark();
        big.compact();
        state("compact-byte", big);
        expectedFailure(big::reset);
        System.out.println("compact-values:" + big.get(0) + ":" + big.get(1) + ":" + big.get(2));
        ByteBuffer advanced = ByteBuffer.wrap(bytes);
        advanced.position(5);
        ByteBuffer clipped = advanced.slice().order(ByteOrder.LITTLE_ENDIAN);
        IntBuffer nested = clipped.asIntBuffer();
        nested.put(0, 0x10203040);
        System.out.println("nested:" + clipped.capacity() + ":" + nested.capacity()
                + ":" + Arrays.toString(Arrays.copyOfRange(bytes, 5, 9)));
        source.position(14);
        state("short", source.asIntBuffer());
    }

    private static void heap() {
        int[] values = { -1, 1, 2, 3, -1 };
        IntBuffer wrapped = IntBuffer.wrap(values, 1, 3);
        state("wrap", wrapped);
        System.out.println("array:" + (wrapped.array() == values) + ":" + wrapped.arrayOffset()
                + ":" + wrapped.get(0));
        IntBuffer slice = wrapped.slice();
        state("heap-slice", slice);
        System.out.println("slice-array:" + (slice.array() == values) + ":" + slice.arrayOffset());
        slice.put(new int[] { 10, 11, 12, 13 }, 1, 2);
        slice.position(1);
        slice.compact();
        System.out.println("heap-compact:" + Arrays.toString(values) + ":" + slice.position());
        IntBuffer ro = wrapped.asReadOnlyBuffer();
        state("heap-ro", ro);
        expectedFailure(ro::array);
        expectedFailure(ro::arrayOffset);
        expectedFailure(ro::compact);
        expectedFailure(() -> IntBuffer.allocate(-1));
        expectedFailure(() -> IntBuffer.wrap(values, Integer.MAX_VALUE, 1));
        expectedFailure(() -> IntBuffer.wrap(null));
        IntBuffer allocated = IntBuffer.allocate(2);
        allocated.put(21).put(22);
        Buffer polymorphic = allocated;
        polymorphic.flip();
        System.out.println("allocated:" + allocated.get() + ":" + allocated.get()
                + ":" + polymorphic.remaining() + ":" + (polymorphic.array() == allocated.array()));
    }

    private static void direct() {
        ByteBuffer source = ByteBuffer.allocateDirect(13);
        source.position(1);
        IntBuffer big = source.asIntBuffer();
        IntBuffer little = source.order(ByteOrder.LITTLE_ENDIAN).asIntBuffer();
        state("direct-big", big);
        state("direct-little", little);
        state("direct-ro", little.asReadOnlyBuffer());
        big.put(0, 0x01020304);
        int value = little.get();
        little.put(1, 0x10203040);
        System.out.println("direct-values:" + Integer.toHexString(value) + ":"
                + Integer.toHexString(big.get(1)) + ":" + source.position());
        expectedFailure(little::array);
    }

    private static void valuesAndTransfers() {
        IntBuffer little = ByteBuffer.allocate(16).order(ByteOrder.LITTLE_ENDIAN).asIntBuffer();
        little.put(17).put(-1).put(99).flip();
        IntBuffer heap = IntBuffer.allocate(4);
        heap.position(1);
        heap.put(little);
        System.out.println("transfer:" + little.position() + ":" + heap.position()
                + ":" + Arrays.toString(heap.array()));
        heap.position(1);
        little.position(0);
        System.out.println("value:" + heap.equals(little) + ":" + little.equals(heap)
                + ":" + little.hashCode() + ":" + heap.hashCode()
                + ":" + heap.compareTo(little) + ":" + heap);
        IntBuffer prefix = IntBuffer.wrap(new int[] { 17, -1 });
        IntBuffer lower = IntBuffer.wrap(new int[] { 17, Integer.MIN_VALUE });
        Comparable<IntBuffer> comparable = heap;
        System.out.println("compare:" + comparable.compareTo(prefix) + ":" + heap.compareTo(lower)
                + ":" + heap.equals(null) + ":" + heap.equals("buffer"));
        IntBuffer overlap = IntBuffer.wrap(new int[] { 1, 2, 3, 4, 5 });
        IntBuffer source = overlap.duplicate();
        source.limit(4);
        overlap.position(1);
        overlap.put(source);
        System.out.println("array-overlap:" + Arrays.toString(overlap.array()) + ":" + source.position());
        expectedFailure(() -> overlap.put(overlap));
        expectedFailure(() -> IntBuffer.allocate(1).put(heap));
    }

    private static void modern() throws Exception {
        try {
            Method mismatch = IntBuffer.class.getDeclaredMethod("mismatch", IntBuffer.class);
            IntBuffer buffer = IntBuffer.wrap(new int[] { 5, 6 });
            System.out.println("mismatch:" + mismatch.invoke(buffer, IntBuffer.wrap(new int[] { 5, 7 }))
                    + ":" + mismatch.invoke(buffer, IntBuffer.wrap(new int[] { 5 }))
                    + ":" + mismatch.invoke(buffer, buffer));
        } catch (NoSuchMethodException olderRelease) {
            System.out.println("mismatch unavailable");
        }

        try {
            Method slice = IntBuffer.class.getDeclaredMethod("slice", int.class, int.class);
            Method put = IntBuffer.class.getDeclaredMethod("put", int.class, int[].class, int.class, int.class);
            Method get = IntBuffer.class.getDeclaredMethod("get", int.class, int[].class, int.class, int.class);
            IntBuffer view = ByteBuffer.allocate(24).order(ByteOrder.LITTLE_ENDIAN).asIntBuffer();
            view.position(3);
            IntBuffer selected = (IntBuffer) slice.invoke(view, 1, 3);
            put.invoke(selected, 0, new int[] { 11, 22, 33, 44 }, 1, 2);
            int[] dest = { -1, -1, -1, -1, -1 };
            get.invoke(view, 1, dest, 2, 3);
            System.out.println("indexed-array:" + Arrays.toString(dest) + ":"
                    + view.position() + ":" + selected.position());
        } catch (NoSuchMethodException olderRelease) {
            System.out.println("indexed arrays unavailable");
        }

        try {
            Method transfer = IntBuffer.class.getDeclaredMethod("put",
                    int.class, IntBuffer.class, int.class, int.class);
            byte[] bytes = new byte[17];
            ByteBuffer parent = ByteBuffer.wrap(bytes);
            IntBuffer big = parent.asIntBuffer();
            big.put(new int[] { 0x10203040, 0x11223344, 0x55667788, 0x76543210 });
            parent.position(1);
            IntBuffer little = parent.order(ByteOrder.LITTLE_ENDIAN).asIntBuffer();
            transfer.invoke(little, 1, big, 0, 3);
            int[] written = { little.get(1), little.get(2), little.get(3) };
            System.out.println("indexed-overlap:" + Arrays.toString(written) + ":"
                    + big.position() + ":" + little.position());
        } catch (NoSuchMethodException olderRelease) {
            System.out.println("indexed transfers unavailable");
        }
    }

    public static void main(String[] args) throws Exception {
        byteViews();
        heap();
        direct();
        valuesAndTransfers();
        modern();
    }
}
