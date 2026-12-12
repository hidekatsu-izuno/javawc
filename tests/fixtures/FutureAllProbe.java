import java.util.concurrent.*;

public class FutureAllProbe {
    static int callbacks;

    public static void main(String[] args) {
        System.out.println(CompletableFuture.allOf().join() == null);
        CompletableFuture<String> done = CompletableFuture.completedFuture("done");
        System.out.println(CompletableFuture.allOf(done).join() == null);
        CompletableFuture<String> a = new CompletableFuture<>();
        CompletableFuture<String> b = new CompletableFuture<>();
        CompletableFuture<?>[] inputs = {a, done, b, a, b};
        CompletableFuture<Void> all = CompletableFuture.allOf(inputs);
        inputs[0] = null;
        CompletableFuture<Void> after = all.thenRun(() -> callbacks++);
        b.complete("second");
        System.out.println(all.isDone());
        a.complete("first");
        System.out.println(after.isDone());
        System.out.println(callbacks);
        CompletableFuture<String> left = new CompletableFuture<>();
        CompletableFuture<String> right = new CompletableFuture<>();
        CompletableFuture<Void> both = CompletableFuture.allOf(left, right);
        right.completeExceptionally(new IllegalArgumentException("right"));
        System.out.println(both.isDone());
        left.completeExceptionally(new IllegalStateException("left"));
        try { both.join(); }
        catch (CompletionException e) { System.out.println(e.getCause().getMessage()); }
        CompletableFuture<Object> one = new CompletableFuture<>();
        CompletableFuture<Void> dependent = CompletableFuture.allOf(one);
        one.cancel(true);
        System.out.println(dependent.isCancelled());
        try { dependent.join(); }
        catch (CompletionException e) { System.out.println(e.getCause() instanceof CancellationException); }
        CompletableFuture<Object> other = new CompletableFuture<>();
        CompletableFuture.allOf(other, done).cancel(true);
        System.out.println(other.isDone());
        try { CompletableFuture.allOf(done, null); }
        catch (NullPointerException e) { System.out.println("null"); }
        CompletableFuture<Void> task = CompletableFuture.runAsync(() -> callbacks++);
        CompletableFuture.allOf(task, done).join();
        System.out.println(callbacks);
    }
}
