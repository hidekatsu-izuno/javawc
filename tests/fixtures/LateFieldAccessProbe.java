import java.io.IOException;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

public final class LateFieldAccessProbe {
    private static final class Loader extends ClassLoader {
        @Override protected Class<?> findClass(String name) throws ClassNotFoundException {
            try {
                byte[] bytes = LateObjectAllocationProbe.bytes(name);
                return defineClass(name, bytes, 0, bytes.length);
            } catch (IOException error) {
                throw new ClassNotFoundException(name, error);
            }
        }
    }

    public static void main(String[] args) throws Throwable {
        Class<?> operations = new Loader().loadClass("LateFieldOperations");
        Method run = operations.getDeclaredMethod("run");
        run.setAccessible(true);
        try {
            run.invoke(null);
        } catch (InvocationTargetException error) {
            throw error.getCause();
        }
    }
}

final class LateFieldOperations {
    public static void run() throws Exception {
        System.out.println("parent-before-target:" + LateFieldTarget.shared);
        System.out.println("interface-before-target:" + LateFieldTarget.INTERFACE_VALUE);
        LateFieldTarget.shared = 9;
        LateFieldTarget target = new LateFieldTarget();
        System.out.println("initial-reference:" + (target.reference == LateObjectAllocationProbe.MARKER));
        Object marker = new Object();
        target.inherited = 23;
        target.small = (byte) 249;
        target.wide = 0x123456789L;
        target.fraction = 0.75f;
        target.precise = -9.125;
        target.reference = marker;
        LateFieldTarget.own = 27L;
        System.out.println("instance:" + target.inherited + ":" + target.small + ":" + target.wide
                + ":" + target.fraction + ":" + target.precise + ":" + (target.reference == marker));
        System.out.println("static:" + LateFieldParent.shared + ":" + LateFieldTarget.own);
        System.out.println("reflection:" + target.getClass().getField("reference").get(target).equals(marker));
        try {
            LateFieldTarget absent = null;
            absent.inherited = 3;
            throw new AssertionError("expected null receiver");
        } catch (NullPointerException expected) {
            System.out.println("null-receiver");
        }
    }
}
