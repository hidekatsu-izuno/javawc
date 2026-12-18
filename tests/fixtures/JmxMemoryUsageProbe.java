import java.lang.management.ManagementFactory;
import java.lang.management.MemoryUsage;
import javax.management.MBeanAttributeInfo;
import javax.management.MBeanServer;
import javax.management.ObjectName;
import javax.management.openmbean.CompositeData;
import javax.management.openmbean.CompositeType;
import javax.management.openmbean.SimpleType;

public class JmxMemoryUsageProbe {
    public static void main(String[] args) throws Exception {
        MBeanServer server = ManagementFactory.getPlatformMBeanServer();
        ObjectName name = new ObjectName("java.lang:type=Memory");
        String[] keys = {"HeapMemoryUsage", "NonHeapMemoryUsage"};
        for (String key : keys) {
            for (MBeanAttributeInfo attr : server.getMBeanInfo(name).getAttributes()) {
                if (key.equals(attr.getName())) {
                    System.out.println(key + "/" + attr.getType() + "/" + attr.isReadable() + "/" + attr.isWritable());
                }
            }
            CompositeData data = (CompositeData) server.getAttribute(name, key);
            CompositeType type = data.getCompositeType();
            System.out.println(type.getTypeName() + "/" + type.keySet().size());
            MemoryUsage usage = MemoryUsage.from(data);
            long[] values = {usage.getInit(), usage.getUsed(), usage.getCommitted(), usage.getMax()};
            String[] fields = {"init", "used", "committed", "max"};
            for (int i = 0; i < fields.length; i++) {
                System.out.println(SimpleType.LONG.equals(type.getType(fields[i])) && data.get(fields[i]).equals(values[i]));
            }
        }
        System.out.println(server.getAttributes(name, keys).size());
    }
}
