import java.util.concurrent.StructuredTaskScope;
import java.util.concurrent.StructuredTaskScope.Joiner;
import java.util.concurrent.Callable;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

public class StructuredScopeProbe {
    static final ScopedValue<String> KEY = ScopedValue.newInstance();

    static void bindings() throws Exception {
        try (var scope = StructuredTaskScope.open()) {
            var a = scope.fork(() -> KEY.get() + ":" + Thread.currentThread().isVirtual());
            var b = scope.fork(() -> ScopedValue.where(KEY, "inner").call(KEY::get));
            var c = scope.fork((Runnable) () -> {});
            try { a.get(); } catch (IllegalStateException ex) { System.out.println(ex.getMessage()); }
            ScopedValue.where(KEY, "changed").run(() -> {
                try { scope.fork(() -> "invalid"); }
                catch (Exception ex) { System.out.println(ex.getClass().getName()); }
            });
            scope.join();
            System.out.println(a.state() + ":" + a.get());
            System.out.println(b.state() + ":" + b.get());
            System.out.println(c.state() + ":" + c.get());
            System.out.println(scope.isCancelled() + ":" + KEY.get());
            try { a.exception(); } catch (IllegalStateException ex) { System.out.println(ex.getMessage()); }
            try { scope.join(); } catch (IllegalStateException ex) { System.out.println(ex.getMessage()); }
        }
    }

    static void failure() throws Exception {
        try (var scope = StructuredTaskScope.open()) {
            var broken = scope.fork((Callable<String>) () -> { throw new Exception("broken"); });
            try { scope.join(); }
            catch (StructuredTaskScope.FailedException e) {
                System.out.println(e.getCause() == broken.exception());
            }
            System.out.println(scope.isCancelled() + ":" + broken.state());
            try { broken.get(); } catch (IllegalStateException ex) { System.out.println(ex.getMessage()); }
        }
        try (var scope = StructuredTaskScope.open(Joiner.awaitAll())) {
            var good = scope.fork(() -> 42);
            var bad = scope.fork((Callable<Integer>) () -> { throw new IllegalArgumentException("bad"); });
            scope.join();
            System.out.println(good.get() + ":" + bad.exception().getMessage() + ":" + scope.isCancelled());
        }
        try (var scope = StructuredTaskScope.open(Joiner.<String>anySuccessfulResultOrThrow())) {
            scope.fork(() -> "ok");
            System.out.println(scope.join() + ":" + scope.isCancelled());
        }
    }

    static void cancelAndClose() throws Exception {
        CountDownLatch ready = new CountDownLatch(1);
        CountDownLatch release = new CountDownLatch(1);
        boolean[] cleaned = {false};
        try (var scope = StructuredTaskScope.open()) {
            scope.fork((Callable<String>) () -> {
                ready.await();
                throw new Exception("cancel");
            });
            var sibling = scope.fork(() -> {
                ready.countDown();
                try { new CountDownLatch(1).await(); }
                catch (InterruptedException cancelled) {
                    cleaned[0] = release.await(3, TimeUnit.SECONDS);
                }
                return "ignored";
            });
            try { scope.join(); }
            catch (StructuredTaskScope.FailedException expected) {
                System.out.println(expected.getCause().getMessage());
                System.out.println(sibling.state());
            } finally { release.countDown(); }
        }
        System.out.println("cleaned=" + cleaned[0]);
    }

    static void collect() throws Exception {
        try (var scope = StructuredTaskScope.open(Joiner.<Integer>allSuccessfulOrThrow())) {
            scope.fork(() -> 23);
            scope.fork(() -> 42);
            System.out.println(scope.join().map(t -> t.get()).toList());
        }
        try (var scope = StructuredTaskScope.open(Joiner.<Integer>allUntil(t -> t.get() == 42))) {
            scope.fork(() -> 42);
            System.out.println(scope.join().count() + ":" + scope.isCancelled());
        }
        try (var scope = StructuredTaskScope.open(Joiner.anySuccessfulResultOrThrow())) {
            try { scope.join(); } catch (StructuredTaskScope.FailedException ex) {
                System.out.println(ex.getCause());
            }
        }
    }

    static void configuration() throws Exception {
        var factory = Thread.ofPlatform().name("configured").factory();
        try (var scope = StructuredTaskScope.open(Joiner.awaitAllSuccessfulOrThrow(),
                c -> c.withName("work").withThreadFactory(factory).withTimeout(java.time.Duration.ofSeconds(30)))) {
            var child = scope.fork(() -> Thread.currentThread().getName() + ":" + Thread.currentThread().isVirtual() + ":" + KEY.get());
            scope.join();
            System.out.println(scope + ":" + child.get());
        }
        try (var scope = StructuredTaskScope.open(Joiner.awaitAll(), c -> c.withThreadFactory(r -> null))) {
            try { scope.fork(() -> 1); }
            catch (java.util.concurrent.RejectedExecutionException ex) { System.out.println(ex.getMessage()); }
            scope.join();
        }
        try (var scope = StructuredTaskScope.open(Joiner.awaitAll(),
                c -> c.withTimeout(java.time.Duration.ofMillis(30)))) {
            var child = scope.fork(() -> { new CountDownLatch(1).await(); return 1; });
            try { scope.join(); } catch (StructuredTaskScope.TimeoutException ex) {
                System.out.println("timeout:" + scope.isCancelled() + ":" + child.state());
            }
        }
    }

    static void custom() throws Exception {
        Joiner<Integer, Integer> joiner = new Joiner<>() {
            int sum;
            int total;
            public boolean onFork(StructuredTaskScope.Subtask<? extends Integer> subtask) {
                total++;
                return false;
            }
            public synchronized boolean onComplete(StructuredTaskScope.Subtask<? extends Integer> subtask) {
                sum += subtask.get();
                return false;
            }
            public Integer result() { return sum / total; }
        };
        try (var scope = StructuredTaskScope.open(joiner)) {
            scope.fork(() -> 10);
            scope.fork(() -> 20);
            System.out.println("mean=" + scope.join());
        }
    }

    public static void main(String[] args) throws Exception {
        custom();
        ScopedValue.where(KEY, "captured").call(() -> { configuration(); return null; });
        cancelAndClose();
        collect();
        ScopedValue.where(KEY, "parent").call(() -> { bindings(); return null; });
        System.out.println(KEY.isBound());
        failure();
        try (var scope = StructuredTaskScope.open()) {
            scope.fork(() -> 1);
        } catch (IllegalStateException ex) { System.out.println(ex.getMessage()); }
        try (var scope = StructuredTaskScope.open()) {
            var other = scope.fork(() -> {
                try { scope.join(); return "unexpected"; }
                catch (WrongThreadException e) { return e.getMessage(); }
            });
            scope.join();
            System.out.println(other.get());
        }
    }
}
