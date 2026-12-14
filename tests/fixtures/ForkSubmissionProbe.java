import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ForkJoinPool;
import java.util.concurrent.ForkJoinTask;
import java.util.concurrent.RecursiveAction;
import java.util.concurrent.TimeUnit;

public abstract class ForkSubmissionProbe extends RecursiveAction {
    public static void main(String[] args) throws Exception {
        System.out.println(pollSubmission() == null);
        ForkJoinPool pool = new ForkJoinPool(1);
        CountDownLatch ready = new CountDownLatch(1);
        CountDownLatch submitted = new CountDownLatch(1);
        try {
            ForkJoinTask<?> worker = pool.submit(() -> {
                ForkJoinTask<?> local = ForkJoinTask.adapt(() -> { System.out.println("local"); });
                local.fork();
                ready.countDown();
                if (!submitted.await(5, TimeUnit.SECONDS)) throw new AssertionError();
                ForkJoinTask<?> external = pollSubmission();
                System.out.println((external != local) + "/" + (pollSubmission() == null)
                        + "/" + getQueuedTaskCount() + "/" + pool.hasQueuedSubmissions());
                external.invoke();
                System.out.println(local.tryUnfork());
                return external;
            });
            if (!ready.await(5, TimeUnit.SECONDS)) throw new AssertionError();
            ForkJoinTask<?> task = pool.submit(() -> { System.out.println("external"); });
            submitted.countDown();
            System.out.println(worker.get(5, TimeUnit.SECONDS) == task);
        } finally {
            submitted.countDown();
            pool.shutdown();
            System.out.println(pool.awaitTermination(5, TimeUnit.SECONDS));
        }
    }
}
