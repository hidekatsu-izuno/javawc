import java.util.concurrent.atomic.AtomicIntegerFieldUpdater;

public final class IntegerFieldUpdaterProbe {
    public static final class Counter {
        private static final AtomicIntegerFieldUpdater<Counter> PRIVATE =
                AtomicIntegerFieldUpdater.newUpdater(Counter.class, "hidden");
        public volatile int value;
        private volatile int hidden;
        public int plain;
        public volatile long wide;
        public static volatile int global;
    }

    private static final class AddTask implements Runnable {
        private final Counter counter;
        private final AtomicIntegerFieldUpdater<Counter> updater;

        AddTask(Counter counter, AtomicIntegerFieldUpdater<Counter> updater) {
            this.counter = counter;
            this.updater = updater;
        }

        public void run() {
            for (int index = 0; index < 100; index++) {
                updater.incrementAndGet(counter);
            }
        }
    }

    public static void main(String[] args) throws InterruptedException {
        String name = args.length == 0 ? "value" : args[0];
        AtomicIntegerFieldUpdater<Counter> u = AtomicIntegerFieldUpdater.newUpdater(Counter.class, name);
        Counter counter = new Counter();
        Counter other = new Counter();
        u.set(counter, 12);
        u.lazySet(other, 50);
        System.out.println(counter.value + ":" + u.get(other));
        counter.value = 19;
        System.out.println(u.compareAndSet(counter, 12, 21) + ":" + u.compareAndSet(counter, 19, 21));
        System.out.println(u.getAndIncrement(counter) + ":" + u.incrementAndGet(counter));
        System.out.println(u.getAndDecrement(counter) + ":" + u.decrementAndGet(counter));
        System.out.println(u.getAndAdd(counter, 14) + ":" + u.addAndGet(counter, -5));
        System.out.println(u.getAndSet(counter, Integer.MAX_VALUE) + ":" + u.incrementAndGet(counter));
        System.out.println(Counter.PRIVATE.incrementAndGet(counter) + ":" + counter.hidden + ":" + other.hidden);
        u.set(counter, 3);
        int[] calls = {0};
        System.out.println(u.getAndUpdate(counter, previous -> {
            if (calls[0]++ == 0) {
                counter.value += 7;
            }
            return previous * 2;
        }) + ":" + calls[0] + ":" + counter.value);
        System.out.println(u.updateAndGet(counter, previous -> previous - 1));
        System.out.println(u.getAndAccumulate(counter, 2, (left, right) -> left * right));
        System.out.println(u.accumulateAndGet(counter, 5, (left, right) -> left + right));
        Thread a = new Thread(new AddTask(other, u));
        Thread b = new Thread(new AddTask(other, u));
        a.start();
        b.start();
        a.join();
        b.join();
        System.out.println(other.value);
        for (String wrong : new String[] {"plain", "wide", "global", "missing", "hidden", null}) {
            try {
                AtomicIntegerFieldUpdater.newUpdater(Counter.class, wrong);
            } catch (RuntimeException error) {
                System.out.println(error.getClass().getSimpleName() + ":" + error.getMessage());
            }
        }
        try {
            u.get(null);
        } catch (ClassCastException wrongReceiver) {
            System.out.println(wrongReceiver.getClass().getSimpleName());
        }
    }
}
