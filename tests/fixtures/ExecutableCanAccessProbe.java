package executableaccess;

import java.io.InputStream;
import java.lang.reflect.AccessibleObject;
import java.lang.reflect.Constructor;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;

public final class ExecutableCanAccessProbe {
    public static class Target {
        public Target() {}
        protected Target(int value) {}
        private Target(String value) {}

        public void instance() {}
        public static void general() {}
        protected void inherited() {}
        protected static void shared() {}
        void local() {}
        private void secret() {}
    }

    public interface Access {
        String check(AccessibleObject member, Object receiver);
        String invalidReceiver(AccessibleObject member, Object receiver);
        Method linkedMethod() throws Exception;
        Constructor<?> linkedConstructor() throws Exception;
        Method ownPrivateMethod() throws Exception;
        Constructor<?> ownConstructor(boolean empty) throws Exception;
    }

    public interface Action {
        int apply(int value);
    }

    private static final class Loader extends ClassLoader {
        Class<?> define(byte[] bytes) {
            return defineClass(null, bytes, 0, bytes.length);
        }
    }

    private static String check(AccessibleObject member, Object receiver) {
        try {
            return Boolean.toString(member.canAccess(receiver));
        } catch (IllegalArgumentException failure) {
            return "argument";
        }
    }

    public static void main(String[] args) throws Exception {
        Loader loader = new Loader();
        Class<?> remote;
        try (InputStream input = ExecutableCanAccessProbe.class.getResourceAsStream("/executable-access.bin")) {
            remote = loader.define(input.readAllBytes());
        }
        Access access = (Access) remote.getConstructor().newInstance();
        Target target = new Target();
        Method instance = Target.class.getMethod("instance");
        Method general = Target.class.getMethod("general");
        Method inherited = Target.class.getDeclaredMethod("inherited");
        Method shared = Target.class.getDeclaredMethod("shared");
        Method local = Target.class.getDeclaredMethod("local");
        Method secret = Target.class.getDeclaredMethod("secret");
        Constructor<Target> publicCtor = Target.class.getConstructor();
        Constructor<Target> protectedCtor = Target.class.getDeclaredConstructor(int.class);
        Constructor<Target> privateCtor = Target.class.getDeclaredConstructor(String.class);
        System.out.println("receiver:" + access.check(instance, target) + ":"
                + access.check(instance, null) + ":" + access.check(instance, new Object())
                + ":" + access.check(general, null) + ":" + access.check(general, target));
        System.out.println("caller:" + access.check(local, target) + ":" + access.check(secret, target)
                + ":" + check(secret, target) + ":" + access.check(inherited, access)
                + ":" + access.check(inherited, target) + ":" + access.check(shared, null));
        System.out.println("constructors:" + access.check(publicCtor, null) + ":"
                + access.check(publicCtor, target) + ":" + access.check(protectedCtor, null)
                + ":" + access.check(privateCtor, null) + ":" + check(privateCtor, null));
        for (String message : new String[] {access.invalidReceiver(instance, null),
                access.invalidReceiver(instance, new Object()), access.invalidReceiver(general, target),
                access.invalidReceiver(publicCtor, target)}) {
            System.out.println("invalid " + message);
        }

        secret.setAccessible(true);
        privateCtor.setAccessible(true);
        System.out.println("override:" + access.check(secret, target) + ":" + access.check(secret, null)
                + ":" + access.check(Target.class.getDeclaredMethod("secret"), target)
                + ":" + access.check(privateCtor, null) + ":" + access.check(privateCtor, target));

        System.out.println("received-linked:" + check(access.linkedMethod(), target) + ":"
                + check(access.linkedConstructor(), null));
        System.out.println("received-defined:" + check(access.ownPrivateMethod(), access)
                + ":" + access.check(access.ownPrivateMethod(), access) + ":"
                + check(access.ownConstructor(true), null) + ":"
                + check(access.ownConstructor(false), null));
        Method canAccess = AccessibleObject.class.getMethod("canAccess", Object.class);
        Method freshSecret = Target.class.getDeclaredMethod("secret");
        System.out.println("indirect:" + canAccess.invoke(freshSecret, target)
                + ":" + canAccess.invoke(access.ownPrivateMethod(), access)
                + ":" + canAccess.invoke(access.linkedConstructor(), new Object[] {null}));
        InvocationHandler handler = (proxy, method, arguments) -> arguments[0];
        Object proxy = Proxy.newProxyInstance(loader, new Class<?>[] {Action.class}, handler);
        Object other = Proxy.newProxyInstance(Action.class.getClassLoader(),
                new Class<?>[] {Action.class}, handler);
        Method apply = proxy.getClass().getDeclaredMethod("apply", int.class);
        Constructor<?> proxyCtor = proxy.getClass().getConstructor(InvocationHandler.class);
        System.out.println("proxy:" + check(apply, proxy) + ":" + check(apply, other)
                + ":" + access.check(apply, proxy) + ":" + check(proxyCtor, null)
                + ":" + access.check(proxyCtor, proxy));
    }
}
