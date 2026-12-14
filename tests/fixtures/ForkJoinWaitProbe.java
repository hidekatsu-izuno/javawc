import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ForkJoinPool;
import java.util.concurrent.ForkJoinTask;
import java.util.concurrent.Phaser;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

public class ForkJoinWaitProbe {
    static void status(ForkJoinTask<?> task) {
        Throwable problem = task.getException();
        System.out.println(task.isDone() + "/" + task.isCompletedNormally() + "/" +
                task.isCompletedAbnormally() + "/" + task.isCancelled() + "/" +
                (problem == null ? "none" : problem.getClass().getName()));
    }

    static void tags(ForkJoinTask<?> task) {
        System.out.println(task.getForkJoinTaskTag());
        System.out.println(task.setForkJoinTaskTag(Short.MIN_VALUE));
        System.out.println(task.compareAndSetForkJoinTaskTag((short) 0, (short) 3));
        System.out.println(task.compareAndSetForkJoinTaskTag(Short.MIN_VALUE, Short.MAX_VALUE));
        System.out.println(task.getForkJoinTaskTag());
    }

    static void outcomes(ForkJoinPool pool) throws Exception {
        CountDownLatch gate = new CountDownLatch(1);
        ForkJoinTask<String> task = pool.submit(() -> {
            gate.await();
            return "ok";
        });
        status(task);
        tags(task);
        gate.countDown();
        task.quietlyJoin();
        status(task);
        System.out.println(task.join() + "/" + task.getForkJoinTaskTag());
        ForkJoinTask<?> failed = pool.submit(() -> {
            throw new IllegalStateException("failed");
        });
        failed.quietlyJoin();
        status(failed);
        try {
            failed.join();
        } catch (IllegalStateException expected) {
            System.out.println("join failure");
        }
        CountDownLatch hold = new CountDownLatch(1);
        ForkJoinTask<String> cancelled = pool.submit(() -> {
            hold.await();
            return "ignored";
        });
        System.out.println(cancelled.cancel(false));
        hold.countDown();
        cancelled.quietlyJoin();
        status(cancelled);
    }

    static void await(ForkJoinPool pool) throws Exception {
        Phaser phaser = new Phaser(2);
        ForkJoinTask<Integer> waiting = pool.submit(() -> phaser.arriveAndAwaitAdvance());
        pool.execute(() -> phaser.arrive());
        System.out.println(waiting.get(5, TimeUnit.SECONDS));
        ForkJoinTask<Integer> nested = pool.submit(() -> {
            int first = pool.submit(() -> 4).join();
            int second = pool.submit(() -> 5).get();
            int third = pool.submit(() -> 6).get(5, TimeUnit.SECONDS);
            return first + second + third;
        });
        System.out.println(nested.get(10, TimeUnit.SECONDS));
        ForkJoinTask<String> timeout = pool.submit(() -> {
            try {
                phaser.awaitAdvanceInterruptibly(1, 1, TimeUnit.MILLISECONDS);
                throw new AssertionError("expected timeout");
            } catch (TimeoutException expected) {
                return "timeout";
            }
        });
        System.out.println(timeout.get(5, TimeUnit.SECONDS));
        System.out.println(pool.getParallelism());
    }

    public static void main(String[] args) throws Exception {
        ForkJoinPool pool = new ForkJoinPool(1);
        try {
            outcomes(pool);
            await(pool);
        } finally {
            pool.shutdownNow();
            System.out.println(pool.awaitTermination(5, TimeUnit.SECONDS));
        }
    }
}
