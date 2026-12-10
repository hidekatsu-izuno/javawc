import java.util.*;
import java.util.concurrent.*;

public class ExecutorBulkProbe {
    static class Inline extends AbstractExecutorService {
        int constructed, executed, rejectedAfter = -1;
        final ArrayList<Runnable> accepted = new ArrayList<>();
        public void shutdown() {}
        public List<Runnable> shutdownNow() { return Collections.emptyList(); }
        public boolean isShutdown() { return false; }
        public boolean isTerminated() { return false; }
        public boolean awaitTermination(long time, TimeUnit unit) { return false; }
        protected <T> RunnableFuture<T> newTaskFor(Callable<T> work) {
            constructed++;
            return super.newTaskFor(work);
        }
        protected <T> RunnableFuture<T> newTaskFor(Runnable work, T value) {
            constructed++;
            return super.newTaskFor(work, value);
        }
        public void execute(Runnable work) {
            if (executed++ == rejectedAfter) throw new RejectedExecutionException("closed");
            accepted.add(work);
            work.run();
        }
    }
    static class Deferred extends Inline {
        public void execute(Runnable work) { accepted.add(work); }
    }
    public static void main(String[] args) throws Exception {
        Inline pool = new Inline();
        System.out.println(pool.submit(() -> 19).get());
        System.out.println(pool.submit(() -> {}, "answer").get());
        System.out.println(pool.submit((Runnable) () -> {}).get());
        List<Callable<String>> inputs = Arrays.asList(() -> "first", () -> { throw new IllegalStateException("bad"); }, () -> "third");
        List<Future<String>> all = pool.invokeAll(inputs);
        System.out.println(all.getClass().getName()+":"+all.get(0).get()+":"+all.get(2).get());
        try { all.get(1).get(); } catch (ExecutionException e) { System.out.println(e.getCause().getMessage()); }
        System.out.println(pool.constructed+":"+pool.executed+":"+pool.invokeAll(Collections.emptyList()).size());
        int old = pool.executed;
        List<Future<String>> timedOut = pool.invokeAll(inputs, 0, TimeUnit.NANOSECONDS);
        System.out.println((old==pool.executed)+":"+timedOut.size()+":"+timedOut.get(0).isCancelled()+":"+timedOut.get(2).isCancelled());
        List<Future<String>> timedAll = pool.invokeAll(inputs, 20, TimeUnit.SECONDS);
        System.out.println(timedAll.get(0).get()+":"+timedAll.get(2).get()+":"+timedAll.get(1).isDone());
        Deferred queued = new Deferred();
        List<Future<String>> queuedOut = queued.invokeAll(inputs, 20, TimeUnit.MILLISECONDS);
        System.out.println(queued.accepted.size()+":"+queuedOut.get(0).isCancelled()+":"+queuedOut.get(2).isCancelled());
        Thread.currentThread().interrupt();
        try { queued.invokeAll(inputs); } catch (InterruptedException e) {
            System.out.println("interrupt:"+Thread.currentThread().isInterrupted()+":"+((Future<?>)queued.accepted.get(3)).isCancelled());
        }
        pool.rejectedAfter = pool.executed + 1;
        try { pool.invokeAll(inputs); } catch (RejectedExecutionException e) { System.out.println(e.getMessage()); }
        try { pool.submit((Runnable)null); } catch (NullPointerException e) { System.out.println("null"); }
    }
}
