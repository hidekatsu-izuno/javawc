import java.lang.management.ManagementFactory;
import java.lang.management.ThreadMXBean;
import java.util.concurrent.CountDownLatch;

public final class ThreadMXBeanCountProbe {
    private static final class Snapshot {
        final int live;
        final int daemon;
        final int peak;
        final long total;

        Snapshot(ThreadMXBean bean) {
            live = bean.getThreadCount();
            daemon = bean.getDaemonThreadCount();
            peak = bean.getPeakThreadCount();
            total = bean.getTotalStartedThreadCount();
        }

        String changesFrom(Snapshot earlier) {
            return (live - earlier.live) + "|" + (daemon - earlier.daemon)
                    + "|" + (peak - earlier.peak) + "|" + (total - earlier.total);
        }
    }

    private static void checkSettled(ThreadMXBean bean, Snapshot baseline) throws InterruptedException {
        long deadline = System.nanoTime() + 2_000_000_000L;
        while (bean.getThreadCount() != baseline.live && System.nanoTime() < deadline) {
            Thread.sleep(1);
        }
    }

    public static void main(String[] args) throws Exception {
        ThreadMXBean bean = ManagementFactory.getThreadMXBean();
        bean.resetPeakThreadCount();
        Snapshot baseline = new Snapshot(bean);
        System.out.println("initial|" + (baseline.live > 0)
                + "|" + (baseline.daemon <= baseline.live)
                + "|" + (baseline.live == baseline.peak)
                + "|" + (baseline.total >= baseline.live));

        CountDownLatch entered = new CountDownLatch(2);
        CountDownLatch release = new CountDownLatch(1);
        Runnable hold = () -> {
            entered.countDown();
            try {
                release.await();
            } catch (InterruptedException failure) {
                throw new AssertionError(failure);
            }
        };
        Thread foreground = new Thread(hold, "count-foreground");
        Thread daemon = new Thread(hold, "count-daemon");
        daemon.setDaemon(true);
        System.out.println("unstarted|" + new Snapshot(bean).changesFrom(baseline));

        foreground.start();
        daemon.start();
        try {
            entered.await();
            System.out.println("started|" + new Snapshot(bean).changesFrom(baseline));
            System.out.println("ids|" + (bean.getAllThreadIds().length == bean.getThreadCount()));
            bean.resetPeakThreadCount();
            System.out.println("reset-live|" + new Snapshot(bean).changesFrom(baseline));
            try {
                daemon.start();
                throw new AssertionError("An already running thread started twice");
            } catch (IllegalThreadStateException expected) {
                System.out.println("duplicate|" + new Snapshot(bean).changesFrom(baseline));
            }
        } finally {
            release.countDown();
        }
        foreground.join();
        daemon.join();
        checkSettled(bean, baseline);
        System.out.println("finished|" + new Snapshot(bean).changesFrom(baseline));
        bean.resetPeakThreadCount();
        System.out.println("reset-empty|" + new Snapshot(bean).changesFrom(baseline));

        Thread failed = new Thread(() -> {
            throw new IllegalStateException("worker failure");
        }, "count-failed");
        failed.setDaemon(true);
        failed.setUncaughtExceptionHandler((thread, failure) -> {
            System.out.println("uncaught|" + (Thread.currentThread() == thread)
                    + "|" + new Snapshot(bean).changesFrom(baseline));
        });
        failed.start();
        failed.join();
        checkSettled(bean, baseline);
        System.out.println("failed-finished|" + new Snapshot(bean).changesFrom(baseline));
    }
}
