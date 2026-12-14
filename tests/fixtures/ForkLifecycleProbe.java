import java.util.concurrent.ForkJoinPool;
import java.util.concurrent.ForkJoinTask;
import java.util.concurrent.RecursiveTask;
import java.util.concurrent.TimeUnit;

public class ForkLifecycleProbe {
    static class Counter extends RecursiveTask<Integer> {
        int counter;
        protected Integer compute() { return ++counter; }
    }

    static void lifecycle(ForkJoinTask<Integer> task) {
        task.complete(12);
        System.out.println(task.getRawResult() + "/" + task.invoke());
        task.complete(13);
        task.completeExceptionally(new Exception("late"));
        System.out.println(task.join() + "/" + task.isCompletedNormally());
        task.setForkJoinTaskTag((short) -2);
        task.reinitialize();
        System.out.println(task.isDone() + "/" + task.getRawResult() + "/" + task.getForkJoinTaskTag());
        System.out.println(task.invoke());
        task.reinitialize();
        task.quietlyComplete();
        System.out.println(task.join());
        task.reinitialize();
        task.completeExceptionally(new Exception("checked"));
        System.out.println(task.getException().getClass().getName() + "/" +
                task.getException().getCause().getMessage());
        task.reinitialize();
        IllegalArgumentException error = new IllegalArgumentException("bad");
        task.completeExceptionally(error);
        System.out.println(task.getException() == error);
        task.reinitialize();
        task.cancel(true);
        task.reinitialize();
        System.out.println(task.isCancelled() + "/" + task.invoke());
    }

    public static void main(String[] args) throws Exception {
        int[] calls = {0};
        lifecycle(ForkJoinTask.adapt(() -> ++calls[0]));
        lifecycle(new Counter());
        Runnable action = () -> calls[0]++;
        ForkJoinTask<String> r = ForkJoinTask.adapt(action, "original");
        r.quietlyComplete();
        System.out.println(r.join() + "/" + calls[0]);
        r.complete("changed");
        r.reinitialize();
        System.out.println(r.invoke() + "/" + calls[0]);
        ForkJoinPool pool = new ForkJoinPool(1);
        try {
            ForkJoinTask<Integer> submitted = pool.submit(() -> ++calls[0]);
            System.out.println(submitted.get(5, TimeUnit.SECONDS));
            submitted.reinitialize();
            System.out.println(pool.invoke(submitted));
        } finally {
            pool.shutdown();
            System.out.println(pool.awaitTermination(5, TimeUnit.SECONDS));
        }
    }
}
