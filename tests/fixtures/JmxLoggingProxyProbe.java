import java.lang.management.*;
import java.util.*;
import java.util.logging.Logger;
import javax.management.*;

public class JmxLoggingProxyProbe {
    public static void main(String[] args) throws Exception {
        Logger logger = Logger.getLogger("javawc.remote.log");
        MBeanServer server = ManagementFactory.getPlatformMBeanServer();
        PlatformLoggingMXBean log = ManagementFactory.getPlatformMXBean(server, PlatformLoggingMXBean.class);
        MBeanInfo info = server.getMBeanInfo(log.getObjectName());
        System.out.println(info.getClassName());
        System.out.println(log.getLoggerNames().contains(logger.getName()));
        System.out.println(log.getParentLoggerName(logger.getName()));
        log.setLoggerLevel(logger.getName(), "FINE");
        System.out.println(logger.getLevel() + "/" + log.getLoggerLevel(logger.getName()));
        log.setLoggerLevel(logger.getName(), null);
        System.out.println(logger.getLevel() == null);
        List<String> methods = new ArrayList<>();
        for (MBeanOperationInfo op : info.getOperations()) methods.add(op.getName() + "/" + op.getSignature().length);
        Collections.sort(methods);
        System.out.println(methods);
    }
}
