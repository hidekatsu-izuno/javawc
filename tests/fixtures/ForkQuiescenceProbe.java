import java.util.concurrent.CountDownLatch;
import java.util.concurrent.CountedCompleter;
import java.util.concurrent.ForkJoinPool;
import java.util.concurrent.ForkJoinTask;
import java.util.concurrent.TimeUnit;

public class ForkQuiescenceProbe {
    static final StringBuilder log = new StringBuilder();

    static class Child extends CountedCompleter<Void> {
        Child(Child parent) { super(parent); }
        public void compute() {
            log.append('C');
            tryComplete();
        }
    }

    static void local(ForkJoinPool pool) {
        System.out.println(pool.isQuiescent());
        Child root = new Child(null);
        root.setPendingCount(1);
        new Child(root).fork();
        new Child(root).fork();
        ForkJoinTask<?> failed = ForkJoinTask.adapt(() -> { throw new IllegalStateException(); });
        failed.fork();
        ForkJoinTask.adapt(() -> {
            log.append('A');
            ForkJoinTask.adapt(() -> { log.append('B'); }).fork();
        }).fork();
        ForkJoinTask.helpQuiesce();
        System.out.println(log + "/" + failed.isCompletedAbnormally() + "/" + root.isDone()
                + "/" + ForkJoinTask.getQueuedTaskCount());
        ForkJoinTask<?> item = ForkJoinTask.adapt(() -> { log.append('D'); }).fork();
        System.out.println(pool.awaitQuiescence(5, TimeUnit.SECONDS) + "/" + item.isDone() + "/" + log);
    }

    static void external(ForkJoinPool pool) throws Exception {
        CountDownLatch entered = new CountDownLatch(1);
        CountDownLatch release = new CountDownLatch(1);
        ForkJoinTask<?> busy = pool.submit(() -> {
            entered.countDown();
            return release.await(10, TimeUnit.SECONDS);
        });
        try {
            if (!entered.await(5, TimeUnit.SECONDS)) throw new AssertionError();
            System.out.println(pool.isQuiescent() + "/" + pool.awaitQuiescence(0, TimeUnit.NANOSECONDS));
            Thread.currentThread().interrupt();
            System.out.println(pool.awaitQuiescence(1, TimeUnit.MILLISECONDS) + "/" + Thread.interrupted());
            Thread caller = Thread.currentThread();
            ForkJoinTask<Boolean> pending = pool.submit(() -> caller == Thread.currentThread());
            System.out.println(pool.awaitQuiescence(10, TimeUnit.MILLISECONDS) + "/" +
                    pending.isDone() + "/" + pending.get(1, TimeUnit.SECONDS));
        } finally {
            release.countDown();
        }
        System.out.println(busy.get(5, TimeUnit.SECONDS));
        System.out.println(pool.awaitQuiescence(5, TimeUnit.SECONDS) + "/" + pool.isQuiescent());
    }

    public static void main(String[] args) throws Exception {
        ForkJoinPool pool = new ForkJoinPool(1);
        try {
            System.out.println(pool.isQuiescent() + "/" + pool.awaitQuiescence(0, TimeUnit.NANOSECONDS));
            Thread.currentThread().interrupt();
            System.out.println(pool.awaitQuiescence(1, TimeUnit.MILLISECONDS) + "/" + Thread.interrupted());
            try {
                pool.awaitQuiescence(1, null);
            } catch (NullPointerException expected) {
                System.out.println("null");
            }
            pool.submit(() -> local(pool)).get(10, TimeUnit.SECONDS);
            external(pool);
            ForkJoinTask<?> common = ForkJoinTask.adapt(() -> { log.append('Z'); }).fork();
            ForkJoinTask.helpQuiesce();
            System.out.println(common.isDone() + "/" + log);
        } finally {
            pool.shutdown();
            System.out.println(pool.awaitTermination(5, TimeUnit.SECONDS) + "/" + pool.isQuiescent());
        }
    }
}
