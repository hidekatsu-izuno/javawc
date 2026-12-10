import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicInteger;

public class ThreadPoolProbe {
    static final class Hooked extends ThreadPoolExecutor {
        final AtomicInteger before = new AtomicInteger();
        final AtomicInteger after = new AtomicInteger();
        final BlockingQueue<Integer> started = new LinkedBlockingQueue<>();
        volatile String termination;
        Hooked(BlockingQueue<Runnable> queue) {
            super(1, 1, 5, TimeUnit.SECONDS, queue, new ThreadPoolExecutor.CallerRunsPolicy());
        }
        protected void beforeExecute(Thread thread, Runnable task) { before.incrementAndGet(); }
        protected void afterExecute(Runnable task, Throwable error) { after.incrementAndGet(); }
        protected void terminated() { termination = isTerminating() + ":" + isTerminated(); }
    }

    public static void main(String[] args) throws Exception {
        AtomicInteger newThreads = new AtomicInteger();
        ExecutorService fixed = Executors.newFixedThreadPool(2, job -> new Thread(job, "worker-" + newThreads.incrementAndGet()));
        ThreadPoolExecutor pool = (ThreadPoolExecutor) fixed;
        System.out.println(pool.getPoolSize()+":"+pool.getCorePoolSize()+":"+pool.getMaximumPoolSize()+":"+pool.isShutdown());
        System.out.println(fixed.submit(() -> Thread.currentThread().getName()).get());
        System.out.println(fixed.submit(() -> Thread.currentThread().getName()).get());
        fixed.shutdown();
        System.out.println(fixed.awaitTermination(10, TimeUnit.SECONDS)+":"+pool.getLargestPoolSize()+":"+pool.getCompletedTaskCount()+":"+pool.getPoolSize()+":"+newThreads.get());
        try { fixed.execute(() -> {}); } catch (RejectedExecutionException refused) { System.out.println("rejected"); }

        BlockingQueue<Runnable> work = new LinkedBlockingQueue<>(1);
        Hooked custom = new Hooked(work);
        BlockingQueue<String> signal = new LinkedBlockingQueue<>();
        Future<String> blocked = custom.submit(() -> {
            custom.started.put(1);
            try { return signal.take(); } catch (InterruptedException expected) { return "interrupted"; }
        });
        custom.started.take();
        AtomicInteger ran = new AtomicInteger();
        Runnable pending = ran::incrementAndGet;
        custom.execute(pending);
        String[] rejectedThread = {""};
        custom.execute(() -> { rejectedThread[0] = Thread.currentThread().getName(); });
        System.out.println((work == custom.getQueue())+":"+custom.getActiveCount()+":"+work.size()+":"+rejectedThread[0]);
        List<Runnable> abandoned = custom.shutdownNow();
        System.out.println(abandoned.size()+":"+(abandoned.get(0)==pending)+":"+blocked.get()+":"+ran.get());
        System.out.println(custom.awaitTermination(10, TimeUnit.SECONDS)+":"+custom.before.get()+":"+custom.after.get()+":"+custom.termination);
        System.out.println(custom.getKeepAliveTime(TimeUnit.MILLISECONDS));
        custom.setKeepAliveTime(20, TimeUnit.MILLISECONDS);
        custom.allowCoreThreadTimeOut(true);
        System.out.println(custom.allowsCoreThreadTimeOut()+":"+custom.getKeepAliveTime(TimeUnit.MILLISECONDS));
        try { custom.setKeepAliveTime(0, TimeUnit.MILLISECONDS); }
        catch (IllegalArgumentException ex) { System.out.println(ex.getMessage()); }
    }
}
