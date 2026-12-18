import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;

// Exercise validation without linking a reflective invocation of the
// proxy method or executing a successful default-method adapter.
public class ProxyDefaultErrorsProbe {
    public interface Base {
        default int value() { return 1; }
        void run();
        static int helper() { return 0; }
    }
    public interface Child extends Base {
        default int value() { return 2; }
    }
    public interface Unrelated {
        default int value() { return 3; }
    }
    static void reject(Object target, Method method) throws Throwable {
        try {
            InvocationHandler.invokeDefault(target, method);
            throw new AssertionError("invalid invocation succeeded");
        } catch (IllegalArgumentException ex) {
            System.out.println(ex.getMessage());
        }
    }
    public static void main(String[] args) throws Throwable {
        Object proxy = Proxy.newProxyInstance(Child.class.getClassLoader(),
                new Class<?>[]{Child.class}, (p,m,a) -> { throw new AssertionError(); });
        Method base = Base.class.getMethod("value");
        reject(proxy, base);
        reject(proxy, Unrelated.class.getMethod("value"));
        reject(proxy, Base.class.getMethod("run"));
        reject(proxy, Base.class.getMethod("helper"));
        reject(new Object(), base);
    }
}
