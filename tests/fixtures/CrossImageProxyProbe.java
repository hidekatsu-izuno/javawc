package imageproxy;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.lang.reflect.UndeclaredThrowableException;

public final class CrossImageProxyProbe {
    public interface Parent {
        int add(int left, int right);
    }

    public interface Echo extends Parent {
        default String label() {
            return "interface body";
        }

        void declared() throws IOException;

        void undeclared();
    }

    public static final class Body {
        private static final IOException FAILURE = new IOException("from handler");
        private static InvocationHandler handler;
        private static Method addMethod;

        public static Echo make(int offset) {
            handler = (proxy, method, arguments) -> {
                switch (method.getName()) {
                    case "add":
                        if (addMethod != null && addMethod != method) {
                            throw new AssertionError("changed Method");
                        }
                        addMethod = method;
                        return offset + (Integer) arguments[0] + (Integer) arguments[1];
                    case "label":
                        return "default:" + method.isDefault() + ":" + (arguments == null);
                    case "declared":
                    case "undeclared":
                        throw FAILURE;
                    case "equals":
                        return method.getDeclaringClass() == Object.class && arguments[0] == proxy;
                    case "hashCode":
                        return method.getDeclaringClass() == Object.class && arguments == null ? 87 : 0;
                    case "toString":
                        return method.getDeclaringClass() == Object.class && arguments == null ? "source proxy" : "wrong";
                    default:
                        throw new AssertionError(method.getName());
                }
            };
            return (Echo) Proxy.newProxyInstance(Echo.class.getClassLoader(), new Class<?>[] {Echo.class}, handler);
        }

        public static Object empty() {
            return Proxy.newProxyInstance(Echo.class.getClassLoader(), new Class<?>[0], handler);
        }

        public static InvocationHandler handler() {
            return handler;
        }

        public static Method method() {
            return addMethod;
        }

        public static IOException failure() {
            return FAILURE;
        }

        public static String apply(Echo echo, InvocationHandler expected) {
            return echo.add(4, 9) + ":" + echo.toString() + ":"
                    + (Proxy.getInvocationHandler(echo) == expected);
        }
    }

    private static final class Loader extends ClassLoader {
        Class<?> define(byte[] bytes) {
            return defineClass(null, bytes, 0, bytes.length);
        }
    }

    public static void main(String[] args) throws Throwable {
        byte[] classfile;
        try (InputStream input = CrossImageProxyProbe.class.getResourceAsStream("/proxy-body.bin")) {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            byte[] buffer = new byte[4096];
            for (int size; (size = input.read(buffer)) != -1;) {
                bytes.write(buffer, 0, size);
            }
            classfile = bytes.toByteArray();
        }
        Class<?> body = new Loader().define(classfile);
        Echo proxy = (Echo) body.getMethod("make", int.class).invoke(null, 10);
        System.out.println("numbers:" + proxy.add(3, 4) + ":" + proxy.add(5, 6));
        Method method = (Method) body.getMethod("method").invoke(null);
        System.out.println("method:" + method.getName() + ":" + (method.getDeclaringClass() == Parent.class));
        System.out.println(proxy.label());
        System.out.println("object:" + ((Object) proxy).equals(proxy) + ":" + proxy.equals(new Object())
                + ":" + ((Object) proxy).hashCode() + ":" + ((Object) proxy).toString());
        IOException failure = (IOException) body.getMethod("failure").invoke(null);
        try {
            proxy.declared();
        } catch (IOException expected) {
            System.out.println("declared:" + (expected == failure));
        }
        try {
            proxy.undeclared();
        } catch (UndeclaredThrowableException expected) {
            System.out.println("undeclared:" + (expected.getCause() == failure));
        }
        InvocationHandler received = Proxy.getInvocationHandler(proxy);
        System.out.println("handler:" + received.invoke(proxy, method, new Object[] {1, 2}));
        Object handler = body.getMethod("handler").invoke(null);
        Class<?> type = proxy.getClass();
        System.out.println("proxy:" + Proxy.isProxyClass(type)
                + ":" + (received == handler)
                + ":" + (type.getSuperclass() == Proxy.class)
                + ":" + (type.getInterfaces()[0] == Echo.class)
                + ":" + (type.getClassLoader() == Echo.class.getClassLoader()));
        Object empty = body.getMethod("empty").invoke(null);
        System.out.println("empty:" + Proxy.isProxyClass(empty.getClass())
                + ":" + empty.getClass().getInterfaces().length + ":" + empty.toString());
        InvocationHandler localHandler = (self, member, arguments) -> {
            if (member.getName().equals("add")) {
                return 100 + (Integer) arguments[0] + (Integer) arguments[1];
            }
            return "archive proxy";
        };
        Echo local = (Echo) Proxy.newProxyInstance(Echo.class.getClassLoader(), new Class<?>[] {Echo.class}, localHandler);
        System.out.println("archive:" + body.getMethod("apply", Echo.class, InvocationHandler.class)
                .invoke(null, local, localHandler));
    }
}
