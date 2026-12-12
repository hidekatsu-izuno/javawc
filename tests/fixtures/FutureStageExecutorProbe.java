import java.util.concurrent.*;

public class FutureStageExecutorProbe {
    static Runnable pending;
    static int calls;
    static Executor queue = task -> {
        if (pending != null) throw new AssertionError("already queued");
        pending = task;
    };
    static Executor direct = Runnable::run;
    static Executor reject = task -> { throw new RejectedExecutionException("rejected"); };

    static void drain() {
        Runnable task = pending;
        pending = null;
        task.run();
        task.run();
    }

    static void failure(CompletableFuture<?> future) {
        try {
            future.join();
            System.out.println("unexpected success");
        } catch (CompletionException e) {
            System.out.println(e.getCause().getMessage());
        }
    }

    static void timing(CompletableFuture<?> result) {
        System.out.println(result.isDone());
        if (pending != null) drain();
        failure(result);
    }

    static void registrationTiming(CompletableFuture<String> ready, CompletableFuture<String> failed) {
        timing(failed.thenComposeAsync(s -> ready, queue));
        timing(failed.thenCombineAsync(ready, (x, y) -> x, queue));
        timing(failed.applyToEitherAsync(ready, x -> x, queue));
        CompletableFuture<String> left = new CompletableFuture<>();
        CompletableFuture<String> right = new CompletableFuture<>();
        CompletableFuture<String> early = left.applyToEitherAsync(right, x -> x, queue);
        right.completeExceptionally(new IllegalArgumentException("later failure"));
        timing(early);
        CompletableFuture<String> chosen = left.applyToEitherAsync(ready, s -> s, queue);
        left.complete("late left");
        drain();
        System.out.println(chosen.join());
        failure(failed.whenCompleteAsync((s, e) -> calls++, reject));
    }

    public static void main(String[] args) {
        CompletableFuture<String> left = new CompletableFuture<>();
        CompletionStage<String> stage = left;
        CompletableFuture<String> first = stage.thenApplyAsync(s -> {
            calls++;
            return s + "!";
        }, queue).toCompletableFuture();
        System.out.println(pending == null);
        left.complete("left");
        System.out.println(first.isDone());
        System.out.println(pending instanceof CompletableFuture.AsynchronousCompletionTask);
        drain();
        System.out.println(first.join());
        System.out.println(calls);
        CompletableFuture<Void> cancelled = left.thenRunAsync(() -> calls++, queue);
        cancelled.cancel(false);
        drain();
        System.out.println(calls);
        left.thenAcceptAsync(s -> calls += s.length(), direct).join();
        System.out.println(calls);
        CompletableFuture<String> right = new CompletableFuture<>();
        CompletableFuture<String> combination = left.thenCombineAsync(right, (x,y) -> x + y, queue);
        System.out.println(pending == null);
        right.complete("right");
        System.out.println(combination.isDone());
        drain();
        System.out.println(combination.join());
        stage.thenAcceptBothAsync(right, (x,y) -> calls += y.length(), direct).toCompletableFuture().join();
        left.runAfterBothAsync(right, () -> calls++, direct).join();
        System.out.println(calls);
        CompletableFuture<String> slow = new CompletableFuture<>();
        CompletableFuture<String> race = slow.applyToEitherAsync(right, s -> s + "!", queue);
        drain();
        System.out.println(race.join());
        slow.acceptEitherAsync(right, s -> calls += s.length(), direct).join();
        slow.runAfterEitherAsync(right, () -> calls++, direct).join();
        slow.complete("slow");
        System.out.println(calls);
        CompletableFuture<String> inner = new CompletableFuture<>();
        CompletableFuture<String> composed = left.thenComposeAsync(s -> inner, queue);
        drain();
        System.out.println(composed.isDone());
        inner.complete("nested");
        System.out.println(composed.join());
        CompletableFuture<String> bad = new CompletableFuture<>();
        bad.completeExceptionally(new IllegalStateException("source"));
        registrationTiming(right, bad);
        failure(bad.thenApplyAsync(s -> s, reject));
        failure(left.thenApplyAsync(s -> s, reject));
        failure(left.thenCombineAsync(right, (a, b) -> b, reject));
        failure(left.thenRunAsync(() -> { throw new IllegalArgumentException("callback"); }, direct));
        System.out.println(bad.handleAsync((s, e) -> e.getMessage(), direct).join());
        failure(bad.whenCompleteAsync((s, e) -> calls++, direct));
        System.out.println(calls);
        try { left.thenRunAsync(() -> {}, null); }
        catch (NullPointerException e) { System.out.println("null executor"); }
        try { left.thenAcceptAsync(null, queue); }
        catch (NullPointerException e) { System.out.println("null callback"); }
        System.out.println(left.thenApplyAsync(s -> s + "-default").join());
        System.out.println(left.thenCombineAsync(right, (x,y) -> y + x).join());
    }
}
