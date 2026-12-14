import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.SegmentAllocator;
import java.util.Arrays;
import static java.lang.foreign.ValueLayout.*;

public class ForeignSlicingProbe {
    private static void attempt(Runnable action) {
        try {
            action.run();
            System.out.println("ok");
        } catch (RuntimeException ex) {
            System.out.println(ex.getClass().getName());
        }
    }

    private static void report(MemorySegment root, MemorySegment part) {
        System.out.println((part.address() - root.address()) + " " + part.byteSize()
                + " " + (root.scope() == part.scope()) + " " + part.isNative());
    }

    private static void identity(MemorySegment source, SegmentAllocator prefix, SegmentAllocator slices) {
        System.out.println((source == prefix) + " " + (prefix == SegmentAllocator.prefixAllocator(source))
                + " " + (source instanceof SegmentAllocator) + " " + (prefix instanceof MemorySegment));
        System.out.println((source != slices) + " " + (slices != SegmentAllocator.slicingAllocator(source)));
    }

    private static void heap() {
        byte[] bytes = new byte[10];
        MemorySegment root = MemorySegment.ofArray(bytes);
        MemorySegment region = root.asSlice(1, 8);
        attempt(() -> SegmentAllocator.slicingAllocator(null));
        attempt(() -> SegmentAllocator.prefixAllocator(null));
        attempt(() -> SegmentAllocator.slicingAllocator(region.asReadOnly()));
        attempt(() -> SegmentAllocator.prefixAllocator(region.asReadOnly()));

        SegmentAllocator slices = SegmentAllocator.slicingAllocator(region);
        SegmentAllocator prefix = SegmentAllocator.prefixAllocator(region);
        identity(region, prefix, slices);
        MemorySegment first = slices.allocate(3);
        first.fill((byte) 7);
        report(root, first);
        attempt(() -> slices.allocate(2, 2));
        attempt(() -> slices.allocate(Long.MAX_VALUE, 1));
        attempt(() -> slices.allocate(-1, 1));
        attempt(() -> slices.allocate(32, 0));
        attempt(() -> slices.allocate(32, 3));
        attempt(() -> slices.allocate(32, Long.MIN_VALUE));
        report(root, slices.allocateFrom(JAVA_BYTE, (byte) 2, (byte) 3));
        report(root, slices.allocate(3, 1));
        report(root, slices.allocate(0));
        attempt(() -> slices.allocate(1));

        report(root, prefix.allocate(8, 1));
        MemorySegment readOnly = region.asReadOnly();
        SegmentAllocator direct = (SegmentAllocator) readOnly;
        System.out.println(direct.allocate(1).isReadOnly());
        attempt(() -> prefix.allocate(9));
        attempt(() -> prefix.allocate(2, 2));
        attempt(() -> prefix.allocate(-1));
        MemorySegment alias = prefix.allocate(2);
        alias.fill((byte) 9);
        report(root, alias);
        System.out.println(Arrays.toString(bytes));
        System.out.println(Arrays.toString(first.toArray(JAVA_BYTE)));
    }

    private static void nativeViews() {
        Arena arena = Arena.ofConfined();
        MemorySegment root = arena.allocate(48, 16);
        MemorySegment region = root.asSlice(3, 29);
        SegmentAllocator slices = SegmentAllocator.slicingAllocator(region);
        report(root, slices.allocate(1));
        report(root, slices.allocate(0, 8));
        report(root, slices.allocate(1));
        attempt(() -> slices.allocate(17, 16));
        report(root, slices.allocateFrom(JAVA_INT, 123));
        report(root, slices.allocate(JAVA_LONG, 2));
        System.out.println(root.get(JAVA_INT, 12));
        attempt(() -> slices.allocate(1));
        SegmentAllocator prefix = SegmentAllocator.prefixAllocator(region);
        identity(region, prefix, slices);
        attempt(() -> prefix.allocate(JAVA_INT));
        report(root, prefix.allocate(4));
        SegmentAllocator aligned = SegmentAllocator.prefixAllocator(root);
        MemorySegment value = aligned.allocateFrom(JAVA_INT, 12);
        report(root, value);
        report(root, aligned.allocateFrom(JAVA_INT, 34));
        System.out.println(value.get(JAVA_INT, 0));

        arena.close();
        MemorySegment expired = aligned.allocate(1);
        System.out.println(expired.scope().isAlive());
        attempt(() -> expired.get(JAVA_BYTE, 0));
        attempt(() -> SegmentAllocator.slicingAllocator(root).allocate(1));
        attempt(() -> aligned.allocateFrom(JAVA_BYTE, (byte) 1));
    }

    public static void main(String[] args) {
        heap();
        nativeViews();
    }
}
