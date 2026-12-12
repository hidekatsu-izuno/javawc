import java.io.IOException;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.lang.reflect.UndeclaredThrowableException;
import java.util.Arrays;

public final class LateProxyProbe {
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
        Class<?> operations = new Loader().loadClass("LateProxyOperations");
        Method run = operations.getDeclaredMethod("run");
        run.setAccessible(true);
        try {
            run.invoke(null);
        } catch (InvocationTargetException error) {
            throw error.getCause();
        }
    }
}

final class LateProxyOperations {
    public static void run() throws Exception {
        ClassLoader loader = LateProxyLeft.class.getClassLoader();
        Class<?>[] ordered = {LateProxyLeft.class, LateProxyRight.class, Runnable.class};
        Class<?>[] reversed = {LateProxyRight.class, LateProxyLeft.class, Runnable.class};
        IOException allowed = new IOException("checked");
        Exception undeclared = new Exception("undeclared");
        InvocationHandler handler = (receiver, method, arguments) -> {
            String name = method.getName();
            if (name.equals("toString")) {
                return "proxy:" + method.getDeclaringClass().getSimpleName();
            }
            if (name.equals("equals")) {
                return receiver == arguments[0];
            }
            if (name.equals("run")) {
                System.out.println("run:" + (arguments == null));
                return null;
            }
            int argument = (Integer) arguments[0];
            if (argument == -1) throw allowed;
            if (argument == -2) throw undeclared;
            return argument + (method.getDeclaringClass() == LateProxyLeft.class ? 10 : 20);
        };
        Class<?> type = Proxy.getProxyClass(loader, ordered);
        Object proxy = Proxy.newProxyInstance(loader, ordered, handler);
        Object other = Proxy.newProxyInstance(loader, reversed, handler);
        System.out.println("metadata:" + (type == proxy.getClass()) + ":" + (type != other.getClass())
                + ":" + Proxy.isProxyClass(type) + ":" + (type.getSuperclass() == Proxy.class)
                + ":" + (type.getClassLoader() == loader) + ":" + Arrays.equals(type.getInterfaces(), ordered));
        System.out.println("handler:" + (Proxy.getInvocationHandler(proxy) == handler));
        System.out.println("dispatch:" + ((LateProxyRight) proxy).call(3) + ":"
                + ((LateProxyLeft) other).call(3) + ":" + proxy.toString() + ":" + proxy.equals(proxy));
        ((Runnable) proxy).run();
        try {
            ((LateProxyLeft) proxy).call(-1);
            throw new AssertionError("expected IOException");
        } catch (IOException failure) {
            System.out.println("checked:" + (failure == allowed));
        }
        try {
            ((LateProxyRight) proxy).call(-2);
            throw new AssertionError("expected wrapper");
        } catch (UndeclaredThrowableException failure) {
            System.out.println("wrapped:" + (failure.getUndeclaredThrowable() == undeclared));
        }
        rejects(loader, new Class<?>[] {LateProxyLeft.class, LateProxyLeft.class}, handler);
        rejects(loader, new Class<?>[] {String.class}, handler);
        rejects(null, ordered, handler);
    }

    private static void rejects(ClassLoader loader, Class<?>[] interfaces, InvocationHandler handler) {
        try {
            Proxy.newProxyInstance(loader, interfaces, handler);
            throw new AssertionError("expected invalid proxy interfaces");
        } catch (IllegalArgumentException expected) {
            System.out.println("rejected");
        }
    }
}

interface LateProxyLeft {
    int call(int value) throws IOException;
}

interface LateProxyRight {
    int call(int value) throws Exception;
}
