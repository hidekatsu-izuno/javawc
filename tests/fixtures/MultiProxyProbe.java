package multiproxy;

import java.io.IOException;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Modifier;
import java.lang.reflect.Proxy;
import java.lang.reflect.UndeclaredThrowableException;
import java.sql.SQLException;

public final class MultiProxyProbe {
    public interface Parent {
        String shared();
    }

    public interface Left extends Parent {
        int left(int value);
        Number result();
        void checked(boolean allowed) throws IOException;
    }

    public interface Right {
        String shared();
        String right(String value);
        Integer result();
        void checked(boolean allowed) throws Exception;
    }

    interface PackagePrivate {
        String label();
    }

    public interface WrongReturn {
        long shared();
    }

    private static Class<?>[] leftFirst() {
        return new Class<?>[] {Left.class, Right.class};
    }

    private static Class<?>[] rightFirst() {
        return new Class<?>[] {Right.class, Left.class};
    }

    public static void main(String[] args) throws Exception {
        ClassLoader loader = MultiProxyProbe.class.getClassLoader();
        InvocationHandler handler = (proxy, method, arguments) -> {
            switch (method.getName()) {
                case "shared":
                    return method.getDeclaringClass().getSimpleName();
                case "left":
                    return (Integer) arguments[0] + 1;
                case "right":
                    return "right:" + arguments[0];
                case "result":
                    System.out.println("result:" + method.getDeclaringClass().getSimpleName());
                    return 17;
                case "checked":
                    if ((Boolean) arguments[0]) {
                        throw new IOException("allowed");
                    }
                    throw new SQLException("wrapped");
                case "label":
                    return "package";
                default:
                    throw new AssertionError(method);
            }
        };
        Object forward = Proxy.newProxyInstance(loader, leftFirst(), handler);
        Object reverse = Proxy.newProxyInstance(loader, rightFirst(), handler);
        System.out.println("forward:" + ((Left) forward).shared() + ":" + ((Right) forward).shared());
        System.out.println("reverse:" + ((Left) reverse).shared() + ":" + ((Right) reverse).shared());
        System.out.println(((Left) forward).left(6) + ":" + ((Right) forward).right("value"));
        System.out.println(((Left) forward).result() + ":" + ((Right) forward).result());
        System.out.println("classes:" + (forward.getClass() == Proxy.getProxyClass(loader, leftFirst()))
                + ":" + (forward.getClass() != reverse.getClass())
                + ":" + (forward.getClass().getInterfaces()[1] == Right.class)
                + ":" + (reverse.getClass().getInterfaces()[1] == Left.class));
        try {
            ((Right) forward).checked(true);
        } catch (IOException error) {
            System.out.println(error.getMessage());
        }
        try {
            ((Right) forward).checked(false);
        } catch (UndeclaredThrowableException error) {
            System.out.println(error.getCause().getMessage());
        }
        Object mixed = Proxy.newProxyInstance(loader, new Class<?>[] {Left.class, PackagePrivate.class}, handler);
        System.out.println(((PackagePrivate) mixed).label() + ":"
                + Modifier.isPublic(mixed.getClass().getModifiers()) + ":"
                + mixed.getClass().getPackage().getName());
        reject(loader, new Class<?>[] {Left.class, Left.class}, handler);
        reject(loader, new Class<?>[] {Left.class, WrongReturn.class}, handler);
        try {
            Proxy.getProxyClass(loader, Left.class, null);
        } catch (NullPointerException expected) {
            System.out.println("null interface");
        }
    }

    private static void reject(ClassLoader loader, Class<?>[] interfaces, InvocationHandler handler) {
        try {
            Proxy.newProxyInstance(loader, interfaces, handler);
            throw new AssertionError("accepted invalid interfaces");
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid interfaces");
        }
    }
}
