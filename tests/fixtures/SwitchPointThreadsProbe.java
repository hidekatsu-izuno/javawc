import java.lang.invoke.*;
import java.util.concurrent.CountDownLatch;

public class SwitchPointThreadsProbe {
    private static final CountDownLatch ready = new CountDownLatch(1);
    private static Throwable failure;

    static String decorate(String value) {
        return "[" + value + "]";
    }

    static void observe(MethodHandle mutable, MethodHandle published, MethodHandle guarded,
                        MethodHandle bound, MethodHandle nested) {
        try {
            System.out.println((String) mutable.invokeExact("m"));
            System.out.println((String) published.invokeExact("v"));
            System.out.println((String) guarded.invokeExact("g"));
            System.out.println((String) bound.invokeExact());
            System.out.println((String) nested.invokeExact("n"));
            ready.countDown();

            // Only the VolatileCallSite update publishes the writer's changes.
            long start = System.nanoTime();
            while ("v".equals((String) published.invokeExact("v"))) {
                if (System.nanoTime() - start > 10_000_000_000L) throw new AssertionError("stale site");
                Thread.yield();
            }
            System.out.println((String) mutable.invokeExact("m"));
            System.out.println((String) published.invokeExact("v"));
            System.out.println((String) guarded.invokeExact("g"));
            System.out.println((String) bound.invokeExact());
            System.out.println((String) nested.invokeExact("n"));
        } catch (Throwable t) {
            failure = t;
        } finally {
            ready.countDown();
        }
    }

    public static void main(String[] args) throws Throwable {
        MethodHandle plain = MethodHandles.identity(String.class);
        MethodHandle decorated = MethodHandles.lookup().findStatic(
                SwitchPointThreadsProbe.class, "decorate", plain.type());
        MutableCallSite mutable = new MutableCallSite(plain);
        VolatileCallSite published = new VolatileCallSite(plain);
        SwitchPoint outer = new SwitchPoint();
        SwitchPoint inner = new SwitchPoint();
        MethodHandle guarded = inner.guardWithTest(plain, decorated);
        MethodHandle bound = inner.guardWithTest(decorated, plain).bindTo("b");
        MethodHandle nested = outer.guardWithTest(guarded, plain);
        Thread reader = new Thread(() -> observe(mutable.dynamicInvoker(),
                published.dynamicInvoker(), guarded, bound, nested));
        reader.start();
        ready.await();
        mutable.setTarget(decorated);
        MutableCallSite.syncAll(new MutableCallSite[]{mutable});
        SwitchPoint.invalidateAll(new SwitchPoint[]{inner, inner});
        published.setTarget(decorated);
        reader.join();
        if (failure != null) throw failure;
        System.out.println(inner.hasBeenInvalidated());
        System.out.println(outer.hasBeenInvalidated());
        System.out.println(inner.guardWithTest(null, plain) == plain);
        try {
            outer.guardWithTest(plain, MethodHandles.identity(int.class));
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("type mismatch");
        }
        SwitchPoint last = new SwitchPoint();
        try {
            SwitchPoint.invalidateAll(new SwitchPoint[]{outer, null, last});
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println(outer.hasBeenInvalidated());
            System.out.println(last.hasBeenInvalidated());
        }
        System.out.println((String) nested.invokeExact("n"));
        SwitchPoint.invalidateAll(new SwitchPoint[0]);
    }
}
