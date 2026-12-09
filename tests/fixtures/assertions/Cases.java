package test.assertions;

public final class Cases {
    private static int calls;

    private static boolean check() {
        calls++;
        return false;
    }

    public static String initialAssertion() {
        try {
            assert check() : 123L;
            return "skipped-" + calls;
        } catch (AssertionError expected) {
            return "failed-" + expected.getMessage() + "-" + calls;
        }
    }

    public static Class<?> exact() {
        return Exact.class;
    }

    public static String exerciseExact() {
        return Exact.exercise();
    }

    public static boolean exerciseFresh() {
        return Fresh.exercise();
    }
}

final class Exact {
    static String exercise() {
        IllegalArgumentException cause = new IllegalArgumentException("detail");
        try {
            assert false : cause;
            return "disabled";
        } catch (AssertionError expected) {
            return expected.getMessage() + "/" + (expected.getCause() == cause);
        }
    }
}

final class Fresh {
    static boolean exercise() {
        boolean enabled = false;
        assert enabled = true;
        return enabled;
    }
}
