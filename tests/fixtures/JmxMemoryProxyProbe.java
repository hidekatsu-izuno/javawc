import java.lang.management.*;
import java.util.Arrays;
import javax.management.*;

public class JmxMemoryProxyProbe {
    static void describe(NotificationEmitter emitter) throws Exception {
        MBeanNotificationInfo[] info = emitter.getNotificationInfo();
        for (MBeanNotificationInfo item : info) {
            System.out.println(item.getName() + "/" + item.getDescription() + "/" + Arrays.toString(item.getNotifTypes()));
        }
        NotificationListener listener = (event, context) -> {};
        emitter.addNotificationListener(listener, null, "test");
        emitter.removeNotificationListener(listener, null, "test");
        try {
            emitter.removeNotificationListener(listener);
        } catch (ListenerNotFoundException expected) {
            System.out.println("removed");
        }
    }

    public static void main(String[] args) throws Exception {
        MemoryMXBean local = ManagementFactory.getMemoryMXBean();
        MBeanServer server = ManagementFactory.getPlatformMBeanServer();
        MemoryMXBean proxy = ManagementFactory.newPlatformMXBeanProxy(server, "java.lang:type=Memory", MemoryMXBean.class);
        System.out.println(proxy.getHeapMemoryUsage().getUsed() >= 0);
        System.out.println(proxy.getNonHeapMemoryUsage().getUsed() >= 0);
        System.out.println(proxy.isVerbose() == local.isVerbose());
        describe((NotificationEmitter)local);
        describe((NotificationEmitter)proxy);
        describe((NotificationEmitter)ManagementFactory.getGarbageCollectorMXBeans().get(0));
    }
}
