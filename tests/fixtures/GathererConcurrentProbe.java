import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.stream.Gatherer;
import java.util.stream.Gatherers;
import java.util.stream.Stream;

public class GathererConcurrentProbe {
    static void await(CountDownLatch latch) {
        try {
            if (!latch.await(5, TimeUnit.SECONDS)) throw new AssertionError("workers did not overlap");
        } catch (InterruptedException e) {
            throw new AssertionError(e);
        }
    }

    static void ordered() {
        CountDownLatch started = new CountDownLatch(1);
        CountDownLatch first = new CountDownLatch(1);
        AtomicInteger active = new AtomicInteger();
        AtomicInteger peak = new AtomicInteger();
        Thread caller = Thread.currentThread();
        var mapping = Gatherers.<Integer, Integer>mapConcurrent(2, n -> {
            if (Thread.currentThread() == caller || !Thread.currentThread().isVirtual())
                throw new AssertionError("not a virtual worker");
            int count = active.incrementAndGet();
            peak.accumulateAndGet(count, Math::max);
            try {
                if (n == 1) { first.countDown(); await(started); }
                if (n == 2) { await(first); started.countDown(); }
                return n * n;
            } finally {
                active.decrementAndGet();
            }
        });
        System.out.println(Stream.of(1, 2, 3, 4, 5).gather(mapping).toList());
        System.out.println(active.get() + "/" + peak.get());
        System.out.println(Stream.<Integer>empty().gather(mapping).toList());
        System.out.println(Stream.of(6).gather(mapping).toList());
    }

    static void failures() {
        try { Gatherers.mapConcurrent(0, null); }
        catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        try { Gatherers.mapConcurrent(2, null); }
        catch (NullPointerException e) { System.out.println(e.getMessage()); }
        RuntimeException failure = new IllegalStateException("bad item");
        try {
            Stream.of(1, 2, 3).gather(Gatherers.mapConcurrent(2, n -> {
                if (n == 2) throw failure;
                return n;
            })).toList();
        } catch (RuntimeException e) {
            System.out.println(e == failure);
        }
        try {
            Stream.of(1).gather(Gatherers.mapConcurrent(1, n -> {
                throw new AssertionError("failed");
            })).toList();
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName() + "/" + e.getCause());
        }
    }

    static <A> void reject(Gatherer<Integer, A, Integer> mapping) {
        A state = mapping.initializer().get();
        var step = mapping.integrator();
        System.out.println(step.integrate(state, 1, n -> false));
        System.out.println(step.integrate(state, 2, n -> false));
        mapping.finisher().accept(state, n -> { throw new AssertionError("late result"); });
    }

    static void cancellation(int mode) {
        CountDownLatch started = new CountDownLatch(1);
        CountDownLatch never = new CountDownLatch(1);
        AtomicInteger interrupted = new AtomicInteger();
        var mapping = Gatherers.<Integer, Integer>mapConcurrent(2, n -> {
            if (n == 1) {
                await(started);
            } else {
                started.countDown();
                try {
                    never.await(5, TimeUnit.SECONDS);
                } catch (InterruptedException e) {
                    interrupted.incrementAndGet();
                }
            }
            return n;
        });
        if (mode == 0) {
            reject(mapping);
        } else if (mode == 1) {
            System.out.println(Stream.of(1, 2).gather(mapping).findFirst());
        } else {
            var chain = mapping.andThen(Gatherers.scan(() -> 0, Integer::sum));
            System.out.println(Stream.of(1, 2).gather(chain).limit(1).toList());
        }
        System.out.println(interrupted.get());
    }

    static void finishOnStop() {
        Gatherer<Integer, Void, Integer> tracing = Gatherer.ofSequential(
                (ignored, n, out) -> out.push(n),
                (ignored, out) -> System.out.println("finish " + out.isRejecting() + "/" + out.push(8)));
        System.out.println(Stream.of(1, 2).gather(tracing).limit(1).toList());
        System.out.println(Stream.of(1, 2).gather(tracing).findFirst());
        System.out.println(Stream.of(1, 2).gather(tracing).toList());
    }

    static void interrupt() {
        Thread.currentThread().interrupt();
        System.out.println(Stream.of(2, 3).gather(Gatherers.mapConcurrent(1, x -> x + 1)).toList());
        System.out.println(Thread.interrupted());
    }

    public static void main(String[] args) {
        ordered();
        failures();
        cancellation(0);
        cancellation(1);
        cancellation(2);
        finishOnStop();
        interrupt();
        System.out.println(Stream.of("a", null, "b")
                .gather(Gatherers.mapConcurrent(10, x -> x)).toList());
        System.out.println(Stream.iterate(1, n -> n + 1)
                .gather(Gatherers.<Integer, Integer>mapConcurrent(2, n -> n * 2)
                        .andThen(Gatherers.scan(() -> 0, Integer::sum)))
                .limit(4).toList());
    }
}
