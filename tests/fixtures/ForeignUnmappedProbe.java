import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import java.nio.ByteBuffer;

public class ForeignUnmappedProbe {
    private static void inspect(String label, MemorySegment segment) {
        System.out.println(label + " mapped=" + segment.isMapped());
        try {
            System.out.println("loaded=" + segment.isLoaded());
        } catch (UnsupportedOperationException ex) {
            System.out.println("isLoaded " + ex.getMessage());
        }
        try {
            segment.load();
        } catch (UnsupportedOperationException ex) {
            System.out.println("load " + ex.getMessage());
        }
        try {
            segment.unload();
        } catch (UnsupportedOperationException ex) {
            System.out.println("unload " + ex.getMessage());
        }
        try {
            segment.force();
        } catch (UnsupportedOperationException ex) {
            System.out.println("force " + ex.getMessage());
        }
    }

    public static void main(String[] args) {
        MemorySegment heap = MemorySegment.ofArray(new byte[8]);
        inspect("heap", heap);
        inspect("heap slice", heap.asSlice(2, 4).asReadOnly());
        inspect("direct buffer", MemorySegment.ofBuffer(ByteBuffer.allocateDirect(8)));
        inspect("null", MemorySegment.NULL);
        inspect("raw", MemorySegment.ofAddress(4096));
        MemorySegment allocation;
        MemorySegment slice;
        try (Arena arena = Arena.ofConfined()) {
            allocation = arena.allocate(8);
            slice = allocation.asSlice(1, 3).asReadOnly();
            inspect("confined", allocation);
            inspect("confined slice", slice);
        }
        inspect("closed", allocation);
        inspect("closed slice", slice);
    }
}
