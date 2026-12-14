import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ForkJoinPool;
import java.util.concurrent.ForkJoinTask;
import java.util.concurrent.RecursiveAction;
import java.util.concurrent.TimeUnit;

public class ForkQueueProbe extends RecursiveAction {
    static final StringBuilder log = new StringBuilder();
    final char name;
    ForkQueueProbe(char name) { this.name = name; }
    protected void compute() { log.append(name); }

    static char id(ForkJoinTask<?> task) {
        return task == null ? '-' : ((ForkQueueProbe) task).name;
    }

    static void local() {
        ForkQueueProbe first = new ForkQueueProbe('A');
        first.fork();
        new ForkQueueProbe('B').fork();
        new ForkQueueProbe('C').fork();
        System.out.println(id(peekNextLocalTask()) + "/" + id(peekNextLocalTask()) + "/" + getQueuedTaskCount());
        ForkJoinTask<?> head = pollNextLocalTask();
        System.out.println(id(head) + "/" + id(peekNextLocalTask()) + "/" + getQueuedTaskCount());
        ForkJoinTask<?> next = pollTask();
        ForkJoinTask<?> last = pollNextLocalTask();
        System.out.println(id(next) + "/" + id(last) + "/" + first.tryUnfork() + "/" + log.length());
        System.out.println(id(peekNextLocalTask()) + "/" + id(pollNextLocalTask()) + "/" + id(pollTask()));
        last.invoke();
        next.invoke();
        head.invoke();
    }

    static void waitFor(CountDownLatch gate) {
        try {
            if (!gate.await(5, TimeUnit.SECONDS)) throw new AssertionError("timeout");
        } catch (InterruptedException ex) {
            throw new AssertionError(ex);
        }
    }

    static void steal() {
        Thread producer = Thread.currentThread();
        CountDownLatch ready = new CountDownLatch(1);
        CountDownLatch done = new CountDownLatch(1);
        ForkJoinTask<?> thief = ForkJoinTask.adapt(() -> {
            try {
                waitFor(ready);
                System.out.println((Thread.currentThread() != producer) + "/" + getQueuedTaskCount()
                        + "/" + id(peekNextLocalTask()) + "/" + id(pollNextLocalTask()));
                new ForkQueueProbe('L').fork();
                ForkJoinTask<?> local = pollTask();
                ForkJoinTask<?> stolen = pollTask();
                ForkJoinTask<?> more = pollTask();
                System.out.println(id(local) + "/" + id(stolen) + "/" + id(more) + "/" + id(pollTask()));
                local.invoke();
                stolen.invoke();
                more.invoke();
            } finally {
                done.countDown();
            }
        });
        thief.fork();
        new ForkQueueProbe('X').fork();
        new ForkQueueProbe('Y').fork();
        ready.countDown();
        waitFor(done);
        thief.join();
        System.out.println(getQueuedTaskCount());
    }

    // Submit A, B, C in that order, with B owned by another worker.
    // Popping either end of the local deque must skip B.
    static void interleaved() {
        CountDownLatch first = new CountDownLatch(1);
        CountDownLatch middle = new CountDownLatch(1);
        CountDownLatch drained = new CountDownLatch(1);
        CountDownLatch finished = new CountDownLatch(1);
        ForkJoinTask<?> other = ForkJoinTask.adapt(() -> {
            waitFor(first);
            new ForkQueueProbe('B').fork();
            middle.countDown();
            waitFor(drained);
            System.out.println(getQueuedTaskCount() + "/" + id(pollNextLocalTask()) + "/" + getQueuedTaskCount());
            finished.countDown();
        });
        other.fork();
        new ForkQueueProbe('A').fork();
        first.countDown();
        waitFor(middle);
        new ForkQueueProbe('C').fork();
        System.out.println(getQueuedTaskCount() + "/" + id(pollNextLocalTask())
                + "/" + id(peekNextLocalTask()) + "/" + id(pollNextLocalTask()) + "/" + getQueuedTaskCount());
        drained.countDown();
        waitFor(finished);
        other.join();
    }

    static void external() throws Exception {
        ForkJoinPool pool = new ForkJoinPool(1);
        CountDownLatch start = new CountDownLatch(1);
        CountDownLatch ready = new CountDownLatch(1);
        log.setLength(0);
        try {
            ForkJoinTask<?> worker = pool.submit(() -> {
                start.countDown();
                waitFor(ready);
                System.out.println(id(peekNextLocalTask()) + "/" + id(pollNextLocalTask()));
                ForkJoinTask<?> stolen = pollTask();
                System.out.println(id(stolen) + "/" + getQueuedTaskCount() + "/" + id(pollTask()));
                stolen.invoke();
            });
            waitFor(start);
            pool.submit(new ForkQueueProbe('E'));
            ready.countDown();
            worker.get(10, TimeUnit.SECONDS);
        } finally {
            pool.shutdown();
            System.out.println(pool.awaitTermination(5, TimeUnit.SECONDS));
        }
        System.out.println(log);
    }

    static void run(ForkJoinPool pool, Runnable body) throws Exception {
        log.setLength(0);
        try {
            pool.submit(body).get(12, TimeUnit.SECONDS);
        } finally {
            pool.shutdown();
            System.out.println(pool.awaitTermination(5, TimeUnit.SECONDS));
        }
        System.out.println(log);
    }

    public static void main(String[] args) throws Exception {
        System.out.println(id(peekNextLocalTask()) + "/" + id(pollNextLocalTask()) + "/" + id(pollTask()));
        run(new ForkJoinPool(1), ForkQueueProbe::local);
        run(new ForkJoinPool(1, ForkJoinPool.defaultForkJoinWorkerThreadFactory, null, true), ForkQueueProbe::local);
        run(new ForkJoinPool(2), ForkQueueProbe::steal);
        run(new ForkJoinPool(2), ForkQueueProbe::interleaved);
        run(new ForkJoinPool(2, ForkJoinPool.defaultForkJoinWorkerThreadFactory, null, true), ForkQueueProbe::interleaved);
        external();
    }
}
