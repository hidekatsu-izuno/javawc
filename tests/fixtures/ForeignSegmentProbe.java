import java.lang.foreign.MemorySegment;
import static java.lang.foreign.ValueLayout.JAVA_BYTE;

public class ForeignSegmentProbe {
    static void show(byte[] data) {
        for (byte value : data) System.out.print(value + " ");
        System.out.println();
    }
    public static void main(String[] args) {
        byte[] data = {1, 2, 3, 4, 5, 6};
        MemorySegment segment = MemorySegment.ofArray(data);
        MemorySegment part = segment.asSlice(1, 4);
        System.out.println(part.address() + " " + part.byteSize() + " " + part.maxByteAlignment());
        System.out.println((part.heapBase().get() == data) + " " + part.isMapped() + " " + part.isNative());
        System.out.println(part.fill((byte)-2) == part);
        data[2] = 42;
        show(data);
        MemorySegment.copy(segment, 0, segment, 1, 5);
        show(data);
        MemorySegment ro = part.asReadOnly();
        System.out.println(ro.isReadOnly() + " " + ro.heapBase().isPresent() + " " + ro.asSlice(2).byteSize());
        System.out.println(ro.mismatch(part));
        System.out.println(part.mismatch(segment));
        System.out.println(segment.mismatch(segment.asSlice(0, 3)));
        try { ro.fill((byte)4); } catch (IllegalArgumentException ex) { System.out.println("readonly"); }
        try { part.asSlice(1, Long.MAX_VALUE); } catch (IndexOutOfBoundsException ex) { System.out.println("limit"); }
        try { part.asSlice(-1); } catch (IndexOutOfBoundsException ex) { System.out.println("negative"); }
        byte[] copy = new byte[5];
        System.out.println(MemorySegment.ofArray(copy).copyFrom(ro).byteSize());
        show(copy);
        System.out.println(part.asByteBuffer().remaining());
        part.asByteBuffer().put(0,(byte)88);
        show(data);
        System.out.println(ro.asByteBuffer().isReadOnly());
        System.out.println(JAVA_BYTE.byteSize() + " " + JAVA_BYTE.byteAlignment());
        part.set(JAVA_BYTE, 1, (byte)-123);
        part.setAtIndex(JAVA_BYTE, 0, (byte)12);
        System.out.println(ro.get(JAVA_BYTE, 0) + " " + ro.getAtIndex(JAVA_BYTE, 1));
        byte[] snapshot = ro.toArray(JAVA_BYTE);
        part.fill((byte)1);
        show(snapshot);
        show(data);
        try { part.get(JAVA_BYTE, 4); } catch (IndexOutOfBoundsException ex) { System.out.println("end"); }
        try { ro.set(JAVA_BYTE, 0, (byte)4); } catch (IllegalArgumentException ex) { System.out.println("readonly"); }
        try { MemorySegment.copy(part, 0, segment, 3, 4); } catch (IndexOutOfBoundsException ex) { System.out.println("dst"); }
        try { MemorySegment.copy(part, 0, segment, 0, -1); } catch (IndexOutOfBoundsException ex) { System.out.println("len"); }
        show(data);
        MemorySegment again = MemorySegment.ofArray(data);
        System.out.println(segment.scope().isAlive() + " " + ro.isAccessibleBy(Thread.currentThread()));
        System.out.println((segment.scope() == again.scope()) + " " + (part.scope() == ro.scope()));
        System.out.println(segment.scope().equals(again.scope()) + " " + segment.scope().equals(MemorySegment.ofArray(copy).scope()));
        System.out.println(segment.equals(again.asSlice(0, 1)) + " " + part.equals(ro) + " " + part.equals(segment));
        System.out.println(part.hashCode() == ro.hashCode());
        System.out.println(segment.scope().hashCode() == again.scope().hashCode());
        MemorySegment overlap = ro.asOverlappingSlice(again.asSlice(3)).get();
        System.out.println(overlap.address() + " " + overlap.byteSize() + " " + overlap.isReadOnly());
        System.out.println(part.asOverlappingSlice(again.asSlice(5)).isPresent());
        System.out.println(part.asOverlappingSlice(MemorySegment.ofArray(copy)).isPresent());
    }
}
