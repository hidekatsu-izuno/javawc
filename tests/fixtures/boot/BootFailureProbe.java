import java.lang.reflect.InvocationTargetException;

public class BootFailureProbe {
    private static Throwable thrown;

    private static void report(Thread thread, Throwable failure) {
        System.out.println(thread.getName() + "|" + (thread == Thread.currentThread()));
        System.out.println(failure);
        System.out.println(failure.getCause());
        if (failure instanceof InvocationTargetException wrapper) {
            System.out.println(wrapper.getTargetException() == thrown);
            System.out.println(wrapper.getCause() == thrown);
            System.out.println(thrown.getSuppressed()[0]);
            System.out.println(thrown.getStackTrace()[0]);
            try {
                wrapper.initCause(null);
                System.out.println("unexpected cause change");
            } catch (IllegalStateException expected) {
                System.out.println("cause locked");
            }
        }
    }

    public static class FailureSource {
        public static void fail(String mode) throws Throwable {
            thrown = switch (mode) {
                case "error" -> new AssertionError("failure");
                case "wrapped" -> new InvocationTargetException(new Exception("nested"));
                default -> new Exception("checked");
            };
            thrown.addSuppressed(new IllegalStateException("suppressed"));
            throw thrown;
        }
    }

    private static int main(String[] args) throws Throwable {
        Thread.currentThread().setName("application");
        Thread.currentThread().setUncaughtExceptionHandler(BootFailureProbe::report);
        FailureSource.fail(args[0]);
        return 1;
    }

    public static class Broken {
        static {
            Thread.setDefaultUncaughtExceptionHandler(BootFailureProbe::report);
            if (Thread.currentThread() != null) throw new IllegalArgumentException("initializing");
        }

        public static void main(String[] args) {
            System.out.println("unexpected entry");
        }
    }
}
