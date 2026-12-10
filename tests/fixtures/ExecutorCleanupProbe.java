import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;

public class ExecutorCleanupProbe {
    private static Thread startWorker() throws Exception {
        ExecutorService service = Executors.newSingleThreadExecutor(task -> new Thread(task, "cleanup-probe"));
        return service.submit(Thread::currentThread).get(5, TimeUnit.SECONDS);
    }

    public static void main(String[] args) throws Exception {
        Thread worker = startWorker();
        long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(10);
        while (worker.isAlive() && System.nanoTime() < deadline) {
            System.gc();
            worker.join(20);
        }
        System.out.println(worker.getName() + ":" + worker.getState());
        ExecutorService service = Executors.newSingleThreadExecutor();
        System.out.println(service.submit(() -> "after cleanup").get(5, TimeUnit.SECONDS));
        service.shutdown();
        service.shutdown();
        System.out.println(service.awaitTermination(5, TimeUnit.SECONDS));
    }
}
