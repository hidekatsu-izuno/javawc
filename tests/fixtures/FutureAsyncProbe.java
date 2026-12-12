import java.util.concurrent.*;

public class FutureAsyncProbe {
    static Runnable pending;
    static int calls;
    static final Executor queue = task -> pending = task;

    static class Custom extends CompletableFuture<Integer> {
        public Executor defaultExecutor() { return queue; }
    }

    public static void main(String[] args) {
        Custom target = new Custom();
        System.out.println(target.completeAsync(() -> ++calls) == target);
        System.out.println(pending instanceof CompletableFuture.AsynchronousCompletionTask);
        System.out.println(target.isDone());
        pending.run();
        pending.run();
        System.out.println(target.join());
        target.completeAsync(() -> ++calls, queue);
        pending.run();
        System.out.println(calls);
        CompletableFuture<Integer> cancelled = new CompletableFuture<>();
        cancelled.completeAsync(() -> ++calls, queue);
        cancelled.cancel(false);
        pending.run();
        System.out.println(calls);
        try {
            new CompletableFuture<>().completeAsync(() -> 1, task -> {
                throw new RejectedExecutionException();
            });
        } catch (RejectedExecutionException e) { System.out.println("rejected"); }
        try {
            target.completeAsync(null, queue);
        } catch (NullPointerException e) { System.out.println("null"); }
        System.out.println(new CompletableFuture<Integer>().completeAsync(() -> 42).join());
    }
}
