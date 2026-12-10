import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLongArray;

public final class AtomicLongArrayProbe {
    private static void failure(Runnable operation) {
        try {
            operation.run();
        } catch (RuntimeException failure) {
            System.out.println(failure.getClass().getSimpleName() + " " + failure.getMessage());
        }
    }

    public static void main(String[] args) throws ReflectiveOperationException {
        long[] source = {742L, Long.MIN_VALUE, 0L};
        AtomicLongArray values = new AtomicLongArray(source);
        source[0] = 0L;
        System.out.println(values.length() + " " + values);
        values.lazySet(2, 15);
        System.out.println(values.getAndSet(0, 4) + " " + values.get(2));
        System.out.println(values.compareAndSet(0, 3, 9) + " " + values.compareAndSet(0, 4, -9));
        System.out.println(values.decrementAndGet(1) + " " + values.getAndIncrement(1));
        System.out.println(values.getAndAdd(2, 7) + " " + values.addAndGet(2, -1));
        System.out.println(values.getAndUpdate(2, number -> number + 10) + " " + values.get(2));
        System.out.println(values.getAndAccumulate(2, 4, (old, operand) -> old - operand));
        System.out.println(values.accumulateAndGet(2, 5, (old, operand) -> old * operand));
        AtomicInteger calls = new AtomicInteger();
        System.out.println(values.updateAndGet(0, old -> {
            if (calls.getAndIncrement() == 0) {
                values.set(0, 100);
            }
            return old + 1;
        }) + " " + calls + " " + values);
        System.out.println(new AtomicLongArray(0));
        failure(() -> new AtomicLongArray(-2));
        failure(() -> new AtomicLongArray((long[]) null));
        failure(() -> values.get(-1));
        failure(() -> values.compareAndSet(3, 0, 1));
        failure(() -> values.getAndUpdate(3, null));
        failure(() -> values.getAndUpdate(0, null));
        failure(() -> values.getAndAccumulate(0, 0, null));

        Field storage = AtomicLongArray.class.getDeclaredField("array");
        System.out.println(storage.getType().getName());
        try {
            storage.get(values);
        } catch (IllegalAccessException expected) {
            System.out.println(expected.getClass().getSimpleName());
        }

        try {
            Class<AtomicLongArray> type = AtomicLongArray.class;
            Method plain = type.getMethod("getPlain", int.class);
            type.getMethod("setRelease", int.class, long.class).invoke(values, 1, 87L);
            Method compare = type.getMethod("compareAndExchangeAcquire", int.class, long.class, long.class);
            System.out.println(plain.invoke(values, 1) + " " + compare.invoke(values, 1, 0L, 63L)
                    + " " + compare.invoke(values, 1, 87L, 63L) + " " + values.get(1));
        } catch (NoSuchMethodException unavailable) {
            System.out.println("access modes unavailable");
        }
    }
}
