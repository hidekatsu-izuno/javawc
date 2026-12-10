import java.lang.management.LockInfo;
import java.lang.management.MonitorInfo;

public class LockInfoProbe {
    private static void create(String name, int depth, StackTraceElement frame) {
        try {
            MonitorInfo monitor = new MonitorInfo(name, -1, depth, frame);
            System.out.println(monitor.getClassName() + ":" + monitor.getIdentityHashCode()
                    + ":" + monitor.getLockedStackDepth() + ":" + (monitor.getLockedStackFrame() == frame)
                    + ":" + monitor);
        } catch (RuntimeException failure) {
            System.out.println(failure.getClass().getSimpleName() + ":" + failure.getMessage());
        }
    }

    public static void main(String[] args) throws Exception {
        LockInfo lock = new LockInfo("java.lang.Object", 0x00abcdef);
        System.out.println(lock.getClassName() + ":" + lock.getIdentityHashCode() + ":" + lock);
        System.out.println(MonitorInfo.class.getSuperclass().getName());
        StackTraceElement frame = new StackTraceElement("Sample", "run", "Sample.java", 12);
        create("Sample", 2, frame);
        create("Sample", -8, null);
        create("Sample", 0, null);
        create("Sample", -2, frame);
        create(null, -2, frame);
        System.out.println(MonitorInfo.class.getMethod("getLockedStackFrame").getReturnType().getName());
    }
}
