import java.util.ArrayList;
import java.util.Collection;
import java.util.Date;
import java.util.List;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.locks.Condition;
import java.util.concurrent.locks.Lock;
import java.util.concurrent.locks.ReentrantLock;

public class ReentrantLockProbe {
    private static class InspectableLock extends ReentrantLock {
        InspectableLock(boolean fair) { super(fair); }
        Thread owner() { return getOwner(); }
        Collection<Thread> queued() { return getQueuedThreads(); }
        Collection<Thread> waiting(Condition condition) { return getWaitingThreads(condition); }
    }

    private interface Check { boolean get(); }

    private static void spin(Check ready) {
        long start = System.nanoTime();
        while (!ready.get()) {
            if (System.nanoTime() - start > TimeUnit.SECONDS.toNanos(3)) {
                throw new AssertionError("test handshake did not arrive");
            }
            Thread.yield();
        }
    }

    private static void basic() throws Exception {
        InspectableLock lock = new InspectableLock(true);
        Lock api = lock;
        api.lock();
        boolean immediate = api.tryLock();
        boolean timed = api.tryLock(0, TimeUnit.NANOSECONDS);
        System.out.println("reentry " + lock.isFair() + " " + immediate + " " + timed
                + " " + lock.getHoldCount() + " " + (lock.owner() == Thread.currentThread())
                + " " + lock.toString().endsWith("[Locked by thread main]"));
        api.unlock();
        api.unlock();
        api.unlock();
        System.out.println("free " + !lock.isLocked() + " " + !lock.isHeldByCurrentThread()
                + " " + lock.toString().endsWith("[Unlocked]"));
        try {
            api.unlock();
        } catch (IllegalMonitorStateException e) {
            System.out.println("unowned unlock");
        }
        Thread.currentThread().interrupt();
        try {
            api.tryLock(1, null);
        } catch (NullPointerException e) {
            System.out.println("null unit " + Thread.currentThread().isInterrupted());
        }
        try {
            api.lockInterruptibly();
        } catch (InterruptedException e) {
            System.out.println("preinterrupt " + Thread.currentThread().isInterrupted());
        }
        synchronized (lock) {
            Thread other = new Thread(() -> {
                boolean independent = lock.tryLock();
                if (independent) lock.unlock();
                System.out.println("independent monitor " + independent);
            });
            other.start();
            other.join();
        }
    }

    private static Thread contender(InspectableLock lock, List<String> order, String name) {
        return new Thread(() -> {
            lock.lock();
            try {
                order.add(name);
            } finally {
                lock.unlock();
            }
        }, name);
    }

    private static void acquisitionQueue() throws Exception {
        InspectableLock lock = new InspectableLock(true);
        List<String> order = new ArrayList<>();
        lock.lock();
        Thread first = contender(lock, order, "first");
        Thread second = contender(lock, order, "second");
        first.start();
        spin(() -> lock.hasQueuedThread(first));
        second.start();
        spin(() -> lock.hasQueuedThread(second));
        System.out.println("queue " + lock.hasQueuedThreads() + " " + lock.getQueueLength()
                + " " + lock.queued().contains(first) + " " + lock.queued().contains(second));
        Thread interruptible = new Thread(() -> {
            try {
                lock.lockInterruptibly();
                throw new AssertionError("unexpected lock");
            } catch (InterruptedException expected) {
                System.out.println("queue interrupted " + Thread.currentThread().isInterrupted());
            }
        });
        interruptible.start();
        spin(() -> lock.hasQueuedThread(interruptible));
        interruptible.interrupt();
        interruptible.join();
        Thread timed = new Thread(() -> {
            try {
                boolean acquired = lock.tryLock(2, TimeUnit.MILLISECONDS);
                if (acquired) lock.unlock();
                System.out.println("timed out " + !acquired);
            } catch (InterruptedException e) {
                throw new AssertionError(e);
            }
        });
        timed.start();
        timed.join();
        System.out.println("cancelled cleanly " + lock.getQueueLength());
        lock.unlock();
        first.join();
        second.join();
        System.out.println("fair order " + order + " " + lock.getQueueLength());

        lock.lock();
        Thread uninterruptible = new Thread(() -> {
            Thread.currentThread().interrupt();
            lock.lock();
            try {
                System.out.println("lock interrupt flag " + Thread.currentThread().isInterrupted());
            } finally {
                lock.unlock();
            }
        });
        uninterruptible.start();
        spin(() -> lock.hasQueuedThread(uninterruptible));
        lock.unlock();
        uninterruptible.join();
    }

