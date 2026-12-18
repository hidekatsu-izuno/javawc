import java.lang.management.*;
import java.lang.reflect.Method;
import java.util.*;
import javax.management.*;

public class PlatformMappingProbe {
    public static void main(String[] args) throws Exception {
        System.out.println(MemoryType.class.isEnum() + "/" + (Enum.valueOf(MemoryType.class, "HEAP") == MemoryType.HEAP));
        MBeanServerConnection server = ManagementFactory.getPlatformMBeanServer();
        RuntimeMXBean runtime = ManagementFactory.getPlatformMXBean(server, RuntimeMXBean.class);
        System.out.println(runtime.getInputArguments().equals(ManagementFactory.getRuntimeMXBean().getInputArguments()));
        String key = "javawc.mxbean.mapping";
        System.setProperty(key, "initial");
        Map<String,String> copy = runtime.getSystemProperties();
        System.setProperty(key, "changed");
        System.out.println(copy.get(key) + "/" + runtime.getSystemProperties().get(key));
        System.clearProperty(key);
        boolean matches = true;
        for (MemoryPoolMXBean pool : ManagementFactory.getPlatformMXBeans(server, MemoryPoolMXBean.class)) {
            MemoryType type = pool.getType();
            matches &= type == MemoryType.HEAP || type == MemoryType.NON_HEAP;
            matches &= pool.getUsage().getUsed() >= 0;
        }
        System.out.println(matches);
        for (String method : new String[]{"getPlatformMXBean","getPlatformMXBeans"}) {
            Method m = ManagementFactory.class.getMethod(method, MBeanServerConnection.class, Class.class);
            System.out.println(m.getGenericReturnType().getTypeName() + "/" + Arrays.toString(m.getExceptionTypes()));
        }
        System.out.println(RuntimeMXBean.class.getMethod("getSystemProperties").getGenericReturnType().getTypeName());
    }
}
