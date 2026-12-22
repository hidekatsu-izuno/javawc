import java.util.ArrayList;
import java.util.NoSuchElementException;

public class ScopedValueKeysProbe {
    public static void main(String[] args) {
        var keys = new ArrayList<ScopedValue<Integer>>();
        for (int i = 0; i < 64; i++) {
            var key = ScopedValue.<Integer>newInstance();
            keys.add(key);
            System.out.println(i + " " + key.hashCode());
        }
        var missing = ScopedValue.<Integer>newInstance();
        var outer = ScopedValue.where(missing, 900);
        var chain = ScopedValue.where(keys.get(0), 0);
        for (int i = 1; i < keys.size(); i++) {
            chain = chain.where(keys.get(i), i);
        }
        var bindings = chain.where(keys.get(0), 100);
        outer.run(() -> bindings.run(() -> {
            for (int i = 0; i < keys.size(); i++) {
                var key = keys.get(i);
                int expected = i == 0 ? 100 : i;
                if (!key.isBound() || key.get() != expected || bindings.get(key) != expected) {
                    throw new AssertionError(i);
                }
            }
            // Cycle through more keys than slots and shadow a hot entry
            // with a bound null. Leaving by exception must evict the shadow.
            for (int i = keys.size() - 1; i >= 0; i--) {
                var key = keys.get(i);
                int expected = i == 0 ? 100 : i;
                if (key.get() != expected) throw new AssertionError(i);
                try {
                    ScopedValue.where(key, null).run(() -> {
                        if (!key.isBound() || key.orElse(999) != null || key.get() != null) {
                            throw new AssertionError("null binding");
                        }
                        throw new IllegalStateException();
                    });
                } catch (IllegalStateException expectedFailure) {
                    if (key.get() != expected) throw new AssertionError("stale binding");
                }
            }
            System.out.println("outer " + missing.get());
            try {
                bindings.get(missing);
                throw new AssertionError();
            } catch (NoSuchElementException expected) {
                System.out.println(expected.getMessage());
            }
        }));
        System.out.println("unbound " + !keys.get(0).isBound() + " " + !missing.isBound());
    }
}
