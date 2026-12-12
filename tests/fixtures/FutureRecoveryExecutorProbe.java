import java.util.concurrent.*;

public class FutureRecoveryExecutorProbe {
    static Runnable pending;
    static Executor queue = task -> pending = task;
    static class Custom extends CompletableFuture<String> {
        @Override public Executor defaultExecutor() { return queue; }
    }
    public static void main(String[] args) {
        Custom source = new Custom();
        CompletionStage<String> base = source;
        var recovery = base.exceptionallyAsync(e -> e.getMessage()).toCompletableFuture();
        source.completeExceptionally(new IllegalArgumentException("original"));
        System.out.println(recovery.isDone());
        pending.run();
        System.out.println(recovery.join());
        pending = null;
        var nested = new CompletableFuture<String>();
        var composed = source.exceptionallyComposeAsync(e -> nested, queue);
        pending.run();
        System.out.println(composed.isDone());
        nested.complete("recovered");
        System.out.println(composed.join());
        pending = null;
        var successful = CompletableFuture.completedFuture("unchanged");
        var passthrough = successful.exceptionallyAsync(e -> "failed", queue);
        System.out.println(passthrough.isDone());
        if (pending != null) pending.run();
        System.out.println(passthrough.join());
        pending = null;
        var passCompose = successful.exceptionallyComposeAsync(e -> nested, queue);
        System.out.println(passCompose.isDone());
        if (pending != null) pending.run();
        System.out.println(passCompose.join());
        System.out.println(source.exceptionallyComposeAsync(e -> successful, Runnable::run).join());
    }
}
