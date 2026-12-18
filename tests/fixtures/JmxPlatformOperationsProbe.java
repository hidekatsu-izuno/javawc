import java.lang.management.*;
import javax.management.*;

public class JmxPlatformOperationsProbe {
    static void invoke(MBeanServer server, ObjectName bean, String method, Object[] params, String[] signature) {
        try {
            Object value = server.invoke(bean, method, params, signature);
            System.out.println(method + "/" + (value == null ? "null" : value.getClass().getName()));
        } catch (Exception e) {
            System.out.println(method + "/" + e.getClass().getName() + "/" +
                    (e.getCause() == null ? "null" : e.getCause().getClass().getName()));
        }
    }

    public static void main(String[] args) throws Exception {
        MBeanServer server = ManagementFactory.getPlatformMBeanServer();
        ObjectName thread = new ObjectName("java.lang:type=Threading");
        ObjectName memory = new ObjectName("java.lang:type=Memory");
        ObjectName pool = ManagementFactory.getMemoryPoolMXBeans().get(0).getObjectName();
        for (ObjectName bean : new ObjectName[]{thread, memory, pool}) {
            java.util.List<String> signatures = new java.util.ArrayList<>();
            for (MBeanOperationInfo op : server.getMBeanInfo(bean).getOperations()) {
                // com.sun.management.ThreadMXBean adds allocation counters to HotSpot.
                if (op.getName().equals("getThreadAllocatedBytes")) continue;
                if (op.getName().equals("getThreadInfo") || op.getName().equals("dumpAllThreads")) continue;
                if (op.getSignature().length == 0 ||
                        (op.getSignature().length == 1 && op.getSignature()[0].getType().equals("long"))) {
                    signatures.add(op.getName() + "/" + op.getSignature().length + "/" + op.getReturnType() + "/" + op.getImpact());
                }
            }
            java.util.Collections.sort(signatures);
            System.out.println(signatures);
        }
        invoke(server, thread, "findMonitorDeadlockedThreads", null, null);
        invoke(server, thread, "findDeadlockedThreads", new Object[0], new String[0]);
        invoke(server, thread, "resetPeakThreadCount", null, null);
        invoke(server, pool, "resetPeakUsage", null, null);
        long id = Thread.currentThread().getId();
        invoke(server, thread, "getThreadCpuTime", new Object[]{id}, new String[]{"long"});
        invoke(server, thread, "getThreadUserTime", new Object[]{id}, new String[]{"long"});
        invoke(server, thread, "getThreadCpuTime", new Object[]{id}, new String[]{"java.lang.Long"});
        invoke(server, thread, "getThreadCpuTime", new Object[]{0L}, new String[]{"long"});
        invoke(server, thread, "unknown", null, null);
        ThreadMXBean proxy = ManagementFactory.getPlatformMXBean(server, ThreadMXBean.class);
        System.out.println(proxy.findDeadlockedThreads() == null);
        System.out.println(proxy.getThreadCpuTime(id) >= 0);
    }
}
