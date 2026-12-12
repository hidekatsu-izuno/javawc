import java.util.concurrent.*;

public class FutureAnyProbe {
    static int calls;

    static void failure(CompletableFuture<?> f) {
        System.out.println(f.isCancelled());
        try {
            f.join();
            System.out.println("unexpected success");
        } catch (CompletionException e) {
            Throwable cause = e.getCause();
            System.out.println(cause instanceof CancellationException ? "cancelled" : cause.getMessage());
        }
    }

    public static void main(String[] args) {
        CompletableFuture<Object> empty = CompletableFuture.anyOf();
        System.out.println(empty.isDone());
        empty.complete("manual");
        System.out.println(empty.join());
        CompletableFuture<String> left = new CompletableFuture<>();
        CompletableFuture<String> right = new CompletableFuture<>();
        CompletableFuture<String> last = new CompletableFuture<>();
        CompletableFuture<?>[] inputs = {left, right, left, last, right};
        CompletableFuture<Object> race = CompletableFuture.anyOf(inputs);
        inputs[0] = null;
        inputs[1] = last;
        CompletableFuture<Void> callback = race.thenRun(() -> calls++);
        CompletableFuture<Void> unrelated = left.thenRun(() -> calls += 10);
        System.out.println(race.isDone());
        String value = new String("winner");
        right.complete(value);
        System.out.println(race.join() == value);
        System.out.println(callback.isDone());
        System.out.println(left.isDone());
        System.out.println(last.isDone());
        last.complete("last");
        left.complete("left");
        unrelated.join();
        System.out.println(calls);
        System.out.println(CompletableFuture.anyOf(left, right, last).join());
        System.out.println(CompletableFuture.anyOf(right) == (Object) right);
        CompletableFuture<String> pending = new CompletableFuture<>();
        System.out.println(CompletableFuture.anyOf(pending, last, left).join());
        try { System.out.println(CompletableFuture.anyOf(left, null).join()); }
        catch (NullPointerException expected) { System.out.println("trailing null"); }
        try { CompletableFuture.anyOf(pending, null, left); }
        catch (NullPointerException expected) { System.out.println("leading null"); }
        try { CompletableFuture.anyOf((CompletableFuture<?>[]) null); }
        catch (NullPointerException expected) { System.out.println("null array"); }
        CompletableFuture<String> failed = new CompletableFuture<>();
        CompletableFuture<Object> error = CompletableFuture.anyOf(pending, failed);
        failed.completeExceptionally(new IllegalArgumentException("failure"));
        failure(error);
        failure(CompletableFuture.anyOf(failed, right));
        CompletableFuture<String> cancelled = new CompletableFuture<>();
        CompletableFuture<Object> result = CompletableFuture.anyOf(cancelled, pending);
        cancelled.cancel(false);
        failure(result);
        CompletableFuture<String> other = new CompletableFuture<>();
        CompletableFuture.anyOf(pending, other, pending).cancel(true);
        System.out.println(pending.isDone());
        System.out.println(other.isDone());
        CompletableFuture<Object> single = CompletableFuture.anyOf(pending);
        pending.complete(null);
        System.out.println(single.join() == null);
        System.out.println(CompletableFuture.anyOf(pending, other).join() == null);
        System.out.println(CompletableFuture.anyOf(other, CompletableFuture.supplyAsync(() -> "async")).join());
    }
}
