import javax.management.MBeanServer;
import javax.management.MBeanServerFactory;
import javax.management.ObjectName;
import javax.management.monitor.CounterMonitor;
import javax.management.monitor.Monitor;

@SuppressWarnings("deprecation")
public class JmxMonitorFieldsProbe extends CounterMonitor {
    private void state() {
        System.out.println(elementCount + "/" + alreadyNotifieds.length + "/" + alreadyNotified);
    }

    private void exercise() throws Exception {
        System.out.println(dbgTag);
        for (String name : new String[]{"capacityIncrement", "RESET_FLAGS_ALREADY_NOTIFIED",
                "OBSERVED_OBJECT_ERROR_NOTIFIED", "OBSERVED_ATTRIBUTE_ERROR_NOTIFIED",
                "OBSERVED_ATTRIBUTE_TYPE_ERROR_NOTIFIED", "RUNTIME_ERROR_NOTIFIED"}) {
            System.out.println(Monitor.class.getDeclaredField(name).getInt(null));
        }
        ObjectName a = new ObjectName("test:type=A");
        ObjectName b = new ObjectName("test:type=B");
        state();
        addObservedObject(a);
        state();
        int[] one = alreadyNotifieds;
        addObservedObject(a);
        removeObservedObject(b);
        System.out.println(one == alreadyNotifieds);
        addObservedObject(b);
        state();
        removeObservedObject(a);
        state();
        removeObservedObject(b);
        state();
        System.out.println(server == null);
        MBeanServer registry = MBeanServerFactory.newMBeanServer();
        preRegister(registry, a);
        System.out.println(server == registry);
        postDeregister();
        System.out.println(server == registry);
    }

    public static void main(String[] args) throws Exception {
        new JmxMonitorFieldsProbe().exercise();
    }
}
