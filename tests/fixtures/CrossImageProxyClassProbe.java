package proxyclass;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.reflect.Proxy;

public final class CrossImageProxyClassProbe {
    public interface First {
        String tag();
    }

    public interface Second {
        String label();
    }

    public static final class Body {
        private static int calls;

        public static Class<?> type() {
            return Proxy.getProxyClass(First.class.getClassLoader(), First.class, Second.class);
        }

        public static Class<?> empty(boolean bootstrap) {
            return Proxy.getProxyClass(bootstrap ? null : First.class.getClassLoader());
        }

        public static First make() {
            return (First) Proxy.newProxyInstance(First.class.getClassLoader(),
                    new Class<?>[] {First.class, Second.class},
                    (proxy, method, arguments) -> "defined:" + method.getName() + ":" + ++calls);
        }

        public static String examine(First local, Class<?> expected) throws Exception {
            return (local.getClass() == expected) + ":" + (type() == expected) + ":"
                    + (expected.getDeclaredMethod("tag").getReturnType() == String.class) + ":"
                    + local.tag();
        }
    }

    private static final class Loader extends ClassLoader {
        Class<?> define(byte[] bytes) {
            return defineClass(null, bytes, 0, bytes.length);
        }
    }

    private static int localCalls;

    private static Class<?> localType() {
        return Proxy.getProxyClass(First.class.getClassLoader(), First.class, Second.class);
    }

    private static First localProxy() {
        return (First) Proxy.newProxyInstance(First.class.getClassLoader(),
                new Class<?>[] {First.class, Second.class},
                (proxy, method, arguments) -> "archive:" + method.getName() + ":" + ++localCalls);
    }

    public static void main(String[] args) throws Exception {
        byte[] classfile;
        try (InputStream input = CrossImageProxyClassProbe.class.getResourceAsStream("/proxy-class.bin")) {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            byte[] buffer = new byte[4096];
            for (int count; (count = input.read(buffer)) != -1;) {
                bytes.write(buffer, 0, count);
            }
            classfile = bytes.toByteArray();
        }
        Class<?> body = new Loader().define(classfile);
        Class<?> remoteType;
        Class<?> archiveType;
        if (args.length == 0) {
            remoteType = (Class<?>) body.getMethod("type").invoke(null);
            System.gc();
            archiveType = localType();
        } else {
            archiveType = localType();
            System.gc();
            remoteType = (Class<?>) body.getMethod("type").invoke(null);
        }
        First local = localProxy();
        First remote = (First) body.getMethod("make").invoke(null);
        System.out.println("class:" + (remoteType == archiveType) + ":"
                + (archiveType == local.getClass()) + ":" + (archiveType == remote.getClass()));
        System.out.println("members:" + (archiveType.getInterfaces()[1] == Second.class) + ":"
                + (archiveType.getDeclaredMethod("tag").getReturnType() == String.class));
        System.out.println("handlers:" + local.tag() + ":" + remote.tag() + ":" + ((Second) remote).label());
        System.out.println("transfer:" + body.getMethod("examine", First.class, Class.class)
                .invoke(null, local, archiveType));
        Class<?> reverse = Proxy.getProxyClass(First.class.getClassLoader(), Second.class, First.class);
        System.out.println("order:" + (reverse != archiveType) + ":" + (reverse.getInterfaces()[0] == Second.class));
        Class<?> system = Proxy.getProxyClass(First.class.getClassLoader());
        Class<?> bootstrap = Proxy.getProxyClass(null);
        System.out.println("loaders:" + (system != bootstrap) + ":"
                + (system == body.getMethod("empty", boolean.class).invoke(null, false)) + ":"
                + (bootstrap == body.getMethod("empty", boolean.class).invoke(null, true)));
    }
}
