import java.util.concurrent.Callable;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ForkJoinPool;
import java.util.concurrent.ForkJoinTask;
import java.util.concurrent.TimeUnit;

public class ForkInterruptibleProbe {
    public static void main(String[] args) throws Exception {
        ForkJoinTask<Boolean> flags = ForkJoinTask.adaptInterruptible(() -> {
            boolean before = Thread.interrupted();
            Thread.currentThread().interrupt();
            return before;
        });
        Thread.currentThread().interrupt();
        boolean result = flags.invoke();
        System.out.println(result + "/" + Thread.interrupted());
        ForkJoinTask<?> failure = ForkJoinTask.adaptInterruptible((Callable<Integer>) () -> {
            throw new Exception("checked");
        });
        failure.quietlyInvoke();
        System.out.println(failure.getException().getClass().getName());
        CountDownLatch ready = new CountDownLatch(1);
        CountDownLatch gate = new CountDownLatch(1);
        CountDownLatch stopped = new CountDownLatch(1);
        ForkJoinTask<Integer> waiting = ForkJoinTask.adaptInterruptible(() -> {
            ready.countDown();
            try {
                gate.await();
                return 0;
            } catch (InterruptedException expected) {
                stopped.countDown();
                return 1;
            }
        });
        ForkJoinPool pool = new ForkJoinPool(1);
        try {
            pool.execute(waiting);
            if (!ready.await(5, TimeUnit.SECONDS)) throw new AssertionError("not started");
            System.out.println(waiting.cancel(true) + "/" + waiting.isCancelled());
            System.out.println(stopped.await(5, TimeUnit.SECONDS));
        } finally {
            gate.countDown();
            pool.shutdownNow();
            System.out.println(pool.awaitTermination(5, TimeUnit.SECONDS));
        }
    }
}
