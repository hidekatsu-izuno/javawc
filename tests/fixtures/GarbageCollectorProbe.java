import java.lang.management.GarbageCollectorMXBean;
import java.lang.management.ManagementFactory;
import java.lang.management.MemoryManagerMXBean;
import java.util.List;
import javax.management.ObjectName;

public final class GarbageCollectorProbe {
    private static long total(List<GarbageCollectorMXBean> collectors, boolean time) {
        long value = 0;
        for (GarbageCollectorMXBean collector : collectors) {
            value += Math.max(0, time ? collector.getCollectionTime() : collector.getCollectionCount());
        }
        return value;
    }

    public static void main(String[] ignored) throws Exception {
        List<GarbageCollectorMXBean> collectors = ManagementFactory.getGarbageCollectorMXBeans();
        List<MemoryManagerMXBean> managers = ManagementFactory.getMemoryManagerMXBeans();
        boolean registered = !collectors.isEmpty();
        for (GarbageCollectorMXBean collector : collectors) {
            ObjectName name = collector.getObjectName();
            String[] pools = collector.getMemoryPoolNames();
            registered &= collector.isValid() && managers.contains(collector)
                    && name.getDomain().equals("java.lang")
                    && name.getKeyProperty("type").equals("GarbageCollector")
                    && name.getKeyProperty("name").equals(collector.getName())
                    && pools.length > 0 && pools != collector.getMemoryPoolNames();
        }
        System.out.println("registered=" + registered);
        long before = total(collectors, false);
        long beforeTime = total(collectors, true);
        System.gc();
        System.out.println("collected=" + (total(collectors, false) > before));
        System.out.println("time-monotonic=" + (total(collectors, true) >= beforeTime));
        GarbageCollectorMXBean first = collectors.get(0);
        collectors.clear();
        System.out.println("shared-bean=" + (ManagementFactory.getGarbageCollectorMXBeans().get(0) == first));
        System.out.println(ManagementFactory.class.getMethod("getGarbageCollectorMXBeans").getGenericReturnType().getTypeName());
        System.out.println(ManagementFactory.class.getMethod("getMemoryManagerMXBeans").getGenericReturnType().getTypeName());
    }
}
