public class ThrowableMutationProbe {
    static class Quiet extends Exception {
        Quiet() { super(null, null, false, false); }
    }

    static class Custom extends Exception {
        int calls;
        public String toString() {
            if (++calls == 1) return null;
            throw new IllegalArgumentException("format");
        }
    }

    static void attempt(Throwable target, Throwable value, boolean suppress) {
        try {
            if (suppress) target.addSuppressed(value);
            else target.initCause(value);
            System.out.println("accepted");
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName() + "/" + e.getMessage()
                + "/" + (e.getCause() == target));
        }
    }

    public static void main(String[] args) {
        Throwable t = new Exception();
        attempt(t, t, false);
        Throwable original = new Exception("first");
        t.initCause(original);
        attempt(t, null, false);
        attempt(t, t, false);
        Custom custom = new Custom();
        attempt(t, custom, false);
        attempt(t, custom, false);
        System.out.println(custom.calls + "/" + (t.getCause() == original));

        Throwable quiet = new Quiet();
        for (Throwable value : new Throwable[] {quiet, t}) {
            attempt(value, null, true);
            attempt(value, value, true);
            System.out.println(value.getSuppressed() == original.getSuppressed());
            value.addSuppressed(original);
            System.out.println(value.getSuppressed().length);
        }
        t.addSuppressed(original);
        Throwable[] copy = t.getSuppressed();
        copy[0] = null;
        Throwable[] next = t.getSuppressed();
        System.out.println(next.length + "/" + (next[0] == original) + "/" + (next[1] == original));
    }
}
