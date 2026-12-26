import java.util.concurrent.*;

// A pool with a custom thread factory and a completion hook, as used by
// ClassGraph. The submitting thread and the hook both read the same task.
public class PoolCallbackProbe extends ThreadPoolExecutor {
    private volatile Object completed;

    PoolCallbackProbe() {
        super(2, 2, 0L, TimeUnit.MILLISECONDS, new LinkedBlockingQueue<>(), new ThreadFactory() {
            public Thread newThread(Runnable task) {
                Thread worker = new Thread(Thread.currentThread().getThreadGroup(), task, "worker");
                worker.setDaemon(true);
                return worker;
            }
        });
    }

    @Override public void afterExecute(Runnable task, Throwable failure) {
        super.afterExecute(task, failure);
        try {
            completed = ((Future<?>) task).get();
        } catch (Exception e) {
            throw new AssertionError(e);
        }
    }

    public static void main(String[] args) throws Exception {
        PoolCallbackProbe pool = new PoolCallbackProbe();
        ExecutorService service = pool;
        try {
            Future<String> result = service.submit(new Callable<String>() {
                public String call() { return Thread.currentThread().getName(); }
            });
            System.out.println(result.get());
        } finally {
            service.shutdown();
        }
        if (!service.awaitTermination(10, TimeUnit.SECONDS)) throw new AssertionError();
        System.out.println(pool.completed);
    }
}
