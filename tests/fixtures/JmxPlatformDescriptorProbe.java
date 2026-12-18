import java.lang.management.*;
import java.util.*;
import javax.management.*;
import javax.management.openmbean.*;

public class JmxPlatformDescriptorProbe {
    public static void main(String[] args) throws Exception {
        MBeanServer server = ManagementFactory.getPlatformMBeanServer();
        for (String kind : new String[]{"ClassLoading","Memory","Compilation","Runtime","Threading","OperatingSystem"}) {
            MBeanInfo info = server.getMBeanInfo(new ObjectName("java.lang:type=" + kind));
            Descriptor d = info.getDescriptor();
            String api = (String)d.getFieldValue("interfaceClassName");
            // HotSpot can expose vendor and OS-specific extensions.
            if (kind.equals("Threading")) api = "thread=" + api.endsWith("ThreadMXBean");
            if (kind.equals("OperatingSystem")) api = "os=" + api.endsWith("OperatingSystemMXBean");
            System.out.println(kind + "/" + d.getFieldValue("immutableInfo") + "/" + d.getFieldValue("mxbean") + "/" +
                    api);
            List<String> fields = new ArrayList<>();
            for (MBeanAttributeInfo attr : info.getAttributes()) {
                String name = attr.getName();
                if (name.equals("LoadedClassCount") || name.equals("Verbose") || name.equals("HeapMemoryUsage") ||
                        name.equals("InputArguments") || name.equals("SystemProperties") || name.equals("AllThreadIds")) {
                    Descriptor a = attr.getDescriptor();
                    OpenType<?> type = (OpenType<?>)a.getFieldValue("openType");
                    fields.add(name + "/" + a.getFieldValue("originalType") + "/" + type.getTypeName() + "/" + attr.getClass().getName());
                }
            }
            Collections.sort(fields);
            for (String field : fields) System.out.println(field);
        }
    }
}
