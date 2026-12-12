import java.io.IOException;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;

public final class LateInvocationProbe {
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
        Class<?> operations = new Loader().loadClass("LateInvocationOperations");
        Method run = operations.getDeclaredMethod("run");
        run.setAccessible(true);
        try {
            run.invoke(null);
        } catch (InvocationTargetException error) {
            throw error.getCause();
        }
    }
}

final class LateInvocationOperations {
    static int argument(int value) {
        System.out.println("argument:" + value);
        return value;
    }

    public static void run() {
        System.out.println("static:" + LateInvocationTarget.inherited(argument(9), 0x123456789L));
        LateInvocationTarget target = new LateInvocationTarget(6);
        LateInvocationTarget child = new LateInvocationChild(8);
        System.out.println("virtual:" + target.read(1) + ":" + child.read(3) + ":" + target.equals(target));
        LateInvocationInterface baseInterface = target;
        LateInvocationInterface childInterface = child;
        System.out.println("interface:" + baseInterface.choose(2) + ":" + childInterface.choose(4));
        System.out.println("special:" + ((LateInvocationChild) child).callSuper(5));
        Object marker = new Object();
        System.out.println("reference:" + (child.echo(marker, -9.125, 0.75f) == marker));
        RuntimeException failure = new IllegalArgumentException("method body");
        try {
            child.fail(failure);
            throw new AssertionError("expected method body to throw");
        } catch (IllegalArgumentException error) {
            System.out.println("same-exception:" + (error == failure));
        }
        try {
            child.failNew();
            throw new AssertionError("expected new exception");
        } catch (IllegalStateException error) {
            System.out.println("new-exception:" + error.getClass().getSimpleName() + ":" + error.getMessage());
        }
        try {
            LateInvocationTarget absent = null;
            absent.read(argument(17));
            throw new AssertionError("expected null receiver");
        } catch (NullPointerException expected) {
            System.out.println("null-receiver");
        }
    }
}
