import java.util.concurrent.*;
import static java.util.concurrent.TimeUnit.*;

public class FutureDeadlineProbe {
    static int submitted;
    static final Executor direct = task -> {
        submitted++;
        task.run();
    };

    public static void main(String[] args) throws Exception {
        CompletableFuture<String> expired = new CompletableFuture<>();
        System.out.println(expired.orTimeout(15, MILLISECONDS) == expired);
        System.out.println(expired.handle((v, e) -> e instanceof TimeoutException).join());
        try { expired.get(); }
        catch (ExecutionException e) { System.out.println(e.getCause() instanceof TimeoutException); }
        try { expired.join(); }
        catch (CompletionException e) { System.out.println(e.getCause() instanceof TimeoutException); }
        CompletableFuture<Object> fallback = new CompletableFuture<>();
        Object value = new Object();
        System.out.println(fallback.completeOnTimeout(value, 1, MILLISECONDS) == fallback);
        System.out.println(fallback.join() == value);
        System.out.println(new CompletableFuture<String>().completeOnTimeout(null, -1, DAYS).join() == null);

        CompletableFuture<String> early = new CompletableFuture<>();
        early.orTimeout(Long.MAX_VALUE, DAYS).completeOnTimeout("unused", 1, HOURS);
        System.out.println(early.complete("first"));
        System.out.println(early.orTimeout(0, NANOSECONDS).join());
        CompletableFuture<String> multiple = new CompletableFuture<>();
        multiple.completeOnTimeout("late", 1, DAYS).completeOnTimeout("early", 1, MILLISECONDS);
        System.out.println(multiple.join());
        CompletableFuture<String> cancelled = new CompletableFuture<>();
        cancelled.completeOnTimeout("unused", 1, HOURS);
        cancelled.cancel(false);
        System.out.println(cancelled.isCancelled());

        CompletableFuture<String> pending = new CompletableFuture<>();
        CompletableFuture<String> dependent = pending.thenApply(s -> s + "!");
        dependent.orTimeout(5, MILLISECONDS);
        System.out.println(dependent.exceptionally(e -> e instanceof TimeoutException ? "expired" : "other").join());
        System.out.println(pending.isDone());
        pending.complete("late");
        System.out.println(dependent.isCompletedExceptionally());

        Executor delayed = CompletableFuture.delayedExecutor(5, MILLISECONDS, direct);
        CompletableFuture<String> delayedValue = CompletableFuture.supplyAsync(() -> "delayed", delayed);
        System.out.println(delayedValue.get(5, SECONDS));
        System.out.println(submitted);
        System.out.println(early.thenApplyAsync(s -> s + "-again", delayed).join());
        System.out.println(submitted);
        System.out.println(CompletableFuture.supplyAsync(() -> "default",
                CompletableFuture.delayedExecutor(0, NANOSECONDS)).join());

        try { early.orTimeout(1, null); }
        catch (NullPointerException expected) { System.out.println("null unit"); }
        try { early.completeOnTimeout("unused", 1, null); }
        catch (NullPointerException expected) { System.out.println("null fallback unit"); }
        try { CompletableFuture.delayedExecutor(1, SECONDS, null); }
        catch (NullPointerException expected) { System.out.println("null executor"); }
        try { CompletableFuture.delayedExecutor(1, null); }
        catch (NullPointerException expected) { System.out.println("null delay unit"); }
    }
}
