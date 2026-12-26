import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.concurrent.Callable;

// ClassGraph calls a captured Callable through a reflective PrivilegedAction.
// The callback must see the same concrete class as the creating application.
public class ProxyHandlerOriginProbe {
    private final class Handler implements InvocationHandler {
        private final Callable<?> callable;

        Handler(Callable<?> callable) {
            this.callable = callable;
        }

        public Object invoke(Object proxy, Method method, Object[] args) throws Throwable {
            if (this != Proxy.getInvocationHandler(proxy)) throw new AssertionError();
            System.out.println(callable.getClass().getName());
            return callable.call();
        }
    }

    private Object action(Callable<?> callable) throws Exception {
        Class<?> type = Class.forName("java.security.PrivilegedAction");
        Method method = Class.forName("java.security.AccessController").getMethod("doPrivileged", type);
        Handler handler = new Handler(callable);
        Object proxy = Proxy.newProxyInstance(type.getClassLoader(), new Class<?>[]{type}, handler);
        if (handler != Proxy.getInvocationHandler(proxy)) throw new AssertionError();
        System.out.println(handler.callable.getClass().getName());
        return method.invoke(null, proxy);
    }

    public static void main(String[] args) throws Exception {
        Callable<String> action = new Callable<String>() {
            public String call() { return "called"; }
        };
        System.out.println(new ProxyHandlerOriginProbe().action(action));
    }
}
