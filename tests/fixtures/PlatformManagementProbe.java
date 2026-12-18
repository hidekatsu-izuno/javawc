import java.lang.management.*;
import java.util.List;
import java.util.Set;

public class PlatformManagementProbe {
    interface Other extends PlatformManagedObject {}

    static void check(Class<? extends PlatformManagedObject> type) {
        try {
            List<? extends PlatformManagedObject> beans = ManagementFactory.getPlatformMXBeans(type);
            System.out.println(type.getSimpleName() + "/" + !beans.isEmpty() + "/" +
                    type.isInstance(beans.get(0)) + "/" +
                    (beans.get(0) == ManagementFactory.getPlatformMXBeans(type).get(0)));
            try {
                beans.clear();
                System.out.println("clear " + beans.size());
            } catch (UnsupportedOperationException e) {
                System.out.println("fixed");
            }
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName() + "/" + e.getMessage());
        }
    }

    public static void main(String[] args) {
        Set<Class<? extends PlatformManagedObject>> types = ManagementFactory.getPlatformManagementInterfaces();
        System.out.println(types.contains(ThreadMXBean.class) + "/" +
                types.contains(MemoryManagerMXBean.class) + "/" + types.contains(PlatformManagedObject.class));
        try {
            types.clear();
            System.out.println(ManagementFactory.getPlatformManagementInterfaces().contains(ThreadMXBean.class));
        } catch (UnsupportedOperationException e) {
            System.out.println("fixed");
        }
        check(ThreadMXBean.class);
        check(PlatformLoggingMXBean.class);
        check(RuntimeMXBean.class);
        check(MemoryMXBean.class);
        check(OperatingSystemMXBean.class);
        check(CompilationMXBean.class);
        check(ClassLoadingMXBean.class);
        check(MemoryPoolMXBean.class);
        check(MemoryManagerMXBean.class);
        check(GarbageCollectorMXBean.class);
        check(Other.class);
        check(null);
    }
}
