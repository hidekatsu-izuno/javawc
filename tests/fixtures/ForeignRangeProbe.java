import java.lang.foreign.MemorySegment;
import static java.lang.foreign.ValueLayout.JAVA_BYTE;

public class ForeignRangeProbe {
    static void compare(MemorySegment a, long af, long at, MemorySegment b, long bf, long bt) {
        try {
            System.out.println(MemorySegment.mismatch(a, af, at, b, bf, bt));
        } catch (NullPointerException expected) {
            System.out.println("null");
        } catch (IndexOutOfBoundsException expected) {
            System.out.println("bounds");
        }
    }

    static void slice(MemorySegment segment, long offset, long size, long alignment) {
        try {
            MemorySegment view = segment.asSlice(offset, size, alignment);
            System.out.println(view.address() + ":" + view.byteSize() + ":" + view.isReadOnly()
                    + ":" + (view.scope() == segment.scope()));
        } catch (IndexOutOfBoundsException expected) {
            System.out.println("bounds");
        } catch (IllegalArgumentException expected) {
            System.out.println("alignment");
        }
    }

    public static void main(String[] args) {
        byte[] data = {0, 1, 2, -1, 1, 2, -1, 9};
        MemorySegment root = MemorySegment.ofArray(data);
        MemorySegment a = root.asSlice(1, 6, 1);
        MemorySegment b = MemorySegment.ofArray(new byte[]{9, 8, 1, 2, -1, 4}).asReadOnly();
        compare(a, 0, 3, b, 2, 5);
        compare(a, 3, 6, b, 2, 5);
        compare(a, 1, 3, b, 2, 4);
        compare(a, 0, 4, b, 2, 6);
        compare(a, 0, 3, b, 2, 6);
        compare(a, 0, 5, b, 2, 5);
        compare(a, 0, 3, a, 3, 6);
        compare(a, 6, 6, b, 0, 0);
        compare(a, 6, 6, b, 0, 1);
        compare(a, 0, 1, b, 6, 6);
        compare(a, 0, 0, b, 0, 7);
        compare(a, -1, 1, b, 0, 0);
        compare(a, 2, 1, b, 1, 1);
        compare(a, 0, 1, b, 2, 1);
        compare(a, 0, 1, b, Long.MIN_VALUE, Long.MIN_VALUE);
        compare(a, 0, Long.MAX_VALUE, b, 0, 0);
        compare(a, 1, Long.MIN_VALUE, b, 0, 0);
        compare(a, 1L << 32, 1L << 32, b, 0, 0);
        compare(null, 0, 0, b, 0, 0);
        compare(a, 0, 7, null, 0, 0);

        slice(a, 0, 6, 1);
        slice(b, 1, 2, 1);
        slice(a, 6, 0, 1);
        slice(root, 0, 8, 2);
        slice(root, 0, 0, 8);
        slice(root, 0, 0, 0);
        slice(a, 1, 3, 3);
        slice(a, 1, 2, -1);
        slice(a, 1, 1, Long.MIN_VALUE);
        slice(a, 1, 1, (1L << 32) + 1);
        slice(a, 6, 1, 0);
        slice(a, Long.MAX_VALUE, 1, -1);
        slice(a, 1, -1, 1);
        slice(a, 1, Long.MAX_VALUE, 1);
        MemorySegment view = a.asSlice(2, 2, 1);
        view.set(JAVA_BYTE, 0, (byte) 42);
        System.out.println(data[3] + ":" + (view.heapBase().get() == data));
        compare(a, 0, 3, a, 3, 6);

        byte[] left = new byte[1032];
        byte[] right = new byte[1032];
        right[1031] = -128;
        compare(MemorySegment.ofArray(left), 5, 1031, MemorySegment.ofArray(right), 6, 1032);
    }
}
