import java.lang.foreign.Arena;
import java.lang.foreign.MemorySegment;
import static java.lang.foreign.ValueLayout.*;

public class ForeignOverflowProbe {
    static int failures;

    static void check(int id, boolean ok) {
        if (!ok) failures++;
        System.out.println("JDK-" + id + (ok ? " PASS" : " FAIL"));
    }

    static boolean rejects(Runnable action) {
        try {
            action.run();
            return false;
        } catch (IndexOutOfBoundsException expected) {
            return true;
        }
    }

    public static void main(String[] args) {
        MemorySegment src = MemorySegment.ofArray(new long[]{23});
        MemorySegment dst = MemorySegment.ofArray(new long[]{42});
        long n = 1L << 61;
        boolean read = rejects(() -> src.getAtIndex(JAVA_LONG, n));
        boolean write = rejects(() -> dst.setAtIndex(JAVA_LONG, -n, 99));
        check(8389631, read && write && dst.get(JAVA_LONG, 0) == 42);
        dst.set(JAVA_LONG, 0, 42);
        boolean zero = rejects(() -> MemorySegment.copy(src, JAVA_LONG, 0, dst, JAVA_LONG, 0, n));
        boolean one = rejects(() -> MemorySegment.copy(src, JAVA_LONG, 0, dst, JAVA_LONG, 0, n + 1));
        check(8389627, rejects(() -> MemorySegment.copy(src, JAVA_INT, 0, dst, JAVA_INT, 0, 1L << 62))
                && zero && one && dst.get(JAVA_LONG, 0) == 42);
        MemorySegment.copy(src, JAVA_LONG, 0, dst, JAVA_LONG, 0, 1);
        if (dst.getAtIndex(JAVA_LONG, 0) != 23) throw new AssertionError();
        try (Arena arena = Arena.ofConfined()) {
            if (arena.allocateFrom(JAVA_LONG, src, JAVA_LONG, 0, 1).get(JAVA_LONG, 0) != 23)
                throw new AssertionError();
            try {
                arena.allocateFrom(JAVA_LONG, src, JAVA_LONG, 0, n);
                check(8389633, false);
            } catch (IllegalArgumentException expected) {
                check(8389633, true);
            }
        }
        if (failures != 0) throw new AssertionError(failures);
    }
}
