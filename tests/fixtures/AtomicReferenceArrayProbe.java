import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReferenceArray;

public class AtomicReferenceArrayProbe {
    private static void failure(Runnable operation) {
        try {
            operation.run();
        } catch (RuntimeException failure) {
            System.out.println(failure.getClass().getName() + "/" + failure.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        String first = new String("same");
        String second = new String("same");
        String[] source = {first, null, "tail"};
        AtomicReferenceArray<Object> values = new AtomicReferenceArray<Object>(source);
        source[0] = "changed";
        values.set(1, Integer.valueOf(6));
        System.out.println("copy=" + (values.get(0) == first) + "/" + source[1] + "/" + values);
        System.out.println("identity=" + first.equals(second) + "/" + values.compareAndSet(0, second, null)
                + "/" + values.compareAndSet(0, first, second) + "/" + (values.getAndSet(0, null) == second));
        System.out.println("null-cas=" + values.compareAndSet(0, null, first) + "/"
                + (values.get(0) == first) + "/" + values.length());
        values.lazySet(0, second);
        boolean changed = false;
        for (int tries = 0; tries < 64 && !changed; tries++) changed = values.weakCompareAndSet(0, second, first);
        System.out.println("weak=" + changed + "/" + (values.get(0) == first));
        System.out.println("empty=" + new AtomicReferenceArray<Object>(0) + "/"
                + new AtomicReferenceArray<Object>(2));

        AtomicInteger calls = new AtomicInteger();
        Object old = values.getAndUpdate(0, previous -> {
            if (calls.getAndIncrement() == 0) values.set(0, second);
            return previous + "!";
        });
        System.out.println("retry=" + (old == second) + "/" + values.get(0) + "/" + calls.get());
        System.out.println("unary=" + values.updateAndGet(0, previous -> previous + "?"));
        System.out.println("binary=" + values.getAndAccumulate(0, "x", (left, right) -> left + "/" + right)
                + "/" + values.accumulateAndGet(0, "y", (left, right) -> left + "/" + right));

        Thread worker = new Thread(() -> values.set(2, "worker"));
        calls.set(0);
        old = values.getAndUpdate(2, previous -> {
            if (calls.getAndIncrement() == 0) {
                worker.start();
                try {
                    worker.join();
                } catch (InterruptedException unexpected) {
                    throw new AssertionError(unexpected);
                }
            }
            return previous + "!";
        });
        System.out.println("thread=" + old + "/" + values.get(2) + "/" + calls.get());

        IllegalStateException problem = new IllegalStateException("callback");
        try {
            values.updateAndGet(2, previous -> { throw problem; });
        } catch (IllegalStateException actual) {
            System.out.println("callback=" + (actual == problem) + "/" + values.get(2));
        }
        System.out.println("null-result=" + (values.updateAndGet(1, previous -> null) == null)
                + "/" + values.get(1));
        failure(() -> values.get(-1));
        failure(() -> values.compareAndSet(3, null, first));
        failure(() -> values.getAndUpdate(3, null));
        failure(() -> values.getAndUpdate(0, null));
        failure(() -> values.getAndAccumulate(0, null, null));
        failure(() -> new AtomicReferenceArray<Object>(-2));
        failure(() -> new AtomicReferenceArray<Object>((Object[]) null));

        Field storage = AtomicReferenceArray.class.getDeclaredField("array");
        Method get = AtomicReferenceArray.class.getMethod("get", int.class);
        System.out.println("reflect=" + storage.getType().getName() + "/"
                + Modifier.isPrivate(storage.getModifiers()) + "/" + Modifier.isFinal(storage.getModifiers())
                + "/" + Modifier.isFinal(get.getModifiers()));
        try {
            storage.get(values);
        } catch (IllegalAccessException expected) {
            System.out.println("private=" + expected.getClass().getName());
        }
        storage.setAccessible(true);
        Object[] backing = (Object[]) storage.get(values);
        backing[0] = "live";
        values.set(1, first);
        System.out.println("backing=" + values.get(0) + "/" + (backing[1] == first)
                + "/" + (backing.getClass() == Object[].class));

        try {
            AtomicReferenceArray.class.getMethod("compareAndExchange", int.class, Object.class, Object.class);
            System.out.println("modes=available");
        } catch (NoSuchMethodException expected) {
            System.out.println("modes=unavailable");
        }
    }
}
