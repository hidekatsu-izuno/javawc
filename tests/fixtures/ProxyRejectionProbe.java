import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Proxy;

public class ProxyRejectionProbe {
    public interface Example {}
    static final InvocationHandler HANDLER = (proxy, method, args) -> null;
    static void check(Class<?>... interfaces) {
        checkWith(ProxyRejectionProbe.class.getClassLoader(), interfaces);
    }
    @SuppressWarnings("deprecation")
    static void checkWith(ClassLoader loader, Class<?>... interfaces) {
        for (int i=0; i<2; i++) {
            try {
                if (i==0) Proxy.getProxyClass(loader, interfaces);
                else Proxy.newProxyInstance(loader, interfaces, HANDLER);
                throw new AssertionError("invalid proxy accepted");
            } catch (IllegalArgumentException ex) {
                String message = ex.getMessage();
                // Java 8 includes the process-specific loader identity.
                String prefix = "int is not visible from class loader: ";
                if (message != null && message.startsWith(prefix)
                        && message.endsWith(loader.toString())) {
                    message = prefix + "<application loader>";
                }
                System.out.println(message);
            }
        }
    }
    public static void main(String[] args) {
        Class<?>[] tooMany = new Class<?>[65536];
        check(tooMany);
        java.util.Arrays.fill(tooMany, Runnable.class);
        check(tooMany);
        checkWith(null, Example.class);
        check(String.class);
        check(int.class);
        check(String[].class);
        check(Example.class, Example.class);
        check(Runnable.class, Example.class, Runnable.class);
    }
}
