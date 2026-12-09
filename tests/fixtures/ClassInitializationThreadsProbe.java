public class ClassInitializationThreadsProbe {
    private static final class Gate {
        volatile boolean entered;
        volatile boolean attempting;
        private boolean released;

        synchronized void pause() {
            entered = true;
            while (!released) {
                try {
                    wait();
                } catch (InterruptedException interrupted) {
                    throw new AssertionError(interrupted);
                }
            }
        }

        synchronized void release() {
            released = true;
            notifyAll();
        }

        void waitUntilEntered() {
            while (!entered) {
                Thread.yield();
            }
        }

        void waitUntilAttempting() throws InterruptedException {
            while (!attempting) {
                Thread.yield();
            }
            Thread.sleep(15L);
        }
    }

    private static final Gate READY = new Gate();
    private static final Gate BROKEN = new Gate();

    private static final class Lazy {
        static int value = initialize();

        private static int initialize() {
            if (read() != 0) {
                throw new AssertionError("recursive initialization lost the default value");
            }
            READY.pause();
            return 42;
        }

        static int read() {
            return value;
        }
    }

    private static class BrokenParent {
        static int value = fail();

        private static int fail() {
            BROKEN.pause();
            throw new IllegalStateException("from initializer");
        }
    }

    private static final class BrokenChild extends BrokenParent {
        static int value = 99;
    }

    private static void successfulInitialization() throws InterruptedException {
        int[] values = new int[2];
        boolean[] interrupted = new boolean[1];
        Thread initializer = new Thread(() -> values[0] = Lazy.read());
        initializer.start();
        READY.waitUntilEntered();

        Thread observer = new Thread(() -> {
            Thread.currentThread().interrupt();
            READY.attempting = true;
            values[1] = Lazy.read();
            interrupted[0] = Thread.interrupted();
        });
        observer.start();
        READY.waitUntilAttempting();
        synchronized (Lazy.class) {
            READY.release();
            initializer.join();
        }
        observer.join();
        System.out.println(values[0]);
        System.out.println(values[1]);
        System.out.println(interrupted[0]);
    }

    private static void failedInitialization() throws InterruptedException {
        String[] failures = new String[2];
        Throwable[] observerCause = new Throwable[1];
        Thread initializer = new Thread(() -> {
            try {
                failures[0] = "unexpected value: " + BrokenChild.value;
            } catch (ExceptionInInitializerError error) {
                failures[0] = error.getCause().getMessage();
            }
        }, "class-initializer");
        initializer.start();
        BROKEN.waitUntilEntered();

        Thread observer = new Thread(() -> {
            BROKEN.attempting = true;
            try {
                failures[1] = "unexpected value: " + BrokenChild.value;
            } catch (NoClassDefFoundError error) {
                failures[1] = error.getMessage();
                observerCause[0] = error.getCause();
            }
        });
        observer.start();
        BROKEN.waitUntilAttempting();
        BROKEN.release();
        initializer.join();
        observer.join();
        System.out.println(failures[0]);
        System.out.println(failures[1]);

        try {
            System.out.println(BrokenChild.value);
        } catch (NoClassDefFoundError error) {
            System.out.println(error.getMessage());
            System.out.println(error.getCause() == observerCause[0]);
            if (observerCause[0] != null) {
                System.out.println(observerCause[0].getMessage());
                System.out.println(observerCause[0].getStackTrace()[0]);
            }
        }
        try {
            System.out.println(BrokenParent.value);
        } catch (NoClassDefFoundError error) {
            System.out.println(error.getMessage());
            Throwable cause = error.getCause();
            if (cause != null) {
                System.out.println(cause.getMessage());
                System.out.println(cause.getStackTrace()[0]);
            }
        }
    }

    public static void main(String[] args) throws InterruptedException {
        successfulInitialization();
        failedInitialization();
    }
}
