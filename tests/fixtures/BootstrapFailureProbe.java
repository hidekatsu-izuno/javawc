import java.lang.invoke.*;

// Replaced by WriteFailureSites before the JAR is assembled.
class FailureSites {
    static int booleanValue(int i) { throw new AssertionError(); }
    static int narrow(int i) { throw new AssertionError(); }
    static int array(int i) { throw new AssertionError(); }
    static int application(int i) { throw new AssertionError(); }
    static int plain(int n) { throw new AssertionError(); }
    static int custom(int n) { throw new AssertionError(); }
    static int customError(int n) { throw new AssertionError(); }
    static int nested(int n) { throw new AssertionError(); }
    static int missing(int n) { throw new AssertionError(); }
    static int assertion(int n) { throw new AssertionError(); }
    static int nullSite(int n) { throw new AssertionError(); }
    static int nullMessage(int n) { throw new AssertionError(); }

    static int explicit(int n) { throw new AssertionError(); }
    static int other(int n) { throw new AssertionError(); }
    static int wrong(int i) { throw new AssertionError(); }
}

public class BootstrapFailureProbe {
    public static Object bootstrap(MethodHandles.Lookup caller, String name, Object type) {
        System.out.println("link " + name);
        switch (name) {
            case "booleanValue": return Boolean.TRUE;
            case "narrow": return Long.valueOf(9L);
            case "array": return new BootstrapFailureProbe[1];
            case "application": return new BootstrapFailureProbe();
            case "wrong": return new ConstantCallSite(MethodHandles.constant(String.class, "x"));
            case "explicit": throw new BootstrapMethodError("explicit", new IllegalArgumentException("x"));
            case "other": return "invalid";
            case "plain": throw new IllegalArgumentException("broken");
            case "custom": throw new Custom("broken");
            case "customError": throw new CustomError("broken");
            case "nested": throw new IllegalStateException("top", new Exception("deep"));
            case "missing": throw new NoSuchMethodError();
            case "assertion": throw new AssertionError("no");
            case "nullSite": return null;
            case "nullMessage": throw new RuntimeException();
            default: throw new AssertionError();
        }
    }
    public static class Custom extends RuntimeException {
        public Custom(String message) { super(message); }
    }
    public static class CustomError extends LinkageError {
        public CustomError(String message) { super(message); }
    }
    public static void main(String[] args) {
        for (int i = 0; i < 15; i++) {
            Throwable previous = null;
            for (int j = 0; j < 3; j++) {
                try {
                    switch (i) {
                        case 14: FailureSites.booleanValue(j); break;
                        case 13: FailureSites.narrow(j); break;
                        case 12: FailureSites.array(j); break;
                        case 11: FailureSites.application(j); break;
                        case 0: FailureSites.plain(j); break;
                        case 1: FailureSites.custom(j); break;
                        case 2: FailureSites.customError(j); break;
                        case 3: FailureSites.nested(j); break;
                        case 4: FailureSites.missing(j); break;
                        case 5: FailureSites.assertion(j); break;
                        case 6: FailureSites.nullSite(j); break;
                        case 7: FailureSites.nullMessage(j); break;
                        case 8: FailureSites.wrong(j); break;
                        case 9: FailureSites.explicit(j); break;
                        case 10: FailureSites.other(j); break;
                    }
                } catch (Throwable t) {
                    System.out.print("same " + (t == previous) + " "
                            + (previous != null && t.getCause() != null && t.getCause() == previous.getCause()));
                    previous = t;
                    for (; t != null; t = t.getCause()) {
                        System.out.print(" / " + t.getClass().getName() + " " + t.getMessage());
                    }
                    System.out.println();
                }
            }
        }
    }
}
