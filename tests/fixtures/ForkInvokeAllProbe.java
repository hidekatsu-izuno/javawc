import java.util.ArrayList;
import java.util.Collection;
import java.util.LinkedList;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ForkJoinPool;
import java.util.concurrent.ForkJoinTask;
import java.util.concurrent.TimeUnit;

public class ForkInvokeAllProbe {
    static ForkJoinTask<Integer> value(int n) {
        return ForkJoinTask.adapt(() -> n);
    }

    static ForkJoinTask<Integer> failure() {
        return ForkJoinTask.adapt(() -> { throw new IllegalStateException("failed"); });
    }

    static void group(Collection<ForkJoinTask<Integer>> tasks) {
        tasks.add(value(5));
        tasks.add(value(6));
        tasks.add(value(7));
        System.out.println(ForkJoinTask.invokeAll(tasks) == tasks);
        int sum = 0;
        for (ForkJoinTask<Integer> task : tasks) sum += task.getRawResult();
        System.out.println(sum);
    }

    // With a single worker, forked siblings stay queued until the first
    // invocation has either succeeded or failed.
    static void cancellations() {
        ForkJoinTask<Integer> second = value(2);
        try {
            ForkJoinTask.invokeAll(failure(), second);
        } catch (IllegalStateException e) {
            System.out.println("pair " + second.isCancelled());
        }
        ForkJoinTask<Integer> b = value(3);
        ForkJoinTask<Integer> c = value(4);
        try {
            ForkJoinTask.invokeAll(failure(), b, c);
        } catch (IllegalStateException e) {
            System.out.println("array " + b.isCancelled() + "/" + c.isCancelled());
        }
        ForkJoinTask<Integer> first = value(1);
        ForkJoinTask<Integer> last = value(2);
        try {
            ForkJoinTask.invokeAll(first, null, last);
        } catch (NullPointerException e) {
            System.out.println("null " + first.isDone() + "/" + last.isCancelled());
        }
        ArrayList<ForkJoinTask<Integer>> tasks = new ArrayList<>();
        tasks.add(failure());
        tasks.add(value(8));
        tasks.add(value(9));
        try {
            ForkJoinTask.invokeAll(tasks);
        } catch (IllegalStateException e) {
            System.out.println("list " + tasks.get(1).isCancelled() + "/" + tasks.get(2).isCancelled());
        }
    }

    static void cancellation(ForkJoinPool pool, boolean wrapped) throws Exception {
        CountDownLatch ready = new CountDownLatch(1);
        CountDownLatch gate = new CountDownLatch(1);
        CountDownLatch done = new CountDownLatch(1);
        boolean[] interrupted = {false};
        Runnable work = () -> {
            ready.countDown();
            try {
                gate.await();
                interrupted[0] = Thread.interrupted();
            } catch (InterruptedException e) {
                interrupted[0] = true;
            }
            done.countDown();
        };
        ForkJoinTask<?> task = wrapped ? pool.submit(ForkJoinTask.adapt(work)) : pool.submit(work);
        if (!ready.await(5, TimeUnit.SECONDS)) throw new AssertionError("not scheduled");
        System.out.println(task.cancel(true) + "/" + task.cancel(true));
        gate.countDown();
        if (!done.await(5, TimeUnit.SECONDS)) throw new AssertionError("stalled");
        System.out.println("interrupt " + interrupted[0]);
    }

    public static void main(String[] args) throws Exception {
        ForkJoinPool pool = new ForkJoinPool(1);
        try {
            cancellation(pool, true);
            cancellation(pool, false);
            pool.submit(ForkInvokeAllProbe::cancellations).get(10, TimeUnit.SECONDS);
        } finally {
            pool.shutdownNow();
            System.out.println(pool.awaitTermination(10, TimeUnit.SECONDS));
        }
        ForkJoinTask.invokeAll();
        ForkJoinTask<Integer> a = value(1);
        ForkJoinTask<Integer> b = value(2);
        ForkJoinTask.invokeAll(a, b);
        System.out.println(a.join() + "/" + b.join());
        ForkJoinTask<Integer> c = value(3);
        ForkJoinTask.invokeAll(a, b, c);
        System.out.println(c.join());
        group(new ArrayList<>());
        group(new LinkedList<>());
        try {
            ForkJoinTask.invokeAll(value(1), failure());
        } catch (IllegalStateException e) {
            System.out.println("second failed");
        }
        try {
            ForkJoinTask.invokeAll(value(1), failure(), value(2));
        } catch (IllegalStateException e) {
            System.out.println("middle failed");
        }
        ForkJoinTask<Integer> cancelled = value(9);
        System.out.println(cancelled.cancel(true) + "/" + cancelled.cancel(false));
        try {
            ForkJoinTask.invokeAll(value(1), cancelled);
        } catch (java.util.concurrent.CancellationException e) {
            System.out.println("cancelled");
        }
        ForkJoinTask<Integer> checked = ForkJoinTask.adapt(() -> { throw new Exception("checked"); });
        try {
            ForkJoinTask.invokeAll(checked);
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName() + "/" + e.getCause().getMessage());
        }
    }
}
