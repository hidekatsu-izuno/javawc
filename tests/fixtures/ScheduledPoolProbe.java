import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicInteger;

public class ScheduledPoolProbe {
    public static void main(String[] args) throws Exception {
        ScheduledThreadPoolExecutor pool = (ScheduledThreadPoolExecutor) Executors.newScheduledThreadPool(1);
        System.out.println(pool.getKeepAliveTime(TimeUnit.MILLISECONDS)+":"+pool.getQueue().getClass().getSimpleName());
        ScheduledFuture<String> delayed = pool.schedule(() -> "later", 70, TimeUnit.MILLISECONDS);
        System.out.println(delayed.get() + ":" + delayed.isDone());
        System.out.println((pool.submit(() -> 37) instanceof ScheduledFuture)+":"+pool.submit(() -> {}, 21).get());
        BlockingQueue<Integer> hits = new LinkedBlockingQueue<>();
        AtomicInteger count = new AtomicInteger();
        ScheduledFuture<?> repeating = pool.scheduleAtFixedRate(() -> hits.add(count.incrementAndGet()), 0, 60, TimeUnit.MILLISECONDS);
        System.out.println(hits.take()+":"+hits.take()+":"+hits.take());
        System.out.println(repeating.cancel(false)+":"+repeating.isCancelled());
        ScheduledFuture<?> failing = pool.scheduleWithFixedDelay(() -> { throw new IllegalStateException("periodic"); }, 0, 20,TimeUnit.MILLISECONDS);
        try { failing.get(); } catch (ExecutionException e) { System.out.println(e.getCause().getMessage()); }
        try { pool.scheduleAtFixedRate(() -> {},0,0,TimeUnit.SECONDS); }
        catch (IllegalArgumentException e) { System.out.println("zero period"); }
        pool.setRemoveOnCancelPolicy(true);
        ScheduledFuture<String> discarded = pool.schedule(() -> "wrong", 90, TimeUnit.SECONDS);
        discarded.cancel(false);
        System.out.println((!pool.getQueue().contains(discarded))+":"+pool.getRemoveOnCancelPolicy());
        ScheduledFuture<String> shutdownFuture = pool.schedule(() -> "shutdown delay", 100, TimeUnit.MILLISECONDS);
        pool.shutdown();
        System.out.println(shutdownFuture.get()+":"+pool.awaitTermination(10,TimeUnit.SECONDS));

        ScheduledThreadPoolExecutor limited = new ScheduledThreadPoolExecutor(1);
        limited.setExecuteExistingDelayedTasksAfterShutdownPolicy(false);
        ScheduledFuture<?> drops = limited.schedule(() -> {}, 90, TimeUnit.SECONDS);
        limited.shutdown();
        System.out.println(limited.awaitTermination(10,TimeUnit.SECONDS)+":"+drops.isCancelled());
        ScheduledThreadPoolExecutor forced = new ScheduledThreadPoolExecutor(1);
        ScheduledFuture<?> pending = forced.schedule(() -> {}, 90, TimeUnit.SECONDS);
        List<Runnable> tasks = forced.shutdownNow();
        System.out.println(tasks.size()+":"+(tasks.get(0)==pending)+":"+forced.awaitTermination(10,TimeUnit.SECONDS));
    }
}
