import java.lang.ref.WeakReference;

public final class ThreadLocalProbe {
    private static final ThreadLocal<Object> WORKER_VALUE = new ThreadLocal<>();
    private static WeakReference<Object> terminatedValue;

    public static void main(String[] args) throws InterruptedException {
        initialValues();
        identity();
        selfReference(new ThreadLocal<>());
        selfReference(new ThreadLocal<Object>() {
            @Override public Object get() {
                System.out.print("override ");
                return super.get();
            }
        });
        inheritance();
        weakStorage();
        terminatedStorage();
    }

    private static void initialValues() throws InterruptedException {
        System.out.println(new ThreadLocal<String>().get() == null);
        int[] attempts = {0};
        ThreadLocal<String> supplied = ThreadLocal.withInitial(() -> {
            int invocation = ++attempts[0];
            if (invocation == 1) throw new IllegalStateException("retry");
            return invocation == 2 ? null : "value-" + invocation;
        });
        try {
            supplied.get();
        } catch (IllegalStateException exception) {
            System.out.println(exception.getMessage());
        }
        System.out.println(supplied.get() + ":" + supplied.get() + ":" + attempts[0]);
        supplied.remove();
        System.out.println(supplied.get() + ":" + attempts[0]);
        supplied.set(null);
        System.out.println(supplied.get() + ":" + attempts[0]);
        try {
            ThreadLocal.withInitial(null);
        } catch (NullPointerException exception) {
            System.out.println("null supplier");
        }

        ThreadLocal<String> side = new ThreadLocal<>();
        ThreadLocal<String> reentrant = new ThreadLocal<String>() {
            @Override protected String initialValue() {
                side.set("side");
                set("overwritten");
                return "initial";
            }

            @Override public void set(String value) {
                super.set("explicit-" + value);
            }
        };
        System.out.println(reentrant.get() + ":" + reentrant.get() + ":" + side.get());
        reentrant.set("next");
        System.out.println(reentrant.get());
        reentrant.remove();
        System.out.println(reentrant.get());
        Thread fresh = new Thread(() -> System.out.println("fresh:" + reentrant.get() + ":" + side.get()));
        fresh.start();
        fresh.join();
    }

    // Charset provider lookup uses a thread-local key as its own marker.
    private static void selfReference(ThreadLocal<Object> guard) {
        guard.set(guard);
        System.out.println(guard.get() == guard);
        guard.remove();
        System.out.println(guard.get() == null);
        guard.set("next");
        System.out.println(guard.get());
        guard.remove();
    }

    private static void identity() {
        ThreadLocal<Integer> first = new HostileKey();
        ThreadLocal<Integer> second = new HostileKey();
        first.set(12);
        second.set(34);
        System.gc();
        System.out.println(first.get() + ":" + second.get());
        first.remove();
        System.out.println(first.get() + ":" + second.get());
    }

    private static void inheritance() throws InterruptedException {
        ThreadLocal<String> isolated = ThreadLocal.withInitial(() -> "isolated");
        int[] inheritedCalls = {0};
        String[] parentName = {null};
        InheritableThreadLocal<String> inherited = new InheritableThreadLocal<String>() {
            @Override protected String childValue(String value) {
                inheritedCalls[0]++;
                parentName[0] = Thread.currentThread().getName();
                return "copy-" + value;
            }
        };
        InheritableThreadLocal<String> nullable = new InheritableThreadLocal<String>() {
            @Override protected String initialValue() {
                return "fresh";
            }
        };
        isolated.set("parent-only");
        inherited.set("during-construction");
        nullable.set(null);
        Thread child = new Thread(() -> {
            System.out.println(inherited.get() + ":" + isolated.get() + ":" + nullable.get());
            nullable.remove();
            System.out.println(nullable.get());
            inherited.set("child-only");
            isolated.set("child-isolated");
        }, "child");
        System.out.println(parentName[0] + ":" + inheritedCalls[0]);
        inherited.set("at-start");
        nullable.set("parent-null-replacement");
        child.start();
        child.join();
        System.out.println(inherited.get() + ":" + isolated.get() + ":" + nullable.get());

        InheritableThreadLocal<String> failing = new InheritableThreadLocal<String>() {
            @Override protected String childValue(String value) {
                throw new IllegalArgumentException(value);
            }
        };
        failing.set("constructor error");
        try {
            new Thread("failed-child");
        } catch (IllegalArgumentException exception) {
            System.out.println(exception.getMessage());
        }
        failing.remove();
        inherited.remove();
        nullable.remove();
    }

    private static void weakStorage() {
        WeakReference<?>[] references = ephemeral();
        for (int pass = 0; pass < 100 && !cleared(references); pass++) {
            System.gc();
            for (int index = 0; index < 32; index++) {
                new ThreadLocal<Object>().set(null);
                new InheritableThreadLocal<Object>().set(null);
            }
        }
        System.out.println("weak locals=" + cleared(references));
    }

    private static boolean cleared(WeakReference<?>[] references) {
        for (WeakReference<?> reference : references) {
            if (reference.get() != null) return false;
        }
        return true;
    }

    private static WeakReference<?>[] ephemeral() {
        ThreadLocal<Object> local = new ThreadLocal<>();
        ThreadLocal<Object> inherited = new InheritableThreadLocal<>();
        Object value = new Object();
        Object inheritedValue = new Object();
        local.set(value);
        inherited.set(inheritedValue);
        return new WeakReference<?>[] {
            new WeakReference<>(local), new WeakReference<>(value),
            new WeakReference<>(inherited), new WeakReference<>(inheritedValue),
        };
    }

    private static void terminatedStorage() throws InterruptedException {
        Thread worker = new Thread(() -> {
            Object value = new Object();
            WORKER_VALUE.set(value);
            terminatedValue = new WeakReference<>(value);
        }, "terminated");
        worker.start();
        worker.join();
        for (int pass = 0; pass < 100 && terminatedValue.get() != null; pass++) System.gc();
        System.out.println(worker.getName() + ":" + (terminatedValue.get() == null));
    }

    private static final class HostileKey extends ThreadLocal<Integer> {
        @Override public int hashCode() {
            throw new AssertionError("ThreadLocal lookup called hashCode");
        }

        @Override public boolean equals(Object other) {
            throw new AssertionError("ThreadLocal lookup called equals");
        }
    }
}