    private static void waitForCondition(InspectableLock lock, Condition condition) {
        spin(() -> {
            lock.lock();
            try {
                return lock.hasWaiters(condition);
            } finally {
                lock.unlock();
            }
        });
    }

    private static void conditionCase(String label, boolean signal, boolean interrupt,
                                      boolean uninterruptible) throws Exception {
        InspectableLock lock = new InspectableLock(true);
        Condition condition = lock.newCondition();
        Thread waiting = new Thread(() -> {
            lock.lock();
            lock.lock();
            if (uninterruptible) {
                Thread.currentThread().interrupt();
            }
            try {
                if (uninterruptible) condition.awaitUninterruptibly();
                else condition.await();
                System.out.println(label + " returned " + lock.getHoldCount()
                        + " " + Thread.interrupted());
            } catch (InterruptedException expected) {
                System.out.println(label + " interrupted " + lock.getHoldCount()
                        + " " + Thread.interrupted());
            } finally {
                lock.unlock();
                lock.unlock();
            }
        }, label);
        waiting.start();
        waitForCondition(lock, condition);
        lock.lock();
        System.out.println(label + " waiting " + lock.getWaitQueueLength(condition)
                + " " + lock.waiting(condition).contains(waiting));
        if (signal) {
            condition.signalAll();
            System.out.println(label + " transferred " + lock.hasQueuedThread(waiting)
                    + " " + !lock.hasWaiters(condition));
        }
        if (interrupt) {
            waiting.interrupt();
        }
        lock.unlock();
        waiting.join();
    }

    private static void conditions() throws Exception {
        conditionCase("signal", true, false, false);
        conditionCase("interrupt", false, true, false);
        conditionCase("after signal", true, true, false);
        conditionCase("uninterruptible", true, false, true);
        InspectableLock lock = new InspectableLock(false);
        Condition condition = lock.newCondition();
        Condition foreign = new ReentrantLock().newCondition();
        try {
            condition.signal();
        } catch (IllegalMonitorStateException e) {
            System.out.println("unowned signal");
        }
        lock.lock();
        lock.lock();
        try {
            lock.hasWaiters(foreign);
        } catch (IllegalArgumentException e) {
            System.out.println("foreign " + e.getMessage());
        }
        System.out.println("expired " + !condition.await(1, TimeUnit.NANOSECONDS)
                + " " + (condition.awaitNanos(0) <= 0)
                + " " + !condition.awaitUntil(new Date(0)) + " " + lock.getHoldCount());
        lock.unlock();
        lock.unlock();
    }

    private static void signalOrder() throws Exception {
        InspectableLock lock = new InspectableLock(true);
        Condition condition = lock.newCondition();
        List<String> order = new ArrayList<>();
        Runnable wait = () -> {
            lock.lock();
            try {
                condition.await();
                order.add(Thread.currentThread().getName());
            } catch (InterruptedException e) {
                throw new AssertionError(e);
            } finally {
                lock.unlock();
            }
        };
        Thread first = new Thread(wait, "first");
        Thread second = new Thread(wait, "second");
        first.start();
        waitForCondition(lock, condition);
        second.start();
        spin(() -> {
            lock.lock();
            try {
                return lock.getWaitQueueLength(condition) == 2;
            } finally {
                lock.unlock();
            }
        });
        lock.lock();
        condition.signal();
        System.out.println("one signalled " + lock.hasQueuedThread(first)
                + " " + lock.hasQueuedThread(second) + " " + lock.getWaitQueueLength(condition));
        condition.signalAll();
        lock.unlock();
        first.join();
        second.join();
        System.out.println("condition order " + order);
    }

    public static void main(String[] args) throws Exception {
        System.out.println("checked " + (Lock.class.getMethod("lockInterruptibly")
                .getExceptionTypes()[0] == InterruptedException.class) + " "
                + (Condition.class.getMethod("awaitNanos", long.class)
                .getExceptionTypes()[0] == InterruptedException.class));
        basic();
        acquisitionQueue();
        conditions();
        signalOrder();
    }
}
