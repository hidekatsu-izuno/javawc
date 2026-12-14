import java.util.concurrent.atomic.AtomicReferenceFieldUpdater;

@SuppressWarnings({"rawtypes", "unchecked"})
public class ReferenceFieldUpdaterProbe {
    private volatile String value;
    public String plain;
    public volatile int primitive;
    public static volatile String global;
    public volatile Object any;

    static void error(Runnable action) {
        try {
            action.run();
            throw new AssertionError("accepted invalid update");
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName() + "/" +
                    (e.getCause() == null ? "-" : e.getCause().getClass().getName()));
        }
    }

    public static void main(String[] args) {
        Class<ReferenceFieldUpdaterProbe> owner = ReferenceFieldUpdaterProbe.class;
        ReferenceFieldUpdaterProbe box = new ReferenceFieldUpdaterProbe();
        AtomicReferenceFieldUpdater<ReferenceFieldUpdaterProbe, String> u =
                AtomicReferenceFieldUpdater.newUpdater(owner, String.class, "value");
        String a = new String("equal");
        String b = new String("equal");
        System.out.println(u.get(box));
        u.set(box, a);
        System.out.println((box.value == a) + "/" + a.equals(b));
        System.out.println(u.compareAndSet(box, b, null));
        System.out.println(u.weakCompareAndSet(box, a, b));
        System.out.println((u.getAndSet(box, null) == b) + "/" + box.value);
        System.out.println(u.compareAndSet(box, null, b));
        u.lazySet(box, "initial");
        int[] calls = {0};
        System.out.println(u.getAndUpdate(box, old -> {
            if (calls[0]++ == 0) box.value = "changed";
            return old + "!";
        }));
        System.out.println(calls[0] + "/" + box.value);
        System.out.println(u.updateAndGet(box, old -> old + "?"));
        System.out.println(u.getAndAccumulate(box, "A", (x, y) -> x + y));
        System.out.println(u.accumulateAndGet(box, "B", (x, y) -> y + x));
        AtomicReferenceFieldUpdater raw = u;
        error(() -> raw.compareAndSet(box, a, 7));
        error(() -> raw.set(box, 7));
        error(() -> raw.get("wrong"));
        error(() -> u.get(null));
        error(() -> u.getAndUpdate(box, null));
        System.out.println(box.value);
        error(() -> AtomicReferenceFieldUpdater.newUpdater(owner, String.class, "plain"));
        error(() -> AtomicReferenceFieldUpdater.newUpdater(owner, Object.class, "value"));
        error(() -> AtomicReferenceFieldUpdater.newUpdater(owner, int.class, "primitive"));
        error(() -> AtomicReferenceFieldUpdater.newUpdater(owner, String.class, "global"));
        error(() -> AtomicReferenceFieldUpdater.newUpdater(owner, String.class, "missing"));
        AtomicReferenceFieldUpdater<ReferenceFieldUpdaterProbe, Object> any =
                AtomicReferenceFieldUpdater.newUpdater(owner, Object.class, "any");
        any.set(box, box);
        System.out.println(any.getAndSet(box, a) == box && box.any == a);
    }
}
