import java.util.concurrent.ForkJoinPool;
import java.util.concurrent.ForkJoinTask;
import java.util.concurrent.TimeUnit;

public class ForkSurplusProbe {
    static void measure(int n) throws Exception {
        ForkJoinPool pool = new ForkJoinPool(n);
        try {
            System.out.println(n + "/" + pool.submit(() -> ForkJoinTask.getSurplusQueuedTaskCount()).get());
            if (n == 1) {
                pool.submit(() -> {
                    ForkJoinTask<?> first = ForkJoinTask.adapt(() -> {}).fork();
                    ForkJoinTask<?> second = ForkJoinTask.adapt(() -> {}).fork();
                    System.out.println(ForkJoinTask.getSurplusQueuedTaskCount());
                    second.tryUnfork();
                    System.out.println(ForkJoinTask.getSurplusQueuedTaskCount());
                    first.tryUnfork();
                }).get();
            }
        } finally {
            pool.shutdown();
            pool.awaitTermination(5, TimeUnit.SECONDS);
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(ForkJoinTask.getSurplusQueuedTaskCount());
        for (int n = 1; n <= 16; n *= 2) measure(n);
    }
}
