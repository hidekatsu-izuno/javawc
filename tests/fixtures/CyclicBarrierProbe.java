import java.util.concurrent.BrokenBarrierException;
import java.util.concurrent.CyclicBarrier;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

public class CyclicBarrierProbe {
    static void waiting(CyclicBarrier barrier) throws InterruptedException {
        for (int i = 0; i < 2000; i++) {
            if (barrier.getNumberWaiting() == 1) return;
            Thread.sleep(1);
        }
        throw new AssertionError("missing participant");
    }

    static Thread partner(CyclicBarrier barrier) throws InterruptedException {
        Thread worker = new Thread(() -> {
            try {
                System.out.println("index " + barrier.await());
            } catch (BrokenBarrierException expected) {
                System.out.println("peer broken");
            } catch (InterruptedException expected) {
                System.out.println("peer interrupt " + Thread.interrupted());
            }
        });
        worker.start();
        waiting(barrier);
        return worker;
    }

    static void broken(CyclicBarrier barrier) throws Exception {
        System.out.println("state " + barrier.isBroken() + "/" + barrier.getNumberWaiting());
        try {
            barrier.await(0, TimeUnit.SECONDS);
            throw new AssertionError("accepted broken barrier");
        } catch (BrokenBarrierException expected) {
            System.out.println("broken");
        }
        barrier.reset();
    }

    static void repeated() throws Exception {
        int[] trips = {0};
        CyclicBarrier barrier = new CyclicBarrier(3, () -> trips[0]++);
        int[] indices = new int[3];
        Thread[] workers = new Thread[3];
        for (int i = 0; i < workers.length; i++) {
            final int id = i;
            workers[i] = new Thread(() -> {
                try {
                    for (int round = 0; round < 8; round++) {
                        indices[id] += barrier.await(5, TimeUnit.SECONDS);
                    }
                } catch (Exception e) {
                    throw new AssertionError(e);
                }
            });
            workers[i].start();
        }
        for (Thread worker : workers) worker.join();
        System.out.println("cycles " + trips[0] + "/" + (indices[0] + indices[1] + indices[2]));
    }

    public static void main(String[] args) throws Exception {
        try {
            new CyclicBarrier(0);
        } catch (IllegalArgumentException expected) {
            System.out.println("zero parties");
        }
        repeated();
        CyclicBarrier solo = new CyclicBarrier(1);
        System.out.println(solo.await() + "/" + solo.await(-1, TimeUnit.MILLISECONDS));
        try {
            solo.await(1, null);
        } catch (NullPointerException expected) {
            System.out.println("null unit " + solo.isBroken());
        }
        int[] trips = {0};
        CyclicBarrier barrier = new CyclicBarrier(2, () -> trips[0]++);
        System.out.println(barrier.getParties());
        for (int i = 0; i < 2; i++) {
            Thread first = partner(barrier);
            int last = barrier.await(0, TimeUnit.NANOSECONDS);
            first.join();
            System.out.println("last " + last + "/" + trips[0] + "/" + barrier.getNumberWaiting());
        }
        Thread reset = partner(barrier);
        barrier.reset();
        reset.join();
        System.out.println("reset " + barrier.isBroken());

        for (long millis : new long[]{-1, 0, 2}) {
            try {
                barrier.await(millis, TimeUnit.MILLISECONDS);
            } catch (TimeoutException expected) {
                System.out.println("timeout " + millis);
            }
            broken(barrier);
        }
        Thread.currentThread().interrupt();
        try {
            barrier.await();
        } catch (InterruptedException expected) {
            System.out.println("interrupt " + Thread.interrupted());
        }
        broken(barrier);
        Thread interrupted = partner(barrier);
        interrupted.interrupt();
        interrupted.join();
        broken(barrier);

        CyclicBarrier failure = new CyclicBarrier(2, () -> {
            throw new IllegalStateException("action");
        });
        Thread worker = partner(failure);
        String message = null;
        try {
            failure.await();
        } catch (IllegalStateException expected) {
            message = expected.getMessage();
        }
        worker.join();
        System.out.println(message);
        broken(failure);
        System.out.println(new BrokenBarrierException("detail").getMessage());
    }
}
