import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

public final class NativeDeclarationProbe {
    private static class Base {
        native String find(long clock, char flag);
    }

    private static final class Child extends Base {
        @Override
        String find(long clock, char flag) {
            return clock + " " + flag;
        }
    }

    private static synchronized native boolean synchronizedValue(String[][] values, int[] states, byte flag);

    private static native void reflective(List<?> values, double[][] extra);

    private static native Object optional();

    private static void describe(String route, UnsatisfiedLinkError error) {
        StackTraceElement top = error.getStackTrace()[0];
        System.out.println(route + " " + error.getMessage() + " " + top + " "
                + top.isNativeMethod() + " " + top.getFileName() + " " + top.getLineNumber());
    }

    private static void nativeMonitor() throws InterruptedException {
        CountDownLatch started = new CountDownLatch(1);
        Thread peer = new Thread(() -> {
            started.countDown();
            try {
                synchronizedValue(null, null, (byte) 5);
                throw new AssertionError("native monitor function returned");
            } catch (UnsatisfiedLinkError expected) {
                // The failure releases the monitor through the normal method exit path.
            }
        });
        synchronized (NativeDeclarationProbe.class) {
            peer.start();
            started.await();
            long deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(5);
            while (peer.getState() != Thread.State.BLOCKED && peer.isAlive() && System.nanoTime() < deadline) {
                Thread.yield();
            }
            System.out.println("native monitor " + peer.getState());
        }
        peer.join();
    }

    public static void main(String[] args) throws Exception {
        for (int attempt = 0; attempt < 2; attempt++) {
            try {
                synchronizedValue(null, null, (byte) 5);
                throw new AssertionError("native function returned");
            } catch (UnsatisfiedLinkError expected) {
                describe("synchronized", expected);
            }
        }
        System.out.println("monitor released " + !Thread.holdsLock(NativeDeclarationProbe.class));
        nativeMonitor();
        Base receiver = new Child();
        System.out.println("overridden " + receiver.find(3, 'A'));
        receiver = new Base();
        try {
            receiver.find(0, 'B');
            throw new AssertionError("native receiver returned");
        } catch (UnsatisfiedLinkError expected) {
            describe("virtual", expected);
        }
        try {
            receiver = null;
            receiver.find(0, 'B');
            throw new AssertionError("native null receiver returned");
        } catch (NullPointerException expected) {
            System.out.println("null receiver");
        }

        Method method = NativeDeclarationProbe.class.getDeclaredMethod("reflective", List.class, double[][].class);
        System.out.println("native modifier " + Modifier.isNative(method.getModifiers())
                + " " + Modifier.isNative(NativeDeclarationProbe.class.getDeclaredMethod("optional").getModifiers()));
        try {
            method.invoke(null, null, null);
            throw new AssertionError("reflective native invocation returned");
        } catch (InvocationTargetException expected) {
            describe("reflective", (UnsatisfiedLinkError) expected.getCause());
        }
    }
}
