import java.time.Instant;
import java.util.concurrent.Callable;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ExecutionException;
import java.util.concurrent.StructuredTaskScope;
import java.util.concurrent.TimeoutException;
import static java.util.concurrent.StructuredTaskScope.*;

public class StructuredScope21Probe {
    static final class Counting extends StructuredTaskScope<Integer> {
        int count;
        Counting() { super("counter", Thread.ofVirtual().factory()); }
        protected void handleComplete(Subtask<? extends Integer> task) {
            super.handleComplete(task);
            count++;
        }
        int count() { ensureOwnerAndJoined(); return count; }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(StructuredTaskScope.class.isInterface());
        for (var state : Subtask.State.values()) {
            System.out.println(state.name() + "/" + (state == Subtask.State.valueOf(state.name())));
        }
        Counting scope = new Counting();
        try (scope) {
            Callable<Integer> job = () -> Thread.currentThread().isVirtual() ? 7 : 0;
            var first = scope.fork(job);
            System.out.println(scope + "/" + (first.task() == job));
            try { first.get(); } catch (IllegalStateException e) { System.out.println(e.getMessage()); }
            System.out.println((scope.join() == scope) + "/" + first.state() + "/" + first.get());
            System.out.println(first.toString().endsWith("[Completed successfully]"));
            var second = scope.fork(() -> 13);
            System.out.println(first.get());
            try { scope.count(); } catch (IllegalStateException e) { System.out.println(e.getMessage()); }
            scope.joinUntil(Instant.now().plusSeconds(10));
            System.out.println(second.get() + "/" + scope.count() + "/" + scope.isShutdown());
            scope.shutdown();
            System.out.println(scope + "/" + scope.isShutdown());
            var skipped = scope.fork(() -> 17);
            System.out.println(skipped.state() + "/" + skipped.toString().endsWith("[Unavailable]"));
        }
        System.out.println(scope);
        try (var failed = new ShutdownOnFailure()) {
            var task = failed.fork(() -> { throw new IllegalArgumentException("bad"); });
            failed.join();
            System.out.println(task.state() + "/" + (failed.exception().get() == task.exception()));
            System.out.println(task.toString().endsWith("[Failed: java.lang.IllegalArgumentException: bad]"));
            try { failed.throwIfFailed(); } catch (ExecutionException e) {
                System.out.println(e.getCause().getMessage());
            }
            try { failed.throwIfFailed(t -> new IllegalStateException("mapped")); }
            catch (IllegalStateException e) { System.out.println(e.getMessage()); }
        }
        try (var success = new ShutdownOnSuccess<String>()) {
            success.fork(() -> null);
            System.out.println((success.join().result() == null) + "/" + success.isShutdown());
        }
        try (var success = new ShutdownOnSuccess<String>()) {
            success.fork(() -> { throw new Exception("failed"); });
            success.join();
            try { success.result(); } catch (ExecutionException e) {
                System.out.println(e.getCause().getMessage());
            }
        }
        try (var success = new ShutdownOnSuccess<String>()) {
            try { success.result(); } catch (IllegalStateException e) { System.out.println(e.getMessage()); }
            success.fork(() -> "done");
            System.out.println(success.joinUntil(Instant.now().plusSeconds(10)).result());
        }
        try (var success = new ShutdownOnFailure()) {
            success.fork(() -> "fine");
            success.join().throwIfFailed();
            System.out.println(success.exception().isEmpty());
        }
        var key = ScopedValue.<String>newInstance();
        ScopedValue.where(key, "inherited").call(() -> {
            try (var nested = new StructuredTaskScope<String>()) {
                var task = nested.fork(() -> {
                    nested.fork(() -> "also joined");
                    try (var inner = new StructuredTaskScope<String>()) {
                        var descendant = inner.fork(() -> {
                            nested.fork(() -> "from child scope");
                            return "child";
                        });
                        inner.join();
                        descendant.get();
                    }
                    try { nested.join(); } catch (WrongThreadException e) { return key.get(); }
                    return "wrong owner";
                });
                nested.join();
                System.out.println(task.get());
            }
            return null;
        });
        CountDownLatch started = new CountDownLatch(1);
        boolean[] interrupted = new boolean[1];
        try (var cancelled = new ShutdownOnFailure()) {
            var sibling = cancelled.fork(() -> {
                started.countDown();
                try { new CountDownLatch(1).await(); }
                catch (InterruptedException e) { interrupted[0] = true; }
                return 9;
            });
            cancelled.fork(() -> {
                started.await();
                throw new IllegalStateException("cancel");
            });
            cancelled.join();
            System.out.println(sibling.state() + "/" + cancelled.isShutdown());
        }
        System.out.println(interrupted[0]);
        var unjoined = new StructuredTaskScope<Integer>();
        unjoined.fork(() -> 42);
        try { unjoined.close(); } catch (IllegalStateException e) { System.out.println(e.getMessage()); }
        unjoined.close();
        try { unjoined.join(); } catch (IllegalStateException e) { System.out.println(e.getMessage()); }
        try (var check = new StructuredTaskScope<Integer>()) {
            try { check.fork(null); } catch (NullPointerException e) { System.out.println(e.getMessage()); }
            Thread outside = Thread.ofVirtual().start(() -> {
                try { check.shutdown(); } catch (WrongThreadException e) { System.out.println(e.getMessage()); }
            });
            outside.join();
        }
        try (var timed = new StructuredTaskScope<String>()) {
            CountDownLatch latch = new CountDownLatch(1);
            var child = timed.fork(() -> { latch.await(); return "awake"; });
            try { timed.joinUntil(Instant.EPOCH); }
            catch (TimeoutException e) { System.out.println("timeout/" + timed.isShutdown()); }
            finally { latch.countDown(); }
            timed.join();
            System.out.println(child.get());
        }
    }
}
