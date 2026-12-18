import java.lang.management.ManagementFactory;
import javax.management.MBeanServer;
import javax.management.ObjectName;
import javax.management.openmbean.*;

public class JmxSystemPropertiesProbe {
    public static void main(String[] args) throws Exception {
        String key = "javawc.jmx.test";
        System.setProperty(key, "first");
        MBeanServer server = ManagementFactory.getPlatformMBeanServer();
        ObjectName runtime = new ObjectName("java.lang:type=Runtime");
        TabularData first = (TabularData) server.getAttribute(runtime, "SystemProperties");
        TabularType table = first.getTabularType();
        System.out.println(table.getTypeName());
        System.out.println(table.getRowType().getTypeName());
        System.out.println(table.getIndexNames());
        System.setProperty(key, "second");
        TabularData second = (TabularData) server.getAttribute(runtime, "SystemProperties");
        Object[] index = {key};
        System.out.println(first.get(index).get("key") + "/" + first.get(index).get("value"));
        System.out.println(second.get(index).get("value"));
        first.clear();
        System.out.println(second.containsKey(index));
        System.clearProperty(key);
    }
}
