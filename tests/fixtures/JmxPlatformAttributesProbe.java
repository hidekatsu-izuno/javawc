import java.lang.management.ManagementFactory;
import java.lang.management.ClassLoadingMXBean;
import javax.management.*;

public class JmxPlatformAttributesProbe {
    static void check(MBeanServer server, String bean, String... attrs) throws Exception {
        ObjectName key = new ObjectName("java.lang:type=" + bean);
        MBeanInfo info = server.getMBeanInfo(key);
        System.out.println(bean + "/" + info.getClassName() + "/" + server.getObjectInstance(key).getClassName());
        System.out.println(server.getAttribute(key,"ObjectName").equals(key));
        for (String name : attrs) {
            for (MBeanAttributeInfo attr : info.getAttributes()) {
                if (name.equals(attr.getName())) {
                    Object value = server.getAttribute(key, name);
                    System.out.println(name + "/" + attr.getType() + "/" + value.getClass().getName() + "/" +
                            attr.isIs() + "/" + attr.isWritable());
                }
            }
        }
        System.out.println(server.getAttributes(key, attrs).size());
    }

    public static void main(String[] args) throws Exception {
        MBeanServer server = ManagementFactory.getPlatformMBeanServer();
        check(server, "ClassLoading", "LoadedClassCount", "TotalLoadedClassCount", "UnloadedClassCount", "Verbose");
        check(server, "Compilation", "Name", "CompilationTimeMonitoringSupported", "TotalCompilationTime");
        check(server, "Runtime", "Name", "VmName", "SpecVersion", "StartTime", "Uptime", "BootClassPathSupported", "InputArguments");
        check(server, "OperatingSystem", "Name", "Arch", "Version", "AvailableProcessors", "SystemLoadAverage");
        check(server, "Threading", "ThreadCount", "PeakThreadCount", "AllThreadIds", "TotalStartedThreadCount",
                "ThreadCpuTimeEnabled", "ThreadContentionMonitoringEnabled", "SynchronizerUsageSupported");
        ObjectName key = new ObjectName("java.lang:type=ClassLoading");
        ClassLoadingMXBean bean = ManagementFactory.getClassLoadingMXBean();
        server.setAttribute(key, new Attribute("Verbose", bean.isVerbose()));
        System.out.println(server.getAttribute(key, "Verbose").equals(bean.isVerbose()));
        try {
            server.setAttribute(key, new Attribute("LoadedClassCount", 1));
        } catch (AttributeNotFoundException expected) {
            System.out.println("read only");
        }
        System.out.println(MBeanServerFactory.newMBeanServer().isRegistered(key));
    }
}
