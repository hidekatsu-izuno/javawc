public class EmptyCloseProbe {
    static int effects;

    static final class Empty implements AutoCloseable {
        final int value;
        Empty(int value) {
            effects++;
            if (value == -1) throw new IllegalArgumentException();
            this.value = value;
        }
        public void close() {}
    }

    static final class Observed implements AutoCloseable {
        final int value;
        Observed(int value) { this.value = value; }
        public void close() {
            effects += 10;
            throw new IllegalStateException();
        }
    }

    public static int empty(int x) {
        try (Empty resource = new Empty(x)) {
            return 200 / resource.value;
        }
    }

    public static int manual(int x) {
        Empty resource = new Empty(x);
        return 200 / resource.value;
    }

    static int observed(int x) {
        try (Observed resource = new Observed(x)) {
            return 200 / resource.value;
        }
    }

    static void nested(int x) {
        try (Observed first = new Observed(x); Empty second = new Empty(x)) {
            effects += first.value + second.value;
        }
    }

    static void show(Exception e) {
        System.out.println(e.getClass().getName());
        for (Throwable other : e.getSuppressed()) {
            System.out.println(other.getClass().getName());
        }
    }

    public static void main(String[] args) {
        for (int i = -1; i <= 1; i++) {
            try { System.out.println(empty(i)); } catch (Exception e) { show(e); }
            try { System.out.println(observed(i)); } catch (Exception e) { show(e); }
            try { nested(i); } catch (Exception e) { show(e); }
            System.out.println(effects);
        }
    }
}
