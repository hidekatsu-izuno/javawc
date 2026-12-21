import java.util.concurrent.*;

public class MinimalStageProbe {
    static String status(Object future) {
        String text = future.toString();
        return text.substring(text.indexOf('['));
    }

    public static void main(String[] args) {
        CompletableFuture<Integer> source = new CompletableFuture<>();
        System.out.println(status(source));
        CompletionStage<Integer> stage = source.minimalCompletionStage();
        CompletionStage<Integer> doubled = stage.thenApply(i -> i * 2);
        System.out.println(source.getNumberOfDependents() + " " + status(source));
        try {
            ((CompletableFuture<Integer>) doubled).complete(123);
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("restricted");
        }
        CompletableFuture<Integer> detached = stage.toCompletableFuture();
        System.out.println(detached.complete(11) + " " + source.isDone());
        source.complete(21);
        System.out.println(doubled.toCompletableFuture().join() + " " + detached.join());
        System.out.println(status(source) + " " + source.getNumberOfDependents());
        CompletionStage<String> ready = CompletableFuture.completedStage("ok");
        System.out.println(ready.toCompletableFuture().join() + " " + (ready == ready.toCompletableFuture()));
        RuntimeException error = new IllegalArgumentException("bad");
        CompletionStage<String> failed = CompletableFuture.failedStage(error);
        System.out.println(status(failed));
        try {
            failed.toCompletableFuture().join();
        } catch (CompletionException e) {
            System.out.println(error == e.getCause());
        }
        FutureTask<Integer> task = new FutureTask<>(() -> 4);
        System.out.println(status(task).startsWith("[Not completed, task = "));
        task.run();
        System.out.println(status(task));
        FutureTask<Integer> cancelled = new FutureTask<>(() -> 5);
        cancelled.cancel(false);
        System.out.println(status(cancelled));
        FutureTask<Integer> bad = new FutureTask<>(() -> { throw error; });
        bad.run();
        System.out.println(status(bad));
    }
}
