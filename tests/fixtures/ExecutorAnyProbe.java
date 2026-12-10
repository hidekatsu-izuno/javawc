import java.util.*;
import java.util.concurrent.*;

public class ExecutorAnyProbe {
    static class Test extends AbstractExecutorService {
        int submitted;
        final boolean defer;
        Test(boolean defer) { this.defer = defer; }
        public void shutdown() {}
        public List<Runnable> shutdownNow() { return Collections.emptyList(); }
        public boolean isShutdown() { return false; }
        public boolean isTerminated() { return false; }
        public boolean awaitTermination(long time, TimeUnit unit) { return false; }
        public void execute(Runnable command) {
            submitted++;
            if (!defer) command.run();
        }
    }
    public static void main(String[] args) throws Exception {
        Callable<String> fail1 = () -> {throw new IllegalArgumentException("first");};
        Callable<String> fail2 = () -> {throw new IllegalArgumentException("second");};
        Test inline = new Test(false);
        List<Callable<String>> tasks = Arrays.asList(() -> "yes", () -> "wrong");
        System.out.println(inline.invokeAny(tasks)+":"+inline.submitted);
        System.out.println(inline.invokeAny(Arrays.asList(fail1, () -> "second", () -> "wrong"))+":"+inline.submitted);
        try { inline.invokeAny(Arrays.asList(fail1, fail2)); }
        catch (ExecutionException e) { System.out.println(e.getCause().getMessage()+":"+inline.submitted); }
        System.out.println(inline.invokeAny(tasks, 0, TimeUnit.SECONDS)+":"+inline.submitted);
        Test queued = new Test(true);
        try { queued.invokeAny(tasks, 10, TimeUnit.MILLISECONDS); }
        catch (TimeoutException e) { System.out.println("timeout:"+queued.submitted); }
        Thread.currentThread().interrupt();
        try { queued.invokeAny(tasks); }
        catch (InterruptedException e) { System.out.println("interrupt:"+queued.submitted+":"+Thread.interrupted()); }
        try { inline.invokeAny(Collections.emptyList()); }
        catch (IllegalArgumentException e) { System.out.println("empty:"+e.getMessage()); }
        try { inline.invokeAny(Arrays.asList((Callable<String>)null)); }
        catch (NullPointerException e) { System.out.println("null-entry"); }
        System.out.println(inline.invokeAny(Collections.singletonList(() -> null)) == null);
    }
}
