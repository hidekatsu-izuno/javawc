import java.io.UncheckedIOException;
import java.io.IOException;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.UndeclaredThrowableException;
import java.security.PrivilegedActionException;
import java.util.concurrent.CountDownLatch;

public class WrapperCauseProbe {
    static final IOException detail = new IOException("initializer");

    static class Broken {
        static int value = fail();

        static int fail() {
            throw new UncheckedIOException(detail);
        }
    }

    static void contention(Throwable failure, int operation) throws Exception {
        CountDownLatch started = new CountDownLatch(1);
        Thread other = new Thread(() -> {
            started.countDown();
            if (operation == 3) ((ExceptionInInitializerError) failure).getException();
            if (operation == 4) ((ClassNotFoundException) failure).getException();
            if (operation == 5) ((UndeclaredThrowableException) failure).getUndeclaredThrowable();
            if (operation == 6) ((PrivilegedActionException) failure).getException();
            if (operation == 7) ((UncheckedIOException) failure).getCause();
            if (operation == 8) ((InvocationTargetException) failure).getTargetException();
        });
        synchronized (failure) {
            other.start();
            started.await();
            while (other.getState() == Thread.State.RUNNABLE) Thread.yield();
            System.out.println(operation + " " + other.getState());
        }
        other.join();
    }

    public static void main(String[] args) throws Exception {
        contention(new ClassNotFoundException("test", detail), 4);
        contention(new UndeclaredThrowableException(detail), 5);
        contention(new PrivilegedActionException(detail), 6);
        contention(new UncheckedIOException(detail), 7);
        contention(new InvocationTargetException(detail), 8);
        ExceptionInInitializerError overridden = new ExceptionInInitializerError(detail) {
            public Throwable getCause() { return null; }
        };
        System.out.println("direct cause " + (overridden.getException() == detail));
        try {
            System.out.println(Broken.value);
        } catch (ExceptionInInitializerError first) {
            contention(first, 3);
            System.out.println(first.getException() == first.getCause());
        }
    }
}
