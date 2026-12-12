import java.util.concurrent.*;

public class ForkJoinScheduleProbe {
    public static void main(String[] args) throws Exception {
        try (ForkJoinPool pool = new ForkJoinPool(2)) {
            ScheduledExecutorService executor = pool;
            ScheduledFuture<String> future = executor.schedule(() -> "scheduled", 1, TimeUnit.MILLISECONDS);
            System.out.println(future.get(10, TimeUnit.SECONDS));
            ScheduledFuture<?> pending = pool.schedule(() -> { throw new AssertionError(); }, 1, TimeUnit.DAYS);
            System.out.println(pending.cancel(false) + "/" + pending.isCancelled());
        }
        ForkJoinPool.commonPool().close();
        System.out.println(ForkJoinPool.commonPool().isShutdown());
    }
}
