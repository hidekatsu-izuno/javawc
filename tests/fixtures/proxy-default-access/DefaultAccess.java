package defaults.fixture;

import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;

public final class DefaultAccess {
    interface PackageInterface {
        default int value() {
            return 41;
        }
    }

    public static Object proxy() {
        return Proxy.newProxyInstance(PackageInterface.class.getClassLoader(),
                new Class<?>[] {PackageInterface.class}, (receiver, method, args) -> -1);
    }

    public static Method method() throws Exception {
        return PackageInterface.class.getMethod("value");
    }

    public static Object call(Object receiver, Method method) throws Throwable {
        return InvocationHandler.invokeDefault(receiver, method);
    }
}
