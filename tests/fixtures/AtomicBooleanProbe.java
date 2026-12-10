import java.io.Serializable;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.concurrent.atomic.AtomicBoolean;

@SuppressWarnings("deprecation")
public class AtomicBooleanProbe {
    private static final class Derived extends AtomicBoolean {
        Derived() {
            super(true);
        }

        @Override
        public boolean weakCompareAndSet(boolean expected, boolean replacement) {
            return false;
        }

        @Override
        public String toString() {
            return "derived";
        }
    }

    private static void baseline() throws Exception {
        AtomicBoolean empty = new AtomicBoolean();
        AtomicBoolean set = new AtomicBoolean(true);
        System.out.println("constructors " + empty.get() + " " + set.get()
                + " " + empty + " " + set + " " + (set instanceof Serializable));
        System.out.println("compare " + empty.compareAndSet(false, true) + " "
                + empty.compareAndSet(false, false) + " " + empty);
        System.out.println("swap " + empty.getAndSet(false) + " " + empty.getAndSet(true));
        empty.set(false);
        empty.lazySet(true);
        System.out.println("set " + empty.get() + " " + !empty.weakCompareAndSet(false, false));

        boolean changed = false;
        for (int attempt = 0; attempt < 64 && !changed; attempt++) {
            changed = empty.weakCompareAndSet(true, false);
        }
        AtomicBoolean derived = new Derived();
        System.out.println("weak " + changed + " " + empty.get() + " "
                + derived.weakCompareAndSet(true, false) + " " + derived.get() + " " + derived);
        System.out.println("final " + isFinal(method("get", 0)) + " "
                + isFinal(method("weakCompareAndSet", 2)));
    }

    private static void contention() throws Exception {
        AtomicBoolean shared = new AtomicBoolean();
        int[] winner = new int[2];
        Thread first = new Thread(() -> winner[0] = shared.compareAndSet(false, true) ? 1 : 0);
        Thread second = new Thread(() -> winner[1] = shared.compareAndSet(false, true) ? 1 : 0);
        first.start();
        second.start();
        first.join();
        second.join();
        System.out.println("contenders " + (winner[0] + winner[1]) + " " + shared.get());
    }

    private static Method method(String name, int arguments) throws Exception {
        Class<?>[] types = new Class<?>[arguments];
        for (int i = 0; i < types.length; i++) {
            types[i] = boolean.class;
        }
        return AtomicBoolean.class.getMethod(name, types);
    }

    private static boolean isFinal(Method method) {
        return (method.getModifiers() & Modifier.FINAL) != 0;
    }

    private static void memoryModes() throws Exception {
        Method getPlain;
        try {
            getPlain = method("getPlain", 0);
        } catch (NoSuchMethodException expected) {
            int unavailable = 0;
            String[] names = {"getOpaque", "getAcquire", "setPlain", "setOpaque", "setRelease",
                "compareAndExchange", "compareAndExchangeAcquire", "compareAndExchangeRelease",
                "weakCompareAndSetPlain", "weakCompareAndSetVolatile", "weakCompareAndSetAcquire",
                "weakCompareAndSetRelease"};
            for (String name : names) {
                int arguments = name.startsWith("get") ? 0 : name.startsWith("set") ? 1 : 2;
                try {
                    method(name, arguments);
                } catch (NoSuchMethodException unavailableMethod) {
                    unavailable++;
                }
            }
            System.out.println("memory modes unavailable " + (unavailable + 1));
            return;
        }

        AtomicBoolean value = new AtomicBoolean();
        method("setPlain", 1).invoke(value, true);
        System.out.println("mode reads " + getPlain.invoke(value) + " "
                + method("getOpaque", 0).invoke(value) + " " + method("getAcquire", 0).invoke(value));
        method("setOpaque", 1).invoke(value, false);
        System.out.println("witness " + method("compareAndExchange", 2).invoke(value, false, true) + " "
                + method("compareAndExchangeAcquire", 2).invoke(value, false, false) + " "
                + method("compareAndExchangeRelease", 2).invoke(value, true, false) + " " + value);
        for (String name : new String[]{"weakCompareAndSetPlain", "weakCompareAndSetVolatile",
                "weakCompareAndSetAcquire", "weakCompareAndSetRelease"}) {
            method("setRelease", 1).invoke(value, false);
            Method weak = method(name, 2);
            boolean changed = false;
            for (int attempt = 0; attempt < 64 && !changed; attempt++) {
                changed = (Boolean) weak.invoke(value, false, true);
            }
            System.out.println(name + " " + changed + " " + value.get() + " "
                    + weak.invoke(value, false, false) + " " + isFinal(weak));
        }
    }

    public static void main(String[] args) throws Exception {
        baseline();
        contention();
        memoryModes();
    }
}
