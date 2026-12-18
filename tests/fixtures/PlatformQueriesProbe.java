import java.io.IOException;
import java.lang.management.*;
import java.lang.reflect.*;
import java.util.*;
import javax.management.*;

public class PlatformQueriesProbe implements InvocationHandler {
    private final List<String> calls = new ArrayList<>();
    private boolean fail;

    public Object invoke(Object proxy, Method method, Object[] args) throws Exception {
        String name = method.getName();
        if (fail) throw new IOException("disconnected");
        if (name.equals("queryNames")) {
            ObjectName pattern = (ObjectName)args[0];
            calls.add("query " + pattern.toString());
            Set<ObjectName> names = new HashSet<>();
            names.add(new ObjectName("java.lang:type=MemoryManager,name=First"));
            return names;
        }
        if (name.equals("isInstanceOf")) {
            calls.add("check " + args[0] + " " + args[1]);
            return !args[1].equals("javax.management.NotificationEmitter");
        }
        throw new AssertionError(name);
    }

    public static void main(String[] args) throws Exception {
        PlatformQueriesProbe probe = new PlatformQueriesProbe();
        MBeanServerConnection connection = (MBeanServerConnection)Proxy.newProxyInstance(
                PlatformQueriesProbe.class.getClassLoader(), new Class<?>[]{MBeanServerConnection.class}, probe);
        ManagementFactory.getPlatformMXBean(connection, RuntimeMXBean.class);
        ManagementFactory.getPlatformMXBeans(connection, ClassLoadingMXBean.class);
        ManagementFactory.getPlatformMXBeans(connection, MemoryManagerMXBean.class);
        ManagementFactory.getPlatformMXBeans(connection, MemoryPoolMXBean.class);
        ManagementFactory.getPlatformMXBeans(connection, GarbageCollectorMXBean.class);
        Collections.sort(probe.calls);
        for (String call : probe.calls) System.out.println(call);
        probe.fail = true;
        try {
            ManagementFactory.getPlatformMXBeans(connection, MemoryPoolMXBean.class);
        } catch (IOException expected) {
            System.out.println(expected.getMessage());
        }
    }
}
