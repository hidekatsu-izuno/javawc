import java.lang.invoke.MethodHandles;

public class LookupInitializationTraceProbe {
    public static final class Broken {
        static int value = fail();
        static int fail() { throw new IllegalStateException("boom"); }
    }
    private static class Denied {}
    static void show(Throwable failure) {
        while (failure != null) {
            System.out.println(failure);
            for (StackTraceElement frame : failure.getStackTrace()) {
                System.out.println(frame);
            }
            failure = failure.getCause();
        }
    }
    public static void main(String[] args) {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        for (Class<?> type : new Class<?>[] { Broken.class, Broken.class, int.class, String[].class, null, Denied.class }) {
            try {
                (type == Denied.class ? MethodHandles.publicLookup() : lookup).ensureInitialized(type);
            } catch (Throwable failure) {
                show(failure);
            }
        }
    }
}
