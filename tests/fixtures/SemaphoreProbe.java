import java.io.Serializable;
import java.util.Collection;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.Semaphore;
import java.util.concurrent.TimeUnit;

public class SemaphoreProbe {
    private static final class Inspectable extends Semaphore {
        Inspectable(int permits, boolean fair) {
            super(permits, fair);
        }

        void reduce(int permits) {
            reducePermits(permits);
        }

        Collection<Thread> queued() {
            return getQueuedThreads();
        }
    }

    private static void awaitQueue(Semaphore semaphore, int size) throws InterruptedException {
        long start = System.nanoTime();
        while (semaphore.getQueueLength() != size) {
            if (System.nanoTime() - start > TimeUnit.SECONDS.toNanos(3)) {
                throw new AssertionError("queue length " + semaphore.getQueueLength());
            }
            Thread.sleep(1);
        }
    }

    private static void await(CountDownLatch done) throws InterruptedException {
        if (!done.await(3, TimeUnit.SECONDS)) throw new AssertionError("waiter did not finish");
    }

    private static Thread acquire(Inspectable semaphore, int permits, CountDownLatch acquired) {
        Thread thread = new Thread(() -> {
            try {
                semaphore.acquire(permits);
                acquired.countDown();
            } catch (InterruptedException unexpected) {
                throw new AssertionError(unexpected);
            }
        });
        thread.setDaemon(true);
        thread.start();
        return thread;
    }

    private static void structural() throws Exception {
        Inspectable debt = new Inspectable(-2, false);
        System.out.println("debt=" + (debt instanceof Serializable) + "," + debt.isFair() + "," +
            debt.availablePermits() + "," + debt.tryAcquire(0));
        debt.release(3);
        System.out.println("release=" + debt.availablePermits() + "," + debt.tryAcquire() + "," +
            debt.availablePermits());
        debt.reduce(2);
        System.out.println("drain=" + debt.drainPermits() + "," + debt.availablePermits() + "," +
            debt.toString().endsWith("[Permits = 0]"));
        try {
            debt.acquire(-1);
        } catch (IllegalArgumentException expected) {
            System.out.println("negative=" + expected.getClass().getSimpleName());
        }
        try {
            new Semaphore(Integer.MAX_VALUE).release();
        } catch (Error expected) {
            System.out.println("overflow=" + expected.getMessage());
        }
        try {
            new Inspectable(Integer.MIN_VALUE, true).reduce(1);
        } catch (Error expected) {
            System.out.println("underflow=" + expected.getMessage());
        }
        System.out.println("checked=" +
            Semaphore.class.getMethod("acquire", int.class).getExceptionTypes()[0].getSimpleName() + "," +
            Semaphore.class.getMethod("tryAcquire", long.class, TimeUnit.class).getExceptionTypes()[0].getSimpleName());
    }

    private static void fairness() throws Exception {
        Inspectable semaphore = new Inspectable(0, true);
        CountDownLatch first = new CountDownLatch(1);
        CountDownLatch second = new CountDownLatch(1);
        Thread before = acquire(semaphore, 2, first);
        awaitQueue(semaphore, 1);
        Thread after = acquire(semaphore, 1, second);
        awaitQueue(semaphore, 2);
        System.out.println("queue=" + semaphore.isFair() + "," + semaphore.hasQueuedThreads() +
            "," + semaphore.queued().contains(before) + "," + semaphore.queued().contains(after));
        semaphore.release();
        System.out.println("barging=" + semaphore.tryAcquire(0, TimeUnit.NANOSECONDS) +
            "," + semaphore.tryAcquire() + "," + semaphore.availablePermits());
        semaphore.release(2);
        await(first);
        System.out.println("head=" + second.getCount() + "," + semaphore.availablePermits());
        semaphore.release();
        await(second);
        before.join();
        after.join();
        System.out.println("finished=" + semaphore.getQueueLength() + "," + semaphore.hasQueuedThreads());
    }

    private static void interruptions() throws Exception {
        Semaphore semaphore = new Semaphore(0);
        System.out.println("timeout=" + semaphore.tryAcquire(2, 5, TimeUnit.MILLISECONDS));
        CountDownLatch interrupted = new CountDownLatch(1);
        Thread waiter = new Thread(() -> {
            try {
                semaphore.acquire();
                throw new AssertionError("acquired without a permit");
            } catch (InterruptedException expected) {
                System.out.println("interrupted=" + Thread.currentThread().isInterrupted());
                interrupted.countDown();
            }
        });
        waiter.setDaemon(true);
        waiter.start();
        awaitQueue(semaphore, 1);
        waiter.interrupt();
        await(interrupted);
        waiter.join();
        semaphore.release();
        Thread.currentThread().interrupt();
        try {
            semaphore.tryAcquire(1, TimeUnit.SECONDS);
        } catch (InterruptedException expected) {
            System.out.println("pre-interrupted=" + Thread.currentThread().isInterrupted() + "," +
                semaphore.availablePermits());
        }
        Thread.currentThread().interrupt();
        semaphore.acquireUninterruptibly();
        System.out.println("uninterruptible=" + Thread.interrupted() + "," + semaphore.availablePermits());
    }

    public static void main(String[] args) throws Exception {
        structural();
        fairness();
        interruptions();
    }
}
