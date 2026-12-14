import java.lang.reflect.Proxy;
import java.util.Arrays;

@SuppressWarnings("deprecation")
public class ProxyFactoryScopeProbe {
    interface First {}
    interface Second {}
    interface Third { int add(int value); }

    static void describe(Class<?> proxy) {
        System.out.println(Proxy.isProxyClass(proxy) + " " + Arrays.toString(proxy.getInterfaces()));
    }

    public static void main(String[] args) {
        ClassLoader loader = ProxyFactoryScopeProbe.class.getClassLoader();
        describe(Proxy.getProxyClass(loader, First.class));
        describe(Proxy.getProxyClass(loader, Second.class, First.class));
        describe(Proxy.getProxyClass(loader));
        try {
            Proxy.getProxyClass(loader, First.class, First.class);
            throw new AssertionError("duplicate interface accepted");
        } catch (IllegalArgumentException expected) {}
        try {
            Proxy.getProxyClass(loader, String.class);
            throw new AssertionError("non-interface accepted");
        } catch (IllegalArgumentException expected) {}
    }

    public static class Mixed {
        public static void main(String[] args) {
            ProxyFactoryScopeProbe.main(args);
            ClassLoader loader = ProxyFactoryScopeProbe.class.getClassLoader();
            Class<?>[] interfaces = {First.class};
            Class<?> first = Proxy.getProxyClass(loader, interfaces);
            System.out.println(first == Proxy.getProxyClass(loader, First.class));
            interfaces[0] = args.length == 0 ? Third.class : Second.class;
            Class<?> third = Proxy.getProxyClass(loader, interfaces);
            describe(third);
            java.lang.reflect.InvocationHandler handler = (proxy, method, values) -> {
                System.out.println(method.getDeclaringClass().getName() + "." + method.getName());
                return values == null ? null : (Integer) values[0] + 2;
            };
            Object instance = Proxy.newProxyInstance(loader, interfaces, handler);
            System.out.println(third == instance.getClass());
            System.out.println(Proxy.getInvocationHandler(instance) == handler);
            System.out.println(((Third) instance).add(5));
            interfaces[0] = Runnable.class;
            Runnable task = (Runnable) Proxy.newProxyInstance(loader, interfaces, handler);
            task.run();
            System.out.println(task.getClass() == Proxy.getProxyClass(loader, interfaces));
            System.out.println(((Third) instance).add(9));
        }
    }
}
