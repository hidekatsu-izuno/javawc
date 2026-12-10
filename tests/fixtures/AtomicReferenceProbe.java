import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;

public class AtomicReferenceProbe {
    private static final class Token {
        private final String name;

        Token(String name) {
            this.name = name;
        }

        @Override public boolean equals(Object value) {
            return value instanceof Token && name.equals(((Token) value).name);
        }

        @Override public int hashCode() {
            return name.hashCode();
        }

        @Override public String toString() {
            return name;
        }
    }

    private static void basic() throws Exception {
        Token first = new Token("same");
        Token second = new Token("same");
        AtomicReference<Token> unset = new AtomicReference<>();
        AtomicReference<Token> reference = new AtomicReference<>(first);
        System.out.println("initial " + (unset.get() == null) + " " + unset + " " + (reference.get() == first));
        System.out.println("identity " + first.equals(second) + " " + reference.compareAndSet(second, null)
                + " " + reference.compareAndSet(first, second) + " " + (reference.get() == second));
        System.out.println("swap " + (reference.getAndSet(null) == second) + " "
                + reference.compareAndSet(null, first));
        reference.lazySet(second);
        boolean changed = false;
        for (int tries = 0; tries < 64 && !changed; tries++) {
            changed = reference.weakCompareAndSet(second, first);
        }
        System.out.println("weak " + changed + " " + reference.weakCompareAndSet(second, null)
                + " " + (reference.get() == first));
        AtomicReference<Object> nullString = new AtomicReference<>(new Object() {
            @Override public String toString() { return null; }
        });
        System.out.println("text " + reference.toString() + " " + (nullString.toString() == null));
        AtomicReference<?> reflected = AtomicReference.class.getConstructor(Object.class).newInstance(first);
        System.out.println("reflect " + (reflected.get() == first) + " "
                + ((AtomicReference.class.getMethod("get").getModifiers() & 0x0010) != 0));
        boolean acquireAvailable;
        try {
            AtomicReference.class.getMethod("getAcquire");
            acquireAvailable = true;
        } catch (NoSuchMethodException expected) {
            acquireAvailable = false;
        }
        System.out.println("release metadata " + (acquireAvailable != "1.8".equals(
                System.getProperty("java.specification.version"))));
    }

    private static void updates() {
        Token start = new Token("start");
        Token equal = new Token("start");
        AtomicReference<Token> reference = new AtomicReference<>(start);
        AtomicInteger calls = new AtomicInteger();
        Token previous = reference.getAndUpdate(current -> {
            if (calls.getAndIncrement() == 0) {
                reference.set(equal);
            }
            return new Token(current.name + "!");
        });
        System.out.println("reentrant " + (previous == equal) + " " + reference + " " + calls.get());
        System.out.println("unary " + reference.updateAndGet(current -> new Token(current.name + "?")));
        Token old = reference.getAndAccumulate(new Token("-a"), (current, added) -> new Token(current.name + added.name));
        System.out.println("accumulate " + old + " " + reference.accumulateAndGet(new Token("-b"),
                (current, added) -> new Token(current.name + added.name)));
        Token preserved = reference.get();
        IllegalStateException expected = new IllegalStateException("updater");
        try {
            reference.updateAndGet(current -> { throw expected; });
            throw new AssertionError();
        } catch (IllegalStateException actual) {
            System.out.println("failure " + (actual == expected) + " " + (reference.get() == preserved));
        }
        try {
            reference.getAndAccumulate(null, null);
            throw new AssertionError();
        } catch (NullPointerException expectedNull) {
            System.out.println("null updater " + (reference.get() == preserved));
        }
        System.out.println("null result " + (reference.updateAndGet(ignored -> null) == null) + " " + reference);
    }

    private static void threadedUpdate() {
        AtomicReference<String> reference = new AtomicReference<>("before");
        AtomicInteger calls = new AtomicInteger();
        Thread changer = new Thread(() -> reference.set("worker"));
        String observed = reference.getAndUpdate(current -> {
            if (calls.getAndIncrement() == 0) {
                changer.start();
                try {
                    changer.join();
                } catch (InterruptedException unexpected) {
                    throw new AssertionError(unexpected);
                }
            }
            return current + "!";
        });
        System.out.println("thread " + observed + " " + reference + " " + calls.get());
    }

    public static void main(String[] args) throws Exception {
        basic();
        updates();
        threadedUpdate();
    }
}
