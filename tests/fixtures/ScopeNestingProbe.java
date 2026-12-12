import java.lang.ScopedValue;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.ThreadFactory;
import java.util.concurrent.StructuredTaskScope;

public class ScopeNestingProbe {
    static final ScopedValue<String> KEY = ScopedValue.newInstance();
    static StructuredTaskScope<Object, Void> saved;

    static void check(Runnable op) {
        try {
            op.run();
            System.out.println("ok");
        } catch (Exception e) {
            System.out.println(e.getClass().getName() + ":" + e.getMessage());
            for (Throwable t : e.getSuppressed()) System.out.println("suppressed " + t);
        }
    }

    static void firstBinding() {
        for (int i = 0; i < 2; i++) {
            try (var scope = StructuredTaskScope.open()) {
                System.out.println(KEY.isBound());
                var before = scope.fork(() -> KEY.isBound());
                ScopedValue.where(KEY, "first").run(() -> System.out.println(KEY.get()));
                check(() -> scope.fork(() -> KEY.isBound()));
                scope.join();
                System.out.println(before.get() + ":" + KEY.isBound());
            } catch (InterruptedException e) {
                throw new AssertionError(e);
            }
        }
    }

    static void outOfOrder() throws Exception {
        var outer = StructuredTaskScope.open();
        var middle = StructuredTaskScope.open();
        var inner = StructuredTaskScope.open();
        CountDownLatch started = new CountDownLatch(1);
        var task = inner.fork(() -> {
            started.countDown();
            Thread.sleep(40);
            return 42;
        });
        started.await();
        check(outer::close);
        System.out.println(task.state() + ":" + inner.isCancelled());
        check(outer::close);
        check(middle::close);
        check(inner::close);
        check(inner::close);
        System.out.println(task.get());
    }

    static void detached() throws Exception {
        var outer = StructuredTaskScope.open();
        outer.fork(() -> 1);
        var inner = StructuredTaskScope.open(StructuredTaskScope.Joiner.awaitAll(),
                c -> c.withThreadFactory(r -> {
                    System.out.println("factory");
                    return new Thread(r);
                }));
        check(() -> ScopedValue.where(KEY, "changed").run(() -> inner.fork(() -> 0)));
        var first = inner.fork(() -> 3);
        check(outer::close);
        var late = ScopedValue.where(KEY, "late").call(() -> inner.fork(() -> 2));
        inner.join();
        System.out.println(first.get() + ":" + late.state());
        inner.close();
    }

    static volatile boolean done;
    static void worker(ThreadFactory factory) throws Exception {
        done = false;
        Thread owner = factory.newThread(() -> {
            var scope = StructuredTaskScope.open();
            scope.fork(() -> {
                Thread.sleep(40);
                done = true;
                return 42;
            });
        });
        owner.setUncaughtExceptionHandler((t, e) -> System.out.println(e));
        owner.start();
        owner.join();
        System.out.println(done);
    }

    static void leaked(boolean fail) {
        check(() -> ScopedValue.where(KEY, "bound").run(() -> {
            saved = StructuredTaskScope.open();
            saved.fork(() -> KEY.get());
            if (fail) throw new IllegalArgumentException("primary");
        }));
        System.out.println(KEY.isBound() + ":" + saved.isCancelled());
        check(saved::close);
    }

    static void nested() throws Exception {
        try (var outer = StructuredTaskScope.open()) {
            check(() -> ScopedValue.where(KEY, "value").run(() -> {
                saved = StructuredTaskScope.open();
            }));
            check(saved::close);
            var result = outer.fork(() -> "outer");
            outer.join();
            System.out.println(result.get());
        }
        var outer = StructuredTaskScope.open();
        check(() -> ScopedValue.where(KEY, "inner").run(outer::close));
        check(outer::close);
        check(() -> ScopedValue.where(KEY, "call").call(() -> {
            saved = StructuredTaskScope.open();
            return KEY.get();
        }));
        check(saved::close);
    }

    public static void main(String[] args) throws Exception {
        firstBinding();
        Thread.ofPlatform().start(ScopeNestingProbe::firstBinding).join();
        Thread.ofVirtual().start(ScopeNestingProbe::firstBinding).join();
        outOfOrder();
        ScopedValue.where(KEY, "root").call(() -> { detached(); return null; });
        worker(Thread.ofPlatform().factory());
        worker(Thread.ofVirtual().factory());
        leaked(false);
        leaked(true);
        nested();
        // The main thread also waits for unclosed scopes before VM shutdown.
        Runtime.getRuntime().addShutdownHook(new Thread(() -> System.out.println("shutdown")));
        var unfinished = StructuredTaskScope.open();
        unfinished.fork(() -> {
            Thread.sleep(50);
            System.out.println("last child");
            return 1;
        });
    }
}
