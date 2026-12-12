public class InitializationFailureProbe {
    static class Broken {
        static int value = fail();
        static int fail() { throw new IllegalArgumentException("bad"); }
    }
    static class Child extends Broken {
        static int child = 1;
    }
    static class Fatal {
        static int value = fail();
        static int fail() { throw new AssertionError("fatal"); }
    }
    static StackTraceElement[] trace = {
        new StackTraceElement("Before", "call", "Before.java", 42)
    };
    static class CustomFailure extends RuntimeException {
        CustomFailure() { super("detail"); }
        public String getMessage() { return "custom"; }
        public StackTraceElement[] getStackTrace() { return trace; }
        public String toString() { return "display"; }
    }
    static class Custom {
        static int value = fail();
        static int fail() { throw new CustomFailure(); }
    }
    static class NoTrace extends Error {
        public StackTraceElement[] getStackTrace() { return null; }
    }
    static class MissingTrace {
        static int value = fail();
        static int fail() { throw new NoTrace(); }
    }
    static class ThrowingTrace extends Error {
        public StackTraceElement[] getStackTrace() { throw new IllegalStateException(); }
    }
    static class BadTrace {
        static int value = fail();
        static int fail() { throw new ThrowingTrace(); }
    }
    static int read(int which) {
        switch (which) {
            case 0: return Child.child;
            case 1: return Broken.value;
            case 2: return Fatal.value;
            case 3: return Custom.value;
            case 4: return MissingTrace.value;
            default: return BadTrace.value;
        }
    }

    public static void main(String[] args) {
        for (int which = 0; which < 6; which++) {
            Throwable last = null;
            for (int i = 0; i < 3; i++) {
                try {
                    System.out.println(read(which));
                } catch (Throwable failure) {
                    System.out.println(failure);
                    Throwable cause = failure.getCause();
                    System.out.println(cause);
                    if (cause != null) {
                        System.out.println(cause == last);
                        System.out.println(cause.getCause());
                        if (which >= 3 && i > 0) {
                            StackTraceElement[] frames = cause.getStackTrace();
                            System.out.println(frames.length);
                            if (frames.length > 0) System.out.println(frames[0]);
                        }
                        last = cause;
                    }
                    if (which == 3 && i == 0) {
                        trace[0] = new StackTraceElement("After", "call", "After.java", 12);
                    }
                    try {
                        failure.initCause(new Exception());
                        System.out.println("mutable");
                    } catch (IllegalStateException locked) {
                        System.out.println("locked");
                    }
                }
            }
        }
    }
}
