import java.util.Arrays;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;

public class CountDownLatchProbe {
    private static int published;

    private static void waitFor(Thread thread, Thread.State expected) throws InterruptedException {
        long end = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
        while (thread.getState() != expected && System.nanoTime() < end) {
            Thread.sleep(1);
        }
        if (thread.getState() != expected) {
            throw new AssertionError(thread.getState());
        }
    }

    public static void main(String[] args) throws Exception {
        try {
            new CountDownLatch(-1);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        CountDownLatch latch = new CountDownLatch(2);
        System.out.println(latch.getCount() + ":" + latch.toString().endsWith("[Count = 2]"));
        System.out.println(latch.await(0, TimeUnit.NANOSECONDS) + ":" + latch.await(10, TimeUnit.MILLISECONDS));
        AtomicInteger outcome = new AtomicInteger();
        Thread first = new Thread(() -> {
            try {
                latch.await();
                outcome.addAndGet(published);
            } catch (InterruptedException e) {
                throw new AssertionError(e);
            }
        });
        Thread second = new Thread(() -> {
            try {
                if (latch.await(Long.MAX_VALUE, TimeUnit.DAYS)) {
                    outcome.addAndGet(published);
                }
            } catch (InterruptedException e) {
                throw new AssertionError(e);
            }
        });
        first.start();
        second.start();
        waitFor(first, Thread.State.WAITING);
        waitFor(second, Thread.State.TIMED_WAITING);
        latch.countDown();
        System.out.println(latch.getCount() + ":" + outcome.get());
        synchronized (latch) {
            published = 7;
            latch.countDown();
            first.join(5000);
            second.join(5000);
        }
        latch.countDown();
        System.out.println(latch.getCount() + ":" + outcome.get() + ":" + latch.await(-1, TimeUnit.SECONDS));

        Thread.currentThread().interrupt();
        try {
            latch.await();
        } catch (InterruptedException expected) {
            System.out.println("pre-interrupted:" + Thread.currentThread().isInterrupted());
        }
        Thread.currentThread().interrupt();
        try {
            latch.await(10, null);
        } catch (NullPointerException expected) {
            System.out.println("null-unit:" + expected.getMessage() + ":" + Thread.interrupted());
        }

        CountDownLatch closed = new CountDownLatch(1);
        Thread cancelling = new Thread(() -> {
            try {
                closed.await();
            } catch (InterruptedException expected) {
                System.out.println("interrupted-waiter:" + Thread.currentThread().isInterrupted());
            }
        });
        cancelling.start();
        waitFor(cancelling, Thread.State.WAITING);
        cancelling.interrupt();
        cancelling.join(5000);
        System.out.println(Arrays.toString(CountDownLatch.class.getMethod("await", long.class, TimeUnit.class).getExceptionTypes()));
    }
}
