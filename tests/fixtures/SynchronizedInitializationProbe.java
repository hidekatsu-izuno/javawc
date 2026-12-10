import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

public final class SynchronizedInitializationProbe {
    private static final CountDownLatch INITIALIZER_ENTERED = new CountDownLatch(1);

    static class Owner {
        static { System.out.println("owner-init-holds:" + Thread.holdsLock(Owner.class)); }
        static synchronized void invoke() {
            System.out.println("owner-body-holds:" + Thread.holdsLock(Owner.class));
        }
    }

    static final class Inherited extends Owner {
        static { System.out.println("unwanted subclass initialization"); }
    }

    static class Native {
        static { System.out.println("native-init-holds:" + Thread.holdsLock(Native.class)); }
        static native void invoke();
    }

    static class SynchronizedNative {
        static { System.out.println("sync-native-init-holds:" + Thread.holdsLock(SynchronizedNative.class)); }
        static synchronized native void invoke();
    }

    static class FailedNative {
        static {
            System.out.println("failed-native-init-holds:" + Thread.holdsLock(FailedNative.class));
            fail();
        }
        private static void fail() { throw new IllegalStateException("failed before linkage"); }
        static synchronized native void invoke();
    }

    static class ReflectiveNative {
        static {
            System.out.println("reflective-native-init-holds:" + Thread.holdsLock(ReflectiveNative.class));
        }
        static synchronized native void invoke();
    }

    static class Contended {
        static { INITIALIZER_ENTERED.countDown(); }
        static synchronized void invoke() {}
    }

    private static void linkage(String label, UnsatisfiedLinkError error) {
        StackTraceElement frame = error.getStackTrace()[0];
        System.out.println(label + ":" + frame.isNativeMethod() + ":" + frame.getLineNumber());
    }

    public static void main(String[] args) throws Exception {
        Inherited.invoke();
        Owner.invoke();
        try {
            Native.invoke();
        } catch (UnsatisfiedLinkError expected) {
            linkage("native-error", expected);
        }
        try {
            SynchronizedNative.invoke();
        } catch (UnsatisfiedLinkError expected) {
            linkage("sync-native-error", expected);
        }
        System.out.println("release:" + !Thread.holdsLock(SynchronizedNative.class));
        for (int attempt = 0; attempt < 2; attempt++) {
            try {
                FailedNative.invoke();
            } catch (LinkageError expected) {
                System.out.println("failed-native:" + expected.getClass().getSimpleName());
            }
        }
        Method reflective = ReflectiveNative.class.getDeclaredMethod("invoke");
        System.out.println("reflective-lookup");
        try {
            reflective.invoke(null);
        } catch (InvocationTargetException expected) {
            linkage("reflective-native-error", (UnsatisfiedLinkError) expected.getCause());
        }

        Thread worker = new Thread(Contended::invoke);
        boolean initialized;
        synchronized (Contended.class) {
            worker.start();
            initialized = INITIALIZER_ENTERED.await(5, TimeUnit.SECONDS);
        }
        worker.join();
        System.out.println("initializer precedes contended class monitor:" + initialized);
    }
}
