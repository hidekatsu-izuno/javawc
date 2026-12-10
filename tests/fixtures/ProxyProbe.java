import java.io.*;
import java.lang.reflect.*;

public final class ProxyProbe {
    public interface Echo {
        long mix(int i, long l, boolean b, char c, double d, String s);
        default String defaults() { return "original"; }
        void ping();
        void declared() throws IOException;
        void undeclared();
        String wrongReference();
        long wrongPrimitive();
        boolean nullPrimitive();
    }

    public static final class Manual extends Proxy {
        Manual(InvocationHandler handler) { super(handler); }
    }

    static class Handler implements InvocationHandler {
        Method firstMix;
        IOException error = new IOException("forwarded");
        public Object invoke(Object proxy, Method method, Object[] args) throws Throwable {
            switch (method.getName()) {
            case "mix":
                System.out.println((method.getDeclaringClass() == Echo.class) + ":" +
                    (method.getReturnType() == long.class) + ":" +
                    args[0].getClass().getSimpleName() + ":" + args[1].getClass().getSimpleName() + ":" +
                    args[2].getClass().getSimpleName() + ":" + args[3].getClass().getSimpleName() + ":" +
                    args[4].getClass().getSimpleName() + ":" + args[5].getClass().getSimpleName() + ":" +
                    (firstMix == null || method == firstMix));
                firstMix = method;
                return ((Integer) args[0]).longValue() + (Long) args[1] +
                    ((Boolean) args[2] ? 1 : 0) + (Character) args[3] +
                    ((Double) args[4]).longValue() + ((String) args[5]).length();
            case "defaults":
                return method.isDefault() + ":" + (args == null);
            case "ping":
                System.out.println("ping " + (args == null));
                return "discard";
            case "declared":
            case "undeclared":
                throw error;
            case "wrongReference":
            case "wrongPrimitive":
                return Integer.valueOf(1);
            case "nullPrimitive":
                return null;
            case "equals":
                return method.getDeclaringClass() == Object.class && args[0] == proxy;
            case "hashCode":
                return method.getDeclaringClass() == Object.class && args == null ? 81 : 0;
            case "toString":
                return method.getDeclaringClass() == Object.class && args == null ? "wrapped" : "wrong";
            default:
                throw new AssertionError(method.getName());
            }
        }
    }

    public static void main(String[] args) throws IOException {
        ClassLoader loader = Echo.class.getClassLoader();
        Handler handler = new Handler();
        Echo proxy = (Echo) Proxy.newProxyInstance(loader, new Class<?>[] {Echo.class}, handler);
        Echo second = (Echo) Proxy.newProxyInstance(loader, new Class<?>[] {Echo.class}, handler);
        Class<?> type = proxy.getClass();
        System.out.println("type " + (type == second.getClass()) + ":" + (type.getSuperclass() == Proxy.class) +
            ":" + (type.getInterfaces().length == 1 && type.getInterfaces()[0] == Echo.class) +
            ":" + (type.getClassLoader() == loader) + ":" + (type == Proxy.getProxyClass(loader, Echo.class)) +
            ":" + (Proxy.getInvocationHandler(proxy) == handler) + ":" + Proxy.isProxyClass(type) +
            ":" + Proxy.isProxyClass(Manual.class) + ":" + Proxy.isProxyClass(Proxy.class));
        System.out.println(proxy.mix(2, 3, true, 'a', 5.5, "hello"));
        System.out.println(proxy.mix(2, 3, true, 'b', 5.5, "hello"));
        System.out.println(proxy.defaults());
        proxy.ping();
        try { proxy.declared(); } catch (IOException e) { System.out.println("declared " + (e == handler.error)); }
        try { proxy.undeclared(); } catch (UndeclaredThrowableException e) {
            System.out.println("undeclared " + (e.getUndeclaredThrowable() == handler.error) + ":" +
                (e.getCause() == handler.error));
        }
        try { proxy.wrongReference(); } catch (ClassCastException e) { System.out.println("reference cast"); }
        try { proxy.wrongPrimitive(); } catch (ClassCastException e) { System.out.println("primitive cast"); }
        try { proxy.nullPrimitive(); } catch (NullPointerException e) { System.out.println("primitive null"); }
        System.out.println(proxy.equals(proxy) + ":" + proxy.equals(second) + ":" + proxy.hashCode() + ":" + proxy);
        Object empty = Proxy.newProxyInstance(loader, new Class<?>[0], handler);
        System.out.println(empty.getClass().getInterfaces().length + ":" + Proxy.isProxyClass(empty.getClass()) + ":" + empty);
        try { Proxy.getInvocationHandler(new Manual(handler)); } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
        try { Proxy.newProxyInstance(null, new Class<?>[] {Echo.class}, handler); } catch (IllegalArgumentException e) {
            System.out.println("bad loader");
        }
        try { Proxy.newProxyInstance(loader, new Class<?>[] {null}, handler); } catch (NullPointerException e) {
            System.out.println("null interface");
        }
    }
}
