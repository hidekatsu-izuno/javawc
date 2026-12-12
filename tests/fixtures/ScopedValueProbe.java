import java.util.NoSuchElementException;

public class ScopedValueProbe {
    static final ScopedValue<String> KEY = ScopedValue.newInstance();
    static final ScopedValue<Integer> COUNT = ScopedValue.newInstance();

    static void state() {
        System.out.println(KEY.isBound() + ":" + KEY.orElse("none") + ":" + COUNT.orElse(-1));
    }

    static void nested() {
        state();
        ScopedValue.where(KEY, null).run(() -> {
            state();
            System.out.println(KEY.get());
            System.out.println(KEY.orElseThrow(AssertionError::new));
            try { System.out.println(KEY.orElse(null)); }
            catch (NullPointerException expected) { System.out.println("null fallback"); }
            try { KEY.orElseThrow(null); }
            catch (NullPointerException expected) { System.out.println("null supplier"); }
        });
        state();
    }

    static String fail() throws Exception {
        state();
        throw new Exception("from call");
    }

    public static void main(String[] args) throws Exception {
        state();
        try { KEY.get(); } catch (NoSuchElementException e) { System.out.println(e.getMessage()); }
        try { KEY.orElseThrow(() -> new Exception("absent")); }
        catch (Exception e) { System.out.println(e.getMessage()); }
        try { KEY.orElseThrow(() -> null); }
        catch (NullPointerException expected) { System.out.println("null failure"); }
        var original = ScopedValue.where(KEY, "one");
        var pair = original.where(COUNT, 123).where(KEY, "two");
        System.out.println(original.get(KEY));
        System.out.println(pair.get(KEY));
        try { original.get(COUNT); } catch (NoSuchElementException e) { System.out.println(e.getMessage()); }
        pair.run(ScopedValueProbe::nested);
        System.out.println(pair.call(() -> KEY.get() + COUNT.get()));
        try { pair.call(ScopedValueProbe::fail); }
        catch (Exception e) { System.out.println(e.getMessage()); }
        state();
        original.run(() -> {
            pair.run(() -> pair.run(ScopedValueProbe::state));
            try {
                pair.run(() -> { throw new IllegalStateException(KEY.get()); });
            } catch (IllegalStateException e) { System.out.println(e.getMessage()); }
            state();
            Thread t = new Thread(() -> {
                state();
                original.run(() -> {
                    Thread.yield();
                    state();
                });
                state();
            });
            Thread virtual = Thread.startVirtualThread(() -> {
                state();
                pair.run(() -> {
                    Thread.yield();
                    System.gc();
                    state();
                });
                state();
            });
            try { virtual.join(); } catch (InterruptedException e) { throw new AssertionError(e); }
            state();
            t.start();
            try { t.join(); } catch (InterruptedException e) { throw new AssertionError(e); }
            state();
        });
        state();
    }
}
