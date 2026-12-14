package chain;

public class Bases {
    public interface Plain {
        default int value() { return 7; }
    }
    public static class Root implements Plain {}
    public static class Middle extends Root {}
    public static class Branch extends Middle {}

    public static int order;
    private static int record(int digit) {
        order = order * 10 + digit;
        return digit;
    }
    public static class Active extends Branch {
        static int initialized = record(1);
    }
    public interface ActiveDefault extends Plain {
        int INITIALIZED = record(2);
        default int extra() { return INITIALIZED; }
    }
    public static class Failing extends Branch {
        static int value = fail();
        private static int fail() {
            record(3);
            throw new IllegalStateException();
        }
    }
}
