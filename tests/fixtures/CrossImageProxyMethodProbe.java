package proxymethod;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;

public final class CrossImageProxyMethodProbe {
    public interface Task {
        Object call(long input);
        Object call(String input);
        Object call(Object input);
    }

    interface PackageTask {
        Object hidden(int input);
    }

    public static final class Body {
        public static Task create() {
            return (Task) Proxy.newProxyInstance(Task.class.getClassLoader(), new Class<?>[] {Task.class},
                    (proxy, method, arguments) -> {
                        Object argument = arguments[0];
                        if (Long.valueOf(0).equals(argument) || "method".equals(argument)) {
                            return method;
                        }
                        if (Long.valueOf(-1).equals(argument)) {
                            throw new IllegalStateException("defined");
                        }
                        if (argument instanceof Task) {
                            return ((Task) argument).call("from-argument");
                        }
                        return "defined:" + argument;
                    });
        }

        public static Object invoke(Method method, Object receiver, Object[] arguments) throws Exception {
            try {
                return method.invoke(receiver, arguments);
            } catch (InvocationTargetException failure) {
                return "target:" + failure.getCause().getMessage();
            } catch (IllegalAccessException failure) {
                return "denied";
            } catch (IllegalArgumentException failure) {
                return "argument";
            } catch (NullPointerException failure) {
                return "receiver";
            }
        }
    }

    public static final class LocalTask implements Task {
        @Override
        public Object call(long input) {
            return "local-long:" + input;
        }

        @Override
        public Object call(String input) {
            return "local-string:" + input;
        }

        @Override
        public Object call(Object input) {
            return "local-object:" + input;
        }
    }

    private static final class Loader extends ClassLoader {
        Class<?> define(byte[] bytes) {
            return defineClass(null, bytes, 0, bytes.length);
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] classfile;
        try (InputStream input = CrossImageProxyMethodProbe.class.getResourceAsStream("/proxy-method.bin")) {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            byte[] buffer = new byte[4096];
            for (int count; (count = input.read(buffer)) != -1;) {
                bytes.write(buffer, 0, count);
            }
            classfile = bytes.toByteArray();
        }
        Class<?> body = new Loader().define(classfile);
        Method invoke = body.getMethod("invoke", Method.class, Object.class, Object[].class);
        Task remote = (Task) body.getMethod("create").invoke(null);
        Task archive = (Task) Proxy.newProxyInstance(Task.class.getClassLoader(), new Class<?>[] {Task.class},
                (proxy, method, arguments) -> method);
        PackageTask packageProxy = (PackageTask) Proxy.newProxyInstance(PackageTask.class.getClassLoader(),
                new Class<?>[] {PackageTask.class}, (proxy, method, arguments) ->
                        Integer.valueOf(0).equals(arguments[0]) ? method : "package:" + arguments[0]);
        Method archiveLong = (Method) archive.call(0L);
        Method archiveObject = (Method) archive.call((Object) null);
        Method remoteLong = (Method) remote.call(0L);
        Method remoteString = (Method) remote.call("method");
        Method packageMethod = (Method) packageProxy.hidden(0);
        LocalTask local = new LocalTask();
        System.gc();
        Object first = remoteLong.invoke(local, Short.valueOf((short) 7));
        Object second = remoteString.invoke(local, "text");
        Object third = remoteLong.invoke(remote, 8L);
        System.out.println("direct:" + first + ":" + second + ":" + third);
        System.out.println("transfer:" + invoke.invoke(null, archiveLong, remote, new Object[] {9L}) + ":"
                + invoke.invoke(null, archiveObject, remote, new Object[] {local}));
        System.out.println("errors:" + invoke.invoke(null, archiveLong, remote, new Object[] {-1L}) + ":"
                + invoke.invoke(null, archiveLong, remote, new Object[] {"wrong"}) + ":"
                + invoke.invoke(null, archiveLong, local, new Object[0]) + ":"
                + invoke.invoke(null, archiveLong, "wrong", new Object[] {7L}) + ":"
                + invoke.invoke(null, archiveLong, null, new Object[] {9L}));
        Object access = invoke.invoke(null, packageMethod, packageProxy, new Object[] {10});
        packageMethod.setAccessible(true);
        System.out.println("access:" + access + ":"
                + invoke.invoke(null, packageMethod, packageProxy, new Object[] {11}));
    }
}
