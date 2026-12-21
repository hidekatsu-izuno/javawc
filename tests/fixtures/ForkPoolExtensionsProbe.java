import java.util.List;
import java.util.concurrent.*;

public class ForkPoolExtensionsProbe {
    static final class Worker extends ForkJoinWorkerThread {
        boolean started;
        Worker(ForkJoinPool pool) { super(null, pool, false); }
        protected void onStart() { super.onStart(); started = true; }
    }

    public static void main(String[] args) throws Exception {
        try (ForkJoinPool pool = new ForkJoinPool(1, Worker::new, null, false,
                1, 4, 1, null, 30, TimeUnit.SECONDS)) {
            System.out.println(pool.getStealCount() + ":" + pool.getDelayedTaskCount());
            System.out.println(pool.toString().contains("parallelism = 1"));
            System.out.println(pool.setParallelism(2) + ":" + pool.getParallelism());
            try {
                pool.setParallelism(0);
                throw new AssertionError();
            } catch (IllegalArgumentException expected) {
                System.out.println("invalid");
            }
            ForkJoinTask<Integer> task = ForkJoinTask.adapt(() -> {
                Worker worker = (Worker) Thread.currentThread();
                if (!worker.started) throw new AssertionError();
                return worker.getQueuedTaskCount();
            });
            System.out.println(task.state());
            System.out.println(pool.externalSubmit(task) == task);
            System.out.println(task.get() + ":" + task.state() + ":" + task.resultNow());
            ForkJoinTask<Integer> failed = ForkJoinTask.adapt(() -> { throw new IllegalStateException(); });
            failed.quietlyInvoke();
            System.out.println(failed.state() + ":" + (failed.exceptionNow() instanceof IllegalStateException));
            List<Callable<Integer>> jobs = List.of(() -> 11, () -> 22);
            System.out.println(pool.invokeAll(jobs).get(1).get());
            System.out.println(pool.invokeAllUninterruptibly(jobs).get(0).get());
            System.out.println(pool.invokeAny(jobs.subList(0, 1)));
            System.out.println(pool.submitWithTimeout(() -> 42, 1, TimeUnit.MINUTES, null).get());
            pool.cancelDelayedTasksOnShutdown();
        }
    }
}
