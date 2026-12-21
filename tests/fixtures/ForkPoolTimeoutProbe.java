import java.util.concurrent.*;

public class ForkPoolTimeoutProbe {
    public static void main(String[] args) throws Exception {
        try (ForkJoinPool pool = new ForkJoinPool(3)) {
            CountDownLatch release = new CountDownLatch(1);
            Callable<Integer> delayed = () -> {
                release.await(4, TimeUnit.SECONDS);
                return 10;
            };
            try {
                ForkJoinTask<Integer> cancelled = pool.submitWithTimeout(delayed, 50, TimeUnit.MILLISECONDS, null);
                try {
                    cancelled.get(3, TimeUnit.SECONDS);
                    throw new AssertionError("not cancelled");
                } catch (ExecutionException expected) {
                    System.out.println(expected.getCause() instanceof CancellationException);
                    System.out.println(cancelled.isCancelled());
                }
                try {
                    cancelled.get();
                    throw new AssertionError("not cancelled");
                } catch (ExecutionException expected) {
                    System.out.println(expected.getCause() instanceof CancellationException);
                }
                ForkJoinTask<Integer> plain = ForkJoinTask.adapt(() -> 1);
                plain.cancel(false);
                try {
                    plain.get();
                    throw new AssertionError("not cancelled");
                } catch (CancellationException expected) {
                    System.out.println("plain");
                }
                ForkJoinTask<Integer> fallback = pool.submitWithTimeout(delayed, 50, TimeUnit.MILLISECONDS,
                        task -> task.complete(42));
                System.out.println(fallback.get(3, TimeUnit.SECONDS));
            } finally {
                release.countDown();
            }
        }
    }
}
