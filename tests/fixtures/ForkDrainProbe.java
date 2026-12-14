import java.util.ArrayList;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ForkJoinPool;
import java.util.concurrent.ForkJoinTask;
import java.util.concurrent.TimeUnit;

public class ForkDrainProbe extends ForkJoinPool {
    ForkDrainProbe() { super(1); }

    void metrics() {
        System.out.println(getQueuedTaskCount() + "/" + getQueuedSubmissionCount() + "/" + hasQueuedSubmissions());
    }

    void check() throws Exception {
        CountDownLatch ready = new CountDownLatch(1);
        CountDownLatch release = new CountDownLatch(1);
        StringBuilder log = new StringBuilder();
        ForkJoinTask<?> a = ForkJoinTask.adapt(() -> { log.append('A'); });
        ForkJoinTask<?> b = ForkJoinTask.adapt(() -> { log.append('B'); });
        ArrayList<ForkJoinTask<?>> drained = new ArrayList<>();
        try {
            metrics();
            ForkJoinTask<?> worker = submit(() -> {
                a.fork();
                b.fork();
                ready.countDown();
                if (!release.await(10, TimeUnit.SECONDS)) throw new AssertionError();
                return true;
            });
            if (!ready.await(5, TimeUnit.SECONDS)) throw new AssertionError();
            metrics();
            System.out.println(pollSubmission() == null);
            ForkJoinTask<?> first = submit(() -> { log.append('X'); });
            execute(() -> { log.append('Y'); });
            metrics();
            ForkJoinTask<?> fetched = pollSubmission();
            System.out.println(fetched == first);
            metrics();
            System.out.println(drainTasksTo(drained) + "/" + drained.size() + "/" + drainTasksTo(drained));
            metrics();
            System.out.println((pollSubmission() == null) + "/" + drained.contains(a) + "/" + drained.contains(b));
            System.out.println(a.isDone() + "/" + b.isDone() + "/" + first.isDone() + "/" + log.length());
            release.countDown();
            worker.get(5, TimeUnit.SECONDS);
            fetched.invoke();
            for (ForkJoinTask<?> task : drained) {
                if (task != a && task != b) task.invoke();
            }
            a.invoke();
            b.invoke();
        } finally {
            release.countDown();
            shutdown();
            System.out.println(awaitTermination(5, TimeUnit.SECONDS));
        }
        metrics();
        System.out.println(log);
    }

    static void failures() throws Exception {
        CountDownLatch reported = new CountDownLatch(1);
        StringBuilder errors = new StringBuilder();
        ForkJoinPool pool = new ForkJoinPool(1, ForkJoinPool.defaultForkJoinWorkerThreadFactory,
                (thread, failure) -> {
                    errors.append(thread == Thread.currentThread()).append('/').append(failure.getMessage());
                    reported.countDown();
                }, false);
        try {
            pool.execute(() -> { throw new IllegalStateException("executed"); });
            System.out.println(reported.await(5, TimeUnit.SECONDS));
            pool.submit(() -> { throw new IllegalStateException("submitted"); }).quietlyJoin();
        } finally {
            pool.shutdown();
            System.out.println(pool.awaitTermination(5, TimeUnit.SECONDS));
        }
        System.out.println(errors);
    }

    public static void main(String[] args) throws Exception {
        new ForkDrainProbe().check();
        failures();
    }
}
