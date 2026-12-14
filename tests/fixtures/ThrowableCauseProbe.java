import java.io.UncheckedIOException;
import java.io.IOException;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.UndeclaredThrowableException;
import java.security.PrivilegedActionException;
import java.util.concurrent.CountDownLatch;

public class ThrowableCauseProbe {
    static final IOException detail = new IOException("initializer");

    static class Broken {
        static int value = fail();

        static int fail() {
            throw new UncheckedIOException(detail);
        }
    }

    static void check(Throwable wrapper) throws Exception {
        Class<?> type = wrapper.getClass();
        Method method = type.getMethod("getCause");
        System.out.println(type.getSimpleName() + " " + method.getDeclaringClass().getSimpleName()
                + " " + method.getModifiers() + " " + method.getReturnType().getSimpleName());
        try {
            System.out.println("declared " + type.getDeclaredMethod("getCause").getModifiers());
        } catch (NoSuchMethodException inherited) {
            System.out.println("inherited");
        }
        System.out.println(method.invoke(wrapper) == wrapper.getCause());
    }

    static void contention(Throwable failure, int operation) throws Exception {
        CountDownLatch started = new CountDownLatch(1);
        Thread other = new Thread(() -> {
            started.countDown();
            if (operation == 0) failure.getCause();
            if (operation == 1) failure.addSuppressed(detail);
            if (operation == 2) failure.getSuppressed();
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
        check(new Throwable(detail));
        check(new ClassNotFoundException("test", detail));
        check(new InvocationTargetException(detail));
        check(new UndeclaredThrowableException(detail));
        check(new PrivilegedActionException(detail));
        check(new UncheckedIOException(detail));
        check(new AssertionError(detail));
        System.out.println(Throwable.class.getMethod("addSuppressed", Throwable.class).getModifiers());
        System.out.println(Throwable.class.getMethod("getSuppressed").getModifiers());
        try {
            System.out.println(Broken.value);
        } catch (ExceptionInInitializerError first) {
            check(first);
            System.out.println(first.getException() == first.getCause());
            System.out.println(first.getCause().getCause() == detail);
            for (int i = 0; i < 3; i++) contention(first, i);
            System.out.println(first.getSuppressed()[0] == detail);
        }
        try {
            System.out.println(Broken.value);
        } catch (NoClassDefFoundError repeated) {
            check(repeated);
            System.out.println(repeated.getCause());
        }
    }
}
