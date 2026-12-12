public class UncaughtLaunchProbe {
    private static void report(Thread thread, Throwable failure) {
        System.out.println(thread.getName() + "|" + (thread == Thread.currentThread())
                + "|" + failure + "|" + failure.getCause());
    }

    public static class Broken {
        static {
            Thread.currentThread().setName("early");
            Thread.setDefaultUncaughtExceptionHandler(UncaughtLaunchProbe::report);
            if (Thread.currentThread() != null) throw new IllegalStateException("initializing");
        }

        public static void main(String[] args) {
            System.out.println("unexpected entry");
        }
    }

    public static class EarlyError extends Error {
        static {
            if (Thread.currentThread() != null) throw new EarlyError();
        }

        @Override public void printStackTrace() {
            System.err.println("no-argument trace");
        }

        @Override public void printStackTrace(java.io.PrintStream out) {
            out.println("stream trace");
        }

        public static void main(String[] args) {
            System.out.println("unexpected entry");
        }
    }

    public static class Parent {
        static int value = fail();

        static int fail() {
            throw new IllegalStateException("parent");
        }
    }

    public static class Child extends Parent {
        static int child = 1;
    }

    public static class Instance {
        Instance() {
            Thread.currentThread().setUncaughtExceptionHandler(UncaughtLaunchProbe::report);
            throw new IllegalStateException("constructing");
        }

        void main() {
            System.out.println("unexpected entry");
        }
    }

    public static void main(String[] args) throws Exception {
        Thread current = Thread.currentThread();
        current.setName("launcher");
        if ("retry".equals(args[0])) {
            for (int attempt = 0; attempt < 4; attempt++) {
                try {
                    System.out.println(attempt == 2 ? Parent.value : Child.child);
                } catch (Error failure) {
                    failure.printStackTrace();
                }
            }
            return;
        }
        if ("plain".equals(args[0])) throw new IllegalArgumentException("plain");
        Thread.setDefaultUncaughtExceptionHandler(UncaughtLaunchProbe::report);
        if ("local".equals(args[0])) {
            current.setUncaughtExceptionHandler((thread, failure) -> {
                System.out.println("local");
                report(thread, failure);
            });
        }
        if ("secondary".equals(args[0]) || "worker".equals(args[0])) {
            Thread.setDefaultUncaughtExceptionHandler((thread, failure) -> {
                report(thread, failure);
                throw new IllegalStateException("secondary");
            });
            if ("worker".equals(args[0])) {
                Thread worker = new Thread(() -> { throw new IllegalArgumentException("child"); }, "child");
                worker.start();
                worker.join();
                System.out.println("joined");
                return;
            }
        }
        throw new IllegalArgumentException(args[0]);
    }
}
