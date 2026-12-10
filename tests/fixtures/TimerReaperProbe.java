import java.lang.ref.WeakReference;
import java.util.Timer;
import java.util.TimerTask;
import java.util.concurrent.atomic.AtomicInteger;

public final class TimerReaperProbe {
    private static final AtomicInteger executions = new AtomicInteger();

    private static WeakReference<Timer> abandon(String name, boolean schedule) {
        Timer timer = new Timer(name);
        if (schedule) {
            timer.schedule(new TimerTask() {
                @Override
                public void run() {
                    executions.incrementAndGet();
                }
            }, 350);
        }
        return new WeakReference<>(timer);
    }

    private static Thread worker(String name) {
        for (Thread thread : Thread.getAllStackTraces().keySet()) {
            if (name.equals(thread.getName())) return thread;
        }
        throw new AssertionError(name);
    }

    private static void awaitCleanup(Thread worker, WeakReference<Timer> reference)
            throws InterruptedException {
        for (int i = 0; i < 40 && (worker.isAlive() || reference.get() != null); i++) {
            System.gc();
            System.runFinalization();
            worker.join(100);
        }
        if (worker.isAlive()) throw new AssertionError("worker still alive: " + worker.getName());
    }

    public static void main(String[] ignored) throws InterruptedException {
        WeakReference<Timer> empty = abandon("abandoned-empty", false);
        Thread emptyWorker = worker("abandoned-empty");
        awaitCleanup(emptyWorker, empty);
        System.out.println("empty=" + (empty.get() == null) + ":" + emptyWorker.isAlive());

        WeakReference<Timer> queued = abandon("abandoned-with-task", true);
        Thread queuedWorker = worker("abandoned-with-task");
        awaitCleanup(queuedWorker, queued);
        System.out.println("queued=" + (queued.get() == null) + ":" + queuedWorker.isAlive()
                + ":" + executions.get());
    }
}
