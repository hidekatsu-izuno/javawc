import java.lang.management.*;
import javax.management.*;

public class JmxPoolThresholdProbe {
    static void access(MBeanServer server, ObjectName name, Object value) {
        try {
            if (value == null) server.getAttribute(name, "CollectionUsageThreshold");
            else server.setAttribute(name, new Attribute("CollectionUsageThreshold", value));
            System.out.println("success");
        } catch (Exception e) {
            System.out.println(e.getClass().getName() + "/" + (e.getCause() == null ? "-" : e.getCause().getClass().getName()));
        }
    }

    public static void main(String[] args) throws Exception {
        MBeanServer server = ManagementFactory.getPlatformMBeanServer();
        for (MemoryPoolMXBean pool : ManagementFactory.getMemoryPoolMXBeans()) {
            if (pool.isCollectionUsageThresholdSupported()) continue;
            ObjectName name = pool.getObjectName();
            for (MBeanAttributeInfo attr : server.getMBeanInfo(name).getAttributes()) {
                if (attr.getName().equals("CollectionUsageThreshold"))
                    System.out.println(attr.getType() + "/" + attr.isReadable() + "/" + attr.isWritable());
            }
            access(server, name, null);
            access(server, name, 1L);
            access(server, name, "1");
            break;
        }
    }
}
