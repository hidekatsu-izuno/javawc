import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Proxy;

@SuppressWarnings("deprecation")
public class ProxyNullArgumentsProbe {
    static final ClassLoader LOADER = ProxyNullArgumentsProbe.class.getClassLoader();
    static final InvocationHandler HANDLER = (p, m, a) -> null;

    static void check(Runnable operation) {
        try {
            operation.run();
            throw new AssertionError("null accepted");
        } catch (NullPointerException ex) {
            System.out.println(ex.getMessage());
        }
    }

    public static void main(String[] args) {
        check(() -> Proxy.isProxyClass(null));
        check(() -> Proxy.getInvocationHandler(null));
        check(() -> Proxy.getProxyClass(LOADER, (Class<?>[]) null));
        check(() -> Proxy.newProxyInstance(LOADER, null, HANDLER));
        check(() -> Proxy.newProxyInstance(LOADER, null, null));
        check(() -> Proxy.newProxyInstance(LOADER, new Class<?>[0], null));
        check(() -> Proxy.getProxyClass(LOADER, new Class<?>[]{null}));
        check(() -> Proxy.newProxyInstance(LOADER, new Class<?>[]{null}, HANDLER));
        check(() -> Proxy.getProxyClass(LOADER, Runnable.class, null));
        check(() -> Proxy.newProxyInstance(LOADER, new Class<?>[]{Runnable.class, null}, HANDLER));
    }
}
