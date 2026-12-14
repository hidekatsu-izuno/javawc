import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ForkJoinPool;
import java.util.concurrent.ForkJoinTask;
import java.util.concurrent.TimeUnit;

public class ManagedBlockProbe {
    static final class Step implements ForkJoinPool.ManagedBlocker {
        private int left;
        private int checks;
        private int calls;

        Step(int left) { this.left = left; }

        public boolean isReleasable() {
            checks++;
            return left == 0;
        }
        public boolean block() throws InterruptedException {
            calls++;
            if (left < 0) throw new InterruptedException("cancelled");
            return --left == 0;
        }
    }

    static final class Gate implements ForkJoinPool.ManagedBlocker {
        final CountDownLatch entered = new CountDownLatch(1);
        final CountDownLatch released = new CountDownLatch(1);

        public boolean isReleasable() {
            return released.getCount() == 0;
        }
        public boolean block() throws InterruptedException {
            entered.countDown();
            if (!released.await(5, TimeUnit.SECONDS)) throw new AssertionError("starved worker");
            return true;
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(ForkJoinTask.inForkJoinPool() + "/" + (ForkJoinTask.getPool() == null));
        for (int n : new int[]{0, 1, 3, -1}) {
            Step step = new Step(n);
            try {
                ForkJoinPool.managedBlock(step);
            } catch (InterruptedException expected) {
                System.out.println(expected.getMessage());
            }
            System.out.println(step.checks + "/" + step.calls);
        }
        try {
            ForkJoinPool.managedBlock(null);
        } catch (NullPointerException expected) {
            System.out.println("null blocker");
        }
        ForkJoinPool pool = new ForkJoinPool(1);
        try {
            Gate gate = new Gate();
            ForkJoinTask<String> task = pool.submit(() -> {
                try {
                    ForkJoinPool.managedBlock(new Step(-1));
                } catch (InterruptedException expected) {
                    if (!"cancelled".equals(expected.getMessage())) throw expected;
                }
                ForkJoinPool.managedBlock(gate);
                return ForkJoinTask.inForkJoinPool() + "/" + (ForkJoinTask.getPool() == pool);
            });
            if (!gate.entered.await(5, TimeUnit.SECONDS)) throw new AssertionError("no blocker");
            pool.execute(() -> gate.released.countDown());
            System.out.println(task.get(10, TimeUnit.SECONDS));
            System.out.println(pool.getParallelism());
        } finally {
            pool.shutdown();
            System.out.println(pool.awaitTermination(10, TimeUnit.SECONDS));
        }
    }
}
