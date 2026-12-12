import java.util.concurrent.*;

public class FutureEitherProbe {
    static int calls;
    static String accepted;

    static void failure(CompletableFuture<?> result) {
        System.out.println(result.isDone());
        if (!result.isDone()) return;
        try {
            result.join();
            System.out.println("unexpected success");
        } catch (CompletionException ex) {
            Throwable cause = ex.getCause();
            System.out.println(cause instanceof CancellationException ? "cancelled" : cause.getMessage());
        }
    }

    public static void main(String[] args) {
        CompletableFuture<String> left = new CompletableFuture<>();
        CompletableFuture<String> right = new CompletableFuture<>();
        CompletionStage<String> stage = left;
        CompletableFuture<String> winner = stage.applyToEither(right, s -> s + "!").toCompletableFuture();
        CompletableFuture<Void> consume = left.acceptEither(right, s -> accepted = s);
        CompletableFuture<Void> run = stage.runAfterEither(right, () -> calls++).toCompletableFuture();
        System.out.println(winner.isDone());
        right.complete("right");
        System.out.println(winner.join());
        System.out.println(consume.join() == null);
        System.out.println(run.join() == null);
        System.out.println(left.isDone());
        left.complete("left");
        System.out.println(accepted);
        System.out.println(calls);
        System.out.println(left.applyToEither(right, s -> s).join());
        stage.acceptEither(right, s -> accepted = s).toCompletableFuture().join();
        System.out.println(accepted);
        CompletableFuture<String> pending = new CompletableFuture<>();
        System.out.println(pending.applyToEither(right, s -> s).join());
        System.out.println(left.applyToEither(pending, s -> s).join());
        CompletableFuture<String> same = new CompletableFuture<>();
        CompletableFuture<Void> once = same.runAfterEither(same, () -> calls++);
        same.complete(null);
        once.join();
        System.out.println(calls);
        System.out.println(same.applyToEither(right, s -> s == null ? "null value" : s).join());
        CompletableFuture<String> failed = new CompletableFuture<>();
        CompletableFuture<Void> skipped = pending.acceptEither(failed, s -> calls++);
        failed.completeExceptionally(new IllegalStateException("early failure"));
        failure(skipped);
        failure(failed.applyToEither(left, s -> s));
        failure(left.applyToEither(right, s -> { throw new IllegalStateException("callback"); }));
        CompletableFuture<String> cancelled = new CompletableFuture<>();
        CompletableFuture<Void> dependent = cancelled.runAfterEither(pending, () -> calls++);
        cancelled.cancel(true);
        System.out.println(dependent.isCancelled());
        failure(dependent);
        CompletableFuture<String> other = new CompletableFuture<>();
        pending.runAfterEither(other, () -> calls++).cancel(true);
        System.out.println(pending.isDone());
        System.out.println(other.isDone());
        pending.complete("late");
        other.complete("later");
        System.out.println(calls);
        CompletableFuture<String> a = new CompletableFuture<>();
        CompletableFuture<String> b = new CompletableFuture<>();
        CompletableFuture<String> nested = a.applyToEither(b, s -> {
            calls++;
            b.complete("reentrant");
            return s;
        });
        a.complete("outer");
        System.out.println(nested.join());
        System.out.println(calls);
        try { left.applyToEither(null, x -> x); }
        catch (NullPointerException e) { System.out.println("null stage"); }
        try { left.acceptEither(right, null); }
        catch (NullPointerException e) { System.out.println("null callback"); }
    }
}
