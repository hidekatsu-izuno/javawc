import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.lang.reflect.Proxy;

public class ProxyCacheFieldProbe {
    interface Contract {
        int apply(int input);
        void zeta();
        void alpha();
        void beta();
        void alpha(int n);
        void gamma();
    }

    interface First {
        int call();
    }

    interface StaticOnly {
        static void helper() {}
    }

    interface Second {
        int call();
        int other();
    }

    static Method received;

    interface Parent {
        void read() throws java.io.IOException;
        void read(int n);
        static void helper() {}
    }

    interface Child extends Parent {}

    interface Narrow {
        void read() throws java.io.FileNotFoundException;
    }

    static void checkInherited() throws Exception {
        InvocationHandlerForRead handler = new InvocationHandlerForRead();
        ClassLoader loader = Child.class.getClassLoader();
        Child both = (Child) Proxy.newProxyInstance(loader,
                new Class<?>[]{Child.class, Narrow.class}, handler);
        Child single = (Child) Proxy.newProxyInstance(loader, new Class<?>[]{Child.class}, handler);
        try {
            both.read();
            throw new AssertionError();
        } catch (java.lang.reflect.UndeclaredThrowableException e) {
            System.out.println("narrow " + (e.getCause() == handler.failure)
                    + " " + (received.getDeclaringClass() == Parent.class));
        }
        try {
            single.read();
            throw new AssertionError();
        } catch (java.io.IOException e) {
            System.out.println("single " + (e == handler.failure));
        }
        try {
            single.read(1);
            throw new AssertionError();
        } catch (java.lang.reflect.UndeclaredThrowableException e) {
            System.out.println("overload " + (e.getCause() == handler.failure));
        }
        System.out.println("inherited fields " + single.getClass().getDeclaredFields().length);
    }

    static class InvocationHandlerForRead implements java.lang.reflect.InvocationHandler {
        final java.io.IOException failure = new java.io.IOException();
        public Object invoke(Object proxy, Method method, Object[] args) throws Throwable {
            received = method;
            throw failure;
        }
    }

    static void checkOrder() throws Exception {
        Object proxy = Proxy.newProxyInstance(First.class.getClassLoader(),
                new Class<?>[]{First.class, StaticOnly.class, Second.class}, (p, m, a) -> { received = m; return 42; });
        Class<?> type = proxy.getClass();
        Field call = type.getDeclaredField("m3");
        Field next = type.getDeclaredField("m4");
        next.setAccessible(true);
        boolean hasStatic = ((Method) next.get(null)).getName().equals("helper");
        Field other = hasStatic ? type.getDeclaredField("m5") : next;
        call.setAccessible(true);
        other.setAccessible(true);
        System.out.println("static " + hasStatic);
        ((Second) proxy).call();
        System.out.println("duplicate " + type.getDeclaredFields().length + " "
                + (received.getDeclaringClass() == First.class) + " " + (call.get(null) == received));
        ((Second) proxy).other();
        System.out.println("other " + (other.get(null) == received));
    }

    public static void main(String[] args) throws Exception {
        Contract proxy = (Contract) Proxy.newProxyInstance(Contract.class.getClassLoader(),
                new Class<?>[]{Contract.class}, (p, m, a) -> { received = m; return 42; });
        Class<?> type = proxy.getClass();
        Method[] methods = Contract.class.getMethods();
        String[] defaults = {"hashCode", "equals", "toString"};
        System.out.println(type.getDeclaredFields().length + " " + type.getFields().length);
        for (int i = 0; i < methods.length + 3; i++) {
            Field field = type.getDeclaredField("m" + i);
            field.setAccessible(true);
            Method method = (Method) field.get(null);
            // OpenJDK's method order can vary even with the same release and class file.
            boolean matches = i < 3 ? method.getName().equals(defaults[i])
                    : method.equals(methods[i - 3]);
            if (args.length > 0)
                System.out.println(field.getName() + "=" + method.getName() + method.getParameterCount());
            System.out.println(field.getName() + " " + field.getType().getName() + " "
                    + Modifier.toString(field.getModifiers()) + " " + matches + " "
                    + (field.getDeclaringClass() == type) + " " + (field.get(proxy) == method)
                    + " " + (field.hashCode() == (type.getName().hashCode() ^ field.getName().hashCode())));
            if (method.getName().equals("apply")) {
                proxy.apply(1);
                if (received != method) throw new AssertionError("different handler method");
            }
        }
        System.out.println("handler " + (received != null));
        checkOrder();
        checkInherited();
    }
}
