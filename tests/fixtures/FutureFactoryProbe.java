import java.util.concurrent.*;

public class FutureFactoryProbe {
    static int count;
    public static void main(String[] args) throws Exception {
        Executor direct = Runnable::run;
        CompletableFuture<Integer> failed = CompletableFuture.supplyAsync(() -> {
            throw new IllegalStateException("supplier");
        }, direct);
        try { failed.join(); }
        catch (CompletionException e) { System.out.println(e.getCause().getMessage()); }
        try { failed.get(); }
        catch (ExecutionException e) { System.out.println(e.getCause().getMessage()); }
        CompletionException wrapped = new CompletionException(new IllegalArgumentException());
        try { CompletableFuture.runAsync(() -> { throw wrapped; }, direct).join(); }
        catch (CompletionException e) { System.out.println(e == wrapped); }
        System.out.println(CompletableFuture.supplyAsync(() -> 7).thenApply(n -> n + 1).join());
        System.out.println(CompletableFuture.runAsync(() -> count++).join() == null);
        System.out.println(count);
    }
}
