import java.lang.management.LockInfo;
import java.lang.management.ManagementFactory;
import java.lang.management.MonitorInfo;
import java.lang.management.ThreadInfo;
import java.lang.management.ThreadMXBean;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

public class ThreadInfoProbe {
    private static final class Outer {}
    private static final class Inner {}
    private final Outer outer = new Outer();
    private final Inner inner = new Inner();
    private final CountDownLatch entered = new CountDownLatch(1);
    private final CountDownLatch release = new CountDownLatch(1);

    private synchronized void hold() {
        synchronized (outer) {
            synchronized (outer) {
                innermost();
            }
        }
    }

    private void innermost() {
        synchronized (inner) {
            entered.countDown();
            try {
                release.await();
            } catch (InterruptedException e) {
                throw new AssertionError(e);
            }
        }
    }

    private static ThreadInfo snapshot(ThreadMXBean bean, long id, boolean monitors) {
        for (ThreadInfo data : bean.dumpAllThreads(monitors, false)) {
            if (data.getThreadId() == id) {
                return data;
            }
        }
        throw new AssertionError("missing thread " + id);
    }

    public static void main(String[] ignored) throws Exception {
        ThreadInfoProbe probe = new ThreadInfoProbe();
        ThreadMXBean bean = ManagementFactory.getThreadMXBean();
        System.out.println(bean.getObjectName().getCanonicalName() + ":" + (bean == ManagementFactory.getThreadMXBean()));
        System.out.println("monitors:" + bean.isObjectMonitorUsageSupported());
        Thread holder = new Thread(probe::hold, "holder");
        Thread blocked = new Thread(() -> {
            synchronized (probe.outer) {
                System.out.println("unblocked");
            }
        }, "blocked");
        holder.start();
        try {
            if (!probe.entered.await(5, TimeUnit.SECONDS)) {
                throw new AssertionError("holder never entered");
            }
            blocked.start();
            long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
            while (blocked.getState() != Thread.State.BLOCKED && System.nanoTime() < deadline) {
                Thread.sleep(1);
            }

            ThreadInfo h = snapshot(bean, holder.getId(), true);
            List<String> sites = new ArrayList<>();
            for (MonitorInfo monitor : h.getLockedMonitors()) {
                int depth = monitor.getLockedStackDepth();
                StackTraceElement frame = monitor.getLockedStackFrame();
                sites.add(monitor.getClassName() + ":" + frame.getMethodName()
                          + ":" + frame.equals(h.getStackTrace()[depth]));
            }
            Collections.sort(sites);
            System.out.println(h.getThreadName() + ":" + h.getThreadState() + ":" + sites);
            System.out.println("without monitors:" + snapshot(bean, holder.getId(), false).getLockedMonitors().length);
            ThreadInfo b = snapshot(bean, blocked.getId(), true);
            LockInfo lock = b.getLockInfo();
            System.out.println(b.getThreadName() + ":" + b.getThreadState() + ":" + lock.getClassName()
                    + ":" + (lock.getIdentityHashCode() == System.identityHashCode(probe.outer))
                    + ":" + b.getLockName().equals(lock.toString()) + ":" + b.getLockOwnerName()
                    + ":" + (b.getLockOwnerId() == holder.getId()));
            System.out.println("depth:" + bean.getThreadInfo(holder.getId()).getStackTrace().length
                    + ":" + bean.getThreadInfo(holder.getId(), 1).getStackTrace().length);
            try {
                bean.getThreadInfo(holder.getId(), -1);
            } catch (IllegalArgumentException e) {
                System.out.println(e.getMessage());
            }
            try {
                bean.getThreadInfo(-2);
            } catch (IllegalArgumentException e) {
                System.out.println(e.getMessage());
            }
        } finally {
            probe.release.countDown();
            holder.join(5000);
            blocked.join(5000);
        }
        System.out.println("terminated:" + (bean.getThreadInfo(holder.getId(), 5) == null));
    }
}
