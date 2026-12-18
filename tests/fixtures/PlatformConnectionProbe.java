import java.lang.management.*;
import java.lang.reflect.Proxy;
import java.util.*;
import javax.management.*;

public class PlatformConnectionProbe {
    interface Other extends PlatformManagedObject {}

    static void result(List<?> beans) {
        System.out.print(beans.isEmpty() + "/");
        try {
            beans.clear();
            System.out.println("clear");
        } catch (UnsupportedOperationException ex) {
            System.out.println("fixed");
        }
    }

    static void reject(MBeanServerConnection server, Class<? extends PlatformManagedObject> type, boolean many) throws Exception {
        try {
            if (many) ManagementFactory.getPlatformMXBeans(server, type);
            else ManagementFactory.getPlatformMXBean(server, type);
            System.out.println("accepted");
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName() + "/" + (e.getCause() == null ? e.getMessage() : e.getCause().getClass().getName()));
        }
    }

    public static void main(String[] args) throws Exception {
        MBeanServerConnection server = ManagementFactory.getPlatformMBeanServer();
        RuntimeMXBean runtime = ManagementFactory.getPlatformMXBean(server, RuntimeMXBean.class);
        System.out.println(Proxy.isProxyClass(runtime.getClass()) + "/" + runtime.getName().equals(ManagementFactory.getRuntimeMXBean().getName()));
        result(ManagementFactory.getPlatformMXBeans(server, ClassLoadingMXBean.class));
        List<MemoryPoolMXBean> pools = ManagementFactory.getPlatformMXBeans(server, MemoryPoolMXBean.class);
        Set<String> names = new HashSet<>();
        for (MemoryPoolMXBean pool : pools) names.add(pool.getName());
        System.out.println(names.size() == ManagementFactory.getMemoryPoolMXBeans().size());
        result(pools);
        List<MemoryManagerMXBean> managers = ManagementFactory.getPlatformMXBeans(server, MemoryManagerMXBean.class);
        System.out.println(managers.size() == ManagementFactory.getMemoryManagerMXBeans().size());
        result(managers);
        List<GarbageCollectorMXBean> collectors = ManagementFactory.getPlatformMXBeans(server, GarbageCollectorMXBean.class);
        System.out.println(collectors.size() == ManagementFactory.getGarbageCollectorMXBeans().size());
        result(collectors);
        reject(server, MemoryPoolMXBean.class, false);
        reject(server, Other.class, false);
        reject(server, Other.class, true);
        MBeanServer empty = MBeanServerFactory.newMBeanServer();
        result(ManagementFactory.getPlatformMXBeans(empty, MemoryPoolMXBean.class));
        reject(empty, RuntimeMXBean.class, false);
        reject(empty, RuntimeMXBean.class, true);
    }
}
