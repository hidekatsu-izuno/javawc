import java.util.concurrent.*;

public class FutureBothProbe {
    static int calls;

    static void failure(CompletableFuture<?> f) {
        try {
            f.join();
            System.out.println("unexpected success");
        } catch (CompletionException expected) {
            Throwable cause = expected.getCause();
            System.out.println(cause instanceof CancellationException ? "cancelled" : cause.getMessage());
        }
    }

    public static void main(String[] args) {
        CompletableFuture<String> a = new CompletableFuture<>();
        CompletableFuture<String> b = new CompletableFuture<>();
        CompletionStage<String> stage = a;
        CompletableFuture<String> joined = stage.thenCombine(b, (x, y) -> x + y).toCompletableFuture();
        CompletableFuture<Void> accepted = a.thenAcceptBoth(b, (x, y) -> calls += x.length() + y.length());
        CompletableFuture<Void> ran = stage.runAfterBoth(b, () -> calls++).toCompletableFuture();
        b.complete("right");
        System.out.println(joined.isDone());
        System.out.println(calls);
        a.complete("left");
        System.out.println(joined.join());
        System.out.println(accepted.join() == null);
        System.out.println(ran.join() == null);
        System.out.println(calls);
        System.out.println(a.thenCombine(b, (x, y) -> y + x).join());
        CompletableFuture<String> same = new CompletableFuture<>();
        CompletableFuture<String> twice = same.thenCombine(same, (x, y) -> { calls++; return x + y; });
        same.complete("x");
        System.out.println(twice.join());
        System.out.println(calls);
        CompletableFuture<String> empty = CompletableFuture.completedFuture(null);
        System.out.println(empty.thenCombine(b, (x, y) -> x == null ? y : x).join());
        failure(a.thenCombine(b, (x, y) -> { throw new IllegalStateException("callback"); }));
        CompletableFuture<String> l = new CompletableFuture<>();
        CompletableFuture<String> r = new CompletableFuture<>();
        CompletableFuture<Void> both = l.runAfterBoth(r, () -> calls++);
        r.completeExceptionally(new IllegalArgumentException("second"));
        System.out.println(both.isDone());
        l.completeExceptionally(new IllegalStateException("first"));
        failure(both);
        failure(a.thenCombine(r, (x, y) -> x));
        CompletableFuture<String> c = new CompletableFuture<>();
        CompletableFuture<Void> cancelled = stage.thenAcceptBoth(c, (x, y) -> calls++).toCompletableFuture();
        c.cancel(true);
        System.out.println(cancelled.isCancelled());
        failure(cancelled);
        CompletableFuture<String> pending = new CompletableFuture<>();
        pending.runAfterBoth(a, () -> calls++).cancel(true);
        System.out.println(pending.isDone());
        pending.complete("unused");
        System.out.println(calls);
        try { a.thenCombine(null, (x, y) -> x); }
        catch (NullPointerException e) { System.out.println("null stage"); }
        try { a.runAfterBoth(b, null); }
        catch (NullPointerException e) { System.out.println("null action"); }
    }
}
