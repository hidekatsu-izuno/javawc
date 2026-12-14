import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ForkJoinPool;
import java.util.concurrent.ForkJoinTask;
import java.util.concurrent.TimeUnit;

public class ForkTimedJoinProbe {
    static final TimeUnit MS = TimeUnit.MILLISECONDS;

    static class Manual extends ForkJoinTask<Integer> {
        public Integer getRawResult() { throw new AssertionError("unexpected raw read"); }
        protected void setRawResult(Integer n) {}
        protected boolean exec() { return true; }
    }

    static void interrupted(ForkJoinTask<?> task) {
        Thread.currentThread().interrupt();
        try {
            System.out.println(task.quietlyJoin(0, MS) + "/" + Thread.interrupted());
        } catch (InterruptedException expected) {
            System.out.println("interrupt/" + Thread.interrupted());
        }
        Thread.currentThread().interrupt();
        System.out.println(task.quietlyJoinUninterruptibly(2, MS) + "/" + Thread.interrupted());
    }

    static void immediate() throws InterruptedException {
        Manual task = new Manual();
        System.out.println(task.quietlyJoin(-1, MS) + "/" + task.quietlyJoinUninterruptibly(0, MS));
        System.out.println(task.quietlyJoin(2, MS) + "/" + task.isDone());
        interrupted(task);
        task.quietlyComplete();
        System.out.println(task.quietlyJoin(0, MS) + "/" + task.quietlyJoinUninterruptibly(-1, MS));
        interrupted(task);
        try {
            task.quietlyJoin(1, null);
        } catch (NullPointerException expected) {
            System.out.println("null");
        }
        Manual failed = new Manual();
        failed.completeExceptionally(new IllegalArgumentException());
        Manual cancelled = new Manual();
        cancelled.cancel(false);
        System.out.println(failed.quietlyJoin(0, MS) + "/" + cancelled.quietlyJoinUninterruptibly(0, MS));
    }

    static void delayed(int mode) throws Exception {
        Manual task = new Manual();
        CountDownLatch ready = new CountDownLatch(1);
        Thread caller = Thread.currentThread();
        Thread helper = new Thread(() -> {
            try {
                ready.await();
                Thread.sleep(10);
                if (mode == 0) task.quietlyComplete();
                if (mode == 1) task.completeExceptionally(new IllegalStateException());
                if (mode == 2) task.cancel(true);
                if (mode >= 3) caller.interrupt();
                if (mode == 4) {
                    Thread.sleep(10);
                    task.quietlyComplete();
                }
            } catch (InterruptedException ex) {
                throw new AssertionError(ex);
            }
        });
        helper.start();
        ready.countDown();
        try {
            boolean result = mode == 4 ? task.quietlyJoinUninterruptibly(5000, MS) : task.quietlyJoin(5000, MS);
            System.out.println(mode + "/" + result + "/" + Thread.interrupted());
        } catch (InterruptedException expected) {
            System.out.println(mode + "/interrupt/" + Thread.interrupted());
        }
        helper.join();
    }

    public static void main(String[] args) throws Exception {
        immediate();
        for (int i = 0; i < 5; i++) delayed(i);
        ForkJoinPool pool = new ForkJoinPool(1);
        try {
            System.out.println(pool.submit(() -> {
                ForkJoinTask<?> child = ForkJoinTask.adapt(() -> {}).fork();
                return child.quietlyJoin(5000, MS) && child.isDone();
            }).get(10, TimeUnit.SECONDS));
        } finally {
            pool.shutdown();
            System.out.println(pool.awaitTermination(5, TimeUnit.SECONDS));
        }
    }
}
