import java.lang.management.ManagementFactory;
import java.lang.management.LockInfo;
import java.lang.management.ThreadMXBean;
import java.lang.management.ThreadInfo;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.locks.AbstractOwnableSynchronizer;
import java.util.concurrent.locks.ReentrantLock;
import java.util.concurrent.locks.ReentrantReadWriteLock;

public final class DeadlockProbe {
    private static final class Owned extends AbstractOwnableSynchronizer {
        void owner(Thread thread) {
            setExclusiveOwnerThread(thread);
        }
    }

    private static void await(CountDownLatch gate) {
        try {
            if (!gate.await(4, TimeUnit.SECONDS)) throw new AssertionError("deadlock workers did not start");
        } catch (InterruptedException error) {
            throw new AssertionError(error);
        }
    }

    private static Thread start(String name, Runnable target) {
        Thread thread = new Thread(target, name);
        thread.setDaemon(true);
        thread.start();
        return thread;
    }

    private static void block(CountDownLatch ready, CountDownLatch proceed) {
        ready.countDown();
        await(proceed);
    }

    private static void awaitState(Thread thread, Thread.State expected) {
        long deadline = System.nanoTime() + 4000000000L;
        while (thread.getState() != expected) {
            if (System.nanoTime() - deadline >= 0) throw new AssertionError(thread.getName() + ":" + thread.getState());
            Thread.yield();
        }
    }

    private static boolean matches(long[] actual, Thread feeder, long... expected) {
        if (actual == null) return expected.length == 0;
        int prefix = contains(actual, feeder.getId()) ? 1 : 0;
        if (actual.length != expected.length + prefix) return false;
        for (long id : expected) {
            if (!contains(actual, id)) return false;
        }
        return true;
    }

    private static boolean contains(long[] ids, long expected) {
        for (long id : ids) {
            if (id == expected) return true;
        }
        return false;
    }

    public static void main(String[] ignored) {
        ThreadMXBean bean = ManagementFactory.getThreadMXBean();
        System.out.println("initial=" + (bean.findMonitorDeadlockedThreads() == null) + ":"
                + (bean.findDeadlockedThreads() == null));

        Object first = new Object();
        Object second = new Object();
        CountDownLatch monitorsReady = new CountDownLatch(2);
        CountDownLatch monitorsGo = new CountDownLatch(1);
        Thread monitorA = start("monitor-a", () -> {
            synchronized (first) {
                block(monitorsReady, monitorsGo);
                synchronized (second) { throw new AssertionError("expected monitor deadlock"); }
            }
        });
        Thread monitorB = start("monitor-b", () -> {
            synchronized (second) {
                block(monitorsReady, monitorsGo);
                synchronized (first) { throw new AssertionError("expected monitor deadlock"); }
            }
        });
        await(monitorsReady);
        monitorsGo.countDown();
        awaitState(monitorA, Thread.State.BLOCKED);
        awaitState(monitorB, Thread.State.BLOCKED);
        Thread outside = start("outside-cycle", () -> { synchronized (first) {} });
        awaitState(outside, Thread.State.BLOCKED);
        long[] monitors = bean.findMonitorDeadlockedThreads();
        System.out.println("monitors=" + matches(monitors, outside, monitorA.getId(), monitorB.getId())
                + ":" + (monitors != null && contains(monitors, outside.getId())));

        ReentrantLock left = new ReentrantLock(true);
        ReentrantLock right = new ReentrantLock();
        CountDownLatch locksReady = new CountDownLatch(2);
        CountDownLatch locksGo = new CountDownLatch(1);
        Thread lockA = start("lock-a", () -> {
            left.lock();
            block(locksReady, locksGo);
            right.lock();
        });
        Thread lockB = start("lock-b", () -> {
            right.lock();
            block(locksReady, locksGo);
            left.lock();
        });
        await(locksReady);
        locksGo.countDown();
        awaitState(lockA, Thread.State.WAITING);
        awaitState(lockB, Thread.State.WAITING);
        long[] deadlocked = bean.findDeadlockedThreads();
        System.out.println("all=" + matches(deadlocked, outside, monitorA.getId(), monitorB.getId(), lockA.getId(), lockB.getId())
                + ":" + (deadlocked != null && contains(deadlocked, outside.getId())));
        long[] ids = bean.getAllThreadIds();
        System.out.println("ids=" + contains(ids, Thread.currentThread().getId())
                + ":" + contains(ids, outside.getId()) + ":" + contains(ids, lockB.getId()));
        ThreadInfo[] snapshots = bean.getThreadInfo(new long[] {monitorB.getId(), Long.MAX_VALUE, monitorA.getId()}, true, false);
        System.out.println("bulk=" + snapshots[0].getThreadName() + ":" + (snapshots[1] == null)
                + ":" + snapshots[2].getLockedMonitors().length + ":" + snapshots[2].getLockOwnerName());
        ThreadInfo[] shallow = bean.getThreadInfo(new long[] {monitorB.getId(), monitorB.getId()}, 0);
        System.out.println("shallow=" + shallow[0].getStackTrace().length + ":" + shallow[1].getThreadName());

        ThreadInfo[] locks = bean.getThreadInfo(new long[] {lockA.getId(), lockB.getId()}, false, true);
        LockInfo leftHeld = locks[0].getLockedSynchronizers()[0];
        LockInfo rightHeld = locks[1].getLockedSynchronizers()[0];
        System.out.println("synchronizers=" + bean.isSynchronizerUsageSupported() + ":"
                + leftHeld.getClassName().endsWith("$FairSync") + ":"
                + rightHeld.getClassName().endsWith("$NonfairSync") + ":"
                + (locks[0].getLockInfo().getIdentityHashCode() == rightHeld.getIdentityHashCode()) + ":"
                + locks[0].getLockOwnerName());

        ReentrantReadWriteLock readWrite = new ReentrantReadWriteLock();
        Owned custom = new Owned();
        long[] current = {Thread.currentThread().getId()};
        custom.owner(Thread.currentThread());
        readWrite.writeLock().lock();
        LockInfo[] held = bean.getThreadInfo(current, false, true)[0].getLockedSynchronizers();
        boolean foundCustom = false;
        boolean foundWrite = false;
        for (LockInfo lock : held) {
            foundCustom |= lock.getClassName().equals(Owned.class.getName())
                    && lock.getIdentityHashCode() == System.identityHashCode(custom);
            foundWrite |= lock.getClassName().equals(
                    "java.util.concurrent.locks.ReentrantReadWriteLock$NonfairSync");
        }
        readWrite.writeLock().unlock();
        custom.owner(null);
        readWrite.readLock().lock();
        int released = bean.getThreadInfo(current, false, true)[0].getLockedSynchronizers().length;
        readWrite.readLock().unlock();
        System.out.println("custom=" + foundCustom + ":" + foundWrite + ":" + released);
    }
}
