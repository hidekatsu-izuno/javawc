import java.util.concurrent.Callable;
import java.util.concurrent.ForkJoinPool;
import java.util.concurrent.ForkJoinTask;
import java.util.concurrent.RecursiveAction;
import java.util.concurrent.RecursiveTask;
import java.util.concurrent.RunnableFuture;
import java.util.concurrent.TimeUnit;

public class ForkTaskProbe {
    static final class Sum extends RecursiveTask<Integer> {
        final int lo, hi;

        Sum(int lo, int hi) { this.lo = lo; this.hi = hi; }

        @Override
        protected Integer compute() {
            if (hi - lo == 1) return lo;
            int middle = (lo + hi) / 2;
            Sum left = new Sum(lo, middle);
            Sum right = new Sum(middle, hi);
            left.fork();
            return right.compute() + left.join();
        }
    }

    static final class Put extends RecursiveAction {
        private final int[] output;
        Put(int[] output) { this.output = output; }
        @Override
        protected void compute() { output[0]++; }
    }

    public static void main(String[] args) throws Exception {
        int[] counter = {0};
        Runnable increment = () -> counter[0]++;
        ForkJoinTask<String> withResult = ForkJoinTask.adapt(increment, "result");
        System.out.println(withResult instanceof RunnableFuture);
        System.out.println(withResult.getRawResult() + "/" + withResult.isDone());
        System.out.println(withResult.invoke() + "/" + withResult.invoke() + "/" + counter[0]);
        ForkJoinTask<?> run = ForkJoinTask.adapt(increment);
        ((Runnable) run).run();
        System.out.println(run.join() + "/" + counter[0]);
        ForkJoinTask<Integer> call = ForkJoinTask.adapt(() -> 42);
        System.out.println(call.getRawResult());
        System.out.println((call.fork() == call) + "/" + call.join() + "/" + call.getRawResult());
        ForkJoinTask<?> cancelled = ForkJoinTask.adapt(increment);
        cancelled.cancel(false);
        cancelled.quietlyInvoke();
        System.out.println(counter[0] + "/" + cancelled.isCancelled());
        ForkJoinTask<Integer> error = ForkJoinTask.adapt(() -> {
            throw new IllegalArgumentException("failure");
        });
        error.quietlyInvoke();
        System.out.println(error.isCompletedAbnormally() + "/" + error.getException().getClass().getName());
        try {
            ForkJoinTask.adapt((Callable<Integer>) null);
        } catch (NullPointerException expected) {
            System.out.println("null task");
        }

        ForkJoinPool pool = new ForkJoinPool(1);
        try {
            ForkJoinTask<Boolean> local = ForkJoinTask.adapt(() -> ForkJoinTask.getPool() == pool);
            System.out.println((pool.submit(local) == local) + "/" + local.get(5, TimeUnit.SECONDS));
            ForkJoinTask<Integer> value = ForkJoinTask.adapt(() -> 7);
            pool.execute(value);
            System.out.println(value.get(5, TimeUnit.SECONDS));
            Put put = new Put(counter);
            System.out.println(pool.invoke(put) + "/" + put.getRawResult() + "/" + counter[0]);
            put.quietlyInvoke();
            System.out.println(counter[0]);
            Sum sum = new Sum(1, 9);
            System.out.println(sum.getRawResult());
            System.out.println(pool.invoke(sum) + "/" + sum.getRawResult() + "/" + sum.join());
        } finally {
            pool.shutdownNow();
            System.out.println(pool.awaitTermination(10, TimeUnit.SECONDS));
        }
    }
}
