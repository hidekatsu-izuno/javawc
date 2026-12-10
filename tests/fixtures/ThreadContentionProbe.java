import java.lang.management.ManagementFactory;
import java.lang.management.ThreadInfo;
import java.lang.management.ThreadMXBean;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.locks.LockSupport;

public final class ThreadContentionProbe {
    private static final ThreadMXBean BEAN = ManagementFactory.getThreadMXBean();

    private static ThreadInfo info(Thread thread) {
        return BEAN.getThreadInfo(thread.getId());
    }

    private static void awaitState(Thread thread, Thread.State expected) throws InterruptedException {
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(3);
        while (thread.getState() != expected) {
            if (System.nanoTime() >= deadline) {
                throw new AssertionError("Expected " + expected + ", saw " + thread.getState());
            }
            Thread.sleep(1);
        }
    }

    public static void main(String[] args) throws Exception {
        Thread main = Thread.currentThread();
        ThreadInfo initial = info(main);
        System.out.println("default|" + BEAN.isThreadContentionMonitoringSupported() + "|"
                + BEAN.isThreadContentionMonitoringEnabled() + "|" + initial.getBlockedTime()
                + "|" + initial.getWaitedTime());
        Thread.sleep(0);
        Thread.yield();
        System.out.println("sleep-zero|" + (info(main).getWaitedCount() - initial.getWaitedCount()));
        LockSupport.unpark(main);
        LockSupport.park();
        main.interrupt();
        LockSupport.park();
        try {
            Thread.sleep(100);
        } catch (InterruptedException expected) {
            // Starting a sleep on an interrupted thread contributes no wait.
        }
        System.out.println("fast-parks|" + (info(main).getWaitedCount() - initial.getWaitedCount()));

        BEAN.setThreadContentionMonitoringEnabled(true);
        ThreadInfo enabled = info(main);
        System.out.println("enabled|" + BEAN.isThreadContentionMonitoringEnabled() + "|"
                + enabled.getBlockedTime() + "|" + enabled.getWaitedTime());
        Thread.sleep(45);
        ThreadInfo slept = info(main);
        BEAN.setThreadContentionMonitoringEnabled(true);
        System.out.println("timed-sleep|" + (slept.getWaitedCount() - enabled.getWaitedCount())
                + "|" + (slept.getWaitedTime() >= 20) + "|" + (info(main).getWaitedTime() == slept.getWaitedTime()));

        Object monitor = new Object();
        CountDownLatch ready = new CountDownLatch(1);
        CountDownLatch release = new CountDownLatch(1);
        Thread waiter = new Thread(() -> {
            try {
                synchronized (monitor) {
                    ready.countDown();
                    monitor.wait();
                }
                release.await();
            } catch (InterruptedException failure) {
                throw new AssertionError(failure);
            }
        });
        waiter.start();
        try {
            if (!ready.await(3, TimeUnit.SECONDS)) {
                throw new AssertionError("Worker did not reach monitor");
            }
            awaitState(waiter, Thread.State.WAITING);
            Thread.sleep(35);
            ThreadInfo waiting = info(waiter);
            System.out.println("waiting|" + waiting.getThreadState() + "|" + waiting.getBlockedCount()
                    + "|" + waiting.getWaitedCount() + "|" + (waiting.getWaitedTime() >= 15));
            ThreadInfo reentering;
            synchronized (monitor) {
                monitor.notify();
                awaitState(waiter, Thread.State.BLOCKED);
                Thread.sleep(40);
                reentering = BEAN.getThreadInfo(new long[] { waiter.getId() })[0];
                System.out.println("reentering|" + reentering.getThreadState() + "|" + reentering.getBlockedCount()
                        + "|" + reentering.getWaitedCount() + "|" + (reentering.getBlockedTime() >= 15)
                        + "|" + (reentering.getWaitedTime() >= waiting.getWaitedTime() + 15));
            }
            awaitState(waiter, Thread.State.WAITING);
            ThreadInfo completed = info(waiter);
            System.out.println("complete|" + completed.getBlockedCount() + "|" + completed.getWaitedCount()
                    + "|" + (completed.getBlockedTime() >= reentering.getBlockedTime())
                    + "|" + (completed.getWaitedTime() >= reentering.getWaitedTime()));

            Thread.sleep(25);
            BEAN.setThreadContentionMonitoringEnabled(false);
            ThreadInfo disabled = info(waiter);
            System.out.println("disabled|" + BEAN.isThreadContentionMonitoringEnabled()
                    + "|" + disabled.getBlockedCount() + "|" + disabled.getWaitedCount()
                    + "|" + disabled.getBlockedTime() + "|" + disabled.getWaitedTime()
                    + "|" + (reentering.getBlockedTime() >= 15));
            BEAN.setThreadContentionMonitoringEnabled(true);
            ThreadInfo reset = info(waiter);
            ThreadInfo resetAgain = info(waiter);
            System.out.println("reset|" + reset.getBlockedCount() + "|" + reset.getWaitedCount()
                    + "|" + reset.getBlockedTime() + "|" + reset.getWaitedTime()
                    + "|" + resetAgain.getBlockedTime() + "|" + resetAgain.getWaitedTime());
        } finally {
            synchronized (monitor) {
                monitor.notifyAll();
            }
            release.countDown();
            waiter.join(3000);
        }
        System.out.println("terminated|" + (info(waiter) == null));
    }
}
