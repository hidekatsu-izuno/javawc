import java.lang.management.*;
import java.util.Arrays;
import javax.management.*;
import javax.management.openmbean.CompositeData;

public class JmxPoolsProbe {
    public static void main(String[] args) throws Exception {
        MBeanServer server = ManagementFactory.getPlatformMBeanServer();
        boolean pools = true, collectors = true;
        for (MemoryPoolMXBean pool : ManagementFactory.getMemoryPoolMXBeans()) {
            ObjectName key = pool.getObjectName();
            pools &= server.isRegistered(key);
            pools &= server.getAttribute(key, "Name").equals(pool.getName());
            pools &= server.getAttribute(key, "Type").equals(pool.getType().name());
            pools &= Arrays.equals((String[])server.getAttribute(key, "MemoryManagerNames"), pool.getMemoryManagerNames());
            pools &= server.getAttribute(key, "Valid").equals(pool.isValid());
            for (String attribute : new String[]{"Usage", "PeakUsage", "CollectionUsage"}) {
                CompositeData data = (CompositeData)server.getAttribute(key, attribute);
                if (data != null) pools &= MemoryUsage.from(data).getUsed() >= 0;
            }
        }
        for (GarbageCollectorMXBean collector : ManagementFactory.getGarbageCollectorMXBeans()) {
            ObjectName key = collector.getObjectName();
            collectors &= server.isRegistered(key);
            collectors &= server.getAttribute(key, "Name").equals(collector.getName());
            collectors &= server.getAttribute(key, "CollectionCount") instanceof Long;
            collectors &= server.getAttribute(key, "CollectionTime") instanceof Long;
            collectors &= Arrays.equals((String[])server.getAttribute(key, "MemoryPoolNames"), collector.getMemoryPoolNames());
        }
        System.out.println(pools + "/" + collectors);
    }
}
