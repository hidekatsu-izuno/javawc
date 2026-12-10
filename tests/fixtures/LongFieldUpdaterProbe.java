import java.util.concurrent.atomic.AtomicLongFieldUpdater;

public final class LongFieldUpdaterProbe {
    private volatile long value;
    public volatile int narrower;

    public static void main(String[] args) {
        AtomicLongFieldUpdater<LongFieldUpdaterProbe> updater =
                AtomicLongFieldUpdater.newUpdater(LongFieldUpdaterProbe.class, "value");
        LongFieldUpdaterProbe instance = new LongFieldUpdaterProbe();
        long start = 0x1_2345_6789_abcdL;
        updater.lazySet(instance, start);
        System.out.println(updater.get(instance) + ":" + instance.value);
        System.out.println(updater.compareAndSet(instance, (int) start, 1L));
        System.out.println(updater.compareAndSet(instance, start, Long.MAX_VALUE));
        System.out.println(updater.getAndIncrement(instance) + ":" + instance.value);
        System.out.println(updater.getAndAdd(instance, 0x1_0000_0000L));
        System.out.println(updater.decrementAndGet(instance));
        System.out.println(updater.getAndSet(instance, 25L));
        int[] invokes = {0};
        System.out.println(updater.getAndUpdate(instance, old -> {
            if (invokes[0]++ == 0) {
                instance.value = 2L;
            }
            return old + 0x2_0000_0000L;
        }) + ":" + invokes[0] + ":" + instance.value);
        System.out.println(updater.accumulateAndGet(instance, 7L, (left, right) -> left * right));
        for (String field : new String[] {"narrower", "missing"}) {
            try {
                AtomicLongFieldUpdater.newUpdater(LongFieldUpdaterProbe.class, field);
            } catch (RuntimeException failure) {
                System.out.println(failure.getClass().getSimpleName() + ":" + failure.getMessage());
            }
        }
        try {
            AtomicLongFieldUpdater.newUpdater(null, "value");
        } catch (RuntimeException failure) {
            System.out.println(failure.getMessage());
        }
    }
}
