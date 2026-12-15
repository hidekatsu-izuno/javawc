import java.lang.reflect.Field;
import sun.misc.Unsafe;

// Guest-only checks. Invalid native addresses must never reach the reference JVM.
@SuppressWarnings("removal")
public class UnsafeGuestBoundsProbe {
    public static void main(String[] args) throws Exception {
        Field f = Unsafe.class.getDeclaredField("theUnsafe");
        f.setAccessible(true);
        Unsafe u = (Unsafe) f.get(null);
        long p = u.allocateMemory(8);
        u.putLong(p, 42);
        try {
            u.putInt(p + 7, 123);
            throw new AssertionError("write crosses allocation");
        } catch (IllegalArgumentException expected) {}
        try {
            u.freeMemory(p + 1);
            throw new AssertionError("interior free");
        } catch (IllegalArgumentException expected) {}
        try {
            u.reallocateMemory(p, -1);
            throw new AssertionError("negative size");
        } catch (IllegalArgumentException expected) {}
        if (u.getLong(p) != 42) throw new AssertionError("lost original data");
        byte[] bytes = {1, 2, 3, 4};
        try {
            u.copyMemory(null, p, bytes, Unsafe.ARRAY_BYTE_BASE_OFFSET, 5);
            throw new AssertionError("array overrun");
        } catch (IllegalArgumentException expected) {}
        if (bytes[0] != 1 || bytes[3] != 4) throw new AssertionError("partial write");
        u.freeMemory(p);
        try {
            u.getLong(p);
            throw new AssertionError("retired address");
        } catch (IllegalArgumentException expected) {}
        System.out.println("guest bounds passed");
    }
}
