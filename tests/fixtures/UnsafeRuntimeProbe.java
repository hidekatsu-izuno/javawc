import java.lang.reflect.Field;
import java.nio.ByteBuffer;
import java.util.concurrent.locks.LockSupport;
import sun.misc.Unsafe;

@SuppressWarnings("removal")
public class UnsafeRuntimeProbe {
    private static void check(boolean condition, String label) {
        if (!condition) throw new AssertionError(label);
    }

    private static void permits(Unsafe u) {
        Thread self = Thread.currentThread();
        LockSupport.parkNanos(1L);
        u.park(false, 1L);
        u.park(true, 1L);
        u.unpark(null);

        // Exercise the shared thread permit in both directions. A lost
        // permit can only delay the test until the bounded park expires.
        long timeout = 2_000_000_000L;
        long start = System.nanoTime();
        u.unpark(self);
        LockSupport.parkNanos(timeout);
        check(System.nanoTime() - start < timeout, "Unsafe to LockSupport permit");
        start = System.nanoTime();
        LockSupport.unpark(self);
        u.park(false, timeout);
        check(System.nanoTime() - start < timeout, "LockSupport to Unsafe permit");
        long deadline = System.currentTimeMillis() + 2000;
        u.unpark(self);
        u.park(true, deadline);
        check(System.currentTimeMillis() < deadline, "absolute park permit");
        System.out.println("thread permits passed");
    }

    private static void badCount(Unsafe u, double[] destination, int count) {
        try {
            u.getLoadAverage(destination, count);
            throw new AssertionError("accepted invalid count");
        } catch (ArrayIndexOutOfBoundsException expected) {}
    }

    private static void load(Unsafe u) {
        for (int count = 0; count <= 3; count++) {
            double[] values = {-1, -1, -1, -1};
            check(u.getLoadAverage(values, count) == count, "load count");
            for (int i = 0; i < count; i++) {
                check(values[i] >= 0 && Double.isFinite(values[i]), "load value");
            }
            for (int i = count; i < values.length; i++) {
                check(values[i] == -1, "load wrote past count");
            }
        }
        badCount(u, new double[3], -1);
        badCount(u, new double[4], 4);
        badCount(u, new double[1], 2);
        try {
            u.getLoadAverage(null, 1);
            throw new AssertionError("accepted null load destination");
        } catch (NullPointerException expected) {}
        System.out.println("load averages passed");
    }

    private static void rejected(Unsafe u, ByteBuffer buffer) {
        try {
            u.invokeCleaner(buffer);
            throw new AssertionError("cleaned heap buffer or view");
        } catch (IllegalArgumentException expected) {}
    }

    private static void cleaner(Unsafe u) {
        rejected(u, ByteBuffer.allocate(8));
        ByteBuffer direct = ByteBuffer.allocateDirect(16);
        direct.putInt(0, 42);
        rejected(u, direct.slice());
        rejected(u, direct.duplicate());
        rejected(u, direct.asReadOnlyBuffer());
        check(direct.getInt(0) == 42, "owner invalidated by view");
        u.invokeCleaner(direct);
        u.invokeCleaner(direct);
        try {
            u.invokeCleaner(null);
            throw new AssertionError("accepted null buffer");
        } catch (NullPointerException expected) {}
        System.out.println("buffer cleaners passed");
    }

    public static void main(String[] args) throws Exception {
        Field field = Unsafe.class.getDeclaredField("theUnsafe");
        field.setAccessible(true);
        Unsafe u = (Unsafe) field.get(null);
        permits(u);
        load(u);
        cleaner(u);
    }
}
