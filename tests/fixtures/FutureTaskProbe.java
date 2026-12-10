import java.util.concurrent.*;
public class FutureTaskProbe {
    static int calls;
    static class Custom extends FutureTask<String> {
        int finishes;
        Custom(Callable<String> work) { super(work); }
        protected void done() { finishes++; }
        boolean resetRun() { return runAndReset(); }
    }
    public static void main(String[] a) throws Exception {
        Custom task = new Custom(() -> { calls++; return "result"; });
        System.out.println(task.isDone()+":"+task.isCancelled()+":"+(task instanceof RunnableFuture));
        try { task.get(0, TimeUnit.NANOSECONDS); } catch (TimeoutException e) { System.out.println("timed"); }
        System.out.println(task.resetRun()+":"+task.isDone()+":"+calls);
        Thread worker = new Thread(task, "worker");
        worker.start();
        System.out.println(task.get(10, TimeUnit.SECONDS));
        worker.join();
        task.run();
        System.out.println(task.get()+":"+task.finishes+":"+calls+":"+task.cancel(true));
        FutureTask<Integer> withResult = new FutureTask<>(() -> { calls += 10; }, 88);
        withResult.run();
        System.out.println(withResult.get()+":"+calls);
        IllegalStateException failure = new IllegalStateException("failed");
        FutureTask<Void> bad = new FutureTask<>(() -> { throw failure; });
        bad.run();
        try { bad.get(); } catch (ExecutionException e) { System.out.println((e.getCause()==failure)+":"+e.getMessage()); }
        Custom cancelled = new Custom(() -> "impossible");
        System.out.println(cancelled.cancel(false)+":"+cancelled.cancel(true)+":"+cancelled.isDone()+":"+
            cancelled.isCancelled()+":"+cancelled.finishes);
        try { cancelled.get(); } catch (CancellationException e) { System.out.println("cancelled"); }
        FutureTask<Void> wait = new FutureTask<>(() -> null);
        Thread.currentThread().interrupt();
        try { wait.get(); } catch (InterruptedException e) { System.out.println("interrupt:"+Thread.currentThread().isInterrupted()); }
        try { task.get(0, null); } catch (NullPointerException e) { System.out.println("null unit"); }
        try { new FutureTask<Void>((Callable<Void>)null); } catch (NullPointerException e) { System.out.println("null callable"); }
    }
}
