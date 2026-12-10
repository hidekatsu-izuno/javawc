import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.locks.AbstractQueuedSynchronizer;

public final class QueuedSynchronizerProbe {
    private static final class Mutex extends AbstractQueuedSynchronizer {
        volatile Thread broken;

        @Override
        protected boolean tryAcquire(int amount) {
            if (Thread.currentThread() == broken) {
                throw new IllegalArgumentException("rejected");
            }
            if (hasQueuedPredecessors() || !compareAndSetState(0, amount)) {
                return false;
            }
            setExclusiveOwnerThread(Thread.currentThread());
            return true;
        }

        @Override
        protected boolean tryRelease(int amount) {
            if (getExclusiveOwnerThread() != Thread.currentThread() || getState() != amount) {
                throw new IllegalMonitorStateException("owner");
            }
            setExclusiveOwnerThread(null);
            setState(0);
            return true;
        }

        String state() {
            Thread owner = getExclusiveOwnerThread();
            return getState() + " " + (owner == null ? "none" : owner.getName());
        }
    }

    private static final class Permits extends AbstractQueuedSynchronizer {
        @Override
        protected int tryAcquireShared(int amount) {
            for (;;) {
                int count = getState();
                if (count < amount) {
                    return -1;
                }
                if (compareAndSetState(count, count - amount)) {
                    return count - amount;
                }
            }
        }

        @Override
        protected boolean tryReleaseShared(int amount) {
            for (;;) {
                int count = getState();
                if (compareAndSetState(count, count + amount)) {
                    return true;
                }
            }
        }

        int available() {
            return getState();
        }
    }

    private static final class Unsupported extends AbstractQueuedSynchronizer {
    }

    private static void awaitQueued(AbstractQueuedSynchronizer sync, Thread thread) {
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
        while (!sync.isQueued(thread)) {
            if (System.nanoTime() >= deadline) {
                throw new AssertionError("thread did not queue: " + thread.getName());
            }
            Thread.yield();
        }
    }

    private static void exclusive() throws InterruptedException {
        Mutex mutex = new Mutex();
        mutex.acquire(7);
        System.out.println("mutex " + mutex.state() + " " + mutex.hasContended()
                + " " + mutex.toString().endsWith("[State = 7, empty queue]"));
        String[] results = new String[2];
        Thread rejected = new Thread(() -> {
            try {
                mutex.acquire(8);
                throw new AssertionError("expected rejection");
            } catch (IllegalArgumentException expected) {
                results[0] = expected.getMessage();
            }
        }, "rejected");
        Thread next = new Thread(() -> {
            mutex.acquire(9);
            results[1] = mutex.state();
            mutex.release(9);
        }, "next");
        rejected.start();
        awaitQueued(mutex, rejected);
        next.start();
        awaitQueued(mutex, next);
        System.out.println("queued " + mutex.getFirstQueuedThread().getName()
                + " " + mutex.getQueueLength() + " " + mutex.hasQueuedPredecessors()
                + " " + mutex.getExclusiveQueuedThreads().contains(next)
                + " " + mutex.getSharedQueuedThreads().isEmpty());
        mutex.broken = rejected;
        mutex.release(7);
        rejected.join();
        next.join();
        System.out.println("after " + results[0] + " " + results[1] + " "
                + mutex.state() + " " + mutex.getQueueLength() + " " + mutex.hasContended());
    }

    private static void shared() throws InterruptedException {
        Permits permits = new Permits();
        boolean timeout = permits.tryAcquireSharedNanos(1, TimeUnit.MILLISECONDS.toNanos(1));
        CountDownLatch acquired = new CountDownLatch(2);
        CountDownLatch finish = new CountDownLatch(1);
        Runnable waiting = () -> {
            permits.acquireShared(1);
            acquired.countDown();
            try {
                finish.await();
            } catch (InterruptedException failure) {
                throw new AssertionError(failure);
            }
            permits.releaseShared(1);
        };
        Thread first = new Thread(waiting, "first");
        Thread second = new Thread(waiting, "second");
        first.start();
        awaitQueued(permits, first);
        second.start();
        awaitQueued(permits, second);
        System.out.println("shared queued " + timeout + " " + permits.getSharedQueuedThreads().size()
                + " " + permits.getExclusiveQueuedThreads().size());
        permits.releaseShared(2);
        acquired.await();
        System.out.println("shared acquired " + permits.available() + " " + permits.hasQueuedThreads());
        finish.countDown();
        first.join();
        second.join();
        System.out.println("shared released " + permits.available());
    }

    public static void main(String[] args) throws Exception {
        exclusive();
        shared();
        Thread.currentThread().interrupt();
        try {
            new Mutex().acquireInterruptibly(1);
            throw new AssertionError("expected interrupt");
        } catch (InterruptedException expected) {
            System.out.println("interrupted " + Thread.currentThread().isInterrupted());
        }
        try {
            new Unsupported().acquire(1);
            throw new AssertionError("default hook did not throw");
        } catch (UnsupportedOperationException expected) {
            System.out.println("default hook");
        }
    }
}
