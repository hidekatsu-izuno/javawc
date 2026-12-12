import java.util.concurrent.*;

public class FutureStateProbe {
    static final IllegalStateException cause = new IllegalStateException("original");

    static class Wrapped implements Future<String> {
        final Future<String> delegate;
        boolean interrupt;
        Wrapped(Future<String> delegate) { this.delegate = delegate; }
        public boolean isDone() { return delegate.isDone(); }
        public boolean isCancelled() { return delegate.isCancelled(); }
        public boolean cancel(boolean flag) { return delegate.cancel(flag); }
        public String get() throws ExecutionException, InterruptedException {
            if (interrupt) {
                interrupt = false;
                throw new InterruptedException();
            }
            return delegate.get();
        }
        public String get(long timeout, TimeUnit unit) throws ExecutionException, InterruptedException {
            return get();
        }
    }

    static void check(Future<String> future) {
        System.out.println(future.state().name());
        try { System.out.println("result=" + future.resultNow()); }
        catch (IllegalStateException e) { System.out.println("result error=" + e.getMessage()); }
        try { System.out.println("cause=" + (future.exceptionNow() == cause)); }
        catch (IllegalStateException e) { System.out.println("exception error=" + e.getMessage()); }
    }

    public static void main(String[] args) throws Exception {
        for (Future.State state : Future.State.values()) {
            System.out.println(state.ordinal() + " " + state.name());
            System.out.println(Future.State.valueOf(state.name()) == state);
        }
        CompletableFuture<String> manual = new CompletableFuture<>();
        check(manual);
        check(new Wrapped(manual));
        manual.complete(null);
        check(manual);
        System.out.println(manual.state() == Future.State.SUCCESS && manual.resultNow() == null);
        CompletableFuture<String> failed = CompletableFuture.failedFuture(new CompletionException(cause));
        check(failed);
        System.out.println(failed.exceptionNow() == cause);
        check(new Wrapped(failed));
        CompletableFuture<String> cancelled = new CompletableFuture<>();
        cancelled.cancel(false);
        check(cancelled);
        check(new Wrapped(cancelled));
        FutureTask<String> task = new FutureTask<>(() -> "value");
        check(task);
        task.run();
        check(task);
        System.out.println(task.state() == Future.State.SUCCESS);
        System.out.println(task.resultNow());
        FutureTask<String> broken = new FutureTask<>(() -> { throw cause; });
        broken.run();
        check(broken);
        System.out.println(broken.exceptionNow() == cause);
        FutureTask<String> skipped = new FutureTask<>(() -> "skipped");
        skipped.cancel(true);
        check(skipped);
        Wrapped wrapped = new Wrapped(task);
        wrapped.interrupt = true;
        System.out.println(wrapped.resultNow());
        System.out.println(Thread.interrupted());
        wrapped = new Wrapped(broken);
        wrapped.interrupt = true;
        System.out.println(wrapped.exceptionNow() == cause);
        System.out.println(Thread.interrupted());
        wrapped.interrupt = true;
        System.out.println(wrapped.state() == Future.State.FAILED);
        System.out.println(Thread.interrupted());
        ExecutorService pool = Executors.newSingleThreadExecutor();
        try {
            Future<String> f = pool.submit(() -> "pool");
            f.get();
            check(f);
        } finally {
            pool.shutdown();
        }
    }
}
