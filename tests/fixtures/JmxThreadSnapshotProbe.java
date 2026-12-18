import java.lang.management.*;
import java.util.*;
import javax.management.*;
import javax.management.openmbean.*;

public class JmxThreadSnapshotProbe {
    public static void main(String[] args) throws Exception {
        MBeanServer server = ManagementFactory.getPlatformMBeanServer();
        ObjectName threads = new ObjectName("java.lang:type=Threading");
        long id = Thread.currentThread().getId();
        List<String> signatures = new ArrayList<>();
        for (MBeanOperationInfo op : server.getMBeanInfo(threads).getOperations()) {
            if (op.getName().equals("getThreadInfo") || op.getName().equals("dumpAllThreads")) {
                String params = "";
                for (MBeanParameterInfo param : op.getSignature()) params += param.getType() + ",";
                signatures.add(op.getName() + "/" + params + "/" + op.getReturnType());
            }
        }
        Collections.sort(signatures);
        System.out.println(signatures);
        CompositeData value = (CompositeData)server.invoke(threads, "getThreadInfo",
                new Object[]{id, 3}, new String[]{"long","int"});
        CompositeType schema = value.getCompositeType();
        System.out.println(schema.getTypeName() + "/" + schema.keySet().size());
        for (String name : new String[]{"stackTrace","lockedMonitors","lockedSynchronizers"}) {
            CompositeType element = (CompositeType)((ArrayType<?>)schema.getType(name)).getElementOpenType();
            System.out.println(element.getTypeName() + "/" + element.keySet().size());
        }
        ThreadInfo one = ThreadInfo.from(value);
        System.out.println((one.getThreadId() == id) + "/" + (one.getStackTrace().length > 0));
        ThreadMXBean proxy = ManagementFactory.getPlatformMXBean(server, ThreadMXBean.class);
        System.out.println(proxy.getThreadInfo(id).getThreadName().equals(Thread.currentThread().getName()));
        System.out.println(proxy.getThreadInfo(Long.MAX_VALUE) == null);
        ThreadInfo[] batch = proxy.getThreadInfo(new long[]{id, Long.MAX_VALUE}, 0);
        System.out.println(batch.length + "/" + batch[0].getStackTrace().length + "/" + (batch[1] == null));
        synchronized (threads) {
            ThreadInfo t = proxy.getThreadInfo(new long[]{id}, true, true)[0];
            boolean held = false;
            for (MonitorInfo monitor : t.getLockedMonitors()) {
                held |= monitor.getClassName().equals(ObjectName.class.getName()) && monitor.getLockedStackFrame() != null;
            }
            System.out.println(held);
        }
        boolean found = false;
        for (ThreadInfo thread : proxy.dumpAllThreads(false, false)) found |= thread.getThreadId() == id;
        System.out.println(found);
    }
}
