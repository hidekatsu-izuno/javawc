import java.lang.reflect.InvocationTargetException;

public class ReflectInitializationTraceProbe {
    private static int fail() { throw new IllegalStateException("boom"); }
    public static class Read { public static int n = fail(); }
    public static class Write { public static int n = fail(); }
    public static class Action {
        static int n = fail();
        public static void call() {}
    }
    public static class Construct { static int n = fail(); }
    public static class Legacy { static int n = fail(); }
    public static class Nested { static int n = fail(); }

    public static void nested() { System.out.println(Nested.n); }

    static void run(int i) throws Exception {
        switch (i) {
            case 0: Read.class.getField("n").get(null); break;
            case 1: Write.class.getField("n").setInt(null, 42); break;
            case 2: Action.class.getMethod("call").invoke(null); break;
            case 3: Construct.class.getConstructor().newInstance(); break;
            case 4: ReflectInitializationTraceProbe.class.getMethod("nested").invoke(null); break;
            case 5: Legacy.class.newInstance(); break;
        }
    }

    public static void main(String[] args) throws Exception {
        for (int i = 0; i < 6; i++) {
            for (int attempt = 0; attempt < 2; attempt++) {
                try {
                    run(i);
                    throw new AssertionError("expected failure");
                } catch (InvocationTargetException wrapper) {
                    // A failure inside the target must not acquire accessor creation frames.
                    Throwable failure = wrapper.getCause();
                    System.out.println(failure);
                    for (StackTraceElement frame : failure.getStackTrace()) {
                        if (frame.getMethodName().equals("ensureClassInitialized")) {
                            throw new AssertionError(frame);
                        }
                    }
                } catch (LinkageError failure) {
                    System.out.println(failure);
                    for (StackTraceElement frame : failure.getStackTrace()) System.out.println(frame);
                }
            }
        }
    }
}
