import java.lang.management.*;
import java.lang.reflect.Proxy;
import javax.management.*;

public class PlatformProxyProbe {
    public interface CustomMXBean { String getName(); }

    static void reject(MBeanServer server, String name, Class<?> type) throws Exception {
        try {
            ManagementFactory.newPlatformMXBeanProxy(server, name, type);
            throw new AssertionError(name);
        } catch (IllegalArgumentException e) {
            Throwable cause = e.getCause();
            System.out.println(cause == null ? e.getMessage() : cause.getClass().getName());
        }
    }

    public static void main(String[] args) throws Exception {
        MBeanServer server = ManagementFactory.getPlatformMBeanServer();
        String name = "java.lang:type=ClassLoading";
        ClassLoadingMXBean proxy = ManagementFactory.newPlatformMXBeanProxy(server, name, ClassLoadingMXBean.class);
        System.out.println(Proxy.isProxyClass(proxy.getClass()));
        System.out.println(proxy.getObjectName().equals(new ObjectName(name)));
        System.out.println(proxy.getLoadedClassCount() > 0);
        System.out.println(proxy.isVerbose() == ManagementFactory.getClassLoadingMXBean().isVerbose());
        System.out.println(((MBeanServerInvocationHandler)Proxy.getInvocationHandler(proxy)).isMXBean());
        reject(server, name, CustomMXBean.class);
        reject(server, name, RuntimeMXBean.class);
        reject(server, "broken", RuntimeMXBean.class);
        reject(server, "test:type=Missing", RuntimeMXBean.class);
    }
}
