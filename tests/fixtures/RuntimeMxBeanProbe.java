import java.lang.management.ManagementFactory;
import java.lang.management.RuntimeMXBean;
import java.lang.reflect.Method;
import java.util.List;
import java.util.Map;

public class RuntimeMxBeanProbe {
    public static void main(String[] args) throws Exception {
        RuntimeMXBean bean = ManagementFactory.getRuntimeMXBean();
        System.out.println("bean|" + (bean == ManagementFactory.getRuntimeMXBean()) + "|"
                + bean.getObjectName().getCanonicalName());
        List<String> input = bean.getInputArguments();
        System.out.println("arguments|" + input + "|app=" + args[0]);
        try {
            input.add("forbidden");
            System.out.println("arguments mutable");
        } catch (UnsupportedOperationException expected) {
            System.out.println("arguments read-only");
        }

        System.out.println("spec|" + bean.getSpecName() + "|" + bean.getSpecVendor() + "|"
                + bean.getSpecVersion() + "|" + bean.getManagementSpecVersion());
        System.out.println("vm|" + bean.getVmName().equals(System.getProperty("java.vm.name"))
                + "|" + bean.getVmVendor().equals(System.getProperty("java.vm.vendor"))
                + "|" + bean.getVmVersion().equals(System.getProperty("java.vm.version")));
        System.out.println("paths|" + bean.getClassPath().equals(System.getProperty("java.class.path"))
                + "|" + !bean.getClassPath().isEmpty()
                + "|" + bean.getLibraryPath().equals(System.getProperty("java.library.path")));
        if (bean.isBootClassPathSupported()) {
            System.out.println("boot|" + (bean.getBootClassPath() != null));
        } else {
            try {
                bean.getBootClassPath();
                System.out.println("boot unexpectedly returned");
            } catch (UnsupportedOperationException expected) {
                System.out.println("boot|" + expected.getMessage());
            }
        }

        String name = bean.getName();
        int at = name.indexOf('@');
        long namePid = Long.parseLong(at < 0 ? name : name.substring(0, at));
        System.out.println("name|" + (namePid > 0) + "|" + name.equals(bean.getName()));
        try {
            Method getPid = RuntimeMXBean.class.getMethod("getPid");
            System.out.println("pid|" + (((Long) getPid.invoke(bean)).longValue() == namePid));
        } catch (NoSuchMethodException expected) {
            System.out.println("pid unavailable");
        }
        long start = bean.getStartTime();
        long before = bean.getUptime();
        Thread.sleep(20);
        long after = bean.getUptime();
        long wall = System.currentTimeMillis();
        System.out.println("time|" + (start > 0 && start <= wall) + "|" + (before >= 0)
                + "|" + (after >= before + 10) + "|" + (Math.abs(wall - start - after) < 4000));

        String key = "javawc.runtime.snapshot";
        System.setProperty(key, "initial");
        System.getProperties().put("javawc.runtime.non-string", Integer.valueOf(17));
        Map<String, String> snapshot = bean.getSystemProperties();
        System.setProperty(key, "changed");
        Map<String, String> later = bean.getSystemProperties();
        later.put(key, "copy");
        System.out.println("properties|" + snapshot.get(key) + "|" + System.getProperty(key)
                + "|" + later.get(key) + "|" + snapshot.containsKey("javawc.runtime.non-string"));
    }
}
