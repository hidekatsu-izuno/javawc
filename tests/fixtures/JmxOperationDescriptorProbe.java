import java.lang.management.*;
import java.util.*;
import javax.management.*;
import javax.management.openmbean.*;

public class JmxOperationDescriptorProbe {
    static String type(MBeanFeatureInfo feature) {
        Descriptor descriptor = feature.getDescriptor();
        OpenType<?> open = (OpenType<?>)descriptor.getFieldValue("openType");
        return feature.getName() + "/" + feature.getDescription() + "/" + feature.getClass().getSimpleName()
                + "/" + descriptor.getFieldValue("originalType") + "/" + open.getTypeName();
    }
    public static void main(String[] args) throws Exception {
        MBeanServer server = ManagementFactory.getPlatformMBeanServer();
        List<String> operations = new ArrayList<>();
        for (String name : new String[]{"java.lang:type=Memory", "java.lang:type=Threading", "java.util.logging:type=Logging"}) {
            for (MBeanOperationInfo op : server.getMBeanInfo(new ObjectName(name)).getOperations()) {
                if (op.getName().equals("getThreadAllocatedBytes")) continue;
                // HotSpot also exposes bulk counters through com.sun.management.ThreadMXBean.
                if ((op.getName().equals("getThreadCpuTime") || op.getName().equals("getThreadUserTime"))
                        && op.getReturnType().equals("[J")) continue;
                String description = type(op);
                for (MBeanParameterInfo p : op.getSignature()) description += " " + type(p);
                operations.add(description);
            }
        }
        Collections.sort(operations);
        for (String operation : operations) System.out.println(operation);
    }
}
